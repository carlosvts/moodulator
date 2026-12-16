// src/tempo.rs
//! Estimativa do BPM global de uma música (spec 012, D-52).
//!
//! Roda uma vez, na abertura, sobre as amostras já decodificadas: nada aqui
//! toca no áudio em tempo real, lê arquivo ou guarda dados. Método clássico
//! (Ellis 2007, librosa `beat.tempo`):
//!
//! 1. mono (média dos canais);
//! 2. **envelope de ataques**: quanto o espectro "sobe" de um quadro para o
//!    outro (fluxo espectral), ~86 valores por segundo a 44,1 kHz;
//! 3. tira a tendência lenta (média de ~0,5 s), suaviza e centra em zero;
//! 4. **autocorrelação**: para cada período possível, quanto o envelope se
//!    parece com ele mesmo deslocado daquele período. O pulso da música aparece
//!    como um pico;
//! 5. entre metade e dobro, prefere o mais perto de 120 BPM (peso suave);
//! 6. interpolação no pico, para ter precisão abaixo de um quadro.
//!
//! A **confiança** é a autocorrelação no período escolhido dividida pela do
//! período zero (0..1): ~1 para um clique regular, perto de 0 para ruído, fala
//! ou som sem pulso. Abaixo de [`CONFIDENCE_THRESHOLD`], o BPM fica desconhecido:
//! nunca inventamos um valor.

use rustfft::FftPlanner;
use rustfft::num_complex::Complex;

/// Faixa do BPM devolvido.
pub(crate) const MIN_BPM: f32 = 60.0;
pub(crate) const MAX_BPM: f32 = 200.0;
/// Centro e largura (em oitavas) da preferência entre metade e dobro.
const PRIOR_CENTER: f32 = 120.0;
const PRIOR_SIGMA: f32 = 1.0;
/// Abaixo disto, o BPM fica desconhecido (calibrado no T020, research R3).
pub(crate) const CONFIDENCE_THRESHOLD: f32 = 0.30;
/// Mínimo de duração com som (do primeiro ao último trecho acima de -60 dBFS).
const MIN_SOUND_S: f32 = 10.0;
const SOUND_RMS: f32 = 0.001; // -60 dBFS
/// Janela da análise: ~93 ms (4096 amostras a 44,1/48 kHz), como no librosa.
/// Mais curta, ela não separa notas próximas e o "batimento" entre elas
/// (um acorde parado) pareceria pulso.
const WINDOW_S: f32 = 0.093;
/// Passo entre quadros, em amostras (~86 envelopes/s a 44,1 kHz).
const HOP: usize = 512;
/// Faixa de períodos comparados (mais larga que a devolvida, para metade/dobro).
const SEARCH_MIN_BPM: f32 = 30.0;
const SEARCH_MAX_BPM: f32 = 400.0;
/// Bins considerados no fluxo espectral.
const FLUX_MIN_HZ: f32 = 30.0;
const FLUX_MAX_HZ: f32 = 8000.0;
/// Compressão da magnitude: ln(1 + GAMMA·|X|).
const GAMMA: f32 = 1000.0;
/// Subidas menores que isto (em unidades de log) são ruído numérico, não ataques.
const FLUX_FLOOR: f32 = 0.05;
/// Piso por quadro, na soma das subidas: um som parado (ex.: acorde sustentado)
/// ainda "mexe" um pouco o espectro pelo batimento entre notas (≤ ~2,5 medido),
/// enquanto um ataque de verdade passa de dezenas (mediana ~28 numa música).
const FRAME_FLOOR: f32 = 5.0;
/// Janela da média móvel que tira a tendência lenta do envelope.
const DETREND_S: f32 = 0.5;

/// Resultado da estimativa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TempoEstimate {
    /// `Some` só com confiança ≥ limiar e valor em `MIN_BPM..=MAX_BPM`.
    pub bpm: Option<f32>,
    /// 0..1, sempre finita.
    pub confidence: f32,
}

impl TempoEstimate {
    const UNKNOWN: TempoEstimate = TempoEstimate {
        bpm: None,
        confidence: 0.0,
    };
}

