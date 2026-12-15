// src/reverb.rs
//! Reverb do moodulator (spec 008, D-45). Só processa amostras: sem sensores
//! nem dados pessoais (PRIV-001).
//!
//! FDN (Feedback Delay Network) de 8 linhas: o som entra em 8 atrasos de
//! tamanhos diferentes; a saída de cada um passa por um passa-baixa (os agudos
//! morrem mais rápido, como numa sala) e por uma matriz Householder, que joga
//! um pouco de cada linha em todas as outras sem ganhar nem perder energia, e
//! volta para a entrada. Cada eco vira 8, que viram 64...: a cauda.
//!
//! O ganho de cada linha sai da duração da cauda pedida (RT60, queda de 60 dB):
//! `g = 10^(−3·atraso/(RT60·fs))`. Um botão `r` (0..1) move juntos a duração
//! (0,3 s a 3,5 s) e a mistura. Com `r = 0` o reverb fica desligado e a saída é
//! a entrada, bit a bit (SC-001).
//!
//! Nada aqui aloca depois de `Reverb::new` (FR-013).

use crate::filter::Ramp;

pub const REVERB_MIN: f32 = 0.0;
pub const REVERB_MAX: f32 = 1.0;

const LINES: usize = 8;
/// Tamanhos das linhas a 48 kHz (25 a 65 ms), primos: os ecos não coincidem.
const DELAYS_48K: [usize; LINES] = [1201, 1433, 1693, 1931, 2203, 2477, 2741, 3121];
/// Separa o som direto do começo da sala.
const PREDELAY_SECONDS: f32 = 0.010;
/// Duração da cauda (RT60) nos extremos do botão.
const RT60_MIN: f32 = 0.3;
const RT60_MAX: f32 = 3.5;
/// RT60 dos agudos = RT60 × isto (abafamento).
const HF_RATIO: f32 = 0.5;
/// Quanto o som direto recua com `r = 1`.
const DRY_DROP: f32 = 0.35;
/// Ganho do molhado depois da normalização por energia. Calibrado com ruído
/// branco (T017): com r = 1 o RMS fica ~+0,3 dB acima do seco (SC-003: ≤ +3 dB).
const WET_LEVEL: f32 = 1.08;
/// Coeficientes recalculados a cada `COEF_BLOCK` frames.
const COEF_BLOCK: u32 = 32;
const RAMP_SECONDS: f32 = 0.2;
/// Pico do molhado abaixo disto (−80 dB) = cauda apagada (fim com dreno).
const SILENT: f32 = 1e-4;
/// Sinais de entrada e saída por linha (descorrelacionam esquerda e direita).
const IN_SIGN: [f32; LINES] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
const OUT_L: [f32; LINES] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
const OUT_R: [f32; LINES] = [1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0];

/// Duração da cauda para o botão `r`, em segundos (escala log).
pub(crate) fn rt60(r: f32) -> f32 {
    RT60_MIN * (RT60_MAX / RT60_MIN).powf(r.clamp(0.0, 1.0))
}

/// Ganho por volta de uma linha de `delay` amostras para cair 60 dB em `rt60` s.
fn line_gain(delay: usize, rt60: f32, fs: f32) -> f32 {
    10f32.powf(-3.0 * delay as f32 / (rt60 * fs))
}

fn sanitize(r: f32) -> Option<f32> {
    r.is_finite().then(|| r.clamp(REVERB_MIN, REVERB_MAX))
}

pub(crate) struct Reverb {
    channels: usize,
    fs: f32,
    /// As 8 linhas num buffer só: linha i em `start[i]..start[i] + len[i]`.
    buf: Vec<f32>,
    start: [usize; LINES],
    len: [usize; LINES],
    pos: [usize; LINES],
    predelay: Vec<f32>,
    pd_pos: usize,
    amount: Ramp,
    /// Passa-baixa de cada linha: `s = b·y + a·s_anterior` (ganho de volta incluso).
    coef_a: [f32; LINES],
    coef_b: [f32; LINES],
    state: [f32; LINES],
    dry: f32,
    dry_target: f32,
    dry_step: f32,
    wet: f32,
    wet_target: f32,
    wet_step: f32,
    /// false = desligado (saída = entrada).
    active: bool,
    countdown: u32,
    block_peak: f32,
    tail_silent: bool,
    pub(crate) resets: u32,
}

