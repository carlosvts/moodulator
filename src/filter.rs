// src/filter.rs
//! Filtro de timbre (spec 006, D-43). Roda no callback, depois do WSOLA e antes
//! do volume. Só processa amostras: sem sensores nem dados pessoais (PRIV-001).
//!
//! - `Svf`: filtro de variáveis de estado "topology-preserving" (Zavalishin/Simper).
//!   O estado (`ic1`, `ic2`) continua válido quando corte e Q mudam: dá para
//!   modular rápido sem estalo nem instabilidade.
//! - `ToneFilter`: um passa-baixa e um passa-alta em série por canal, controlados
//!   por um eixo `tone` (-1..+1) e uma ressonância (Q). Ver research.md.
//!
//! Nada aqui aloca depois de `ToneFilter::new` (FR-013).

use std::f32::consts::{FRAC_1_SQRT_2, PI};

pub const TONE_MIN: f32 = -1.0;
pub const TONE_MAX: f32 = 1.0;
/// Sem realce (Butterworth).
pub const RESONANCE_MIN: f32 = FRAC_1_SQRT_2;
/// Teto da ressonância (D-43): realce forte, mas o ganho é compensado.
pub const RESONANCE_MAX: f32 = 4.0;

/// De quantos em quantos frames os coeficientes são recalculados (`tan()` é caro).
const COEF_BLOCK: usize = 32;
/// Duração da rampa de tone/ressonância (TIM-002).
const RAMP_SECONDS: f32 = 0.2;
/// |tone| abaixo disto: mistura som original e filtrado (0 = original exato).
const MIX_ZONE: f32 = 0.05;
/// |tone| abaixo disto: o Q efetivo cresce do mínimo até o pedido.
const Q_ZONE: f32 = 0.25;
/// Cortes nos extremos do eixo e na posição "aberta".
const LP_MIN_HZ: f32 = 200.0;
const HP_MAX_HZ: f32 = 2_000.0;
const OPEN_LP_HZ: f32 = 20_000.0;
const OPEN_HP_HZ: f32 = 20.0;

/// Rampa linear: anda do valor atual até o alvo em `len` passos.
pub(crate) struct Ramp {
    pub(crate) current: f32,
    target: f32,
    step: f32,
    len: f32,
}

impl Ramp {
    pub(crate) fn new(value: f32, len: f32) -> Self {
        Self {
            current: value,
            target: value,
            step: 0.0,
            len: len.max(1.0),
        }
    }

    pub(crate) fn set_target(&mut self, target: f32) {
        if target != self.target {
            // Alvo novo, mesmo no meio da rampa: parte do valor atual.
            self.target = target;
            self.step = (target - self.current) / self.len;
        }
    }

    pub(crate) fn target(&self) -> f32 {
        self.target
    }

    pub(crate) fn tick(&mut self) -> f32 {
        if self.current != self.target {
            self.current += self.step;
            let passed = (self.step > 0.0 && self.current >= self.target)
                || (self.step < 0.0 && self.current <= self.target);
            if passed || self.step == 0.0 {
                self.current = self.target;
            }
        }
        self.current
    }
}

/// Um filtro SVF TPT (2ª ordem). Dá passa-baixa e passa-alta do mesmo estado.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Svf {
    ic1: f32,
    ic2: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
}

impl Svf {
    pub(crate) fn new() -> Self {
        let mut s = Self {
            ic1: 0.0,
            ic2: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            k: 0.0,
        };
        s.set(1_000.0, RESONANCE_MIN, 48_000.0);
        s
    }

    /// Corte `fc` (Hz), ressonância `q`, taxa `fs`. `fc` fica abaixo de Nyquist.
    pub(crate) fn set(&mut self, fc: f32, q: f32, fs: f32) {
        let fc = fc.clamp(10.0, 0.45 * fs);
        let g = (PI * fc / fs).tan();
        self.k = 1.0 / q.max(RESONANCE_MIN);
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// Uma amostra: devolve (passa-baixa, passa-alta).
    #[inline]
    pub(crate) fn process(&mut self, x: f32) -> (f32, f32) {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v2, x - self.k * v1 - v2)
    }

    pub(crate) fn reset(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }

    pub(crate) fn is_finite(&self) -> bool {
        self.ic1.is_finite() && self.ic2.is_finite()
    }
}

/// Ganho máximo de um passa-baixa/alta de 2ª ordem com ressonância `q`.
pub(crate) fn peak_gain(q: f32) -> f32 {
    if q > RESONANCE_MIN + 1e-4 {
        q / (1.0 - 1.0 / (4.0 * q * q)).sqrt()
    } else {
        1.0
    }
}

