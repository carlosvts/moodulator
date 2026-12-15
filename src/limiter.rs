// src/limiter.rs
//! Limitador de pico do moodulator (spec 009, D-46). Só processa amostras: sem
//! sensores nem dados pessoais (PRIV-001).
//!
//! Sempre ligado, no fim da cadeia (depois do volume). Garante que a saída
//! nunca passa do teto, `min(1, max_volume)` (0 dBFS no máximo; D-46), sem
//! cortar a onda (o corte duro distorce):
//!
//! 1. O som atrasa `L` frames (2 ms, "lookahead"): o limitador vê um pico
//!    antes de ele sair.
//! 2. Para cada frame que entra, `need` = ganho que esse frame precisaria
//!    (1 se não passa do teto, `1/pico` se passa).
//! 3. `hold` = o menor `need` dos últimos `L + 1` frames.
//! 4. `rel` desce na hora até `hold`; para subir, espera 10 ms e volta devagar
//!    (150 ms): assim o ganho não "bombeia" entre os picos dos graves.
//! 5. O ganho aplicado é a média de `rel` nos últimos `L + 1` frames: a queda
//!    vira uma rampa de 2 ms que termina exatamente no pico.
//!
//! Por que nunca passa: cada `rel` da média é ≤ `need` do frame que está
//! saindo (a janela do mínimo cobre esse frame), então a média também é.
//!
//! Abaixo do teto o ganho é exatamente 1.0: a saída é a entrada atrasada 2 ms,
//! bit a bit (SC-001). Nada aqui aloca depois de `Limiter::new` (FR-013).

/// Quanto o limitador enxerga à frente (atraso fixo do som).
const LOOKAHEAD_SECONDS: f32 = 0.002;
/// Depois de reduzir, espera isto antes de soltar.
const HOLD_SECONDS: f32 = 0.010;
/// Constante de tempo da soltura (volta ao ganho 1).
const RELEASE_SECONDS: f32 = 0.150;

pub(crate) struct Limiter {
    channels: usize,
    /// Teto da saída: `min(1, max_volume)`.
    ceiling: f32,
    /// Atraso em frames (`L`).
    lookahead: usize,
    /// Janela do mínimo e da média: `L + 1` frames.
    window: usize,
    /// Atraso do som: anel de `L` frames.
    delay: Vec<f32>,
    d_pos: usize,
    /// `need` dos últimos `window` frames.
    need: Vec<f32>,
    n_pos: usize,
    /// Frames até o último `need < 1` sair da janela (0 = janela toda em 1).
    over_left: usize,
    /// Em f64: perto de 1, o passo da soltura some no arredondamento de f32.
    rel: f64,
    hold_left: u32,
    hold_frames: u32,
    release_coef: f64,
    /// `rel` dos últimos `window` frames e a soma deles.
    avg: Vec<f32>,
    a_pos: usize,
    avg_sum: f64,
    /// Frames até o último `rel < 1` sair da média (0 = ganho exatamente 1).
    reduced_left: usize,
    /// Conta frames para recalcular a soma (sem acumular erro).
    resum_left: usize,
    block_min_gain: f32,
    pub(crate) resets: u32,
}

impl Limiter {
    /// Aloca tudo aqui, fora do callback.
    pub(crate) fn new(fs: u32, channels: usize, ceiling: f32) -> Self {
        let fs = fs as f32;
        let channels = channels.max(1);
        let lookahead = ((LOOKAHEAD_SECONDS * fs).round() as usize).max(1);
        let window = lookahead + 1;
        Self {
            channels,
            ceiling: if ceiling.is_finite() {
                ceiling.clamp(0.0, 1.0)
            } else {
                1.0
            },
            lookahead,
            window,
            delay: vec![0.0; lookahead * channels],
            d_pos: 0,
            need: vec![1.0; window],
            n_pos: 0,
            over_left: 0,
            rel: 1.0,
            hold_left: 0,
            hold_frames: (HOLD_SECONDS * fs).round() as u32,
            release_coef: (-1.0 / (RELEASE_SECONDS as f64 * fs as f64)).exp(),
            avg: vec![1.0; window],
            a_pos: 0,
            avg_sum: window as f64,
            reduced_left: 0,
            resum_left: window,
            block_min_gain: 1.0,
            resets: 0,
        }
    }

    /// Atraso que o limitador acrescenta, em frames.
    pub(crate) fn latency(&self) -> usize {
        self.lookahead
    }

    /// Zera tudo (seek/rewind ou estado inválido): atraso em silêncio, ganho 1.
    pub(crate) fn reset(&mut self) {
        self.delay.fill(0.0);
        self.d_pos = 0;
        self.need.fill(1.0);
        self.n_pos = 0;
        self.over_left = 0;
        self.rel = 1.0;
        self.hold_left = 0;
        self.avg.fill(1.0);
        self.a_pos = 0;
        self.avg_sum = self.window as f64;
        self.reduced_left = 0;
        self.resum_left = self.window;
    }

