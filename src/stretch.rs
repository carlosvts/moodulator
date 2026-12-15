// src/stretch.rs
//! Time-stretch (mudar a velocidade sem mudar o tom) por WSOLA.
//!
//! Spec: specs/001-realtime-time-stretch e 002-control-api. Decisões: D-10, D-11, D-14, D-21.

use crate::decoder::RawAudio;
use crate::resample::FrameSource;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// Velocidade de reprodução compartilhada entre threads (1.0 = original).
///
/// Clonar o `Speed` não copia o valor: todos os clones apontam para o mesmo
/// atomic. Uma thread chama `set`, o callback de áudio lê com `get`.
#[derive(Clone, Debug)]
pub(crate) struct Speed(Arc<AtomicU32>);

impl Speed {
    /// Menor velocidade permitida (SAFE-001).
    pub(crate) const MIN: f32 = 0.25;
    /// Maior velocidade permitida (SAFE-001).
    pub(crate) const MAX: f32 = 4.0;

    /// Cria com uma velocidade inicial; valor inválido vira 1.0.
    pub(crate) fn new(initial: f32) -> Self {
        // f32 não tem versão atômica; guardamos os bits dele num AtomicU32.
        let speed = Self(Arc::new(AtomicU32::new(1.0f32.to_bits())));
        speed.set(initial);
        speed
    }

    /// Pede uma nova velocidade. Nunca bloqueia.
    ///
    /// NaN, infinito e valores <= 0 são ignorados; o resto é limitado a [MIN, MAX].
    pub(crate) fn set(&self, value: f32) {
        if !value.is_finite() || value <= 0.0 {
            return;
        }
        let clamped = value.clamp(Self::MIN, Self::MAX);
        // Relaxed basta: é um valor só, sem outros dados que precisem vir junto.
        self.0.store(clamped.to_bits(), Ordering::Relaxed);
    }

    /// Velocidade pedida atualmente (o alvo, não o valor no meio da rampa).
    pub(crate) fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// Tamanho da janela de análise, em frames (~46 ms a 44,1 kHz).
const FRAME: usize = 2048;
/// Hop de síntese: quanto a saída anda por passo. FRAME/2 = 50% de overlap.
const HOP: usize = FRAME / 2;
/// Quanto (em frames) a busca pode deslocar o trecho para alinhar a forma de onda.
const TOLERANCE: usize = 512;
/// Quantos frames são comparados na busca.
const COMPARE: usize = 512;
/// Duração da rampa de velocidade (TIM-002).
const RAMP_SECONDS: f32 = 0.2;

/// Estado do WSOLA. Tudo é alocado em `new`; `next_sample` não aloca.
pub(crate) struct Wsola {
    input: Vec<f32>,
    channels: usize,
    frames: usize,

    window: Vec<f32>,
    out_buf: Vec<f32>,
    out_read: usize,
    overlap: Vec<f32>,

    // Rascunhos da busca (mono), pré-alocados.
    natural_mono: Vec<f32>,
    region_mono: Vec<f32>,

    ana_pos: f64,
    prev_start: usize,
    first_hop: bool,
    draining: bool,
    finished: bool,
    looping: bool,

    speed: Speed,
    current: f32,
    ramp_target: f32,
    ramp_step: f32,
    ramp_hops: f32,
    /// Tom atual (007): estica por velocidade ÷ tom; o reamostrador compensa.
    pitch: f32,
}

impl Wsola {
    pub(crate) fn new(audio: RawAudio, speed: Speed) -> Self {
        let channels = audio.channel_count.max(1);
        let frames = audio.samples.len() / channels;

        // Hann periódica: com 50% de overlap, w[i] + w[i + HOP] == 1 (volume constante).
        let window = (0..FRAME)
            .map(|i| {
                let x = std::f32::consts::PI * i as f32 / FRAME as f32;
                x.sin() * x.sin()
            })
            .collect();

        let ramp_hops = (RAMP_SECONDS * audio.sample_rate as f32 / HOP as f32)
            .ceil()
            .max(1.0);
        let current = speed.get();

        Self {
            input: audio.samples,
            channels,
            frames,
            window,
            out_buf: vec![0.0; HOP * channels],
            // "buffer vazio": o primeiro next_sample já gera um hop.
            out_read: HOP * channels,
            overlap: vec![0.0; HOP * channels],
            natural_mono: vec![0.0; COMPARE],
            region_mono: vec![0.0; 2 * TOLERANCE + COMPARE],
            ana_pos: 0.0,
            prev_start: 0,
            first_hop: true,
            draining: false,
            finished: false,
            looping: false,
            speed,
            current,
            ramp_target: current,
            ramp_step: 0.0,
            ramp_hops,
            pitch: 1.0,
        }
    }

