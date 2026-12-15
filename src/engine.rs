// src/engine.rs
//! Lógica de áudio do callback, separada do cpal para poder ser testada sem
//! dispositivo. Spec: specs/002-control-api. Decisões: D-18, D-20, D-23, D-25.
//!
//! - `Shared`: atomics entre quem chama (Player), a thread de áudio e o callback.
//! - `Engine`: vive dentro do callback; lê pedidos, roda o WSOLA, aplica
//!   o filtro de timbre (006), volume/fades e publica a telemetria. Não aloca, não trava, não imprime.

use crate::filter::{RESONANCE_MIN, Ramp, ToneFilter};
use crate::player::PlaybackState;
use crate::stretch::{Speed, Wsola};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Duração dos fades de play/pause/stop/seek (evita estalo; AUD-003).
const FADE_SECONDS: f32 = 0.010;
/// Duração da rampa de volume (TIM-002, D-19).
const VOLUME_RAMP_SECONDS: f32 = 0.2;

/// Sem callback por mais que isto (depois do primeiro): dispositivo perdido (D-29, D-34).
pub(crate) const STALL_LIMIT: Duration = Duration::from_millis(500);
/// Tolerância até o primeiro callback (ex.: fone Bluetooth acordando).
pub(crate) const STARTUP_GRACE: Duration = Duration::from_secs(2);

/// f32 atômico (bits num AtomicU32), como no `Speed`.
pub(crate) struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub(crate) fn new(v: f32) -> Self {
        Self(AtomicU32::new(v.to_bits()))
    }
    pub(crate) fn load(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
    pub(crate) fn store(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed)
    }
}

/// f64 atômico (bits num AtomicU64).
pub(crate) struct AtomicF64(AtomicU64);

impl AtomicF64 {
    pub(crate) fn new(v: f64) -> Self {
        Self(AtomicU64::new(v.to_bits()))
    }
    pub(crate) fn load(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::Relaxed))
    }
    pub(crate) fn store(&self, v: f64) {
        self.0.store(v.to_bits(), Ordering::Relaxed)
    }
    pub(crate) fn swap(&self, v: f64) -> f64 {
        f64::from_bits(self.0.swap(v.to_bits(), Ordering::Relaxed))
    }
}

/// O que quem chama pediu por último.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Request {
    Pause = 0,
    Play = 1,
    Stop = 2,
}

impl Request {
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Request::Play,
            2 => Request::Stop,
            _ => Request::Pause,
        }
    }
}

/// Resultado de validar um valor de controle contra uma faixa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Checked {
    /// Dentro da faixa.
    Within(f64),
    /// Fora da faixa; este é o valor limitado.
    Clamped(f64),
    /// NaN ou infinito: ignorar.
    Invalid,
}

pub(crate) fn check(value: f64, min: f64, max: f64) -> Checked {
    if !value.is_finite() {
        Checked::Invalid
    } else if value < min || value > max {
        Checked::Clamped(value.clamp(min, max))
    } else {
        Checked::Within(value)
    }
}

/// Contador + "latch" do aviso de limite: avisa uma vez por entrada no limite (D-18).
pub(crate) struct LimitTracker {
    count: AtomicU64,
    at_limit: AtomicBool,
}

impl LimitTracker {
    fn new() -> Self {
        Self {
            count: AtomicU64::new(0),
            at_limit: AtomicBool::new(false),
        }
    }

    /// Registra o resultado de um pedido. Devolve `true` se deve avisar agora.
    pub(crate) fn record(&self, limited: bool) -> bool {
        if limited {
            self.count.fetch_add(1, Ordering::Relaxed);
            // swap devolve o valor anterior: só avisa na transição false -> true.
            !self.at_limit.swap(true, Ordering::Relaxed)
        } else {
            // Saiu do limite: rearma o aviso.
            self.at_limit.store(false, Ordering::Relaxed);
            false
        }
    }

    pub(crate) fn count(&self) -> u64 {
        self.count.load(Ordering::Relaxed)
    }
}

/// Estado compartilhado (ver data-model.md).
pub(crate) struct Shared {
    // Fixos, definidos no open.
    pub(crate) sample_rate: u32,
    pub(crate) duration: f64,
    pub(crate) max_volume: f32,
    pub(crate) bpm: Option<f32>,
    /// Ao chegar no fim sem loop: volta para Paused em 0 s (D-30).
    pub(crate) rewind_on_end: bool,

