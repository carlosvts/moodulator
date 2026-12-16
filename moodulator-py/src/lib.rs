//! Binding Python do moodulator (marco 4, `specs/004-python-binding`).
//!
//! Espelha 1:1 a API Rust do `moodulator::player` (D-36). Toda regra (faixas,
//! limites, avisos) fica no core: aqui só convertemos tipos e erros (FR-004).
//! Contrato: `specs/004-python-binding/contracts/python-api.md`.

use std::time::{Duration, Instant};

use moodulator::error::MoodError;
use moodulator::player as core;
use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyValueError};
use pyo3::prelude::*;

// ---------------------------------------------------------------------------
// Exceções (D-37, D-39): uma base e 5 categorias.
// ---------------------------------------------------------------------------

create_exception!(
    moodulator,
    MoodulatorError,
    PyException,
    "Base de todos os erros do moodulator."
);
create_exception!(
    moodulator,
    FileError,
    MoodulatorError,
    "O arquivo não existe ou não pôde ser aberto."
);
create_exception!(
    moodulator,
    FormatError,
    MoodulatorError,
    "Formato não suportado, arquivo sem faixa de áudio ou falha ao decodificar."
);
create_exception!(
    moodulator,
    DeviceError,
    MoodulatorError,
    "Sem dispositivo de saída, configuração não suportada ou falha no stream de áudio."
);
create_exception!(
    moodulator,
    BpmUnknownError,
    MoodulatorError,
    "set_bpm sem BPM original: não informado nas PlayerOptions e não detectado com confiança."
);
create_exception!(
    moodulator,
    InvalidOptionError,
    MoodulatorError,
    "Opção inválida em PlayerOptions."
);

/// Converte um erro do core na exceção Python da categoria certa.
/// A mensagem é o `Display` do core, que já diz o motivo exato.
fn to_pyerr(e: MoodError) -> PyErr {
    let msg = e.to_string();
    match e {
        MoodError::FileNotFound(_) => FileError::new_err(msg),
        MoodError::UnsupportedFormat(_) | MoodError::NoAudioTrack | MoodError::Decode(_) => {
            FormatError::new_err(msg)
        }
        MoodError::NoOutputDevice | MoodError::UnsupportedDeviceConfig | MoodError::Stream(_) => {
            DeviceError::new_err(msg)
        }
        MoodError::BpmUnknown => BpmUnknownError::new_err(msg),
        MoodError::InvalidOption(_) => InvalidOptionError::new_err(msg),
    }
}

// ---------------------------------------------------------------------------
// PlaybackState
// ---------------------------------------------------------------------------

/// Estado da reprodução. Compare com `==`, ex.: `s.state == PlaybackState.Playing`.
#[pyclass(eq, name = "PlaybackState", module = "moodulator")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum PlaybackState {
    Playing,
    Paused,
    /// Parado por `stop()`. Terminal.
    Stopped,
    /// Chegou ao fim sem loop. Terminal.
    Finished,
    /// O dispositivo de áudio parou ou sumiu. Terminal.
    DeviceLost,
}

impl From<core::PlaybackState> for PlaybackState {
    fn from(s: core::PlaybackState) -> Self {
        match s {
            core::PlaybackState::Playing => Self::Playing,
            core::PlaybackState::Paused => Self::Paused,
            core::PlaybackState::Stopped => Self::Stopped,
            core::PlaybackState::Finished => Self::Finished,
            core::PlaybackState::DeviceLost => Self::DeviceLost,
        }
    }
}

impl From<PlaybackState> for core::PlaybackState {
    fn from(s: PlaybackState) -> Self {
        match s {
            PlaybackState::Playing => Self::Playing,
            PlaybackState::Paused => Self::Paused,
            PlaybackState::Stopped => Self::Stopped,
            PlaybackState::Finished => Self::Finished,
            PlaybackState::DeviceLost => Self::DeviceLost,
        }
    }
}