/// Parâmetros derivados de (tone, q). Ver data-model.md ("Derivados").
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Targets {
    pub lp_fc: f32,
    pub lp_q: f32,
    pub hp_fc: f32,
    pub hp_q: f32,
    /// 0 = só o som original; 1 = só o filtrado.
    pub mix: f32,
    /// Compensação de ganho: 1 / pico do Q efetivo (SAFE-001).
    pub comp: f32,
}

pub(crate) fn targets(tone: f32, q: f32) -> Targets {
    let a = tone.abs().min(1.0);
    let mix = (a / MIX_ZONE).min(1.0);
    let q_ef = RESONANCE_MIN + (q - RESONANCE_MIN) * (a / Q_ZONE).min(1.0);
    let comp = 1.0 / peak_gain(q_ef);
    if tone < 0.0 {
        Targets {
            // Escala logarítmica: 20 kHz em 0, 200 Hz em -1.
            lp_fc: OPEN_LP_HZ * (LP_MIN_HZ / OPEN_LP_HZ).powf(a),
            lp_q: q_ef,
            hp_fc: OPEN_HP_HZ,
            hp_q: RESONANCE_MIN,
            mix,
            comp,
        }
    } else {
        Targets {
            lp_fc: OPEN_LP_HZ,
            lp_q: RESONANCE_MIN,
            // 20 Hz em 0, 2 kHz em +1.
            hp_fc: OPEN_HP_HZ * (HP_MAX_HZ / OPEN_HP_HZ).powf(a),
            hp_q: q_ef,
            mix,
            comp,
        }
    }
}

/// Timbre por canal: passa-baixa → passa-alta, misturado com o som original.
pub(crate) struct ToneFilter {
    lp: Vec<Svf>,
    hp: Vec<Svf>,
    fs: f32,
    tone: Ramp,
    resonance: Ramp,
    mix: f32,
    mix_step: f32,
    comp: f32,
    comp_step: f32,
    /// Frames até o próximo recálculo de coeficientes.
    countdown: usize,
    /// Filtro desligado (tone 0 parado): a amostra passa intacta.
    bypass: bool,
    /// Quantas vezes um estado inválido foi zerado (FAIL-002; para testes).
    pub(crate) resets: u64,
}

impl ToneFilter {
    /// Aloca tudo aqui, fora do callback.
    pub(crate) fn new(fs: u32, channels: usize, tone: f32, q: f32) -> Self {
        let fs = fs as f32;
        let ramp_len = RAMP_SECONDS * fs / COEF_BLOCK as f32;
        let tone = sanitize_tone(tone).unwrap_or(0.0);
        let q = sanitize_q(q).unwrap_or(RESONANCE_MIN);
        let t = targets(tone, q);
        let mut f = Self {
            lp: vec![Svf::new(); channels.max(1)],
            hp: vec![Svf::new(); channels.max(1)],
            fs,
            tone: Ramp::new(tone, ramp_len),
            resonance: Ramp::new(q, ramp_len),
            mix: t.mix,
            mix_step: 0.0,
            comp: t.comp,
            comp_step: 0.0,
            countdown: 0,
            bypass: tone == 0.0,
            resets: 0,
        };
        f.apply_coefficients(&t);
        f
    }

    /// Novos alvos (uma vez por buffer). Limita de novo, independente de quem chama (SAFE-002).
    pub(crate) fn set_targets(&mut self, tone: f32, q: f32) {
        if let Some(t) = sanitize_tone(tone) {
            self.tone.set_target(t);
        }
        if let Some(q) = sanitize_q(q) {
            self.resonance.set_target(q);
        }
    }

    /// Timbre atual (no meio da rampa, se houver).
    pub(crate) fn current_tone(&self) -> f32 {
        self.tone.current
    }

    /// Zera o estado dos filtros (seek/rewind, com o som já mudo).
    pub(crate) fn reset_state(&mut self) {
        for s in self.lp.iter_mut().chain(self.hp.iter_mut()) {
            s.reset();
        }
    }

    /// Filtra um frame (uma amostra por canal), no lugar.
    #[inline]
    pub(crate) fn process_frame(&mut self, frame: &mut [f32]) {
        if self.bypass {
            if self.tone.target() == 0.0 {
                return; // som original, sem custo
            }
            // Vai ligar: parte de estado limpo e de mistura 0 (sem salto).
            self.bypass = false;
            self.reset_state();
            self.mix = 0.0;
            self.countdown = 0;
        }

        if self.countdown == 0 {
            self.update_block();
            if self.bypass {
                return;
            }
        }
        self.countdown -= 1;

        self.mix += self.mix_step;
        self.comp += self.comp_step;
        let (mix, comp) = (self.mix, self.comp);
        for (ch, s) in frame.iter_mut().enumerate() {
            let Some((lp, hp)) = self.lp.get_mut(ch).zip(self.hp.get_mut(ch)) else {
                break;
            };
            let x = *s;
            let low = lp.process(x).0;
            let wet = hp.process(low).1 * comp;
            *s = x + (wet - x) * mix;
        }
    }