    // Pedidos (Player -> callback).
    pub(crate) requested: AtomicU8,
    pub(crate) speed: Speed,
    pub(crate) volume_target: AtomicF32,
    /// Timbre pedido, -1..1 (006).
    pub(crate) tone_target: AtomicF32,
    /// Ressonância (Q) pedida.
    pub(crate) resonance_target: AtomicF32,
    pub(crate) looping: AtomicBool,
    /// Segundos; NaN = nenhum seek pendente.
    pub(crate) seek_request: AtomicF64,

    // Telemetria (callback -> Player).
    pub(crate) state: AtomicU8,
    pub(crate) position: AtomicF64,
    pub(crate) speed_now: AtomicF32,
    pub(crate) volume_now: AtomicF32,
    pub(crate) tone_now: AtomicF32,
    pub(crate) buffer_frames: AtomicU32,
    /// ms; NaN = desconhecido.
    pub(crate) latency_ms: AtomicF32,
    pub(crate) stream_errors: AtomicU64,

    // Saúde do dispositivo (D-29).
    /// +1 a cada callback de áudio; a thread de áudio verifica se anda.
    pub(crate) heartbeat: AtomicU64,
    /// O callback de erro viu o dispositivo sumir.
    pub(crate) device_lost: AtomicBool,

    // Limites e avisos (só na thread de quem chama).
    pub(crate) speed_limit: LimitTracker,
    pub(crate) volume_limit: LimitTracker,
    pub(crate) seek_limit: LimitTracker,
    pub(crate) tone_limit: LimitTracker,
    pub(crate) resonance_limit: LimitTracker,
    pub(crate) terminal_warned: AtomicBool,

    // Fim da reprodução (thread de áudio -> wait()). O callback nunca usa.
    pub(crate) done: Mutex<bool>,
    pub(crate) done_cv: Condvar,
}

impl Shared {
    pub(crate) fn new(
        sample_rate: u32,
        duration: f64,
        max_volume: f32,
        bpm: Option<f32>,
        looping: bool,
        rewind_on_end: bool,
    ) -> Self {
        let volume = 1.0f32.min(max_volume);
        Self {
            sample_rate,
            duration,
            max_volume,
            bpm,
            rewind_on_end,
            requested: AtomicU8::new(Request::Pause as u8),
            speed: Speed::new(1.0),
            volume_target: AtomicF32::new(volume),
            tone_target: AtomicF32::new(0.0),
            resonance_target: AtomicF32::new(RESONANCE_MIN),
            looping: AtomicBool::new(looping),
            seek_request: AtomicF64::new(f64::NAN),
            state: AtomicU8::new(PlaybackState::Paused.to_u8()),
            position: AtomicF64::new(0.0),
            speed_now: AtomicF32::new(1.0),
            volume_now: AtomicF32::new(volume),
            tone_now: AtomicF32::new(0.0),
            buffer_frames: AtomicU32::new(0),
            latency_ms: AtomicF32::new(f32::NAN),
            stream_errors: AtomicU64::new(0),
            heartbeat: AtomicU64::new(0),
            device_lost: AtomicBool::new(false),
            speed_limit: LimitTracker::new(),
            volume_limit: LimitTracker::new(),
            seek_limit: LimitTracker::new(),
            tone_limit: LimitTracker::new(),
            resonance_limit: LimitTracker::new(),
            terminal_warned: AtomicBool::new(false),
            done: Mutex::new(false),
            done_cv: Condvar::new(),
        }
    }

    pub(crate) fn request(&self, r: Request) {
        self.requested.store(r as u8, Ordering::Release);
    }

    pub(crate) fn state(&self) -> PlaybackState {
        PlaybackState::from_u8(self.state.load(Ordering::Acquire))
    }

    /// Só para a thread de áudio, depois de soltar o stream (o Engine já não roda).
    pub(crate) fn set_state(&self, state: PlaybackState) {
        self.state.store(state.to_u8(), Ordering::Release);
    }
}

pub(crate) struct Engine {
    shared: Arc<Shared>,
    wsola: Wsola,
    channels: usize,
    state: PlaybackState,
    /// Envelope de fade: 0 = mudo, 1 = som pleno.
    fade: f32,
    fade_step: f32,
    volume: Ramp,
    /// Filtro de timbre, depois do WSOLA e antes do volume (FR-008).
    tone: ToneFilter,
    /// Seek esperando o fade-out terminar (em frames).
    pending_seek: Option<usize>,
}