impl Reverb {
    /// Aloca tudo aqui, fora do callback.
    pub(crate) fn new(fs: u32, channels: usize, amount: f32) -> Self {
        let fs = fs as f32;
        let mut len = [0; LINES];
        let mut start = [0; LINES];
        let mut total = 0;
        for i in 0..LINES {
            len[i] = ((DELAYS_48K[i] as f32 * fs / 48_000.0).round() as usize).max(1);
            start[i] = total;
            total += len[i];
        }
        let amount = sanitize(amount).unwrap_or(0.0);
        let mut r = Self {
            channels: channels.max(1),
            fs,
            buf: vec![0.0; total],
            start,
            len,
            pos: [0; LINES],
            predelay: vec![0.0; ((PREDELAY_SECONDS * fs).round() as usize).max(1)],
            pd_pos: 0,
            amount: Ramp::new(amount, RAMP_SECONDS * fs / COEF_BLOCK as f32),
            coef_a: [0.0; LINES],
            coef_b: [0.0; LINES],
            state: [0.0; LINES],
            dry: 1.0,
            dry_target: 1.0,
            dry_step: 0.0,
            wet: 0.0,
            wet_target: 0.0,
            wet_step: 0.0,
            active: false,
            countdown: 0,
            block_peak: 0.0,
            tail_silent: true,
            resets: 0,
        };
        if amount > 0.0 {
            // Já começa no valor pedido, sem rampa.
            r.active = true;
            r.apply_coefficients(amount);
            r.dry = r.dry_target;
            r.wet = r.wet_target;
            r.countdown = COEF_BLOCK;
        }
        r
    }

    /// Novo alvo (uma vez por buffer). Limita de novo (SAFE-001); NaN é ignorado.
    pub(crate) fn set_target(&mut self, amount: f32) {
        if let Some(r) = sanitize(amount) {
            self.amount.set_target(r);
        }
    }

    /// Valor atual (no meio da rampa, se houver).
    pub(crate) fn current(&self) -> f32 {
        self.amount.current
    }

    #[cfg(test)]
    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    /// true quando o molhado ficou abaixo de −80 dB num bloco inteiro.
    pub(crate) fn tail_silent(&self) -> bool {
        !self.active || self.tail_silent
    }

    /// Duração atual da cauda, em segundos (para o limite do dreno no fim).
    pub(crate) fn current_rt60(&self) -> f32 {
        rt60(self.amount.current)
    }

    /// Apaga a cauda (seek/rewind, com o som já mudo). Mantém o valor do botão.
    pub(crate) fn reset(&mut self) {
        self.buf.fill(0.0);
        self.predelay.fill(0.0);
        self.state = [0.0; LINES];
        self.block_peak = 0.0;
        self.tail_silent = true;
    }

    /// Processa um frame no lugar.
    #[inline]
    pub(crate) fn process_frame(&mut self, frame: &mut [f32]) {
        if !self.active {
            if self.amount.target() == 0.0 {
                return; // desligado: saída = entrada, bit a bit
            }
            self.active = true;
            self.countdown = 0;
        }
        if self.countdown == 0 {
            self.update_block();
            if !self.active {
                return;
            }
            self.countdown = COEF_BLOCK;
        }
        self.countdown -= 1;

        let n = self.channels.min(frame.len());
        let input = frame[..n].iter().sum::<f32>() / n as f32;

        // Pré-atraso.
        let pd = self.predelay[self.pd_pos];
        self.predelay[self.pd_pos] = input;
        self.pd_pos += 1;
        if self.pd_pos == self.predelay.len() {
            self.pd_pos = 0;
        }

        // Lê as linhas, abafa, soma para a Householder.
        let mut s = [0.0f32; LINES];
        let mut sum = 0.0;
        for i in 0..LINES {
            let y = self.buf[self.start[i] + self.pos[i]];
            let v = self.coef_b[i] * y + self.coef_a[i] * self.state[i];
            self.state[i] = v;
            s[i] = v;
            sum += v;
        }
        let k = 2.0 / LINES as f32;
        let (mut out_l, mut out_r) = (0.0, 0.0);
        for i in 0..LINES {
            out_l += OUT_L[i] * s[i];
            out_r += OUT_R[i] * s[i];
            // Householder: A·s = s − (2/N)·Σs. Escreve de volta com a entrada.
            let idx = self.start[i] + self.pos[i];
            self.buf[idx] = IN_SIGN[i] * pd + (s[i] - k * sum);
            self.pos[i] += 1;
            if self.pos[i] == self.len[i] {
                self.pos[i] = 0;
            }
        }

        self.dry += self.dry_step;
        self.wet += self.wet_step;
        let wet_l = self.wet * out_l;
        let wet_r = self.wet * out_r;
        self.block_peak = self.block_peak.max(wet_l.abs()).max(wet_r.abs());
        for (c, x) in frame[..n].iter_mut().enumerate() {
            let w = if c % 2 == 0 { wet_l } else { wet_r };
            // Garante |seco + molhado| ≤ 1 antes do volume (teto, SAFE-002).
            *x = (self.dry * *x + w).clamp(-1.0, 1.0);
        }
    }

