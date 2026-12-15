// src/resample.rs
//! Reamostrador do pitch shift (spec 007, D-44). Só processa amostras: sem
//! sensores nem dados pessoais (PRIV-001).
//!
//! O WSOLA estica o áudio por `velocidade ÷ tom`; este módulo lê a saída dele
//! `tom` vezes mais rápido. Resultado: andamento = velocidade, frequências × tom.
//!
//! Interpolação por sinc com janela de Kaiser. O corte encolhe com o tom
//! (`min(1, 1/tom) · 0,97`): é isso que impede o aliasing ao subir o tom.
//! O reamostrador puxa até `H` frames adiantados da fonte (para o lado direito
//! do núcleo), sem atrasar o som. Com tom 1,0 a amostra passa direto (som
//! original, bit a bit), com crossfade na troca.
//!
//! Nada aqui aloca depois de `Resampler::new` (FR-013).

use crate::filter::Ramp;

pub const PITCH_MIN: f32 = 0.5;
pub const PITCH_MAX: f32 = 2.0;

/// Cruzamentos de zero do sinc de cada lado (qualidade do filtro).
const ZEROS: usize = 16;
/// Pontos da tabela por cruzamento de zero (interpolação linear entre eles).
const TABLE_RES: usize = 256;
/// Janela de Kaiser: ~−90 dB fora da banda.
const KAISER_BETA: f64 = 8.6;
/// Margem do corte abaixo de Nyquist.
const CUTOFF_SCALE: f32 = 0.97;
/// Meia-largura máxima do núcleo (tom 2,0), em amostras de entrada.
pub(crate) const H: usize = 33;
/// Frames adiantados no caminho direto: o mesmo que o núcleo usa com tom 1,0
/// (`ceil(ZEROS / CUTOFF_SCALE) + 1`), para a troca para o sinc não precisar
/// puxar vários frames de uma vez.
const DIRECT_LOOKAHEAD: u64 = 18;
/// Rampa do tom (TIM-002).
const RAMP_SECONDS: f32 = 0.2;
/// Crossfade entre o caminho direto (tom 1,0) e o reamostrado.
const XFADE_SECONDS: f32 = 0.010;
/// Tamanho do buffer circular por canal (potência de 2, folgado para 2·H + puxadas).
const RING: usize = 256;

/// Fonte de frames (o WSOLA, ou um sinal de teste).
pub(crate) trait FrameSource {
    /// Próxima amostra interleaved; 0 depois do fim.
    fn next_sample(&mut self) -> f32;
    /// Tom atual: a fonte estica por velocidade ÷ tom.
    fn set_pitch(&mut self, pitch: f32);
    /// Todo o áudio já foi entregue.
    fn is_finished(&self) -> bool;
}

/// Corte do anti-aliasing, normalizado por Nyquist da entrada.
pub(crate) fn cutoff(pitch: f32) -> f32 {
    (1.0 / pitch).min(1.0) * CUTOFF_SCALE
}

/// Regra de conflito (D-44): a velocidade vence. O WSOLA só estica de 0,25 a 4,
/// então o tom possível fica entre `speed / 4` e `speed / 0,25`.
pub(crate) fn effective_target(pitch: f32, speed: f32) -> f32 {
    if !pitch.is_finite() || !speed.is_finite() || speed <= 0.0 {
        return 1.0;
    }
    pitch
        .clamp(speed / 4.0, speed / 0.25)
        .clamp(PITCH_MIN, PITCH_MAX)
}

/// sinc(x)·kaiser(x/ZEROS) tabelado para |x| < ZEROS.
struct SincTable {
    values: Vec<f32>,
}

impl SincTable {
    fn new() -> Self {
        let n = ZEROS * TABLE_RES + 1;
        let i0_beta = bessel_i0(KAISER_BETA);
        let values = (0..n)
            .map(|i| {
                let x = i as f64 / TABLE_RES as f64;
                let sinc = if i == 0 {
                    1.0
                } else {
                    (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x)
                };
                let t = x / ZEROS as f64;
                let w = bessel_i0(KAISER_BETA * (1.0 - t * t).max(0.0).sqrt()) / i0_beta;
                (sinc * w) as f32
            })
            .collect();
        Self { values }
    }

    #[inline]
    fn value(&self, x: f32) -> f32 {
        let pos = x.abs() * TABLE_RES as f32;
        let i = pos as usize;
        if i + 1 >= self.values.len() {
            return 0.0;
        }
        let frac = pos - i as f32;
        self.values[i] + (self.values[i + 1] - self.values[i]) * frac
    }
}