impl Engine {
    pub(crate) fn new(shared: Arc<Shared>, wsola: Wsola, channels: usize) -> Self {
        let rate = shared.sample_rate as f32;
        let volume = Ramp::new(shared.volume_target.load(), VOLUME_RAMP_SECONDS * rate);
        let tone = ToneFilter::new(
            shared.sample_rate,
            channels.max(1),
            shared.tone_target.load(),
            shared.resonance_target.load(),
        );
        Self {
            shared,
            wsola,
            channels: channels.max(1),
            state: PlaybackState::Paused,
            fade: 0.0,
            fade_step: 1.0 / (FADE_SECONDS * rate).max(1.0),
            volume,
            tone,
            pending_seek: None,
        }
    }

    /// Preenche `out` (interleaved). Chamado pelo callback de áudio.
    pub(crate) fn process(&mut self, out: &mut [f32]) {
        if self.state.is_terminal() {
            out.fill(0.0);
            return;
        }

        // 1. Lê os pedidos (uma vez por buffer).
        let request = Request::from_u8(self.shared.requested.load(Ordering::Acquire));
        let seek = self.shared.seek_request.swap(f64::NAN);
        if !seek.is_nan() {
            let frame = (seek * self.shared.sample_rate as f64) as usize;
            self.pending_seek = Some(frame.min(self.wsola.frames()));
        }
        self.wsola
            .set_looping(self.shared.looping.load(Ordering::Relaxed));
        // Teto aplicado de novo aqui, independente de quem chama (SAFE-002).
        let target = self
            .shared
            .volume_target
            .load()
            .clamp(0.0, self.shared.max_volume);
        self.volume.set_target(target);
        // O filtro limita tone/Q de novo por conta própria (SAFE-002).
        self.tone.set_targets(
            self.shared.tone_target.load(),
            self.shared.resonance_target.load(),
        );

        // 2. Gera frame a frame.
        let mut written = 0;
        for frame in out.chunks_mut(self.channels) {
            written += frame.len();
            let want_sound = request == Request::Play && self.pending_seek.is_none();

            // Fade em direção a 1 (tocar) ou 0 (pausar/parar/seek).
            if want_sound {
                self.fade = (self.fade + self.fade_step).min(1.0);
            } else {
                self.fade = (self.fade - self.fade_step).max(0.0);
            }

            if self.fade == 0.0 && !want_sound {
                // Já está mudo: aplica o que estava esperando o fade-out.
                if let Some(f) = self.pending_seek.take() {
                    self.wsola.seek(f);
                    // Som mudo: zera o filtro para não carregar o estado de outro trecho.
                    self.tone.reset_state();
                }
                match request {
                    Request::Stop => self.state = PlaybackState::Stopped,
                    Request::Pause => self.state = PlaybackState::Paused,
                    Request::Play => {} // seek acabou de ser aplicado; volta no próximo frame
                }
                frame.fill(0.0);
                if self.state.is_terminal() {
                    break;
                }
                continue;
            }

            // Tocando (ou no meio de um fade): avança o WSOLA.
            self.state = PlaybackState::Playing;
            let gain = self.fade * self.volume.tick();
            for s in frame.iter_mut() {
                *s = self.wsola.next_sample();
            }
            self.tone.process_frame(frame);
            for s in frame.iter_mut() {
                *s = (*s * gain).clamp(-1.0, 1.0);
            }
            if self.wsola.is_finished() {
                if self.shared.rewind_on_end {
                    self.rewind();
                } else {
                    self.state = PlaybackState::Finished;
                }
                break;
            }
        }

        // Se parou/terminou no meio do buffer, o resto é silêncio.
        out[written..].fill(0.0);
        self.publish();
    }