    /// A cada bloco: rampa, coeficientes, checagem de estado e desligamento.
    fn update_block(&mut self) {
        // Fecha o bloco anterior exatamente nos alvos.
        self.dry = self.dry_target;
        self.wet = self.wet_target;
        self.tail_silent = self.block_peak < SILENT;
        self.block_peak = 0.0;

        if !self.state.iter().all(|v| v.is_finite()) {
            // FAIL-002: estado inválido → apaga a cauda, segue seco neste bloco.
            self.reset();
            self.resets += 1;
        }

        let r = self.amount.tick();
        if r == 0.0 && self.amount.target() == 0.0 && self.wet == 0.0 {
            // Chegou ao seco: desliga e esvazia (a cauda já está muda, wet = 0).
            self.active = false;
            self.dry = 1.0;
            self.dry_target = 1.0;
            self.reset();
            return;
        }
        self.apply_coefficients(r);
        self.dry_step = (self.dry_target - self.dry) / COEF_BLOCK as f32;
        self.wet_step = (self.wet_target - self.wet) / COEF_BLOCK as f32;
    }

    fn apply_coefficients(&mut self, r: f32) {
        let t_low = rt60(r);
        let t_high = t_low * HF_RATIO;
        let mut energy = 0.0;
        for i in 0..LINES {
            let gl = line_gain(self.len[i], t_low, self.fs);
            let gh = line_gain(self.len[i], t_high, self.fs);
            // Passa-baixa de 1 polo com ganho gl em 0 Hz e gh em Nyquist.
            let a = (gl - gh) / (gl + gh);
            self.coef_a[i] = a;
            self.coef_b[i] = gl * (1.0 - a);
            energy += 1.0 / (1.0 - gl * gl);
        }
        energy /= LINES as f32;
        self.dry_target = 1.0 - DRY_DROP * r;
        self.wet_target = r * WET_LEVEL / (energy.sqrt() * (LINES as f32).sqrt());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: u32 = 48_000;

    fn run_mono(rv: &mut Reverb, input: &[f32]) -> Vec<f32> {
        input
            .iter()
            .map(|&x| {
                let mut f = [x];
                rv.process_frame(&mut f);
                f[0]
            })
            .collect()
    }

    /// RT60 pela integral de Schroeder: queda de −5 a −35 dB, × 2.
    fn measure_rt60(h: &[f32], fs: f32) -> f32 {
        let mut edc = vec![0.0f64; h.len() + 1];
        for i in (0..h.len()).rev() {
            edc[i] = edc[i + 1] + (h[i] as f64).powi(2);
        }
        let total = edc[0];
        let db = |i: usize| 10.0 * (edc[i] / total).log10();
        let t5 = (0..h.len()).find(|&i| db(i) <= -5.0).unwrap();
        let t35 = (0..h.len()).find(|&i| db(i) <= -35.0).unwrap();
        2.0 * (t35 - t5) as f32 / fs
    }

    /// Ruído determinístico (LCG) em −1..1.
    pub(crate) fn noise(n: usize, seed: u32) -> Vec<f32> {
        let mut s = seed;
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (s >> 8) as f32 / (1u32 << 23) as f32 - 1.0
            })
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn rt60_mapping() {
        assert!((rt60(0.0) - 0.3).abs() < 1e-6);
        assert!((rt60(1.0) - 3.5).abs() < 1e-5);
        assert!((0..=10).map(|i| rt60(i as f32 / 10.0)).is_sorted());
        assert!(line_gain(3121, 3.5, 44_100.0) < 1.0);
    }

    #[test]
    fn zero_is_bit_exact() {
        // SC-001: desligado não toca na amostra; nem depois de ir a 1 e voltar.
        let input = noise(20_000, 1);
        let mut rv = Reverb::new(FS, 1, 0.0);
        assert_eq!(run_mono(&mut rv, &input), input);
        rv.set_target(1.0);
        run_mono(&mut rv, &noise(30_000, 2));
        rv.set_target(0.0);
        run_mono(&mut rv, &noise(20_000, 3)); // rampa de 200 ms + 1 bloco
        assert!(!rv.is_active());
        assert_eq!(run_mono(&mut rv, &input), input);
    }