    /// Próximo sample interleaved da saída. Depois do fim, devolve 0.0.
    pub(crate) fn next_sample(&mut self) -> f32 {
        if self.out_read >= self.out_buf.len() {
            if !self.finished {
                self.next_hop();
            }
            if self.finished {
                return 0.0;
            }
            self.out_read = 0;
        }
        let s = self.out_buf[self.out_read];
        self.out_read += 1;
        s
    }

    /// true quando todo o áudio (inclusive o último overlap) já foi entregue.
    pub(crate) fn is_finished(&self) -> bool {
        self.finished && self.out_read >= self.out_buf.len()
    }

    /// Velocidade efetiva (no meio da rampa, se houver).
    pub(crate) fn current_speed(&self) -> f32 {
        self.current
    }

    /// Liga/desliga o loop: a entrada passa a ser lida de forma circular.
    pub(crate) fn set_looping(&mut self, looping: bool) {
        self.looping = looping && self.frames > 0;
    }

    /// Posição atual na entrada, em frames (à frente do que se ouve em no máximo um hop).
    pub(crate) fn position_frames(&self) -> f64 {
        self.ana_pos
    }

    /// Duração da entrada, em frames.
    pub(crate) fn frames(&self) -> usize {
        self.frames
    }

    /// Pula para `frame` da entrada. Descarta o que estava em buffer: quem chama
    /// deve fazer fade-out antes para não estalar.
    pub(crate) fn seek(&mut self, frame: usize) {
        self.ana_pos = frame.min(self.frames) as f64;
        self.prev_start = frame;
        self.first_hop = true;
        self.draining = false;
        self.finished = false;
        self.overlap.fill(0.0);
        self.out_read = self.out_buf.len();
    }

    /// Sample da entrada; fora do arquivo vale 0 (ou dá a volta, com loop).
    fn sample(&self, frame: usize, ch: usize) -> f32 {
        if self.looping {
            self.input[(frame % self.frames) * self.channels + ch]
        } else if frame < self.frames {
            self.input[frame * self.channels + ch]
        } else {
            0.0
        }
    }

    /// Média dos canais (só para a busca).
    fn mono(&self, frame: usize) -> f32 {
        let mut sum = 0.0;
        for ch in 0..self.channels {
            sum += self.sample(frame, ch);
        }
        sum / self.channels as f32
    }

    /// Anda a velocidade efetiva um passo em direção ao alvo (TIM-002).
    fn update_ramp(&mut self) {
        let target = self.speed.get();
        if target != self.ramp_target {
            // Alvo novo (mesmo no meio de uma rampa): recomeça a partir do valor atual.
            self.ramp_target = target;
            self.ramp_step = (target - self.current) / self.ramp_hops;
        }
        if self.current != self.ramp_target {
            self.current += self.ramp_step;
            let passed = (self.ramp_step > 0.0 && self.current >= self.ramp_target)
                || (self.ramp_step < 0.0 && self.current <= self.ramp_target);
            if passed || self.ramp_step == 0.0 {
                self.current = self.ramp_target;
            }
        }
    }

    /// Escolhe onde começar o próximo trecho da entrada: perto de `nominal`,
    /// no ponto que mais se parece com a continuação natural do trecho anterior.
    fn find_start(&mut self, nominal: usize) -> usize {
        let natural = self.prev_start + HOP;
        // Não deixa a busca começar antes do início do arquivo.
        let lo = nominal.saturating_sub(TOLERANCE);
        let hi = nominal + TOLERANCE;

        for i in 0..COMPARE {
            self.natural_mono[i] = self.mono(natural + i);
        }
        let region_len = hi - lo + COMPARE;
        for i in 0..region_len {
            self.region_mono[i] = self.mono(lo + i);
        }

        // Correlação normalizada pela energia do candidato: evita preferir
        // trechos só porque são mais altos.
        let score = |offset: usize, region: &[f32], natural: &[f32]| {
            let cand = &region[offset..offset + COMPARE];
            let mut corr = 0.0f32;
            let mut energy = 0.0f32;
            for (c, n) in cand.iter().zip(natural) {
                corr += c * n;
                energy += c * c;
            }
            corr / (energy + 1e-9).sqrt()
        };

        // Começa pelo deslocamento zero: em empate (ex.: silêncio), fica nele.
        let mut best_offset = nominal - lo;
        let mut best_score = score(best_offset, &self.region_mono, &self.natural_mono);
        for offset in 0..=(hi - lo) {
            let s = score(offset, &self.region_mono, &self.natural_mono);
            if s > best_score {
                best_score = s;
                best_offset = offset;
            }
        }
        lo + best_offset
    }