    /// Fim com `rewind_on_end` (D-30): volta para 0 s e fica pausado até um novo `play()`.
    fn rewind(&mut self) {
        self.wsola.seek(0);
        self.tone.reset_state();
        self.pending_seek = None;
        // O fim natural do WSOLA já é silêncio; fade 0 faz o próximo play entrar com fade-in.
        self.fade = 0.0;
        self.state = PlaybackState::Paused;
        // Sem isto o próximo buffer leria "Play" de novo e tocaria sozinho (SAFE-002).
        // compare_exchange só troca se ainda for Play: um stop() concorrente vence.
        let _ = self.shared.requested.compare_exchange(
            Request::Play as u8,
            Request::Pause as u8,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }

    /// Publica a telemetria (atomics; D-25).
    fn publish(&self) {
        let s = &self.shared;
        let rate = s.sample_rate as f64;
        s.position
            .store((self.wsola.position_frames() / rate).min(s.duration));
        s.speed_now.store(self.wsola.current_speed());
        s.volume_now.store(self.volume.current);
        s.tone_now.store(self.tone.current_tone());
        s.state.store(self.state.to_u8(), Ordering::Release);
    }
}

/// Vigia o `heartbeat` do callback (D-29). Vive na thread de áudio.
///
/// Lógica pura: recebe o contador e o instante atual, então dá para testar
/// sem dispositivo e sem esperar de verdade.
pub(crate) struct Watchdog {
    last: u64,
    last_change: Instant,
    started: bool,
}

impl Watchdog {
    pub(crate) fn new(now: Instant) -> Self {
        Self {
            last: 0,
            last_change: now,
            started: false,
        }
    }