/// Função de Bessel modificada I0 (série), para a janela de Kaiser.
fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let q = x * x / 4.0;
    for k in 1..50 {
        term *= q / (k * k) as f64;
        sum += term;
        if term < 1e-12 * sum {
            break;
        }
    }
    sum
}

pub(crate) struct Resampler {
    channels: usize,
    /// Um buffer circular por canal, em sequência: canal c em `c*RING..(c+1)*RING`.
    ring: Vec<f32>,
    /// Frames já escritos (coordenada absoluta; as H primeiras repetem o 1º frame).
    written: u64,
    /// Posição de leitura (coordenada absoluta, fracionária).
    read: f64,
    pitch: Ramp,
    /// Peso do caminho reamostrado: 0 = direto, 1 = sinc.
    xfade: f32,
    xfade_step: f32,
    /// Primeiro frame (coordenada absoluta) escrito depois do fim da fonte.
    end: Option<u64>,
    table: SincTable,
}

impl Resampler {
    /// Aloca tudo aqui, fora do callback.
    pub(crate) fn new(fs: u32, channels: usize, pitch: f32) -> Self {
        let pitch = sanitize(pitch).unwrap_or(1.0);
        let fs = fs as f32;
        let mut r = Self {
            channels: channels.max(1),
            ring: vec![0.0; RING * channels.max(1)],
            written: 0,
            read: 0.0,
            pitch: Ramp::new(pitch, RAMP_SECONDS * fs),
            xfade: if pitch == 1.0 { 0.0 } else { 1.0 },
            xfade_step: 1.0 / (XFADE_SECONDS * fs).max(1.0),
            end: None,
            table: SincTable::new(),
        };
        r.reset();
        r
    }

    /// Novo alvo (uma vez por buffer). Limita de novo (SAFE-001).
    pub(crate) fn set_target(&mut self, pitch: f32) {
        if let Some(p) = sanitize(pitch) {
            self.pitch.set_target(p);
        }
    }

    /// Tom atual (no meio da rampa, se houver).
    pub(crate) fn current_pitch(&self) -> f32 {
        self.pitch.current
    }

    /// Esvazia o buffer (seek/rewind, com o som já mudo). Mantém o tom.
    pub(crate) fn reset(&mut self) {
        self.ring.fill(0.0);
        // As H posições antes do início (lado esquerdo do núcleo) recebem o
        // primeiro frame repetido, em `fill_until`.
        // A leitura começa no primeiro frame real: sem atraso; o reamostrador só
        // puxa até H frames adiantados da fonte. Assim o fade-in do engine e o
        // começo do som (seek, rewind) continuam juntos.
        self.written = H as u64;
        self.read = H as f64;
        self.end = None;
    }

    /// true quando a leitura passou de todo o áudio real da fonte.
    pub(crate) fn is_finished(&self) -> bool {
        matches!(self.end, Some(end) if self.read >= end as f64)
    }

    /// Gera um frame (uma amostra por canal) em `out`.
    #[inline]
    pub(crate) fn next_frame(&mut self, src: &mut impl FrameSource, out: &mut [f32]) {
        let pitch = self.pitch.tick();

        // Caminho rápido: tom 1,0 parado e sem crossfade. Leitura inteira,
        // a amostra sai como entrou (SC-001) e o custo fica mínimo (SC-007).
        if self.xfade == 0.0 && pitch == 1.0 && self.pitch.target() == 1.0 {
            let at = self.read as u64;
            self.fill_until(src, at + DIRECT_LOOKAHEAD);
            for (ch, o) in out.iter_mut().enumerate().take(self.channels) {
                *o = self.at(ch, at);
            }
            self.read += 1.0;
            return;
        }

        src.set_pitch(pitch);

        let resampling = !(pitch == 1.0 && self.pitch.target() == 1.0);
        if resampling {
            self.xfade = (self.xfade + self.xfade_step).min(1.0);
        } else if self.xfade > 0.0 {
            self.xfade = (self.xfade - self.xfade_step).max(0.0);
            if self.xfade == 0.0 {
                // Entrou no caminho direto: leitura volta a ser inteira
                // (erro < 0,5 amostra, já escondido pelo crossfade).
                self.read = self.read.round();
            }
        }

        let fc = cutoff(pitch);
        let half = (ZEROS as f32 / fc).ceil() as i64;
        let base = self.read.floor() as i64;
        self.fill_until(src, (base + half + 1) as u64);

        let direct_at = self.read.round() as u64;
        for (ch, o) in out.iter_mut().enumerate().take(self.channels) {
            let direct = if self.xfade < 1.0 {
                self.at(ch, direct_at)
            } else {
                0.0
            };
            let sinc = if self.xfade > 0.0 {
                self.interpolate(ch, base, half, fc)
            } else {
                0.0
            };
            *o = direct + (sinc - direct) * self.xfade;
        }
        self.read += pitch as f64;
    }

