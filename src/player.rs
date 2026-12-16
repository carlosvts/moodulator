// src/player.rs
//! API pública de reprodução (marco 3). Spec: specs/002-control-api; timbre: specs/006-tone-filter; tom: specs/007-pitch-shift; reverb: specs/008-reverb; limitador e compressão: specs/009-limiter-compressor; detecção de BPM: specs/012-bpm-detection.
//! Decisões: D-16 a D-26. Contrato: specs/002-control-api/contracts/rust-api.md.
//!
//! Nada aqui bloqueia, exceto `open` (decodifica o arquivo) e `wait`.
//! O áudio roda numa thread própria, dona do stream do cpal (D-22).

pub use crate::compressor::{COMPRESSION_MAX, COMPRESSION_MIN};
use crate::decoder::{RawAudio, load_music};
use crate::engine::{Checked, Engine, LimitTracker, Request, Shared, Watchdog, check};
use crate::error::MoodError;
pub use crate::filter::{RESONANCE_MAX, RESONANCE_MIN, TONE_MAX, TONE_MIN};
use crate::resample::effective_target;
pub use crate::resample::{PITCH_MAX, PITCH_MIN};
pub use crate::reverb::{REVERB_MAX, REVERB_MIN};
use crate::stretch::{Speed, Wsola};
use crate::tempo::{self, CONFIDENCE_THRESHOLD, TempoEstimate};
use cpal::{
    ErrorKind,
    SampleFormat::F32,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Faixa de `set_speed` (razão; 1.0 = original). Exportada para o binding (010).
pub const SPEED_MIN: f32 = Speed::MIN;
/// Ver [`SPEED_MIN`].
pub const SPEED_MAX: f32 = Speed::MAX;

/// Teto absoluto de volume (+12 dB), D-19.
const ABSOLUTE_MAX_VOLUME: f32 = 4.0;
/// Quanto a thread de áudio espera o fade-out do stop antes de fechar o stream à força.
const STOP_GRACE: Duration = Duration::from_millis(200);
const POLL: Duration = Duration::from_millis(10);

/// Estado da reprodução.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackState {
    Playing,
    Paused,
    /// Parado por `stop()`. Terminal.
    Stopped,
    /// Chegou ao fim sem loop. Terminal.
    Finished,
    /// O dispositivo de áudio parou ou sumiu. Terminal (D-29).
    DeviceLost,
}

impl PlaybackState {
    /// `Stopped`, `Finished` e `DeviceLost` são terminais: comandos são ignorados (D-26, D-29).
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            PlaybackState::Stopped | PlaybackState::Finished | PlaybackState::DeviceLost
        )
    }

    pub(crate) fn to_u8(self) -> u8 {
        match self {
            PlaybackState::Playing => 0,
            PlaybackState::Paused => 1,
            PlaybackState::Stopped => 2,
            PlaybackState::Finished => 3,
            PlaybackState::DeviceLost => 4,
        }
    }

    pub(crate) fn from_u8(v: u8) -> Self {
        match v {
            0 => PlaybackState::Playing,
            2 => PlaybackState::Stopped,
            3 => PlaybackState::Finished,
            4 => PlaybackState::DeviceLost,
            _ => PlaybackState::Paused,
        }
    }
}

/// De onde veio o BPM original da música (012, D-52).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BpmSource {
    /// Informado em [`PlayerOptions::bpm`]: vale sempre, sem estimativa.
    Given,
    /// Estimado ao abrir, com confiança suficiente. Pode errar por metade ou
    /// dobro; para corrigir, informe `bpm`.
    Detected,
    /// Não informado e sem confiança suficiente: `set_bpm` dá `BpmUnknown`.
    Unknown,
}