    /// `true` se o dispositivo parece perdido: o contador não anda há tempo demais.
    pub(crate) fn check(&mut self, count: u64, now: Instant) -> bool {
        if count != self.last {
            self.last = count;
            self.last_change = now;
            self.started = true;
            return false;
        }
        let limit = if self.started {
            STALL_LIMIT
        } else {
            STARTUP_GRACE
        };
        now.duration_since(self.last_change) > limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decoder::RawAudio;

    const RATE: u32 = 44_100;
    const BUF: usize = 512;

    /// Engine mono com `samples` de entrada e teto `max_volume`.
    fn engine(samples: Vec<f32>, max_volume: f32) -> (Engine, Arc<Shared>) {
        engine_with(samples, max_volume, false)
    }

    fn engine_with(samples: Vec<f32>, max_volume: f32, rewind: bool) -> (Engine, Arc<Shared>) {
        let duration = samples.len() as f64 / RATE as f64;
        let shared = Arc::new(Shared::new(RATE, duration, max_volume, None, false, rewind));
        let audio = RawAudio {
            samples,
            sample_rate: RATE,
            channel_count: 1,
        };
        let wsola = Wsola::new(audio, shared.speed.clone());
        (Engine::new(Arc::clone(&shared), wsola, 1), shared)
    }

    /// Roda `n` buffers e devolve tudo o que saiu.
    fn run(e: &mut Engine, n: usize) -> Vec<f32> {
        let mut all = Vec::new();
        let mut buf = [0.0f32; BUF];
        for _ in 0..n {
            e.process(&mut buf);
            all.extend_from_slice(&buf);
        }
        all
    }

    fn dc(seconds: f32) -> Vec<f32> {
        vec![0.5; (seconds * RATE as f32) as usize]
    }

    fn peak(s: &[f32]) -> f32 {
        s.iter().fold(0.0, |m, x| m.max(x.abs()))
    }

    #[test]
    fn starts_paused_and_silent() {
        let (mut e, shared) = engine(dc(2.0), 1.0);
        assert_eq!(peak(&run(&mut e, 10)), 0.0);
        assert_eq!(shared.state(), PlaybackState::Paused);
        assert_eq!(shared.position.load(), 0.0);
    }

    #[test]
    fn pause_freezes_position_and_resume_continues() {
        let (mut e, shared) = engine(dc(5.0), 1.0);
        shared.request(Request::Play);
        run(&mut e, 100);
        assert_eq!(shared.state(), PlaybackState::Playing);

        shared.request(Request::Pause);
        run(&mut e, 2); // fade-out de 10 ms cabe em 2 buffers
        let paused_at = shared.position.load();
        let silent = run(&mut e, 50);
        assert_eq!(shared.state(), PlaybackState::Paused);
        assert_eq!(peak(&silent), 0.0);
        assert_eq!(shared.position.load(), paused_at);

        shared.request(Request::Play);
        run(&mut e, 1);
        // SC-002: continua a ±50 ms de onde pausou.
        assert!((shared.position.load() - paused_at).abs() < 0.05);
    }

    #[test]
    fn fades_have_no_jumps() {
        // Entrada constante 0.5: sem fade, pause/play seriam um degrau de 0.5.
        let (mut e, shared) = engine(dc(5.0), 1.0);
        shared.request(Request::Play);
        run(&mut e, 50);
        shared.request(Request::Pause);
        let mut out = run(&mut e, 3);
        shared.request(Request::Play);
        out.extend(run(&mut e, 3));
        let max_jump = out
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        let fade_step = 0.5 / (FADE_SECONDS * RATE as f32);
        assert!(max_jump <= fade_step * 1.01, "salto de {max_jump}");
    }

    #[test]
    fn stop_is_terminal_and_silent() {
        let (mut e, shared) = engine(dc(5.0), 1.0);
        shared.request(Request::Play);
        run(&mut e, 20);
        shared.request(Request::Stop);
        run(&mut e, 2);
        assert_eq!(shared.state(), PlaybackState::Stopped);
        shared.request(Request::Play);
        assert_eq!(peak(&run(&mut e, 20)), 0.0);
        assert_eq!(shared.state(), PlaybackState::Stopped);
    }

    #[test]
    fn volume_never_exceeds_cap_and_ramps() {
        // SAFE-002: mesmo que o alvo chegue acima do teto, o Engine limita.
        let (mut e, shared) = engine(dc(5.0), 0.8);
        shared.request(Request::Play);
        shared.volume_target.store(2.0);
        let out = run(&mut e, 200);
        assert!(peak(&out) <= 0.5 * 0.8 + 1e-6, "pico {}", peak(&out));

        // Rampa de 200 ms: depois de ~50 ms o volume ainda está no caminho.
        shared.volume_target.store(0.2);
        run(&mut e, 5); // ~58 ms
        let mid = shared.volume_now.load();
        assert!(mid < 0.8 && mid > 0.2, "volume {mid}");
        run(&mut e, 20); // > 200 ms
        assert!((shared.volume_now.load() - 0.2).abs() < 1e-4);
    }

    #[test]
    fn limit_warns_once_per_entry() {
        // SC-004: 100 pedidos acima do teto -> 1 aviso, contador 100.
        let t = LimitTracker::new();
        let warnings = (0..100).filter(|_| t.record(true)).count();
        assert_eq!(warnings, 1);
        assert_eq!(t.count(), 100);
        // Sai do limite e volta: avisa de novo.
        assert!(!t.record(false));
        assert!(t.record(true));
    }

    #[test]
    fn check_classifies_values() {
        assert_eq!(check(0.5, 0.0, 1.0), Checked::Within(0.5));
        assert_eq!(check(2.0, 0.0, 1.0), Checked::Clamped(1.0));
        assert_eq!(check(-1.0, 0.0, 1.0), Checked::Clamped(0.0));
        assert_eq!(check(f64::NAN, 0.0, 1.0), Checked::Invalid);
        assert_eq!(check(f64::INFINITY, 0.0, 1.0), Checked::Invalid);
    }

    #[test]
    fn seek_moves_position() {
        let (mut e, shared) = engine(dc(10.0), 1.0);
        shared.request(Request::Play);
        run(&mut e, 20);
        shared.seek_request.store(7.0);
        run(&mut e, 3);
        // SC-003: ±50 ms.
        assert!(
            (shared.position.load() - 7.0).abs() < 0.05,
            "{}",
            shared.position.load()
        );
        assert_eq!(shared.state(), PlaybackState::Playing);
    }

    #[test]
    fn seek_while_paused_applies_immediately() {
        let (mut e, shared) = engine(dc(10.0), 1.0);
        shared.seek_request.store(3.0);
        run(&mut e, 1);
        assert!((shared.position.load() - 3.0).abs() < 0.01);
        assert_eq!(shared.state(), PlaybackState::Paused);
    }

    #[test]
    fn end_without_loop_finishes() {
        let (mut e, shared) = engine(dc(0.5), 1.0);
        shared.request(Request::Play);
        run(&mut e, 100); // ~1,2 s > 0,5 s
        assert_eq!(shared.state(), PlaybackState::Finished);
    }

    #[test]
    fn loop_keeps_playing() {
        let (mut e, shared) = engine(dc(0.5), 1.0);
        shared.looping.store(true, Ordering::Relaxed);
        shared.request(Request::Play);
        let out = run(&mut e, 300); // ~3,5 s
        assert_eq!(shared.state(), PlaybackState::Playing);
        // Depois do fade-in inicial, nunca fica mudo.
        assert!(out[RATE as usize..].iter().all(|&s| s > 0.4));
    }

    #[test]
    fn watchdog_quiet_while_heartbeat_moves() {
        let t0 = Instant::now();
        let mut w = Watchdog::new(t0);
        // 1 h de callbacks a cada ~12 ms: nunca dispara (SC-002).
        for i in 1..=300_000u64 {
            assert!(!w.check(i, t0 + Duration::from_millis(i * 12)));
        }
    }

    #[test]
    fn watchdog_fires_after_stall_limit() {
        let t0 = Instant::now();
        let mut w = Watchdog::new(t0);
        assert!(!w.check(1, t0)); // primeiro callback
        assert!(!w.check(1, t0 + Duration::from_millis(499)));
        assert!(w.check(1, t0 + Duration::from_millis(501)));
    }

    #[test]
    fn watchdog_startup_grace() {
        let t0 = Instant::now();
        let mut w = Watchdog::new(t0);
        // Antes do primeiro callback, a tolerância é de 2 s.
        assert!(!w.check(0, t0 + Duration::from_millis(1_500)));
        assert!(!w.check(0, t0 + Duration::from_millis(2_000)));
        assert!(w.check(0, t0 + Duration::from_millis(2_001)));
    }

    fn max_jump(s: &[f32]) -> f32 {
        s.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn rewind_on_end_pauses_at_start() {
        let (mut e, shared) = engine_with(dc(0.5), 1.0, true);
        shared.request(Request::Play);
        run(&mut e, 100); // ~1,2 s > 0,5 s
        assert_eq!(shared.state(), PlaybackState::Paused);
        assert_eq!(shared.position.load(), 0.0);
        assert_eq!(
            shared.requested.load(Ordering::Acquire),
            Request::Pause as u8
        );

        // SAFE-002: não toca sozinho depois de voltar ao início.
        assert_eq!(peak(&run(&mut e, 50)), 0.0);

        // play() recomeça do início, partindo do silêncio com fade-in (sem degrau).
        shared.request(Request::Play);
        let restart = run(&mut e, 10);
        assert_eq!(shared.state(), PlaybackState::Playing);
        assert!(shared.position.load() < 0.2);
        assert!(peak(&restart) > 0.4, "voltou a tocar");
        let fade_step = 0.5 / (FADE_SECONDS * RATE as f32);
        let jump = max_jump(&restart);
        assert!(jump <= fade_step * 1.5, "salto de {jump}");
    }

    #[test]
    fn rewind_off_still_finishes() {
        let (mut e, shared) = engine_with(dc(0.5), 1.0, false);
        shared.request(Request::Play);
        run(&mut e, 100);
        assert_eq!(shared.state(), PlaybackState::Finished);
    }

    #[test]
    fn loop_wins_over_rewind() {
        let (mut e, shared) = engine_with(dc(0.5), 1.0, true);
        shared.looping.store(true, Ordering::Relaxed);
        shared.request(Request::Play);
        run(&mut e, 300);
        assert_eq!(shared.state(), PlaybackState::Playing);
    }

    #[test]
    fn rewind_does_not_override_stop() {
        // O CAS só troca Play -> Pause; se o pedido já é Stop, fica Stop.
        let (mut e, shared) = engine_with(dc(0.5), 1.0, true);
        shared.request(Request::Play);
        run(&mut e, 100);
        shared.request(Request::Stop);
        e.rewind();
        assert_eq!(
            shared.requested.load(Ordering::Acquire),
            Request::Stop as u8
        );
        run(&mut e, 2);
        assert_eq!(shared.state(), PlaybackState::Stopped);
    }

    fn sine_input(freq: f32, seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * freq * i as f32 / RATE as f32).sin())
            .collect()
    }