    /// A cada `COEF_BLOCK` frames: avança as rampas e recalcula coeficientes.
    fn update_block(&mut self) {
        let tone = self.tone.tick();
        let q = self.resonance.tick();
        if tone == 0.0 && self.tone.target() == 0.0 {
            // A rampa terminou em 0: desliga e devolve o som original exato.
            self.bypass = true;
            self.mix = 0.0;
            self.mix_step = 0.0;
            return;
        }
        let t = targets(tone, q);
        // Mistura e compensação andam amostra a amostra dentro do bloco.
        let n = COEF_BLOCK as f32;
        self.mix_step = (t.mix - self.mix) / n;
        self.comp_step = (t.comp - self.comp) / n;
        self.apply_coefficients(&t);
        // FAIL-002: estado inválido -> zera aquele filtro (a música continua).
        for s in self.lp.iter_mut().chain(self.hp.iter_mut()) {
            if !s.is_finite() {
                s.reset();
                self.resets += 1;
            }
        }
        self.countdown = COEF_BLOCK;
    }

    fn apply_coefficients(&mut self, t: &Targets) {
        for s in self.lp.iter_mut() {
            s.set(t.lp_fc, t.lp_q, self.fs);
        }
        for s in self.hp.iter_mut() {
            s.set(t.hp_fc, t.hp_q, self.fs);
        }
    }
}

fn sanitize_tone(t: f32) -> Option<f32> {
    t.is_finite().then(|| t.clamp(TONE_MIN, TONE_MAX))
}