    /// Gera os próximos HOP frames em `out_buf`.
    fn next_hop(&mut self) {
        self.update_ramp();
        let nominal = self.ana_pos.round() as usize;

        if nominal >= self.frames && !self.looping {
            // Entrada acabou: entrega o resto do overlap uma vez, depois só zeros (AUD-003).
            // Se o overlap veio de depois do fim do arquivo, ele é só silêncio: pula.
            let overlap_is_silence = self.prev_start + HOP >= self.frames;
            if self.draining || overlap_is_silence {
                self.finished = true;
            } else {
                self.out_buf.copy_from_slice(&self.overlap);
                self.overlap.fill(0.0);
                self.draining = true;
            }
            return;
        }

        let start = if self.first_hop {
            self.first_hop = false;
            nominal
        } else {
            self.find_start(nominal)
        };

        // Overlap-add: primeira metade da janela soma com o que sobrou do hop anterior.
        for i in 0..HOP {
            let w_in = self.window[i];
            let w_out = self.window[HOP + i];
            for ch in 0..self.channels {
                let idx = i * self.channels + ch;
                let head = self.sample(start + i, ch) * w_in;
                let tail = self.sample(start + HOP + i, ch) * w_out;
                // Clamp final de segurança (AUD-001).
                self.out_buf[idx] = (self.overlap[idx] + head).clamp(-1.0, 1.0);
                self.overlap[idx] = tail;
            }
        }

        self.prev_start = start;
        // A entrada anda HOP * velocidade ÷ tom; a saída sempre anda HOP.
        // O reamostrador lê esta saída `tom` vezes mais rápido (007).
        // Faixa do WSOLA (SAFE-001): 0,25..4, qualquer que seja o pedido.
        let stretch = (self.current / self.pitch).clamp(Speed::MIN, Speed::MAX);
        self.ana_pos += HOP as f64 * stretch as f64;
        if self.looping && self.ana_pos >= self.frames as f64 {
            // Loop: a entrada dá a volta; a busca do WSOLA alinha o fim com o começo.
            self.ana_pos -= self.frames as f64;
        }
    }
}

impl FrameSource for Wsola {
    fn next_sample(&mut self) -> f32 {
        Wsola::next_sample(self)
    }
    fn set_pitch(&mut self, pitch: f32) {
        if pitch.is_finite() && pitch > 0.0 {
            self.pitch = pitch;
        }
    }
    fn is_finished(&self) -> bool {
        Wsola::is_finished(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 44_100;

    fn raw(samples: Vec<f32>, channels: usize) -> RawAudio {
        RawAudio {
            samples,
            sample_rate: RATE,
            channel_count: channels,
        }
    }

    /// Ruído determinístico (LCG), sem depender de crate de random.
    fn noise(frames: usize) -> Vec<f32> {
        let mut state: u32 = 12345;
        (0..frames)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 8) as f32 / (1u32 << 24) as f32 - 0.5
            })
            .collect()
    }

    fn sine(freq: f32, frames: usize, amp: f32) -> Vec<f32> {
        (0..frames)
            .map(|i| amp * (2.0 * std::f32::consts::PI * freq * i as f32 / RATE as f32).sin())
            .collect()
    }

    fn render(w: &mut Wsola) -> Vec<f32> {
        let mut out = Vec::new();
        while !w.is_finished() {
            out.push(w.next_sample());
        }
        out
    }