    #[test]
    fn tone_zero_matches_original_path() {
        // SC-001: tone 0 não muda nenhuma amostra. A tem tone 0 o tempo todo;
        // B vai a -1 e volta a 0. Depois que B volta, as saídas são idênticas.
        let input = sine_input(300.0, 4.0);
        let (mut a, sa) = engine(input.clone(), 1.0);
        let (mut b, sb) = engine(input, 1.0);
        sa.request(Request::Play);
        sb.request(Request::Play);
        sb.tone_target.store(-1.0);
        run(&mut a, 40);
        let during = run(&mut b, 40);
        sb.tone_target.store(0.0);
        run(&mut a, 40);
        run(&mut b, 40); // ~460 ms: rampa de volta terminada
        assert_eq!(sb.tone_now.load(), 0.0);
        let (oa, ob) = (run(&mut a, 100), run(&mut b, 100));
        assert_eq!(oa, ob);
        assert_ne!(peak(&during), 0.0);
    }

    #[test]
    fn tone_targets_out_of_range_are_limited_by_engine() {
        // SAFE-002 / AUD-001: alvo absurdo gravado direto (sem o Player): saída finita e no teto.
        let (mut e, shared) = engine(sine_input(300.0, 3.0), 0.8);
        shared.request(Request::Play);
        shared.tone_target.store(-50.0);
        shared.resonance_target.store(1e9);
        let out = run(&mut e, 200);
        assert!(out.iter().all(|s| s.is_finite()));
        assert!(peak(&out) <= 0.5 * 0.8 + 1e-3, "pico {}", peak(&out));
        assert_eq!(shared.tone_now.load(), -1.0);
        shared.tone_target.store(f32::NAN);
        run(&mut e, 5);
        assert_eq!(shared.tone_now.load(), -1.0, "NaN ignorado");
    }