/// Estima o BPM de `samples` (intercaladas, `channels` canais, `sample_rate` Hz).
pub(crate) fn estimate(samples: &[f32], sample_rate: u32, channels: usize) -> TempoEstimate {
    let channels = channels.max(1);
    if sample_rate == 0 {
        return TempoEstimate::UNKNOWN;
    }
    let fs = sample_rate as f32;
    let frames = samples.len() / channels;
    let mono = |i: usize| -> f32 {
        let base = i * channels;
        samples[base..base + channels].iter().sum::<f32>() / channels as f32
    };

    // Quanto dura a parte com som: do primeiro ao último bloco de HOP amostras
    // com RMS > -60 dBFS (silêncio no começo e no fim não conta; pausas no
    // meio, como entre cliques, contam).
    let mut first = None;
    let mut last = 0usize;
    for b in 0..frames / HOP {
        let energy: f32 = (b * HOP..(b + 1) * HOP).map(|i| mono(i).powi(2)).sum();
        let rms = (energy / HOP as f32).sqrt();
        if !rms.is_finite() {
            return TempoEstimate::UNKNOWN;
        }
        if rms > SOUND_RMS {
            first.get_or_insert(b);
            last = b;
        }
    }
    let sound_s = first.map_or(0.0, |f| ((last + 1 - f) * HOP) as f32 / fs);
    let window = window_len(fs);
    if sound_s < MIN_SOUND_S || frames < window {
        return TempoEstimate::UNKNOWN;
    }

    let env = onset_envelope(frames, fs, window, mono);
    let fe = fs / HOP as f32; // valores do envelope por segundo
    pick_tempo(&env, fe)
}

/// Fluxo espectral: para cada quadro, a soma das subidas de magnitude (em log)
/// em relação ao quadro anterior.
fn onset_envelope(frames: usize, fs: f32, window: usize, mono: impl Fn(usize) -> f32) -> Vec<f32> {
    let n_frames = (frames - window) / HOP + 1;
    let fft = FftPlanner::<f32>::new().plan_fft_forward(window);
    let hann: Vec<f32> = (0..window)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / window as f32).cos())
        .collect();
    // Normaliza para |X| ≈ amplitude de um seno.
    let norm = 2.0 / hann.iter().sum::<f32>();
    let k_lo = ((FLUX_MIN_HZ * window as f32 / fs).ceil() as usize).max(1);
    let k_hi = ((FLUX_MAX_HZ * window as f32 / fs).floor() as usize).min(window / 2);

    let mut buf = vec![Complex::new(0.0f32, 0.0); window];
    let mut scratch = vec![Complex::new(0.0f32, 0.0); fft.get_inplace_scratch_len()];
    let mut prev = vec![0.0f32; k_hi + 1];
    let mut cur = vec![0.0f32; k_hi + 1];
    let mut env = Vec::with_capacity(n_frames);
    for f in 0..n_frames {
        let start = f * HOP;
        for (j, c) in buf.iter_mut().enumerate() {
            *c = Complex::new(mono(start + j) * hann[j], 0.0);
        }
        fft.process_with_scratch(&mut buf, &mut scratch);
        let mut flux = 0.0f32;
        for k in k_lo..=k_hi {
            cur[k] = (1.0 + GAMMA * buf[k].norm() * norm).ln();
            let rise = cur[k] - prev[k] - FLUX_FLOOR;
            if f > 0 && rise > 0.0 {
                flux += rise;
            }
        }
        std::mem::swap(&mut prev, &mut cur);
        env.push((flux - FRAME_FLOOR).max(0.0));
    }
    env
}

/// Potência de 2 mais próxima de `WINDOW_S` segundos (≥ 2·HOP).
fn window_len(fs: f32) -> usize {
    let target = WINDOW_S * fs;
    let up = (target.max(1.0) as usize).next_power_of_two();
    let down = up / 2;
    let n = if (target - down as f32) < (up as f32 - target) {
        down
    } else {
        up
    };
    n.max(2 * HOP)
}