    #[test]
    fn speed_clamps_and_ignores_invalid() {
        let s = Speed::new(1.0);
        s.set(10.0);
        assert_eq!(s.get(), Speed::MAX);
        s.set(0.01);
        assert_eq!(s.get(), Speed::MIN);
        s.set(1.5);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -2.0] {
            s.set(bad);
            assert_eq!(
                s.get(),
                1.5,
                "valor inválido {bad} não deveria mudar a velocidade"
            );
        }
        assert_eq!(Speed::new(f32::NAN).get(), 1.0);
    }

    #[test]
    fn speed_clones_share_value() {
        let a = Speed::new(1.0);
        let b = a.clone();
        b.set(2.0);
        assert_eq!(a.get(), 2.0);
    }

    #[test]
    fn unity_speed_reconstructs_input() {
        // FR-003: em 1.0× a saída é igual à entrada (depois do fade-in do 1º hop).
        let input = noise(RATE as usize);
        let mut w = Wsola::new(raw(input.clone(), 1), Speed::new(1.0));
        let out = render(&mut w);
        for i in HOP..input.len() {
            assert!((out[i] - input[i]).abs() < 1e-4, "diferença no sample {i}");
        }
    }

    #[test]
    fn duration_matches_speed() {
        // SC-001: duração ±2% de original / velocidade.
        let frames = 10 * RATE as usize;
        let input = noise(frames);
        for speed in [0.25, 0.5, 1.5, 2.0, 4.0] {
            let mut w = Wsola::new(raw(input.clone(), 1), Speed::new(speed));
            let len = render(&mut w).len() as f32;
            let expected = frames as f32 / speed;
            let err = (len - expected).abs() / expected;
            assert!(err < 0.02, "velocidade {speed}: erro de duração {err}");
        }
    }

    #[test]
    fn pitch_is_preserved() {
        // SC-002: frequência de uma senoide fica a ±1%.
        let freq = 440.0;
        let input = sine(freq, 5 * RATE as usize, 0.5);
        for speed in [0.5, 1.5, 2.0] {
            let mut w = Wsola::new(raw(input.clone(), 1), Speed::new(speed));
            let out = render(&mut w);
            // Mede no meio, longe das bordas.
            let mid = &out[out.len() / 4..3 * out.len() / 4];
            let crossings = mid.windows(2).filter(|p| p[0] <= 0.0 && p[1] > 0.0).count() as f32;
            let measured = crossings * RATE as f32 / mid.len() as f32;
            let err = (measured - freq).abs() / freq;
            assert!(err < 0.01, "velocidade {speed}: {measured} Hz (erro {err})");
        }
    }

    #[test]
    fn peak_does_not_grow() {
        // AUD-001: pico da saída não passa do pico da entrada + 1 dB.
        let input = sine(220.0, 3 * RATE as usize, 0.5);
        for speed in [0.5, 1.5, 3.0] {
            let mut w = Wsola::new(raw(input.clone(), 1), Speed::new(speed));
            let peak = render(&mut w).iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak <= 0.5 * 1.122, "velocidade {speed}: pico {peak}");
        }
    }

    #[test]
    fn stereo_keeps_channels() {
        // Canal esquerdo = senoide, direito = silêncio: o direito tem que continuar mudo.
        let left = sine(440.0, RATE as usize, 0.5);
        let samples: Vec<f32> = left.iter().flat_map(|&l| [l, 0.0]).collect();
        let mut w = Wsola::new(raw(samples, 2), Speed::new(1.5));
        let out = render(&mut w);
        assert!(out.iter().skip(1).step_by(2).all(|&r| r == 0.0));
        assert!(out.iter().step_by(2).any(|&l| l.abs() > 0.1));
    }

    #[test]
    fn ramp_is_smooth_and_reaches_target() {
        // TIM-002: sem saltos; chega ao alvo em ~200 ms.
        let speed = Speed::new(1.0);
        let mut w = Wsola::new(raw(noise(5 * RATE as usize), 1), speed.clone());
        w.next_hop();
        speed.set(2.0);

        let max_step = (2.0 - 1.0) / w.ramp_hops + 1e-6;
        let mut prev = w.current_speed();
        let mut hops = 0;
        while w.current_speed() != 2.0 {
            w.next_hop();
            hops += 1;
            assert!(
                (w.current_speed() - prev).abs() <= max_step,
                "salto na rampa"
            );
            prev = w.current_speed();
            assert!(hops < 100, "rampa nunca chegou ao alvo");
        }
        let ramp_ms = hops as f32 * HOP as f32 / RATE as f32 * 1000.0;
        assert!(
            (150.0..=250.0).contains(&ramp_ms),
            "rampa levou {ramp_ms} ms"
        );

        // Alvo novo no meio da rampa: parte da velocidade atual, sem salto.
        speed.set(1.0);
        w.next_hop();
        speed.set(0.5);
        let before = w.current_speed();
        w.next_hop();
        assert!(w.current_speed() < before);
        assert!((w.current_speed() - before).abs() <= (before - 0.5) / w.ramp_hops + 1e-6);
    }

    #[test]
    fn seek_moves_position() {
        let mut w = Wsola::new(raw(noise(10 * RATE as usize), 1), Speed::new(1.0));
        w.next_sample();
        w.seek(5 * RATE as usize);
        w.next_sample();
        let pos_s = w.position_frames() / RATE as f64;
        // Depois de 1 hop a posição avança ~23 ms; SC-003 pede ±50 ms.
        assert!((pos_s - 5.0).abs() < 0.05, "posição {pos_s}");
    }

    #[test]
    fn looping_never_finishes_and_wraps() {
        let frames = RATE as usize / 2;
        let mut w = Wsola::new(raw(noise(frames), 1), Speed::new(1.0));
        w.set_looping(true);
        for _ in 0..(3 * frames) {
            w.next_sample();
        }
        assert!(!w.is_finished());
        assert!(w.position_frames() < frames as f64);
        // Desligando o loop, termina normalmente.
        w.set_looping(false);
        for _ in 0..(2 * frames) {
            w.next_sample();
        }
        assert!(w.is_finished());
    }
}
