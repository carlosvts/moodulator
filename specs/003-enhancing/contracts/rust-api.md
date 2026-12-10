# Contrato: mudanças na API Rust (003-enhancing)

Base: [002 contracts/rust-api.md](../../002-control-api/contracts/rust-api.md). Só o que muda:

```rust
// moodulator::player

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackState {
    Playing,
    Paused,
    Stopped,
    Finished,
    /// O dispositivo de áudio parou ou sumiu. Terminal. (NOVO, D-29)
    DeviceLost,
}
// is_terminal(): Stopped | Finished | DeviceLost

#[derive(Clone, Debug)]
pub struct PlayerOptions {
    pub max_volume: f32,
    pub bpm: Option<f32>,
    pub looping: bool,
    /// Ao chegar no fim sem loop: volta para Paused em 0 s em vez de Finished. Padrão false. (NOVO, D-30)
    pub rewind_on_end: bool,
}

impl Player {
    pub fn wait(&self);                                  // inalterado
    /// Espera no máximo `timeout`. true = terminou (Stopped/Finished/DeviceLost). (NOVO, D-31)
    pub fn wait_timeout(&self, timeout: Duration) -> bool;
}
```

Mensagens no stderr (D-32): `MOODULATOR[WARN]: <msg>` e `MOODULATOR[ERR]: <msg>`.

Quebra de compatibilidade: quem faz `match` exaustivo em `PlaybackState` precisa tratar `DeviceLost`; quem cria `PlayerOptions` sem `..Default::default()` precisa do campo novo.

Mapeamento previsto para o Python (marco 4): `wait(timeout=None) -> bool`; `rewind_on_end=False` como kwarg.