fn sanitize_q(q: f32) -> Option<f32> {
    q.is_finite().then(|| q.clamp(RESONANCE_MIN, RESONANCE_MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, fs: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (2.0 * PI * freq * i as f32 / fs).sin())
            .collect()
    }

    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
    }

    fn db(ratio: f32) -> f32 {
        20.0 * ratio.log10()
    }

    /// Filtra um sinal mono com tone/q fixos desde o início; devolve a saída.
    fn run_mono(input: &[f32], fs: u32, tone: f32, q: f32) -> Vec<f32> {
        let mut f = ToneFilter::new(fs, 1, tone, q);
        input
            .iter()
            .map(|&x| {
                let mut fr = [x];
                f.process_frame(&mut fr);
                fr[0]
            })
            .collect()
    }

    #[test]
    fn svf_cutoff_is_minus_3db_and_stable() {
        let fs = 48_000.0;
        let mut s = Svf::new();
        s.set(1_000.0, RESONANCE_MIN, fs);
        let x = sine(1_000.0, fs, 48_000);
        let y: Vec<f32> = x.iter().map(|&v| s.process(v).0).collect();
        let g = db(rms(&y[24_000..]) / rms(&x[24_000..]));
        assert!((g + 3.01).abs() < 0.1, "ganho no corte {g} dB");

        // Entrada no limite por 10 s: estado continua finito.
        s.set(200.0, RESONANCE_MAX, fs);
        for i in 0..480_000 {
            s.process(if i % 2 == 0 { 1.0 } else { -1.0 });
        }
        assert!(s.is_finite());
    }

    #[test]
    fn peak_gain_values() {
        assert_eq!(peak_gain(RESONANCE_MIN), 1.0);
        assert!((peak_gain(4.0) - 4.0316).abs() < 1e-3);
        assert!(peak_gain(2.0) > 2.0);
    }

    #[test]
    fn tone_zero_is_bit_exact() {
        // SC-001: tone 0 devolve a entrada sem mudar nenhum bit.
        let x = sine(440.0, 44_100.0, 44_100);
        assert_eq!(run_mono(&x, 44_100, 0.0, RESONANCE_MAX), x);

        // E volta a ser exato depois de ir a -1 e voltar a 0.
        let mut f = ToneFilter::new(44_100, 1, 0.0, RESONANCE_MIN);
        f.set_targets(-1.0, 2.0);
        for &v in &x[..22_050] {
            f.process_frame(&mut [v]);
        }
        f.set_targets(0.0, 2.0);
        for &v in &x[..22_050] {
            f.process_frame(&mut [v]);
        }
        let tail: Vec<f32> = x
            .iter()
            .map(|&v| {
                let mut fr = [v];
                f.process_frame(&mut fr);
                fr[0]
            })
            .collect();
        assert_eq!(tail, x);
    }

    #[test]
    fn extremes_attenuate_and_pass() {
        // SC-002, nas duas taxas.
        for fs in [44_100u32, 48_000] {
            let n = fs as usize;
            let settle = n / 5; // 200 ms
            let level = |freq: f32, tone: f32| {
                let x = sine(freq, fs as f32, n);
                let y = run_mono(&x, fs, tone, RESONANCE_MIN);
                db(rms(&y[settle..]) / rms(&x[settle..]))
            };
            assert!(level(5_000.0, -1.0) <= -24.0, "LP 5 kHz @ {fs}");
            assert!(level(100.0, -1.0) >= -3.0, "LP 100 Hz @ {fs}");
            assert!(level(100.0, 1.0) <= -24.0, "HP 100 Hz @ {fs}");
            assert!(level(8_000.0, 1.0) >= -3.0, "HP 8 kHz @ {fs}");
        }
    }

    #[test]
    fn output_never_above_input_peak() {
        // SC-003 / SAFE-001: tons de 20 Hz a 20 kHz × tones × Qs.
        let fs = 48_000u32;
        let n = fs as usize / 2;
        let settle = n / 2;
        let mut freq = 20.0f32;
        while freq <= 20_000.0 {
            let x = sine(freq, fs as f32, n);
            for tone in [-1.0, -0.5, -0.1, 0.0, 0.1, 0.5, 1.0] {
                for q in [RESONANCE_MIN, 1.0, 2.0, 4.0] {
                    let y = run_mono(&x, fs, tone, q);
                    let peak = y[settle..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
                    assert!(
                        peak <= 1.0 + 1e-3,
                        "pico {peak} em {freq:.0} Hz, tone {tone}, q {q}"
                    );
                }
            }
            freq *= 2f32.powf(1.0 / 3.0);
        }
    }

    #[test]
    fn fast_sweeps_have_no_jumps() {
        // SC-004 / AUD-002: tone alternando -1/+1 a cada 33 ms por 30 s, com Q 4.
        let fs = 44_100u32;
        let x = sine(440.0, fs as f32, fs as usize * 30);
        let mut f = ToneFilter::new(fs, 1, 0.0, RESONANCE_MAX);
        let block = (fs as f32 * 0.033) as usize;
        let mut prev = 0.0f32;
        let mut max_jump = 0.0f32;
        let mut max_dry_jump = 0.0f32;
        for (i, chunk) in x.chunks(block).enumerate() {
            f.set_targets(if i % 2 == 0 { -1.0 } else { 1.0 }, RESONANCE_MAX);
            for &v in chunk {
                let mut fr = [v];
                f.process_frame(&mut fr);
                assert!(fr[0].is_finite());
                max_jump = max_jump.max((fr[0] - prev).abs());
                prev = fr[0];
            }
        }
        for w in x.windows(2) {
            max_dry_jump = max_dry_jump.max((w[1] - w[0]).abs());
        }
        // O tom de 440 Hz já varia até ~0,063 por amostra; o filtro não pode
        // criar degraus maiores que isso (seria um estalo).
        assert!(
            max_jump <= max_dry_jump * 1.05,
            "salto {max_jump} vs {max_dry_jump}"
        );
        assert_eq!(f.resets, 0);
    }

    #[test]
    fn invalid_targets_are_ignored_or_clamped() {
        let mut f = ToneFilter::new(44_100, 2, 0.0, RESONANCE_MIN);
        f.set_targets(f32::NAN, f32::INFINITY);
        assert_eq!(f.tone.target(), 0.0);
        assert_eq!(f.resonance.target(), RESONANCE_MIN);
        f.set_targets(-7.0, 99.0);
        assert_eq!(f.tone.target(), TONE_MIN);
        assert_eq!(f.resonance.target(), RESONANCE_MAX);
        for _ in 0..44_100 {
            let mut fr = [0.9, -0.9];
            f.process_frame(&mut fr);
            assert!(fr.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        }
    }

    #[test]
    fn invalid_state_is_reset() {
        // FAIL-002: estado corrompido -> zerado no próximo bloco, saída volta a ser finita.
        let mut f = ToneFilter::new(44_100, 1, -0.5, 2.0);
        for _ in 0..64 {
            f.process_frame(&mut [0.5]);
        }
        f.lp[0].ic1 = f32::NAN;
        let mut last = [0.0];
        for _ in 0..128 {
            last = [0.5];
            f.process_frame(&mut last);
        }
        assert!(f.resets >= 1);
        assert!(last[0].is_finite());
    }

    #[test]
    fn ramp_reaches_target_in_200ms() {
        let fs = 44_100u32;
        let mut f = ToneFilter::new(fs, 1, 0.0, RESONANCE_MIN);
        f.set_targets(-0.8, RESONANCE_MIN);
        for _ in 0..(fs as usize / 10) {
            f.process_frame(&mut [0.1]);
        }
        let mid = f.current_tone();
        assert!(mid < -0.2 && mid > -0.6, "meio da rampa {mid}");
        for _ in 0..(fs as usize / 10 + 64) {
            f.process_frame(&mut [0.1]);
        }
        assert_eq!(f.current_tone(), -0.8);
    }
}