/// Opções de criação do player.
#[derive(Clone, Debug)]
pub struct PlayerOptions {
    /// Teto de volume, 0.0..=4.0. 1.0 = nível do arquivo.
    pub max_volume: f32,
    /// BPM original da música, se conhecido. Sem ele, a lib estima o BPM ao
    /// abrir (012); informado, ele sempre vence a estimativa.
    pub bpm: Option<f32>,
    /// Repetir a música ao chegar no fim.
    pub looping: bool,
    /// Ao chegar no fim sem loop: volta para `Paused` em 0 s em vez de `Finished`,
    /// esperando um novo `play()` (D-30). Com `looping`, o loop tem prioridade.
    pub rewind_on_end: bool,
    /// Timbre inicial, `TONE_MIN..=TONE_MAX` (-1..1). 0 = som original (006).
    pub tone: f32,
    /// Ressonância inicial (Q), `RESONANCE_MIN..=RESONANCE_MAX` (0,707..4). Mínimo = sem realce.
    pub resonance: f32,
    /// Tom inicial como razão de frequência, `PITCH_MIN..=PITCH_MAX` (0,5..2). 1.0 = original (007).
    pub pitch: f32,
    /// Reverb inicial, `REVERB_MIN..=REVERB_MAX` (0..1). 0 = seco (008).
    pub reverb: f32,
    /// Compressão inicial, `COMPRESSION_MIN..=COMPRESSION_MAX` (0..1). 0 = desligada (009).
    pub compression: f32,
}

impl Default for PlayerOptions {
    fn default() -> Self {
        Self {
            max_volume: 1.0,
            bpm: None,
            looping: false,
            rewind_on_end: false,
            tone: 0.0,
            resonance: RESONANCE_MIN,
            pitch: 1.0,
            reverb: 0.0,
            compression: 0.0,
        }
    }
}

/// Retrato do player num instante (telemetria, D-20).
///
/// Os campos vêm de atomics lidos separadamente: podem divergir entre si em até
/// um callback de áudio (~10–20 ms). Ver D-25.
#[derive(Clone, Debug)]
pub struct Status {
    pub state: PlaybackState,
    /// Posição em segundos.
    pub position: f64,
    /// Duração total em segundos.
    pub duration: f64,
    /// Velocidade pedida.
    pub speed_target: f32,
    /// Velocidade efetiva (no meio da rampa, se houver).
    pub speed: f32,
    /// Volume pedido (já limitado ao teto).
    pub volume_target: f32,
    /// Volume efetivo.
    pub volume: f32,
    pub max_volume: f32,
    /// BPM atual (original × velocidade), se o BPM original é conhecido
    /// (informado ou detectado; ver `bpm_source`).
    pub bpm: Option<f32>,
    /// De onde veio o BPM original.
    pub bpm_source: BpmSource,
    /// Confiança da estimativa, 0..1; `None` quando o BPM foi informado.
    pub bpm_confidence: Option<f32>,
    /// Erros reportados pelo stream de áudio.
    pub stream_errors: u64,
    /// Tamanho do último buffer do dispositivo, em frames.
    pub buffer_frames: u32,
    /// Atraso medido entre gerar o áudio e ele tocar, em ms (se o backend informar).
    pub latency_ms: Option<f32>,
    /// Pedidos de velocidade limitados ou ignorados.
    pub speed_clamps: u64,
    /// Pedidos de volume limitados ou ignorados.
    pub volume_clamps: u64,
    /// Pedidos de seek limitados ou ignorados.
    pub seek_clamps: u64,
    /// Timbre pedido (já limitado), -1..1.
    pub tone_target: f32,
    /// Timbre efetivo (no meio da rampa, se houver).
    pub tone: f32,
    /// Ressonância (Q) pedida, já limitada.
    pub resonance: f32,
    /// Pedidos de timbre limitados ou ignorados.
    pub tone_clamps: u64,
    /// Pedidos de ressonância limitados ou ignorados.
    pub resonance_clamps: u64,
    /// Tom pedido (já limitado à faixa), como razão de frequência.
    pub pitch_target: f32,
    /// Tom efetivo: com rampa e com a regra de conflito (a velocidade vence).
    pub pitch: f32,
    /// Pedidos de tom limitados ou ignorados.
    pub pitch_clamps: u64,
    /// Reverb pedido (já limitado à faixa).
    pub reverb_target: f32,
    /// Reverb efetivo (com rampa).
    pub reverb: f32,
    /// Pedidos de reverb limitados ou ignorados.
    pub reverb_clamps: u64,
    /// Compressão pedida (já limitada à faixa).
    pub compression_target: f32,
    /// Compressão efetiva (com rampa).
    pub compression: f32,
    /// Pedidos de compressão limitados ou ignorados.
    pub compression_clamps: u64,
    /// Quanto a compressão está reduzindo agora, em dB (≥ 0; sem a compensação).
    pub compression_reduction_db: f32,
    /// Quanto o limitador está reduzindo agora, em dB (≥ 0). Acima de 0 = a
    /// saída passaria do teto `min(1, max_volume)` (ex.: volume alto demais).
    pub limiter_reduction_db: f32,
}