    /// Σ h(k)·x(k) em volta de `read`, pesos normalizados (ganho DC = 1).
    #[inline]
    fn interpolate(&self, ch: usize, base: i64, half: i64, fc: f32) -> f32 {
        let mut acc = 0.0f32;
        let mut norm = 0.0f32;
        let first = (base - half + 1).max(0);
        for k in first..=base + half {
            let w = self.table.value((k as f64 - self.read) as f32 * fc);
            acc += w * self.at(ch, k as u64);
            norm += w;
        }
        if norm.abs() > 1e-6 { acc / norm } else { 0.0 }
    }

    #[inline]
    fn at(&self, ch: usize, frame: u64) -> f32 {
        self.ring[ch * RING + (frame as usize & (RING - 1))]
    }

    /// Puxa frames da fonte até ter `upto` frames escritos.
    fn fill_until(&mut self, src: &mut impl FrameSource, upto: u64) {
        while self.written < upto {
            if self.end.is_none() && src.is_finished() {
                self.end = Some(self.written);
            }
            let slot = self.written as usize & (RING - 1);
            for ch in 0..self.channels {
                let s = if self.end.is_some() {
                    0.0
                } else {
                    src.next_sample()
                };
                self.ring[ch * RING + slot] = s;
                if self.written == H as u64 {
                    // Primeiro frame depois do reset: repete-o para trás no lugar do
                    // silêncio, para o núcleo não ver um degrau (sem estalo no seek).
                    for i in 0..H {
                        self.ring[ch * RING + i] = s;
                    }
                }
            }
            self.written += 1;
        }
    }
}