    #[test]
    fn tone_status_ramps() {
        // US3 / TIM-002: tone_now a caminho em ~100 ms, igual ao alvo depois de 200 ms.
        let (mut e, shared) = engine(sine_input(300.0, 3.0), 1.0);
        shared.request(Request::Play);
        run(&mut e, 5);
        shared.tone_target.store(-0.8);
        run(&mut e, 9); // ~104 ms
        let mid = shared.tone_now.load();
        assert!(mid < -0.2 && mid > -0.6, "meio {mid}");
        run(&mut e, 12); // > 200 ms
        assert_eq!(shared.tone_now.load(), -0.8);
    }

    #[test]
    fn seek_with_tone_has_no_jumps() {
        // AUD-002: seek e pausa com filtro ativo continuam sem degrau.
        let (mut e, shared) = engine(dc(10.0), 1.0);
        shared.tone_target.store(-1.0);
        shared.resonance_target.store(4.0);
        shared.request(Request::Play);
        run(&mut e, 100);
        shared.seek_request.store(5.0);
        let mut out = run(&mut e, 10);
        shared.request(Request::Pause);
        out.extend(run(&mut e, 5));
        shared.request(Request::Play);
        out.extend(run(&mut e, 10));
        let fade_step = 0.5 / (FADE_SECONDS * RATE as f32);
        assert!(
            max_jump(&out) <= fade_step * 1.5,
            "salto {}",
            max_jump(&out)
        );
    }

    /// SC-006: custo do filtro. Rodar à mão em release:
    /// `cargo test --release -- --ignored filter_cpu --nocapture`
    #[test]
    #[ignore]
    fn filter_cpu() {
        const R: u32 = 48_000;
        let samples: Vec<f32> = (0..R as usize * 60 * 2)
            .map(|i| 0.5 * ((i / 2) as f32 * 0.0577).sin())
            .collect();
        let measure = |tone: f32| {
            let mut times = Vec::new();
            for _ in 0..5 {
                let shared = Arc::new(Shared::new(R, 60.0, 1.0, None, true, false));
                shared.tone_target.store(tone);
                shared.resonance_target.store(2.0);
                let audio = RawAudio {
                    samples: samples.clone(),
                    sample_rate: R,
                    channel_count: 2,
                };
                let wsola = Wsola::new(audio, shared.speed.clone());
                let mut e = Engine::new(Arc::clone(&shared), wsola, 2);
                shared.request(Request::Play);
                let mut buf = [0.0f32; 1024]; // 512 frames estéreo
                let t = Instant::now();
                for _ in 0..2_000 {
                    e.process(&mut buf);
                }
                times.push(t.elapsed().as_secs_f64());
                std::hint::black_box(&buf);
            }
            times.sort_by(f64::total_cmp);
            times[2]
        };
        let base = measure(0.0);
        let with = measure(-0.7);
        let extra = (with / base - 1.0) * 100.0;
        println!("callback sem filtro {base:.4} s, com filtro {with:.4} s: +{extra:.1} %");
        assert!(extra <= 10.0, "filtro custa +{extra:.1} %");
    }
}
