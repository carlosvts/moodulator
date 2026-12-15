// src/compressor.rs
//! Compressor do moodulator (spec 009, D-46). Só processa amostras: sem
//! sensores nem dados pessoais (PRIV-001).
//!
//! Aproxima as partes baixas e altas da música. Um botão `c` (0..1) move
//! juntos o limiar, a razão e a compensação de nível:
//!
//! - limiar `T = −6 − 24·c` dBFS (de −6 a −30);
//! - razão `R = 1 + 3·c` (até 4:1): acima do limiar, cada 4 dB a mais na
//!   entrada viram 1 dB na saída;
//! - compensação `M = K·(−T)·(1 − 1/R)` dB: devolve parte do volume perdido,
//!   para o nível médio não cair ao ligar.
//!
//! O nível é medido por uma envoltória de pico (sobe em 10 ms, desce em 150 ms),
//! com o mesmo ganho para todos os canais (a imagem estéreo não anda). Com
//! `c = 0` o compressor fica desligado e a saída é a entrada, bit a bit.
//!
//! Fica antes do volume (Carlos): mudar o volume não muda o quanto comprime.
//! Nada aqui aloca (FR-013).

use crate::filter::Ramp;

pub const COMPRESSION_MIN: f32 = 0.0;
pub const COMPRESSION_MAX: f32 = 1.0;

const COEF_BLOCK: u32 = 32;
const RAMP_SECONDS: f32 = 0.2;
const ATTACK_SECONDS: f32 = 0.010;
const RELEASE_SECONDS: f32 = 0.150;
/// Largura do joelho suave, em dB.
const KNEE_DB: f32 = 6.0;
/// Quanto da redução no limiar volta como compensação. Calibrado (T013) para
/// o nível médio mudar no máximo ±3 dB ao ligar (SC-005): com 0,65, a música
/// de teste fica entre −1,6 e +1,6 dB (c = 0,3..1) e ruído com dinâmica, +2 dB.
const MAKEUP_K: f32 = 0.65;

/// Limiar (dBFS), razão e compensação (dB) para o botão `c`.
pub(crate) fn curve(c: f32) -> (f32, f32, f32) {
    let c = c.clamp(0.0, 1.0);
    let t = -6.0 - 24.0 * c;
    let r = 1.0 + 3.0 * c;
    let m = MAKEUP_K * (-t) * (1.0 - 1.0 / r);
    (t, r, m)
}

/// Redução de ganho (dB, ≤ 0) para um nível `level` (dBFS), com joelho suave.
fn reduction_db(level: f32, t: f32, r: f32) -> f32 {
    let over = level - t;
    let slope = 1.0 / r - 1.0;
    if 2.0 * over < -KNEE_DB {
        0.0
    } else if 2.0 * over.abs() <= KNEE_DB {
        slope * (over + KNEE_DB / 2.0).powi(2) / (2.0 * KNEE_DB)
    } else {
        slope * over
    }
}

fn sanitize(c: f32) -> Option<f32> {
    c.is_finite()
        .then(|| c.clamp(COMPRESSION_MIN, COMPRESSION_MAX))
}

pub(crate) struct Compressor {
    channels: usize,
    amount: Ramp,
    threshold: f32,
    ratio: f32,
    makeup: f32,
    env: f32,
    attack: f32,
    release: f32,
    /// false = desligado (saída = entrada).
    active: bool,
    countdown: u32,
    block_max_reduction: f32,
    pub(crate) resets: u32,
}

impl Compressor {
    pub(crate) fn new(fs: u32, channels: usize, amount: f32) -> Self {
        let fs = fs as f32;
        let amount = sanitize(amount).unwrap_or(0.0);
        let (threshold, ratio, makeup) = curve(amount);
        Self {
            channels: channels.max(1),
            amount: Ramp::new(amount, RAMP_SECONDS * fs / COEF_BLOCK as f32),
            threshold,
            ratio,
            makeup,
            env: 0.0,
            attack: (-1.0 / (ATTACK_SECONDS * fs)).exp(),
            release: (-1.0 / (RELEASE_SECONDS * fs)).exp(),
            active: amount > 0.0,
            countdown: COEF_BLOCK,
            block_max_reduction: 0.0,
            resets: 0,
        }
    }

    /// Novo alvo (uma vez por buffer). Limita de novo (SAFE-001); NaN é ignorado.
    pub(crate) fn set_target(&mut self, c: f32) {
        if let Some(c) = sanitize(c) {
            self.amount.set_target(c);
            if c > 0.0 {
                self.active = true;
            }
        }
    }

    pub(crate) fn current(&self) -> f32 {
        self.amount.current
    }

    /// Zera a envoltória (seek/rewind): o trecho novo não herda redução.
    pub(crate) fn reset(&mut self) {
        self.env = 0.0;
    }