#[pymethods]
impl PlaybackState {
    /// `Stopped`, `Finished` e `DeviceLost` são terminais: comandos são ignorados.
    fn is_terminal(&self) -> bool {
        // A regra é a do core; aqui só convertemos.
        core::PlaybackState::from(*self).is_terminal()
    }
}

// ---------------------------------------------------------------------------
// BpmSource (012)
// ---------------------------------------------------------------------------

/// De onde veio o BPM original. Compare com `==`, ex.: `s.bpm_source == BpmSource.Detected`.
#[pyclass(eq, frozen, name = "BpmSource", module = "moodulator")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum BpmSource {
    /// Informado em `PlayerOptions(bpm=...)`.
    Given,
    /// Estimado ao abrir, com confiança suficiente (pode errar por metade/dobro).
    Detected,
    /// Sem BPM: `set_bpm` levanta `BpmUnknownError`.
    Unknown,
}

impl From<core::BpmSource> for BpmSource {
    fn from(s: core::BpmSource) -> Self {
        match s {
            core::BpmSource::Given => Self::Given,
            core::BpmSource::Detected => Self::Detected,
            core::BpmSource::Unknown => Self::Unknown,
        }
    }
}

// ---------------------------------------------------------------------------
// PlayerOptions
// ---------------------------------------------------------------------------

/// Opções de criação do player. Omitidas → padrão do core
/// (max_volume=1.0, bpm=None, looping=False, rewind_on_end=False, tone=0.0,
/// resonance=0.7071, pitch=1.0, reverb=0.0, compression=0.0).
///
/// - max_volume: teto de volume, 0.0..=4.0 (1.0 = nível do arquivo).
/// - bpm: BPM original da música, se conhecido; habilita set_bpm.
/// - looping: repetir ao chegar no fim.
/// - rewind_on_end: ao chegar no fim sem loop, volta para Paused em 0 s.
/// - tone: timbre inicial, -1.0..=1.0 (0 = original; < 0 abafado; > 0 brilhante).
/// - resonance: ressonância inicial (Q), 0.707..=4.0.
/// - pitch: tom inicial como razão de frequência, 0.5..=2.0 (1.0 = original).
/// - reverb: reverb inicial, 0.0..=1.0 (0 = seco).
/// - compression: compressão inicial, 0.0..=1.0 (0 = desligada).
#[pyclass(get_all, set_all, name = "PlayerOptions", module = "moodulator")]
#[derive(Clone)]
struct PlayerOptions {
    max_volume: f32,
    bpm: Option<f32>,
    looping: bool,
    rewind_on_end: bool,
    tone: f32,
    resonance: f32,
    pitch: f32,
    reverb: f32,
    compression: f32,
}

#[pymethods]
impl PlayerOptions {
    // Os padrões vêm de `core::PlayerOptions::default()`, para não duplicar valores.
    // Um parâmetro keyword-only por opção (espelho do core, D-36): o limite de
    // argumentos do clippy não se aplica a um construtor Python assim.
    #[allow(clippy::too_many_arguments)]
    #[new]
    #[pyo3(signature = (*, max_volume=None, bpm=None, looping=None, rewind_on_end=None, tone=None, resonance=None, pitch=None, reverb=None, compression=None))]
    fn new(
        max_volume: Option<f32>,
        bpm: Option<f32>,
        looping: Option<bool>,
        rewind_on_end: Option<bool>,
        tone: Option<f32>,
        resonance: Option<f32>,
        pitch: Option<f32>,
        reverb: Option<f32>,
        compression: Option<f32>,
    ) -> Self {
        let d = core::PlayerOptions::default();
        Self {
            max_volume: max_volume.unwrap_or(d.max_volume),
            bpm: bpm.or(d.bpm),
            looping: looping.unwrap_or(d.looping),
            rewind_on_end: rewind_on_end.unwrap_or(d.rewind_on_end),
            tone: tone.unwrap_or(d.tone),
            resonance: resonance.unwrap_or(d.resonance),
            pitch: pitch.unwrap_or(d.pitch),
            reverb: reverb.unwrap_or(d.reverb),
            compression: compression.unwrap_or(d.compression),
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "PlayerOptions(max_volume={:?}, bpm={}, looping={}, rewind_on_end={}, tone={:?}, \
             resonance={:?}, pitch={:?}, reverb={:?}, compression={:?})",
            self.max_volume,
            py_opt(self.bpm),
            py_bool(self.looping),
            py_bool(self.rewind_on_end),
            self.tone,
            self.resonance,
            self.pitch,
            self.reverb,
            self.compression,
        )
    }
}

