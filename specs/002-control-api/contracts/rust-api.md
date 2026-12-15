# Contrato: API Rust do marco 3 (aprovado em 2026-11-07)

> Atualizado pelo 003-enhancing: `PlaybackState::DeviceLost`, `PlayerOptions::rewind_on_end`, `Player::wait_timeout`. Ver [003 contracts](../../003-enhancing/contracts/rust-api.md).

O core só modula áudio; não conhece visão nem "mood" (D-16).

```rust
// moodulator::player
pub struct Player { /* thread de áudio própria; Send + Sync */ }

#[derive(Clone, Debug)]
pub struct PlayerOptions {
    pub max_volume: f32,      // teto de volume, 0.0..=4.0; padrão 1.0 (nível do arquivo)
    pub bpm: Option<f32>,     // BPM original, se conhecido; padrão None
    pub looping: bool,        // padrão false
}
impl Default for PlayerOptions { /* 1.0, None, false */ }

impl Player {
    // Criação: decodifica e abre o dispositivo. Ainda não toca.
    pub fn open(path: &str) -> Result<Player, MoodError>;
    pub fn open_with(path: &str, options: PlayerOptions) -> Result<Player, MoodError>;

    // Transporte (nunca bloqueiam)
    pub fn play(&self);       // começa ou retoma
    pub fn pause(&self);
    pub fn stop(&self);       // fim definitivo; libera o dispositivo
    pub fn wait(&self);       // bloqueia até terminar ou parar (opcional)

    // Parâmetros (nunca bloqueiam; fora da faixa -> limite + aviso único)
    pub fn set_speed(&self, speed: f32);
    pub fn set_bpm(&self, bpm: f32) -> Result<(), MoodError>; // Err(BpmUnknown) sem bpm nas opções
    pub fn set_volume(&self, volume: f32);
    pub fn set_looping(&self, looping: bool);
    pub fn seek(&self, seconds: f64);

    // Telemetria (nunca bloqueia)
    pub fn status(&self) -> Status;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackState { Playing, Paused, Stopped, Finished }

#[derive(Clone, Debug)]
pub struct Status {
    pub state: PlaybackState,
    pub position: f64,          // s
    pub duration: f64,          // s
    pub speed_target: f32,
    pub speed: f32,             // efetiva (rampa)
    pub volume_target: f32,
    pub volume: f32,            // efetivo (rampa)
    pub max_volume: f32,
    pub bpm: Option<f32>,       // bpm original × speed, se conhecido
    pub stream_errors: u64,     // falhas do stream
    pub buffer_frames: u32,     // tamanho do último callback
    pub latency_ms: Option<f32>,// callback -> playback, se o backend informar
    pub speed_clamps: u64,      // pedidos limitados/ignorados
    pub volume_clamps: u64,
    pub seek_clamps: u64,
}

// moodulator::error
#[derive(Debug)]
pub enum MoodError {
    FileNotFound(String),
    UnsupportedFormat(String),
    NoAudioTrack,
    Decode(String),
    NoOutputDevice,
    UnsupportedDeviceConfig,
    Stream(String),
    BpmUnknown,
    InvalidOption(String),
}
impl std::fmt::Display for MoodError { /* mensagem legível */ }
impl std::error::Error for MoodError {}
```

Exemplo do loop da US1:

```rust
let player = Player::open("musics/song.mp3")?;
player.play();
loop {
    // a lógica de "mood" (visão + máquina de estados) é de quem chama, não do core
    player.set_speed(1.3);
    let s = player.status();
    if s.state == PlaybackState::Finished { break; }
    sleep(Duration::from_millis(33));
}
```

Removidos: `play_file`, `play_file_with_speed`, `play`, `play_with_speed`. `stretch::Speed` vira `pub(crate)`.
Comandos depois de `stop()`: ignorados com aviso único. Rampas de velocidade e volume: ~200 ms.