    /// Maior redução (dB, ≥ 0, sem a compensação) desde a última chamada.
    pub(crate) fn take_block_max_reduction_db(&mut self) -> f32 {
        std::mem::replace(&mut self.block_max_reduction, 0.0)
    }

    pub(crate) fn process_frame(&mut self, frame: &mut [f32]) {
        if !self.active {
            return; // bit a bit (SC-001)
        }
        self.countdown -= 1;
        if self.countdown == 0 {
            self.countdown = COEF_BLOCK;
            self.update_block();
            if !self.active {
                return;
            }
        }
        let n = self.channels.min(frame.len());
        let x = frame[..n].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let coef = if x > self.env {
            self.attack
        } else {
            self.release
        };
        self.env = x + (self.env - x) * coef;
        let level = 20.0 * self.env.max(1e-9).log10();
        let gr = reduction_db(level, self.threshold, self.ratio);
        if gr < 0.0 {
            self.block_max_reduction = self.block_max_reduction.max(-gr);
        }
        let gain = 10f32.powf((gr + self.makeup) / 20.0);
        for s in &mut frame[..n] {
            *s *= gain;
        }
    }

    /// A cada bloco: rampa, curva, checagem de estado e desligamento.
    fn update_block(&mut self) {
        let c = self.amount.tick();
        let (t, r, m) = curve(c);
        self.threshold = t;
        self.ratio = r;
        self.makeup = m;
        if !self.env.is_finite() {
            // FAIL-002: estado inválido → zera e segue.
            self.env = 0.0;
            self.resets += 1;
        }
        if c == 0.0 && self.amount.target() == 0.0 {
            self.active = false;
            self.env = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: u32 = 48_000;

    fn run(c: &mut Compressor, input: &[f32], channels: usize) -> Vec<f32> {
        let mut out = input.to_vec();
        for frame in out.chunks_mut(channels) {
            c.process_frame(frame);
        }
        out
    }

    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32).sqrt()
    }

    fn db(x: f32) -> f32 {
        20.0 * x.log10()
    }

    fn sine(freq: f32, amp: f32, n: usize, offset: usize) -> impl Iterator<Item = f32> {
        (offset..offset + n)
            .map(move |i| amp * (2.0 * std::f32::consts::PI * freq * i as f32 / FS as f32).sin())
    }

    /// Trechos de 1 s alternando −30 e −6 dBFS (pico), seno de 1 kHz.
    fn alternating(seconds: usize) -> Vec<f32> {
        let mut v = Vec::new();
        for k in 0..seconds {
            let amp = if k % 2 == 0 {
                10f32.powf(-30.0 / 20.0)
            } else {
                0.5
            };
            v.extend(sine(1000.0, amp, FS as usize, k * FS as usize));
        }
        v
    }

    /// Diferença (dB) entre os trechos alto e baixo, medida no meio de cada um.
    fn section_gap(out: &[f32]) -> f32 {
        let s = FS as usize;
        let quiet = rms(&out[4 * s + s / 2..5 * s]);
        let loud = rms(&out[5 * s + s / 2..6 * s]);
        db(loud) - db(quiet)
    }

    #[test]
    fn curve_is_monotonic() {
        let (t0, r0, m0) = curve(0.0);
        assert_eq!((t0, r0, m0), (-6.0, 1.0, 0.0));
        let mut last = curve(0.0);
        for k in 1..=10 {
            let now = curve(k as f32 / 10.0);
            assert!(now.0 < last.0 && now.1 > last.1 && now.2 > last.2);
            last = now;
        }
        assert_eq!(reduction_db(-40.0, -30.0, 4.0), 0.0);
        assert!((reduction_db(-6.0, -30.0, 4.0) + 18.0).abs() < 1e-4);
    }

    #[test]
    fn zero_is_bit_exact() {
        // SC-001 / FR-005, também depois de ir a 1 e voltar.
        let input: Vec<f32> = sine(440.0, 0.8, FS as usize, 0).collect();
        let mut c = Compressor::new(FS, 1, 0.0);
        assert_eq!(run(&mut c, &input, 1), input);
        c.set_target(1.0);
        run(&mut c, &input, 1);
        c.set_target(0.0);
        run(&mut c, &input, 1);
        assert_eq!(c.current(), 0.0);
        assert_eq!(run(&mut c, &input, 1), input);
    }