/// Peso suave pelo andamento: 1 em 120 BPM, cai com a distância em oitavas.
fn prior(bpm: f32) -> f32 {
    let octaves = (bpm / PRIOR_CENTER).log2() / PRIOR_SIGMA;
    (-0.5 * octaves * octaves).exp()
}

/// Envelope -> BPM + confiança.
fn pick_tempo(env: &[f32], fe: f32) -> TempoEstimate {
    let m = env.len();
    // 1. Tira a tendência lenta (média móvel centrada) e fica só com as subidas.
    let half = ((DETREND_S * fe / 2.0).round() as usize).max(1);
    let mut prefix = vec![0.0f64; m + 1];
    for i in 0..m {
        prefix[i + 1] = prefix[i] + env[i] as f64;
    }
    let pulse: Vec<f32> = (0..m)
        .map(|i| {
            let a = i.saturating_sub(half);
            let b = (i + half + 1).min(m);
            let mean = (prefix[b] - prefix[a]) / (b - a) as f64;
            (env[i] as f64 - mean).max(0.0) as f32
        })
        .collect();
    // 2. Suaviza (1-2-1) e centra em zero: sem isso, a média positiva faria
    //    qualquer ruído parecer periódico.
    let mut e: Vec<f32> = (0..m)
        .map(|i| {
            let l = pulse[i.saturating_sub(1)];
            let r = pulse[(i + 1).min(m - 1)];
            0.25 * l + 0.5 * pulse[i] + 0.25 * r
        })
        .collect();
    let mean = e.iter().map(|&x| x as f64).sum::<f64>() / m as f64;
    for x in &mut e {
        *x -= mean as f32;
    }

    // 3. Autocorrelação (média por par, para períodos longos não perderem peso).
    let acf = |lag: usize| -> f64 {
        let n = m - lag;
        let s: f64 = (0..n).map(|i| e[i] as f64 * e[i + lag] as f64).sum();
        s / n as f64
    };
    let acf0 = acf(0);
    if acf0.is_nan() || acf0 <= 1e-12 {
        return TempoEstimate::UNKNOWN;
    }
    let lag_min = ((60.0 * fe / SEARCH_MAX_BPM).floor() as usize).max(2);
    let lag_max = ((60.0 * fe / SEARCH_MIN_BPM).ceil() as usize).min(m.saturating_sub(2));
    if lag_min + 2 > lag_max {
        return TempoEstimate::UNKNOWN;
    }
    let r: Vec<f64> = (lag_min - 1..=lag_max + 1).map(|l| acf(l) / acf0).collect();
    let at = |lag: usize| r[lag + 1 - lag_min];

    // 4. Melhor período dentro de 60..200 BPM, com o peso por andamento.
    let mut best: Option<(usize, f64)> = None;
    for lag in lag_min..=lag_max {
        let bpm = 60.0 * fe / lag as f32;
        if !(MIN_BPM * 0.97..=MAX_BPM * 1.03).contains(&bpm) {
            continue;
        }
        let score = at(lag) * prior(bpm) as f64;
        if best.is_none_or(|(_, s)| score > s) {
            best = Some((lag, score));
        }
    }
    let Some((lag, _)) = best else {
        return TempoEstimate::UNKNOWN;
    };

    // 5. Interpolação parabólica em volta do pico.
    let (y0, y1, y2) = (at(lag - 1), at(lag), at(lag + 1));
    let denom = y0 - 2.0 * y1 + y2;
    let shift = if denom < 0.0 {
        (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    let bpm = 60.0 * fe / (lag as f64 + shift) as f32;
    let confidence = (y1 as f32).clamp(0.0, 1.0);

    if !bpm.is_finite() || !confidence.is_finite() {
        return TempoEstimate::UNKNOWN;
    }
    // Na borda (até 3 % fora, ex.: 59,8 numa música de 60), fica no limite da faixa.
    let in_range = (MIN_BPM * 0.97..=MAX_BPM * 1.03).contains(&bpm);
    let bpm = bpm.clamp(MIN_BPM, MAX_BPM);
    TempoEstimate {
        bpm: (confidence >= CONFIDENCE_THRESHOLD && in_range).then_some(bpm),
        confidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gerador pseudoaleatório simples e determinístico (sem crate `rand`).
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> f32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
        }
    }

    /// Cliques (rajadas de ruído de 10 ms com decaimento) a `bpm`, mono.
    fn clicks(bpm: f32, seconds: f32, fs: u32) -> Vec<f32> {
        let n = (seconds * fs as f32) as usize;
        let mut out = vec![0.0f32; n];
        let mut rng = Lcg(7);
        let period = 60.0 / bpm;
        let burst = (0.010 * fs as f32) as usize;
        let mut t = 0.0f32;
        while ((t * fs as f32) as usize) < n {
            let s = (t * fs as f32).round() as usize;
            for j in 0..burst.min(n.saturating_sub(s)) {
                let decay = (-(j as f32) / (0.003 * fs as f32)).exp();
                out[s + j] += 0.8 * decay * rng.next();
            }
            t += period;
        }
        out
    }

    fn sines(freqs: &[f32], amp: f32, seconds: f32, fs: u32) -> Vec<f32> {
        let n = (seconds * fs as f32) as usize;
        (0..n)
            .map(|i| {
                let t = i as f64 / fs as f64;
                freqs
                    .iter()
                    .map(|&f| amp * (2.0 * std::f64::consts::PI * f as f64 * t).sin() as f32)
                    .sum()
            })
            .collect()
    }

    fn noise(seconds: f32, fs: u32, seed: u64) -> Vec<f32> {
        let mut rng = Lcg(seed);
        (0..(seconds * fs as f32) as usize)
            .map(|_| 0.3 * rng.next())
            .collect()
    }

    fn stereo(mono: &[f32]) -> Vec<f32> {
        mono.iter().flat_map(|&x| [x, x]).collect()
    }

    /// Acerto: ±2 % do real; fora de 80..160, metade ou dobro também valem (SC-001).
    fn assert_close(bpm: f32, est: TempoEstimate) {
        let got = est
            .bpm
            .unwrap_or_else(|| panic!("{bpm} BPM: desconhecido (confiança {})", est.confidence));
        let ok = |target: f32| (got / target - 1.0).abs() <= 0.02;
        let octave_ok = !(80.0..=160.0).contains(&bpm) && (ok(bpm * 2.0) || ok(bpm / 2.0));
        assert!(ok(bpm) || octave_ok, "{bpm} BPM: estimou {got} ({est:?})");
    }

    #[test]
    fn clicks_from_60_to_200_bpm() {
        for bpm in (60..=200).step_by(10) {
            let bpm = bpm as f32;
            assert_close(
                bpm,
                estimate(&stereo(&clicks(bpm, 20.0, 44_100)), 44_100, 2),
            );
            assert_close(bpm, estimate(&clicks(bpm, 20.0, 48_000), 48_000, 1));
        }
    }

    #[test]
    fn clicks_over_a_chord() {
        for bpm in [72.0, 100.0, 128.0, 150.0] {
            let mut x = clicks(bpm, 20.0, 44_100);
            for (s, c) in x
                .iter_mut()
                .zip(sines(&[220.0, 277.2, 329.6], 0.1, 20.0, 44_100))
            {
                *s += c;
            }
            assert_close(bpm, estimate(&x, 44_100, 1));
        }
    }

    #[test]
    fn no_pulse_is_unknown() {
        let fs = 44_100;
        let slow: Vec<f32> = noise(30.0, fs, 3)
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let t = i as f32 / fs as f32;
                x * (0.6 + 0.4 * (2.0 * std::f32::consts::PI * 0.2 * t).sin())
            })
            .collect();
        let cases = [
            ("silêncio", vec![0.0; 30 * fs as usize]),
            ("ruído", noise(30.0, fs, 1)),
            ("seno 440", sines(&[440.0], 0.5, 30.0, fs)),
            (
                "acorde parado",
                sines(&[220.0, 277.2, 329.6], 0.2, 30.0, fs),
            ),
            ("ruído lento", slow),
        ];
        for (name, x) in cases {
            let est = estimate(&x, fs, 1);
            assert_eq!(est.bpm, None, "{name}: inventou BPM ({est:?})");
            assert!(est.confidence.is_finite() && est.confidence < CONFIDENCE_THRESHOLD);
        }
    }

    #[test]
    fn too_short_is_unknown() {
        assert_eq!(estimate(&clicks(120.0, 5.0, 44_100), 44_100, 1).bpm, None);
    }

    #[test]
    fn tempo_change_never_gives_another_value() {
        let mut x = clicks(100.0, 15.0, 44_100);
        x.extend(clicks(140.0, 15.0, 44_100));
        if let Some(got) = estimate(&x, 44_100, 1).bpm {
            let near = |t: f32| (got / t - 1.0).abs() <= 0.04;
            assert!(near(100.0) || near(140.0), "estimou {got}");
        }
    }

    #[test]
    fn deterministic() {
        let x = clicks(123.0, 20.0, 44_100);
        let first = estimate(&x, 44_100, 1);
        for _ in 0..10 {
            let again = estimate(&x, 44_100, 1);
            assert_eq!(again.bpm.map(f32::to_bits), first.bpm.map(f32::to_bits));
            assert_eq!(again.confidence.to_bits(), first.confidence.to_bits());
        }
    }

    #[test]
    fn invalid_samples_are_unknown() {
        let mut x = clicks(120.0, 20.0, 44_100);
        x[1000] = f32::NAN;
        x[2000] = f32::INFINITY;
        let est = estimate(&x, 44_100, 1);
        assert_eq!(est.bpm, None);
        assert!(est.confidence.is_finite());
        assert_eq!(estimate(&[], 44_100, 2), TempoEstimate::UNKNOWN);
        assert_eq!(estimate(&x, 0, 1), TempoEstimate::UNKNOWN);
    }

    #[test]
    fn low_sample_rate_works() {
        assert_close(110.0, estimate(&clicks(110.0, 20.0, 22_050), 22_050, 1));
    }

    /// Confianças dos sinais de teste, para calibrar o limiar (T020, research R3):
    /// `cargo test --release -- --ignored tempo_confidences --nocapture`.
    #[test]
    #[ignore]
    fn tempo_confidences() {
        let fs = 44_100;
        let mut change = clicks(100.0, 15.0, fs);
        change.extend(clicks(140.0, 15.0, fs));
        let mut chord = clicks(128.0, 20.0, fs);
        for (s, c) in chord
            .iter_mut()
            .zip(sines(&[220.0, 277.2, 329.6], 0.1, 20.0, fs))
        {
            *s += c;
        }
        let mut cases = vec![
            ("ruído".to_string(), noise(30.0, fs, 1)),
            ("ruído 2".to_string(), noise(30.0, fs, 9)),
            ("seno 440".to_string(), sines(&[440.0], 0.5, 30.0, fs)),
            (
                "acorde".to_string(),
                sines(&[220.0, 277.2, 329.6], 0.2, 30.0, fs),
            ),
            ("100->140".to_string(), change),
            ("cliques 128 + acorde".to_string(), chord),
        ];
        for bpm in [60.0, 97.0, 150.0, 200.0] {
            cases.push((format!("cliques {bpm}"), clicks(bpm, 20.0, fs)));
        }
        for (name, x) in cases {
            println!("{name:>22}: {:?}", estimate(&x, fs, 1));
        }
    }

    /// `cargo test --release -- --ignored tempo_perf_4min --nocapture` (T005, TIM-001).
    #[test]
    #[ignore]
    fn tempo_perf_4min() {
        let x = stereo(&clicks(120.0, 240.0, 44_100));
        let t = std::time::Instant::now();
        let est = estimate(&x, 44_100, 2);
        let dt = t.elapsed();
        println!("4 min estéreo: {dt:?} -> {est:?}");
        assert!(dt.as_secs_f32() <= 0.5, "{dt:?}");
    }
}