impl From<&PlayerOptions> for core::PlayerOptions {
    fn from(o: &PlayerOptions) -> Self {
        Self {
            max_volume: o.max_volume,
            bpm: o.bpm,
            looping: o.looping,
            rewind_on_end: o.rewind_on_end,
            tone: o.tone,
            resonance: o.resonance,
            pitch: o.pitch,
            reverb: o.reverb,
            compression: o.compression,
        }
    }
}

// ---------------------------------------------------------------------------
// Status
// ---------------------------------------------------------------------------

/// Retrato do player num instante (telemetria). Os campos podem divergir entre si
/// em até um callback de áudio (~10–20 ms).
#[pyclass(frozen, get_all, name = "Status", module = "moodulator")]
struct Status {
    state: PlaybackState,
    /// Posição em segundos.
    position: f64,
    /// Duração em segundos.
    duration: f64,
    speed_target: f32,
    /// Velocidade efetiva (com rampa).
    speed: f32,
    volume_target: f32,
    /// Volume efetivo (com rampa).
    volume: f32,
    max_volume: f32,
    /// BPM original × velocidade, se o BPM original for conhecido (informado ou detectado).
    bpm: Option<f32>,
    /// De onde veio o BPM original.
    bpm_source: BpmSource,
    /// Confiança da estimativa, 0..1; None quando o BPM foi informado.
    bpm_confidence: Option<f32>,
    stream_errors: u64,
    buffer_frames: u32,
    latency_ms: Option<f32>,
    speed_clamps: u64,
    volume_clamps: u64,
    seek_clamps: u64,
    tone_target: f32,
    /// Timbre efetivo (com rampa).
    tone: f32,
    resonance: f32,
    tone_clamps: u64,
    resonance_clamps: u64,
    pitch_target: f32,
    /// Tom efetivo (rampa + regra de conflito: a velocidade vence).
    pitch: f32,
    pitch_clamps: u64,
    reverb_target: f32,
    /// Reverb efetivo (com rampa).
    reverb: f32,
    reverb_clamps: u64,
    compression_target: f32,
    /// Compressão efetiva (com rampa).
    compression: f32,
    compression_clamps: u64,
    /// Redução da compressão agora, dB (≥ 0).
    compression_reduction_db: f32,
    /// Redução do limitador agora, dB (≥ 0); > 0 = volume alto demais.
    limiter_reduction_db: f32,
}

impl From<core::Status> for Status {
    fn from(s: core::Status) -> Self {
        Self {
            state: s.state.into(),
            position: s.position,
            duration: s.duration,
            speed_target: s.speed_target,
            speed: s.speed,
            volume_target: s.volume_target,
            volume: s.volume,
            max_volume: s.max_volume,
            bpm: s.bpm,
            bpm_source: s.bpm_source.into(),
            bpm_confidence: s.bpm_confidence,
            stream_errors: s.stream_errors,
            buffer_frames: s.buffer_frames,
            latency_ms: s.latency_ms,
            speed_clamps: s.speed_clamps,
            volume_clamps: s.volume_clamps,
            seek_clamps: s.seek_clamps,
            tone_target: s.tone_target,
            tone: s.tone,
            resonance: s.resonance,
            tone_clamps: s.tone_clamps,
            resonance_clamps: s.resonance_clamps,
            pitch_target: s.pitch_target,
            pitch: s.pitch,
            pitch_clamps: s.pitch_clamps,
            reverb_target: s.reverb_target,
            reverb: s.reverb,
            reverb_clamps: s.reverb_clamps,
            compression_target: s.compression_target,
            compression: s.compression,
            compression_clamps: s.compression_clamps,
            compression_reduction_db: s.compression_reduction_db,
            limiter_reduction_db: s.limiter_reduction_db,
        }
    }
}