    #[test]
    fn narrows_the_gap_between_quiet_and_loud() {
        // SC-004: 24 dB de diferença → ≤ 12 dB com c = 1; monotônico.
        let input = alternating(8);
        let mut last = f32::MAX;
        for c in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let mut comp = Compressor::new(FS, 1, c);
            let gap = section_gap(&run(&mut comp, &input, 1));
            println!("c = {c}: diferença {gap:.1} dB");
            assert!(gap < last + 1e-3, "não monotônico em {c}");
            last = gap;
        }
        assert!(last <= 12.0, "c = 1: {last:.1} dB");
    }

    #[test]
    fn stereo_gain_is_linked() {
        let left: Vec<f32> = sine(300.0, 0.9, FS as usize, 0).collect();
        let input: Vec<f32> = left.iter().flat_map(|&v| [v, 0.1 * v]).collect();
        let mut c = Compressor::new(FS, 2, 1.0);
        let out = run(&mut c, &input, 2);
        for f in out.chunks(2).skip(1000) {
            if f[0].abs() > 1e-3 {
                assert!((f[1] / f[0] - 0.1).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn quiet_noise_does_not_breathe() {
        // Silêncio e ruído baixo (−60 dBFS) com c = 1: nível estável.
        let mut x = 3u32;
        let noise: Vec<f32> = (0..FS as usize * 10)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                1e-3 * ((x >> 8) as f32 / (1u32 << 23) as f32 - 1.0)
            })
            .collect();
        let mut c = Compressor::new(FS, 1, 1.0);
        let out = run(&mut c, &noise, 1);
        let levels: Vec<f32> = out[FS as usize..]
            .chunks(FS as usize / 2)
            .map(|w| db(rms(w)))
            .collect();
        let (lo, hi) = levels
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), &l| (a.min(l), b.max(l)));
        assert!(hi - lo <= 1.0, "{lo:.1}..{hi:.1} dB");
        let silence = run(&mut c, &vec![0.0; 1000], 1);
        assert!(silence.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn invalid_state_resets() {
        let mut c = Compressor::new(FS, 1, 1.0);
        c.env = f32::NAN; // estado corrompido
        run(&mut c, &[0.5; 64], 1);
        assert_eq!(c.resets, 1);
        let out = run(&mut c, &[0.5; 64], 1);
        assert!(out.iter().all(|v| v.is_finite()));
        c.set_target(f32::NAN);
        c.set_target(5.0);
        assert_eq!(c.amount.target(), 1.0);
    }

    #[test]
    fn sweep_has_no_jumps() {
        // SC-006: c 0↔1 a cada 33 ms por 30 s, seno de 440 Hz.
        let input: Vec<f32> = sine(440.0, 0.5, FS as usize * 30, 0).collect();
        let jump = |s: &[f32]| {
            s.windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max)
        };
        // Referência: o próprio seno (o maior nível que sai, com c perto de 0).
        let natural = jump(&input);
        let mut c = Compressor::new(FS, 1, 0.0);
        let step = (0.033 * FS as f32) as usize;
        let mut out = Vec::new();
        for (k, chunk) in input.chunks(step).enumerate() {
            let phase = (k as f32 * 0.033 / 4.0).fract();
            c.set_target(1.0 - (2.0 * phase - 1.0).abs());
            out.extend(run(&mut c, chunk, 1));
        }
        assert!(out.iter().all(|v| v.is_finite()));
        assert!(jump(&out) <= 2.0 * natural, "{} vs {natural}", jump(&out));
    }

    #[test]
    fn level_stays_close_when_turned_on() {
        // SC-005 (T013): ruído com dinâmica (trechos de −30 a −6 dBFS) → RMS
        // com c = 1 a ±3 dB do RMS com c = 0.
        let mut x = 11u32;
        let mut input = Vec::new();
        for k in 0..20 {
            let level = -30.0 + 24.0 * ((k * 7) % 10) as f32 / 9.0;
            let amp = 10f32.powf(level / 20.0);
            for _ in 0..FS as usize / 2 {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                input.push(amp * ((x >> 8) as f32 / (1u32 << 23) as f32 - 1.0));
            }
        }
        let mut c = Compressor::new(FS, 1, 1.0);
        let out = run(&mut c, &input, 1);
        let gain = db(rms(&out)) - db(rms(&input));
        println!("c = 1: nível {gain:+.2} dB");
        assert!(gain.abs() <= 3.0, "{gain:+.2} dB");
    }

    /// T013 com música de verdade (se houver em `musics/`). Rodar à mão:
    /// `cargo test --release --lib -- --ignored compression_on_music --nocapture`
    #[test]
    #[ignore]
    fn compression_on_music() {
        let Ok(audio) = crate::decoder::load_music("musics/i-wish-you-love.mp3") else {
            println!("sem música; pulando");
            return;
        };
        let ch = audio.channel_count;
        for c in [0.3, 0.7, 1.0] {
            let mut comp = Compressor::new(audio.sample_rate, ch, c);
            let out = run(&mut comp, &audio.samples, ch);
            let gain = db(rms(&out)) - db(rms(&audio.samples));
            let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            println!("c = {c}: nível {gain:+.2} dB, pico {:.2} dBFS", db(peak));
            assert!(gain.abs() <= 3.0, "c = {c}: {gain:+.2} dB");
        }
    }
}