    #[test]
    fn invalid_targets_and_state() {
        let mut rv = Reverb::new(FS, 2, 0.0);
        rv.set_target(f32::NAN);
        assert_eq!(rv.amount.target(), 0.0);
        rv.set_target(5.0);
        assert_eq!(rv.amount.target(), 1.0);
        // FAIL-002: estado não finito → zera e conta.
        let mut f = [0.5, 0.5];
        rv.process_frame(&mut f);
        rv.state[3] = f32::NAN;
        for _ in 0..COEF_BLOCK {
            let mut f = [0.5, 0.5];
            rv.process_frame(&mut f);
        }
        assert_eq!(rv.resets, 1);
        for _ in 0..10_000 {
            let mut f = [0.5, -0.5];
            rv.process_frame(&mut f);
            assert!(f.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn tail_length_follows_knob() {
        // SC-002: r = 1 → RT60 entre 2 e 4 s; r = 0,3 → ≤ 1 s; monotônico.
        let mut last = 0.0;
        for r in [0.2f32, 0.3, 0.5, 0.8, 1.0] {
            let mut rv = Reverb::new(FS, 1, r);
            let mut imp = vec![0.0; FS as usize * 6];
            imp[0] = 1.0;
            let out = run_mono(&mut rv, &imp);
            let t = measure_rt60(&out[1..], FS as f32);
            if r == 1.0 {
                assert!((2.0..=4.0).contains(&t), "r = 1: RT60 {t}");
            }
            if r == 0.3 {
                assert!(t <= 1.0, "r = 0,3: RT60 {t}");
            }
            assert!(t > last, "r = {r}: {t} <= {last}");
            last = t;
        }
    }

    #[test]
    fn stable_and_dies_out() {
        // SC-005 / FR-006: 60 s de ruído com r = 1, depois silêncio.
        let mut rv = Reverb::new(FS, 2, 1.0);
        let mut per_second = Vec::new();
        let noise = noise(FS as usize * 2, 9);
        for sec in 0..60 {
            let mut sq = 0.0f64;
            for i in 0..FS as usize {
                let x = 0.3 * noise[(sec * FS as usize + i) % noise.len()];
                let mut f = [x, x];
                rv.process_frame(&mut f);
                assert!(f.iter().all(|v| v.is_finite()));
                sq += (f[0] * f[0]) as f64;
            }
            per_second.push((sq / FS as f64).sqrt());
        }
        let late_max = per_second[5..].iter().cloned().fold(0.0, f64::max);
        assert!(late_max <= per_second[4] * 1.2, "{per_second:?}");
        // 10 s de silêncio: abaixo de −90 dBFS no último segundo.
        let mut peak = 0.0f32;
        for i in 0..FS as usize * 10 {
            let mut f = [0.0, 0.0];
            rv.process_frame(&mut f);
            if i >= FS as usize * 9 {
                peak = peak.max(f[0].abs()).max(f[1].abs());
            }
        }
        assert!(peak < 10f32.powf(-90.0 / 20.0), "pico {peak}");
    }

    #[test]
    fn sweep_has_no_jumps() {
        // SC-004 / AUD-002: r varrendo 0↔1 a cada 33 ms por 30 s sobre 440 Hz.
        let fs = FS as f32;
        let sine = |i: usize| 0.5 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / fs).sin();
        let block = (fs * 0.033) as usize;
        let max_jump = |sweep: bool| {
            let mut rv = Reverb::new(FS, 1, if sweep { 0.0 } else { 1.0 });
            let (mut prev, mut jump) = (0.0f32, 0.0f32);
            for b in 0..(30.0 * fs) as usize / block {
                if sweep {
                    rv.set_target(if (b / 20) % 2 == 0 { 1.0 } else { 0.0 });
                }
                for j in 0..block {
                    let mut f = [sine(b * block + j)];
                    rv.process_frame(&mut f);
                    assert!(f[0].is_finite());
                    jump = jump.max((f[0] - prev).abs());
                    prev = f[0];
                }
            }
            jump
        };
        let fixed = max_jump(false);
        let swept = max_jump(true);
        assert!(swept <= 2.0 * fixed, "varrendo {swept} vs fixo {fixed}");
    }

    #[test]
    fn level_is_compensated_and_peak_capped() {
        // SC-003 (no módulo): RMS com r = 1 até +3 dB do seco; |saída| ≤ 1.
        let input: Vec<f32> = noise(FS as usize * 10, 4);
        let mut rv = Reverb::new(FS, 1, 1.0);
        let out = run_mono(&mut rv, &input);
        let gain_db = 20.0 * (rms(&out[FS as usize..]) / rms(&input[FS as usize..])).log10();
        eprintln!("ganho com r = 1: {gain_db:.2} dB");
        assert!((0.0..=3.0).contains(&gain_db), "ganho {gain_db:.2} dB");
        assert!(out.iter().all(|v| v.abs() <= 1.0));
    }

    #[test]
    fn stereo_outputs_differ() {
        let mut rv = Reverb::new(FS, 2, 1.0);
        let mut diff = 0.0f32;
        for x in noise(FS as usize, 5) {
            let mut f = [x * 0.3, x * 0.3];
            rv.process_frame(&mut f);
            diff = diff.max((f[0] - f[1]).abs());
        }
        assert!(diff > 0.01, "esquerda e direita iguais");
    }
}