#[pymethods]
impl Status {
    fn __repr__(&self) -> String {
        format!(
            "Status(state={}, position={:.3}, duration={:.3}, speed_target={:?}, speed={:?}, \
             volume_target={:?}, volume={:?}, max_volume={:?}, bpm={}, bpm_source={}, \
             bpm_confidence={}, stream_errors={}, \
             buffer_frames={}, latency_ms={}, speed_clamps={}, volume_clamps={}, seek_clamps={}, \
             tone_target={:?}, tone={:?}, resonance={:?}, tone_clamps={}, resonance_clamps={}, \
             pitch_target={:?}, pitch={:?}, pitch_clamps={}, \
             reverb_target={:?}, reverb={:?}, reverb_clamps={}, \
             compression_target={:?}, compression={:?}, compression_clamps={}, \
             compression_reduction_db={:?}, limiter_reduction_db={:?})",
            state_name(self.state),
            self.position,
            self.duration,
            self.speed_target,
            self.speed,
            self.volume_target,
            self.volume,
            self.max_volume,
            py_opt(self.bpm),
            bpm_source_name(self.bpm_source),
            py_opt(self.bpm_confidence),
            self.stream_errors,
            self.buffer_frames,
            py_opt(self.latency_ms),
            self.speed_clamps,
            self.volume_clamps,
            self.seek_clamps,
            self.tone_target,
            self.tone,
            self.resonance,
            self.tone_clamps,
            self.resonance_clamps,
            self.pitch_target,
            self.pitch,
            self.pitch_clamps,
            self.reverb_target,
            self.reverb,
            self.reverb_clamps,
            self.compression_target,
            self.compression,
            self.compression_clamps,
            self.compression_reduction_db,
            self.limiter_reduction_db,
        )
    }
}

// ---------------------------------------------------------------------------
// Player
// ---------------------------------------------------------------------------

/// Tamanho máximo de cada espera em `wait()`: entre fatias o Python checa Ctrl+C.
const WAIT_SLICE: Duration = Duration::from_millis(100);

/// Uma música aberta e seu controle. Crie com `Player.open` ou `Player.open_with`.
/// Pode ser usado de qualquer thread. Ao ser liberado, o som para.
#[pyclass(frozen, name = "Player", module = "moodulator")]
struct Player {
    // O `Drop` do core para o áudio e encerra a thread de áudio (FR-010).
    inner: core::Player,
}

#[pymethods]
impl Player {
    /// Abre com as opções padrão. Estado inicial: Paused em 0 s.
    /// Erros: FileError, FormatError, DeviceError.
    #[staticmethod]
    fn open(py: Python<'_>, path: &str) -> PyResult<Self> {
        let path = path.to_owned();
        // Decodificar pode levar segundos: solta o interpretador enquanto isso.
        let inner = py
            .detach(move || core::Player::open(&path))
            .map_err(to_pyerr)?;
        Ok(Self { inner })
    }

    /// Abre com as opções dadas. Ainda não toca: chame play().
    /// Erros: InvalidOptionError, FileError, FormatError, DeviceError.
    #[staticmethod]
    fn open_with(py: Python<'_>, path: &str, options: PyRef<'_, PlayerOptions>) -> PyResult<Self> {
        let path = path.to_owned();
        let opts = core::PlayerOptions::from(&*options);
        let inner = py
            .detach(move || core::Player::open_with(&path, opts))
            .map_err(to_pyerr)?;
        Ok(Self { inner })
    }