fn sanitize(p: f32) -> Option<f32> {
    p.is_finite().then(|| p.clamp(PITCH_MIN, PITCH_MAX))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::f32::consts::PI;

    /// Fonte de teste: toca `samples` (interleaved) uma vez e termina.
    pub(crate) struct VecSource {
        samples: Vec<f32>,
        pos: usize,
        pub(crate) last_pitch: f32,
    }

    impl VecSource {
        pub(crate) fn new(samples: Vec<f32>) -> Self {
            Self {
                samples,
                pos: 0,
                last_pitch: 1.0,
            }
        }
    }

    impl FrameSource for VecSource {
        fn next_sample(&mut self) -> f32 {
            let s = self.samples.get(self.pos).copied().unwrap_or(0.0);
            self.pos += 1;
            s
        }
        fn set_pitch(&mut self, pitch: f32) {
            self.last_pitch = pitch;
        }
        fn is_finished(&self) -> bool {
            self.pos >= self.samples.len()
        }
    }

    fn tones(freqs: &[f32], fs: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| {
                freqs
                    .iter()
                    .map(|f| (2.0 * PI * f * i as f32 / fs).sin())
                    .sum::<f32>()
                    / freqs.len() as f32
            })
            .collect()
    }

    /// Magnitude da DFT de `x` na frequência `f` (janela de Hann).
    pub(crate) fn dft_mag(x: &[f32], f: f32, fs: f32) -> f32 {
        let n = x.len() as f32;
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, &v) in x.iter().enumerate() {
            let w = 0.5 - 0.5 * (2.0 * PI * i as f32 / n).cos();
            let a = 2.0 * std::f64::consts::PI * f as f64 * i as f64 / fs as f64;
            re += (v * w) as f64 * a.cos();
            im -= (v * w) as f64 * a.sin();
        }
        (re * re + im * im).sqrt() as f32
    }

    fn run(r: &mut Resampler, src: &mut VecSource, frames: usize, channels: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * channels];
        for f in out.chunks_mut(channels) {
            r.next_frame(src, f);
        }
        out
    }

    #[test]
    fn effective_target_rule() {
        assert_eq!(effective_target(2.0, 0.25), 1.0);
        assert_eq!(effective_target(0.5, 4.0), 1.0);
        assert_eq!(effective_target(2.0, 1.0), 2.0);
        assert_eq!(effective_target(0.5, 1.0), 0.5);
        assert_eq!(effective_target(f32::NAN, 1.0), 1.0);
        assert_eq!(effective_target(9.0, 1.0), PITCH_MAX);
    }

    #[test]
    fn table_is_sinc_at_integers() {
        let t = SincTable::new();
        assert_eq!(t.value(0.0), 1.0);
        for k in 1..ZEROS {
            assert!(t.value(k as f32).abs() < 1e-6);
        }
        assert_eq!(t.value(ZEROS as f32 + 0.5), 0.0);
        // O caminho direto adianta o mesmo que o núcleo com tom 1,0.
        let half = (ZEROS as f32 / cutoff(1.0)).ceil() as u64;
        assert_eq!(DIRECT_LOOKAHEAD, half + 1);
        // A meia-largura máxima (tom 2,0) cabe em H.
        assert!((ZEROS as f32 / cutoff(PITCH_MAX)).ceil() as usize <= H);
    }

    #[test]
    fn dc_gain_is_one() {
        for pitch in [0.5, 1.3, 2.0] {
            let mut src = VecSource::new(vec![0.5; 20_000]);
            let mut r = Resampler::new(48_000, 1, pitch);
            let out = run(&mut r, &mut src, 4_000, 1);
            for &v in &out[200..] {
                assert!((v - 0.5).abs() < 1e-4, "tom {pitch}: {v}");
            }
        }
    }

    #[test]
    fn pitch_one_is_original() {
        // SC-001: tom 1,0 = entrada, bit a bit, mono e estéreo.
        for channels in [1usize, 2] {
            let n = 5_000;
            let input: Vec<f32> = (0..n * channels)
                .map(|i| ((i * 7919) % 1000) as f32 / 1000.0 - 0.5)
                .collect();
            let mut src = VecSource::new(input.clone());
            let mut r = Resampler::new(44_100, channels, 1.0);
            let out = run(&mut r, &mut src, n, channels);
            assert_eq!(out, input);
        }
    }

    #[test]
    fn no_aliasing_at_pitch_two() {
        // SC-004: 15 kHz com tom 2,0 iria a 30 kHz e voltaria como 18 kHz.
        let fs = 48_000.0;
        let input = tones(&[1_000.0, 15_000.0], fs, 120_000);
        let mut src = VecSource::new(input);
        let mut r = Resampler::new(48_000, 1, 2.0);
        let out = run(&mut r, &mut src, 48_000, 1);
        let x = &out[4_000..36_000];
        let wanted = dft_mag(x, 2_000.0, fs);
        let alias = [17_900.0, 18_000.0, 18_100.0]
            .iter()
            .map(|&f| dft_mag(x, f, fs))
            .fold(0.0f32, f32::max);
        let db = 20.0 * (alias / wanted).log10();
        assert!(db <= -40.0, "alias em {db:.1} dB");
    }

    #[test]
    fn sweeps_and_crossfade_have_no_jumps() {
        // SC-005 / AUD-002: varrendo 0,5↔2 e passando por 1,0 (crossfade).
        let fs = 44_100.0;
        let input = tones(&[440.0], fs, 44_100 * 80);
        let mut src = VecSource::new(input);
        let mut r = Resampler::new(44_100, 1, 1.0);
        let block = (fs * 0.033) as usize;
        let targets = [2.0, 0.5, 1.0, 1.2, 1.0, 0.7];
        let mut prev = 0.0f32;
        let mut max_jump = 0.0f32;
        for i in 0..(30.0 * fs) as usize / block {
            r.set_target(targets[(i / 6) % targets.len()]);
            for _ in 0..block {
                let mut f = [0.0];
                r.next_frame(&mut src, &mut f);
                assert!(f[0].is_finite());
                max_jump = max_jump.max((f[0] - prev).abs());
                prev = f[0];
            }
        }
        // O maior passo natural é o de 880 Hz (440 Hz no tom 2,0).
        let natural = 2.0 * PI * 880.0 / fs;
        assert!(max_jump <= 2.0 * natural, "salto {max_jump} vs {natural}");
    }

    #[test]
    fn source_gets_pitch_and_end_is_not_cut() {
        let input = vec![0.25; 1_000];
        let mut src = VecSource::new(input);
        let mut r = Resampler::new(44_100, 1, 0.5);
        let mut out = Vec::new();
        while !r.is_finished() {
            let mut f = [0.0];
            r.next_frame(&mut src, &mut f);
            out.push(f[0]);
            assert!(out.len() < 10_000);
        }
        assert_eq!(src.last_pitch, 0.5);
        // Tom 0,5: 1 000 frames de entrada viram ~2 000 de saída (+ atraso).
        let loud = out.iter().filter(|v| v.abs() > 0.2).count();
        assert!((1_900..=2_100).contains(&loud), "{loud} frames");
    }
}