    /// Menor ganho aplicado desde a última chamada (para o status); volta a 1.
    pub(crate) fn take_block_min_gain(&mut self) -> f32 {
        std::mem::replace(&mut self.block_min_gain, 1.0)
    }

    /// Recebe um frame e devolve, no mesmo slice, o frame de `L` frames atrás
    /// com o ganho aplicado.
    pub(crate) fn process_frame(&mut self, frame: &mut [f32]) {
        let ch = self.channels.min(frame.len());
        let mut peak = 0.0f32;
        let mut finite = true;
        for &x in &frame[..ch] {
            finite &= x.is_finite();
            peak = peak.max(x.abs());
        }
        if !finite {
            // FAIL-002: valor inválido zera o estado; este frame entra como silêncio.
            self.reset();
            self.resets += 1;
            frame[..ch].fill(0.0);
            peak = 0.0;
        }

        // 2-3. need deste frame e mínimo da janela.
        let need = if peak > self.ceiling {
            self.ceiling / peak
        } else {
            1.0
        };
        self.need[self.n_pos] = need;
        self.n_pos = (self.n_pos + 1) % self.window;
        if need < 1.0 {
            self.over_left = self.window;
        } else if self.over_left > 0 {
            self.over_left -= 1;
        }
        let hold = if self.over_left == 0 {
            1.0
        } else {
            self.need.iter().copied().fold(1.0, f32::min) as f64
        };

        // 4. Desce na hora; sobe depois do hold, devagar.
        if hold < self.rel {
            self.rel = hold;
            self.hold_left = self.hold_frames;
        } else if self.hold_left > 0 {
            self.hold_left -= 1;
        } else if self.rel < hold {
            self.rel = hold - (hold - self.rel) * self.release_coef;
            if hold - self.rel < 1e-5 {
                self.rel = hold;
            }
        }

        // 5. Média móvel de rel.
        let old = self.avg[self.a_pos];
        let rel = self.rel as f32;
        self.avg[self.a_pos] = rel;
        self.a_pos = (self.a_pos + 1) % self.window;
        self.avg_sum += rel as f64 - old as f64;
        self.resum_left -= 1;
        if self.resum_left == 0 {
            self.avg_sum = self.avg.iter().map(|&v| v as f64).sum();
            self.resum_left = self.window;
        }
        if rel < 1.0 {
            self.reduced_left = self.window;
        } else if self.reduced_left > 0 {
            self.reduced_left -= 1;
        }
        let gain = if self.reduced_left == 0 {
            1.0
        } else {
            (self.avg_sum / self.window as f64) as f32
        };
        self.block_min_gain = self.block_min_gain.min(gain);

        // 1. Troca o frame pelo atrasado, com o ganho.
        let base = self.d_pos * self.channels;
        for (c, s) in frame[..ch].iter_mut().enumerate() {
            let delayed = self.delay[base + c];
            self.delay[base + c] = *s;
            *s = delayed * gain;
        }
        self.d_pos = (self.d_pos + 1) % self.lookahead;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: u32 = 48_000;

    fn run(l: &mut Limiter, input: &[f32], channels: usize) -> Vec<f32> {
        let mut out = input.to_vec();
        for frame in out.chunks_mut(channels) {
            l.process_frame(frame);
        }
        out
    }

    fn sine(freq: f32, amp: f32, seconds: f32) -> Vec<f32> {
        (0..(seconds * FS as f32) as usize)
            .map(|i| amp * (2.0 * std::f32::consts::PI * freq * i as f32 / FS as f32).sin())
            .collect()
    }

    /// Distorção harmônica total de um seno de `freq` (períodos inteiros).
    pub(crate) fn thd(s: &[f32], freq: f32, fs: f32) -> f32 {
        let period = fs / freq;
        let n = ((s.len() as f32 / period).floor() * period) as usize;
        let s = &s[..n];
        let mean = s.iter().map(|&v| v as f64).sum::<f64>() / n as f64;
        let (mut re, mut im, mut total) = (0.0f64, 0.0f64, 0.0f64);
        for (i, &v) in s.iter().enumerate() {
            let v = v as f64 - mean;
            let w = 2.0 * std::f64::consts::PI * freq as f64 * i as f64 / fs as f64;
            re += v * w.cos();
            im += v * w.sin();
            total += v * v;
        }
        let fund = 2.0 * (re * re + im * im) / (n as f64 * n as f64); // amplitude²/… ×2
        let total = total / n as f64; // potência média
        let fund_power = fund; // potência da fundamental = A²/2 = 2(re²+im²)/n²
        ((total - fund_power).max(0.0) / fund_power).sqrt() as f32
    }

    #[test]
    fn below_ceiling_is_delayed_identity() {
        // SC-001: abaixo do teto = entrada atrasada L, bit a bit, também
        // depois de uma redução e da soltura.
        let mut l = Limiter::new(FS, 1, 1.0);
        let lat = l.latency();
        assert_eq!(lat, 96);
        let quiet = sine(440.0, 0.99, 1.0);
        let out = run(&mut l, &quiet, 1);
        assert!(out[..lat].iter().all(|&v| v == 0.0));
        assert!(out[lat..] == quiet[..quiet.len() - lat], "primeira passada");

        run(&mut l, &sine(440.0, 3.0, 0.5), 1); // reduz
        run(&mut l, &vec![0.0; FS as usize * 2], 1); // solta
        assert!((l.take_block_min_gain() - 1.0 / 3.0).abs() < 1e-3);
        let out = run(&mut l, &quiet, 1);
        assert!(
            out[lat..] == quiet[..quiet.len() - lat],
            "depois da soltura"
        );
        assert_eq!(l.take_block_min_gain(), 1.0);
    }

    #[test]
    fn never_above_ceiling() {
        // SC-002: ruído, tons, batidas secas e quadrada com pico 4.
        let mut l = Limiter::new(FS, 2, 1.0);
        let mut x = 7u32;
        let mut input = Vec::new();
        for i in 0..(FS as usize * 60) {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (x >> 8) as f32 / (1u32 << 23) as f32 - 1.0;
            let sec = i / FS as usize;
            let v = match sec % 4 {
                0 => 4.0 * noise,
                1 => 4.0 * (2.0 * std::f32::consts::PI * 60.0 * i as f32 / FS as f32).sin(),
                2 => {
                    if i % 4800 == 0 {
                        4.0
                    } else {
                        0.1 * noise
                    }
                }
                _ => {
                    if (i / 240) % 2 == 0 {
                        4.0
                    } else {
                        -4.0
                    }
                }
            };
            input.push(v);
            input.push(-0.5 * v);
        }
        let out = run(&mut l, &input, 2);
        let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak <= 1.0 + 1e-6, "pico {peak}");
        assert!(out.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn tone_above_ceiling_is_clean_and_steady() {
        // SC-003: seno 6 dB acima → THD ≤ 1 % e nível estável depois de 100 ms.
        for freq in [1000.0, 100.0] {
            let mut l = Limiter::new(FS, 1, 1.0);
            let out = run(&mut l, &sine(freq, 2.0, 2.0), 1);
            let steady = &out[FS as usize / 2..];
            let d = thd(steady, freq, FS as f32);
            assert!(d <= 0.01, "{freq} Hz: THD {:.2} %", d * 100.0);
            // Pico por janela de 50 ms: variação ≤ 0,5 dB.
            let win = FS as usize / 20;
            let peaks: Vec<f32> = out[FS as usize / 10..]
                .chunks(win)
                .filter(|c| c.len() == win)
                .map(|c| c.iter().fold(0.0f32, |m, v| m.max(v.abs())))
                .collect();
            let (lo, hi) = peaks
                .iter()
                .fold((f32::MAX, 0.0f32), |(a, b), &p| (a.min(p), b.max(p)));
            assert!(20.0 * (hi / lo).log10() <= 0.5, "{freq} Hz: {lo}..{hi}");
            assert!(hi <= 1.0 + 1e-6);
        }
        // Referência: o corte duro de hoje.
        let clipped: Vec<f32> = sine(1000.0, 2.0, 1.0)
            .iter()
            .map(|v| v.clamp(-1.0, 1.0))
            .collect();
        assert!(thd(&clipped, 1000.0, FS as f32) > 0.15);
    }

    #[test]
    fn stereo_gain_is_linked() {
        let mut l = Limiter::new(FS, 2, 1.0);
        let left = sine(300.0, 3.0, 0.5);
        let input: Vec<f32> = left.iter().flat_map(|&v| [v, 0.25 * v]).collect();
        let out = run(&mut l, &input, 2);
        for f in out.chunks(2).skip(100) {
            if f[0].abs() > 1e-3 {
                assert!((f[1] / f[0] - 0.25).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn invalid_input_resets() {
        let mut l = Limiter::new(FS, 1, 1.0);
        run(&mut l, &sine(300.0, 3.0, 0.2), 1);
        let out = run(&mut l, &[f32::NAN, f32::INFINITY, 0.5], 1);
        assert!(out.iter().all(|v| v.is_finite()));
        assert_eq!(l.resets, 2); // NaN e inf: dois frames inválidos
        // Depois do reset, o atraso está em silêncio.
        let out = run(&mut l, &vec![0.0; 200], 1);
        assert!(out.iter().all(|&v| v == 0.0 || v == 0.5));
    }

    #[test]
    fn reset_clears_delay() {
        let mut l = Limiter::new(FS, 1, 1.0);
        run(&mut l, &sine(300.0, 0.9, 0.1), 1);
        l.reset();
        let out = run(&mut l, &vec![0.0; 200], 1);
        assert!(out.iter().all(|&v| v == 0.0));
    }
}