    /// Começa ou retoma a reprodução.
    fn play(&self) {
        self.inner.play();
    }

    /// Pausa (fade de 10 ms); a posição congela.
    fn pause(&self) {
        self.inner.pause();
    }

    /// Para de vez (fade de 10 ms) e libera o dispositivo. Terminal.
    fn stop(&self) {
        self.inner.stop();
    }

    /// Espera o player terminar (Stopped, Finished ou DeviceLost).
    ///
    /// timeout em segundos; None = sem limite; <= 0 = só consulta.
    /// Devolve True se terminou, False se o tempo acabou antes.
    /// Ctrl+C interrompe a espera (KeyboardInterrupt); o player continua.
    #[pyo3(signature = (timeout=None))]
    fn wait(&self, py: Python<'_>, timeout: Option<f64>) -> PyResult<bool> {
        let deadline = match timeout {
            None => None,
            Some(t) if !t.is_finite() => {
                return Err(PyValueError::new_err(format!(
                    "timeout must be a finite number of seconds or None, got {t}"
                )));
            }
            Some(t) => {
                // Negativo → 0 (só consulta). Valores enormes → sem limite prático.
                let d = Duration::try_from_secs_f64(t.max(0.0)).unwrap_or(Duration::MAX);
                Instant::now().checked_add(d)
            }
        };

        loop {
            let slice = match deadline {
                None => WAIT_SLICE,
                Some(d) => d.saturating_duration_since(Instant::now()).min(WAIT_SLICE),
            };
            // Solta o interpretador: outras threads Python rodam durante a espera.
            if py.detach(|| self.inner.wait_timeout(slice)) {
                return Ok(true);
            }
            if deadline.is_some_and(|d| Instant::now() >= d) {
                return Ok(false);
            }
            // Ctrl+C (ou outro sinal) vira exceção Python aqui.
            py.check_signals()?;
        }
    }

    /// Velocidade (1.0 = original), 0.25..=4.0. Fora da faixa: limita e avisa uma vez.
    fn set_speed(&self, speed: f32) {
        self.inner.set_speed(speed);
    }

    /// Velocidade pelo BPM desejado: bpm / BPM original (informado ou detectado).
    /// Erro: BpmUnknownError sem BPM original (não informado nem detectado); a música continua.
    fn set_bpm(&self, bpm: f32) -> PyResult<()> {
        self.inner.set_bpm(bpm).map_err(to_pyerr)
    }

    /// Volume (1.0 = nível do arquivo), 0.0..=max_volume, com rampa de ~200 ms.
    fn set_volume(&self, volume: f32) {
        self.inner.set_volume(volume);
    }

    /// Timbre, -1.0..=1.0, com rampa de ~200 ms. 0 = original; negativo = mais
    /// abafado; positivo = mais fino/brilhante. Fora da faixa: limita e avisa.
    fn set_tone(&self, tone: f32) {
        self.inner.set_tone(tone);
    }

    /// Ressonância do timbre (Q), 0.707..=4.0. Nunca passa do teto de volume.
    fn set_resonance(&self, q: f32) {
        self.inner.set_resonance(q);
    }

    /// Tom como razão de frequência, 0.5..=2.0 (±12 semitons; 1.0 = original),
    /// rampa de ~200 ms, sem mudar a velocidade. Semitons: `2 ** (st / 12)`.
    /// Se velocidade ÷ tom sair de 0.25..=4.0, a velocidade vence (status.pitch).
    fn set_pitch(&self, ratio: f32) {
        self.inner.set_pitch(ratio);
    }

    /// Reverb, 0.0..=1.0 (0 = seco; 1 = sala grande), rampa de ~200 ms. Pausa
    /// congela a cauda; seek a apaga; no fim da música ela soa até sumir.
    fn set_reverb(&self, amount: f32) {
        self.inner.set_reverb(amount);
    }