/// Uma música aberta e seu controle. `Send + Sync`: pode ser usado de qualquer thread.
pub struct Player {
    shared: Arc<Shared>,
    bpm_source: BpmSource,
    bpm_confidence: Option<f32>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Player {
    /// Abre com as opções padrão. Estado inicial: `Paused` em 0 s.
    pub fn open(path: &str) -> Result<Player, MoodError> {
        Self::open_with(path, PlayerOptions::default())
    }

    /// Decodifica o arquivo e abre o dispositivo. Ainda não toca: chame `play()`.
    pub fn open_with(path: &str, options: PlayerOptions) -> Result<Player, MoodError> {
        validate(&options)?;
        let audio = load_music(path)?;

        // BPM original (012): o informado vence; senão, estima uma vez, aqui,
        // antes de existir o stream (nada disso roda no callback de áudio).
        let (bpm, bpm_source, bpm_confidence) = resolve_bpm(options.bpm, || {
            tempo::estimate(&audio.samples, audio.sample_rate, audio.channel_count)
        });
        if bpm_source == BpmSource::Unknown {
            warn!(
                "BPM not detected (confidence {:.2} < {CONFIDENCE_THRESHOLD:.2}); pass `bpm` in PlayerOptions to use set_bpm",
                bpm_confidence.unwrap_or(0.0)
            );
        }

        let channels = audio.channel_count.max(1);
        let frames = audio.samples.len() / channels;
        let duration = frames as f64 / audio.sample_rate as f64;
        let shared = Arc::new(Shared::new(
            audio.sample_rate,
            duration,
            options.max_volume,
            bpm,
            options.looping,
            options.rewind_on_end,
        ));
        shared.tone_target.store(options.tone);
        shared.resonance_target.store(options.resonance);
        shared.pitch_target.store(options.pitch);
        // O status mostra os valores iniciais já antes do primeiro callback.
        shared.tone_now.store(options.tone);
        shared.reverb_target.store(options.reverb);
        shared.reverb_now.store(options.reverb);
        shared.compression_target.store(options.compression);
        shared.compression_now.store(options.compression);
        shared
            .pitch_now
            .store(effective_target(options.pitch, shared.speed.get()));

        // A thread de áudio monta o stream e avisa se deu certo.
        let (ready_tx, ready_rx) = sync_channel(1);
        let thread_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("moodulator-audio".into())
            .spawn(move || audio_thread(audio, thread_shared, ready_tx))
            .map_err(|e| MoodError::Stream(format!("could not spawn audio thread: {e}")))?;

        let started = ready_rx
            .recv()
            .unwrap_or_else(|_| Err(MoodError::Stream("audio thread exited".into())));
        if let Err(e) = started {
            let _ = handle.join();
            return Err(e);
        }

        Ok(Player {
            shared,
            bpm_source,
            bpm_confidence,
            thread: Mutex::new(Some(handle)),
        })
    }

    /// Começa ou retoma a reprodução.
    pub fn play(&self) {
        if self.ignore_if_terminal() {
            return;
        }
        self.shared.request(Request::Play);
    }

    /// Pausa (fade de 10 ms); a posição congela.
    pub fn pause(&self) {
        if self.ignore_if_terminal() {
            return;
        }
        self.shared.request(Request::Pause);
    }

    /// Para de vez (fade de 10 ms) e libera o dispositivo. Terminal.
    pub fn stop(&self) {
        if self.ignore_if_terminal() {
            return;
        }
        self.shared.request(Request::Stop);
    }

    /// Bloqueia até a música terminar ou ser parada. Com loop, só volta depois de `stop()`.
    pub fn wait(&self) {
        let mut done = self.shared.done.lock().unwrap_or_else(|e| e.into_inner());
        while !*done {
            done = self
                .shared
                .done_cv
                .wait(done)
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Espera no máximo `timeout`. Devolve `true` se o player terminou
    /// (`Stopped`, `Finished` ou `DeviceLost`), `false` se o tempo acabou antes (D-31).
    /// `Duration::ZERO` só consulta, sem esperar.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        wait_done_timeout(&self.shared, timeout)
    }

    /// Velocidade (1.0 = original), 0.25..=4.0. Fora da faixa: limita e avisa uma vez.
    pub fn set_speed(&self, speed: f32) {
        if self.ignore_if_terminal() {
            return;
        }
        if let Some(v) = limited(
            &self.shared.speed_limit,
            "speed",
            speed as f64,
            Speed::MIN as f64,
            Speed::MAX as f64,
        ) {
            self.shared.speed.set(v as f32);
            self.check_pitch_conflict();
        }
    }

    /// Andamento em BPM: velocidade = `bpm` / BPM original (informado ou
    /// detectado), com os limites de `set_speed`. Com BPM desconhecido
    /// (`BpmSource::Unknown`) dá `BpmUnknown` e nada muda.
    pub fn set_bpm(&self, bpm: f32) -> Result<(), MoodError> {
        let original = self.shared.bpm.ok_or(MoodError::BpmUnknown)?;
        self.set_speed(bpm / original);
        Ok(())
    }

    /// Volume, 0.0..=max_volume (rampa de 200 ms). Acima do teto: limita e avisa uma vez.
    pub fn set_volume(&self, volume: f32) {
        if self.ignore_if_terminal() {
            return;
        }
        if let Some(v) = limited(
            &self.shared.volume_limit,
            "volume",
            volume as f64,
            0.0,
            self.shared.max_volume as f64,
        ) {
            self.shared.volume_target.store(v as f32);
        }
    }

    /// Timbre, -1.0..=1.0 (rampa de 200 ms). 0 = som original; negativo = mais
    /// abafado (passa-baixa); positivo = mais fino/brilhante (passa-alta).
    /// Fora da faixa: limita e avisa uma vez. NaN/infinito: ignora e avisa.
    pub fn set_tone(&self, tone: f32) {
        if self.ignore_if_terminal() {
            return;
        }
        if let Some(v) = limited(
            &self.shared.tone_limit,
            "tone",
            tone as f64,
            TONE_MIN as f64,
            TONE_MAX as f64,
        ) {
            self.shared.tone_target.store(v as f32);
        }
    }

    /// Ressonância do filtro de timbre (Q), 0.707..=4.0 (rampa de 200 ms).
    /// Realça perto do corte sem nunca passar do teto de volume (ganho compensado).
    /// Só tem efeito com timbre diferente de 0. Mesmas regras de faixa do `set_tone`.
    pub fn set_resonance(&self, q: f32) {
        if self.ignore_if_terminal() {
            return;
        }
        if let Some(v) = limited(
            &self.shared.resonance_limit,
            "resonance",
            q as f64,
            RESONANCE_MIN as f64,
            RESONANCE_MAX as f64,
        ) {
            self.shared.resonance_target.store(v as f32);
        }
    }

    /// Tom como razão de frequência, 0.5..=2.0 (±12 semitons; 1.0 = original;
    /// 2.0 = uma oitava acima). Não muda a velocidade. Rampa de 200 ms.
    /// Para semitons: `2f32.powf(semitons / 12.0)`.
    /// Fora da faixa: limita e avisa uma vez. NaN/infinito: ignora e avisa.
    /// Se velocidade ÷ tom sair de 0.25..=4.0, a velocidade vence: o tom efetivo
    /// (`Status::pitch`) é limitado e um aviso é emitido uma vez (D-44).
    pub fn set_pitch(&self, ratio: f32) {
        if self.ignore_if_terminal() {
            return;
        }
        if let Some(v) = limited(
            &self.shared.pitch_limit,
            "pitch",
            ratio as f64,
            PITCH_MIN as f64,
            PITCH_MAX as f64,
        ) {
            self.shared.pitch_target.store(v as f32);
            self.check_pitch_conflict();
        }
    }

    /// Avisa uma vez quando o tom pedido não cabe com a velocidade pedida.
    fn check_pitch_conflict(&self) {
        let pitch = self.shared.pitch_target.load();
        let speed = self.shared.speed.get();
        let effective = effective_target(pitch, speed);
        let conflict = (effective - pitch).abs() > 1e-6;
        if self.shared.pitch_conflict.record(conflict) {
            warn!(
                "pitch {pitch:.3} not possible at speed {speed:.3}; using {effective:.3} (speed wins)"
            );
        }
    }

    /// Reverb, 0.0..=1.0: 0 = seco (som original); 1 = sala grande e bem
    /// molhada (cauda de ~3,5 s). Tamanho da sala e mistura sobem juntos;
    /// rampa de 200 ms; o nível é compensado e nunca passa do teto.
    /// Pausa congela a cauda; seek/rewind a apagam; no loop ela passa por cima
    /// do recomeço; no fim da música ela soa até sumir antes de `Finished` (D-45).
    /// Fora da faixa: limita e avisa uma vez. NaN/infinito: ignora e avisa.
    pub fn set_reverb(&self, amount: f32) {
        if self.ignore_if_terminal() {
            return;
        }
        if let Some(v) = limited(
            &self.shared.reverb_limit,
            "reverb",
            amount as f64,
            REVERB_MIN as f64,
            REVERB_MAX as f64,
        ) {
            self.shared.reverb_target.store(v as f32);
        }
    }

    /// Compressão, 0.0..=1.0: 0 = desligada (som original); 1 = bem comprimida
    /// (partes baixas e altas mais próximas). Limiar, razão e compensação de
    /// nível andam juntos; rampa de 200 ms. Atua antes do volume (009/D-46).
    ///
    /// O limitador de pico é sempre ligado e não tem controle: segura a saída
    /// em `min(1, max_volume)`, com 2 ms de atraso fixo (`Finished` também
    /// chega 2 ms mais tarde). Veja `Status::limiter_reduction_db`.
    /// Fora da faixa: limita e avisa uma vez. NaN/infinito: ignora e avisa.
    pub fn set_compression(&self, amount: f32) {
        if self.ignore_if_terminal() {
            return;
        }
        if let Some(v) = limited(
            &self.shared.compression_limit,
            "compression",
            amount as f64,
            COMPRESSION_MIN as f64,
            COMPRESSION_MAX as f64,
        ) {
            self.shared.compression_target.store(v as f32);
        }
    }

    /// Liga ou desliga o loop.
    pub fn set_looping(&self, looping: bool) {
        if self.ignore_if_terminal() {
            return;
        }
        self.shared.looping.store(looping, Ordering::Relaxed);
    }

    /// Pula para `seconds`. Fora de [0, duração]: limita e avisa uma vez.
    pub fn seek(&self, seconds: f64) {
        if self.ignore_if_terminal() {
            return;
        }
        if let Some(v) = limited(
            &self.shared.seek_limit,
            "seek position (s)",
            seconds,
            0.0,
            self.shared.duration,
        ) {
            self.shared.seek_request.store(v);
        }
    }

    /// Retrato atual do player. Nunca bloqueia.
    pub fn status(&self) -> Status {
        let s = &self.shared;
        let speed = s.speed_now.load();
        let latency = s.latency_ms.load();
        Status {
            state: s.state(),
            position: s.position.load(),
            duration: s.duration,
            speed_target: s.speed.get(),
            speed,
            volume_target: s.volume_target.load(),
            volume: s.volume_now.load(),
            max_volume: s.max_volume,
            bpm: s.bpm.map(|b| b * speed),
            bpm_source: self.bpm_source,
            bpm_confidence: self.bpm_confidence,
            stream_errors: s.stream_errors.load(Ordering::Relaxed),
            buffer_frames: s.buffer_frames.load(Ordering::Relaxed),
            latency_ms: if latency.is_nan() {
                None
            } else {
                Some(latency)
            },
            speed_clamps: s.speed_limit.count(),
            volume_clamps: s.volume_limit.count(),
            seek_clamps: s.seek_limit.count(),
            tone_target: s.tone_target.load(),
            tone: s.tone_now.load(),
            resonance: s.resonance_target.load(),
            tone_clamps: s.tone_limit.count(),
            resonance_clamps: s.resonance_limit.count(),
            pitch_target: s.pitch_target.load(),
            pitch: s.pitch_now.load(),
            pitch_clamps: s.pitch_limit.count(),
            reverb_target: s.reverb_target.load(),
            reverb: s.reverb_now.load(),
            reverb_clamps: s.reverb_limit.count(),
            compression_target: s.compression_target.load(),
            compression: s.compression_now.load(),
            compression_clamps: s.compression_limit.count(),
            compression_reduction_db: s.compression_reduction_db.load(),
            limiter_reduction_db: s.limiter_reduction_db.load(),
        }
    }

    /// true (e avisa uma vez) se o player já parou/terminou (D-18, D-26).
    fn ignore_if_terminal(&self) -> bool {
        let stopping = self.shared.requested.load(Ordering::Acquire) == Request::Stop as u8;
        if !(stopping || self.shared.state().is_terminal()) {
            return false;
        }
        if !self.shared.terminal_warned.swap(true, Ordering::Relaxed) {
            warn!("player is stopped/finished/device lost; command ignored");
        }
        true
    }
}

impl Drop for Player {
    /// Soltar o player para o áudio e espera a thread de áudio encerrar.
    fn drop(&mut self) {
        self.shared.request(Request::Stop);
        let handle = self
            .thread
            .get_mut()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(h) = handle {
            let _ = h.join();
        }
    }
}

/// BPM informado ou estimativa -> (BPM original, origem, confiança).
/// O informado vence e a estimativa nem roda.
fn resolve_bpm(
    given: Option<f32>,
    estimate: impl FnOnce() -> TempoEstimate,
) -> (Option<f32>, BpmSource, Option<f32>) {
    if let Some(b) = given {
        return (Some(b), BpmSource::Given, None);
    }
    let e = estimate();
    let source = if e.bpm.is_some() {
        BpmSource::Detected
    } else {
        BpmSource::Unknown
    };
    (e.bpm, source, Some(e.confidence))
}

fn validate(options: &PlayerOptions) -> Result<(), MoodError> {
    let v = options.max_volume;
    if !v.is_finite() || !(0.0..=ABSOLUTE_MAX_VOLUME).contains(&v) {
        return Err(MoodError::InvalidOption(format!(
            "max_volume must be in 0.0..={ABSOLUTE_MAX_VOLUME}, got {v}"
        )));
    }
    if let Some(b) = options.bpm
        && (!b.is_finite() || b <= 0.0)
    {
        return Err(MoodError::InvalidOption(format!(
            "bpm must be > 0, got {b}"
        )));
    }
    let t = options.tone;
    if !t.is_finite() || !(TONE_MIN..=TONE_MAX).contains(&t) {
        return Err(MoodError::InvalidOption(format!(
            "tone must be in {TONE_MIN:.1}..={TONE_MAX:.1}, got {t}"
        )));
    }
    let q = options.resonance;
    if !q.is_finite() || !(RESONANCE_MIN..=RESONANCE_MAX).contains(&q) {
        return Err(MoodError::InvalidOption(format!(
            "resonance must be in {RESONANCE_MIN:.3}..={RESONANCE_MAX:.1}, got {q}"
        )));
    }
    let c = options.compression;
    if !c.is_finite() || !(COMPRESSION_MIN..=COMPRESSION_MAX).contains(&c) {
        return Err(MoodError::InvalidOption(format!(
            "compression must be in {COMPRESSION_MIN:.1}..={COMPRESSION_MAX:.1}, got {c}"
        )));
    }
    let r = options.reverb;
    if !r.is_finite() || !(REVERB_MIN..=REVERB_MAX).contains(&r) {
        return Err(MoodError::InvalidOption(format!(
            "reverb must be in {REVERB_MIN:.1}..={REVERB_MAX:.1}, got {r}"
        )));
    }
    let p = options.pitch;
    if !p.is_finite() || !(PITCH_MIN..=PITCH_MAX).contains(&p) {
        return Err(MoodError::InvalidOption(format!(
            "pitch must be in {PITCH_MIN:.1}..={PITCH_MAX:.1}, got {p}"
        )));
    }
    Ok(())
}

/// Valida um pedido: devolve o valor a aplicar (ou None se inválido), conta e
/// avisa uma vez por entrada no limite.
fn limited(tracker: &LimitTracker, name: &str, value: f64, min: f64, max: f64) -> Option<f64> {
    match check(value, min, max) {
        Checked::Within(v) => {
            tracker.record(false);
            Some(v)
        }
        Checked::Clamped(v) => {
            if tracker.record(true) {
                warn!("{name} {value:.3} outside {min:.3}..={max:.3}; using {v:.3}");
            }
            Some(v)
        }
        Checked::Invalid => {
            if tracker.record(true) {
                warn!("invalid {name} {value}; ignored");
            }
            None
        }
    }
}

/// Corpo da thread de áudio: monta o stream, mantém vivo até terminar, avisa `wait()`.
fn audio_thread(audio: RawAudio, shared: Arc<Shared>, ready: SyncSender<Result<(), MoodError>>) {
    let stream = match build_stream(audio, &shared) {
        Ok(stream) => stream,
        Err(e) => {
            let _ = ready.send(Err(e));
            mark_done(&shared);
            return;
        }
    };
    let _ = ready.send(Ok(()));

    let mut watchdog = Watchdog::new(Instant::now());
    let mut stopping_for = Duration::ZERO;
    let mut lost: Option<&str> = None;
    loop {
        if shared.state().is_terminal() {
            break;
        }
        // D-29: o dispositivo sumiu (erro) ou parou de pedir áudio (watchdog).
        if shared.device_lost.load(Ordering::Relaxed) {
            lost = Some("device unavailable");
            break;
        }
        let beats = shared.heartbeat.load(Ordering::Relaxed);
        if watchdog.check(beats, Instant::now()) {
            lost = Some("no audio requested by the device");
            break;
        }
        if shared.requested.load(Ordering::Acquire) == Request::Stop as u8 {
            // O callback faz o fade e marca Stopped; se o stream morreu, não espera para sempre.
            stopping_for += POLL;
            if stopping_for >= STOP_GRACE {
                break;
            }
        }
        thread::sleep(POLL);
    }

    // Solta o stream ANTES de escrever o estado: depois do drop nenhum callback
    // roda, então ninguém sobrescreve DeviceLost/Stopped com Playing.
    drop(stream);
    if let Some(reason) = lost {
        shared.set_state(PlaybackState::DeviceLost);
        error!("audio device lost ({reason}); playback stopped");
    } else if !shared.state().is_terminal() {
        // Stop pedido, mas o callback não chegou a marcar Stopped (D-34).
        shared.set_state(PlaybackState::Stopped);
    }
    mark_done(&shared);
}

/// Espera `done` virar true por no máximo `timeout`; devolve o valor final.
fn wait_done_timeout(shared: &Shared, timeout: Duration) -> bool {
    let done = shared.done.lock().unwrap_or_else(|e| e.into_inner());
    // wait_timeout_while já trata acordar espúrio: só sai com done ou com o tempo esgotado.
    let (done, _) = shared
        .done_cv
        .wait_timeout_while(done, timeout, |d| !*d)
        .unwrap_or_else(|e| e.into_inner());
    *done
}

fn mark_done(shared: &Shared) {
    let mut done = shared.done.lock().unwrap_or_else(|e| e.into_inner());
    *done = true;
    shared.done_cv.notify_all();
}

fn build_stream(audio: RawAudio, shared: &Arc<Shared>) -> Result<cpal::Stream, MoodError> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or(MoodError::NoOutputDevice)?;
    let supported = device
        .supported_output_configs()
        .map_err(|e| MoodError::Stream(e.to_string()))?
        .find(|cfg| {
            cfg.channels() == audio.channel_count as u16
                && cfg.contains_rate(audio.sample_rate)
                && cfg.sample_format() == F32
        })
        .ok_or(MoodError::UnsupportedDeviceConfig)?
        .with_sample_rate(audio.sample_rate);
    let config: cpal::StreamConfig = supported.into();

    let channels = audio.channel_count.max(1);
    // WSOLA e Engine alocam tudo aqui, fora do callback.
    let wsola = Wsola::new(audio, shared.speed.clone());
    let mut engine = Engine::new(Arc::clone(shared), wsola, channels);

    let cb_shared = Arc::clone(shared);
    let err_shared = Arc::clone(shared);
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                // Sinal de vida para o watchdog (D-29).
                cb_shared.heartbeat.fetch_add(1, Ordering::Relaxed);
                engine.process(data);
                // Telemetria do dispositivo (fecha o D-15): só atomics, sem alocar.
                cb_shared
                    .buffer_frames
                    .store((data.len() / channels) as u32, Ordering::Relaxed);
                let ts = info.timestamp();
                let latency = ts.playback.duration_since(ts.callback);
                cb_shared.latency_ms.store(latency.as_secs_f32() * 1000.0);
            },
            move |err: cpal::Error| {
                // Callback de erro (não é o de áudio): pode imprimir.
                err_shared.stream_errors.fetch_add(1, Ordering::Relaxed);
                if matches!(
                    err.kind(),
                    ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable
                ) {
                    // A thread de áudio vê isto e encerra com DeviceLost.
                    err_shared.device_lost.store(true, Ordering::Relaxed);
                }
                error!("audio stream: {err}");
            },
            None,
        )
        .map_err(|e| MoodError::Stream(e.to_string()))?;
    stream
        .play()
        .map_err(|e| MoodError::Stream(e.to_string()))?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_bpm_wins_without_estimating() {
        let got = resolve_bpm(Some(90.0), || panic!("não deve estimar"));
        assert_eq!(got, (Some(90.0), BpmSource::Given, None));
    }

    #[test]
    fn confident_estimate_is_detected() {
        let est = TempoEstimate {
            bpm: Some(128.0),
            confidence: 0.8,
        };
        assert_eq!(
            resolve_bpm(None, || est),
            (Some(128.0), BpmSource::Detected, Some(0.8))
        );
    }

    #[test]
    fn unconfident_estimate_is_unknown() {
        let est = TempoEstimate {
            bpm: None,
            confidence: 0.1,
        };
        assert_eq!(
            resolve_bpm(None, || est),
            (None, BpmSource::Unknown, Some(0.1))
        );
    }

    #[test]
    fn bpm_unknown_message_explains_detection() {
        let msg = MoodError::BpmUnknown.to_string();
        assert!(msg.contains("not detected with confidence"), "{msg}");
        assert!(msg.contains("pass `bpm` in PlayerOptions"), "{msg}");
    }

    #[test]
    fn player_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Player>();
    }

    #[test]
    fn invalid_options_are_errors() {
        let bad = [
            PlayerOptions {
                max_volume: 9.0,
                ..Default::default()
            },
            PlayerOptions {
                max_volume: f32::NAN,
                ..Default::default()
            },
            PlayerOptions {
                bpm: Some(-1.0),
                ..Default::default()
            },
            PlayerOptions {
                tone: 1.5,
                ..Default::default()
            },
            PlayerOptions {
                tone: f32::NAN,
                ..Default::default()
            },
            PlayerOptions {
                resonance: 0.5,
                ..Default::default()
            },
            PlayerOptions {
                resonance: 5.0,
                ..Default::default()
            },
            PlayerOptions {
                resonance: f32::INFINITY,
                ..Default::default()
            },
            PlayerOptions {
                pitch: 3.0,
                ..Default::default()
            },
            PlayerOptions {
                pitch: 0.1,
                ..Default::default()
            },
            PlayerOptions {
                pitch: f32::NAN,
                ..Default::default()
            },
            PlayerOptions {
                reverb: 1.5,
                ..Default::default()
            },
            PlayerOptions {
                reverb: -0.1,
                ..Default::default()
            },
            PlayerOptions {
                reverb: f32::NAN,
                ..Default::default()
            },
            PlayerOptions {
                compression: 1.5,
                ..Default::default()
            },
            PlayerOptions {
                compression: -0.1,
                ..Default::default()
            },
            PlayerOptions {
                compression: f32::NAN,
                ..Default::default()
            },
        ];
        for o in bad {
            assert!(matches!(validate(&o), Err(MoodError::InvalidOption(_))));
        }
        assert!(validate(&PlayerOptions::default()).is_ok());
    }

    #[test]
    fn wait_timeout_expires_then_sees_done() {
        let shared = Arc::new(Shared::new(44_100, 1.0, 1.0, None, false, false));

        // Ninguém termina: volta false depois de ~timeout.
        let t = Instant::now();
        assert!(!wait_done_timeout(&shared, Duration::from_millis(100)));
        let waited = t.elapsed();
        assert!(waited >= Duration::from_millis(100) && waited < Duration::from_millis(150));

        // ZERO só consulta.
        assert!(!wait_done_timeout(&shared, Duration::ZERO));

        // Outra thread termina no meio da espera: volta true logo (SC-003).
        let other = Arc::clone(&shared);
        let h = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            mark_done(&other);
        });
        let t = Instant::now();
        assert!(wait_done_timeout(&shared, Duration::from_secs(5)));
        assert!(t.elapsed() < Duration::from_millis(500));
        h.join().unwrap();

        // Já terminado: volta true na hora, com qualquer limite.
        assert!(wait_done_timeout(&shared, Duration::ZERO));
    }

    #[test]
    fn missing_file_is_an_error() {
        let r = Player::open("does/not/exist.mp3");
        assert!(matches!(r, Err(MoodError::FileNotFound(_))));
    }
}