    /// Compressão, 0.0..=1.0 (0 = desligada; 1 = bem comprimida), rampa de
    /// ~200 ms, antes do volume. O limitador de pico é sempre ligado (teto
    /// min(1, max_volume), 2 ms de atraso): veja status().limiter_reduction_db.
    fn set_compression(&self, amount: f32) {
        self.inner.set_compression(amount);
    }

    /// Liga ou desliga o loop.
    fn set_looping(&self, looping: bool) {
        self.inner.set_looping(looping);
    }

    /// Pula para a posição em segundos (limitada a 0..=duração).
    fn seek(&self, seconds: f64) {
        self.inner.seek(seconds);
    }

    /// Retrato atual (estado, posição, velocidade, volume, saúde do stream...).
    fn status(&self) -> Status {
        self.inner.status().into()
    }
}

// ---------------------------------------------------------------------------
// Módulo
// ---------------------------------------------------------------------------

/// Módulo nativo do moodulator. Quem usa importa `moodulator` (o pacote
/// Python reexporta tudo daqui, spec 010 / D-47).
#[pymodule(name = "_core")]
fn moodulator_py(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    // Faixas dos controles (010): fonte única para quem valida no Python.
    m.add("SPEED_MIN", core::SPEED_MIN)?;
    m.add("SPEED_MAX", core::SPEED_MAX)?;
    m.add("TONE_MIN", core::TONE_MIN)?;
    m.add("TONE_MAX", core::TONE_MAX)?;
    m.add("RESONANCE_MIN", core::RESONANCE_MIN)?;
    m.add("RESONANCE_MAX", core::RESONANCE_MAX)?;
    m.add("PITCH_MIN", core::PITCH_MIN)?;
    m.add("PITCH_MAX", core::PITCH_MAX)?;
    m.add("REVERB_MIN", core::REVERB_MIN)?;
    m.add("REVERB_MAX", core::REVERB_MAX)?;
    m.add("COMPRESSION_MIN", core::COMPRESSION_MIN)?;
    m.add("COMPRESSION_MAX", core::COMPRESSION_MAX)?;
    m.add_class::<Player>()?;
    m.add_class::<PlayerOptions>()?;
    m.add_class::<Status>()?;
    m.add_class::<PlaybackState>()?;
    m.add_class::<BpmSource>()?;
    m.add("MoodulatorError", py.get_type::<MoodulatorError>())?;
    m.add("FileError", py.get_type::<FileError>())?;
    m.add("FormatError", py.get_type::<FormatError>())?;
    m.add("DeviceError", py.get_type::<DeviceError>())?;
    m.add("BpmUnknownError", py.get_type::<BpmUnknownError>())?;
    m.add("InvalidOptionError", py.get_type::<InvalidOptionError>())?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Auxiliares de __repr__ (formato Python: None, True, False)
// ---------------------------------------------------------------------------

fn py_opt(v: Option<f32>) -> String {
    v.map_or_else(|| "None".to_owned(), |x| format!("{x:?}"))
}

fn py_bool(b: bool) -> &'static str {
    if b { "True" } else { "False" }
}

fn state_name(s: PlaybackState) -> &'static str {
    match s {
        PlaybackState::Playing => "PlaybackState.Playing",
        PlaybackState::Paused => "PlaybackState.Paused",
        PlaybackState::Stopped => "PlaybackState.Stopped",
        PlaybackState::Finished => "PlaybackState.Finished",
        PlaybackState::DeviceLost => "PlaybackState.DeviceLost",
    }
}

fn bpm_source_name(s: BpmSource) -> &'static str {
    match s {
        BpmSource::Given => "BpmSource.Given",
        BpmSource::Detected => "BpmSource.Detected",
        BpmSource::Unknown => "BpmSource.Unknown",
    }
}
