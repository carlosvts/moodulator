# Data Model: 002-control-api

Tipos públicos: ver [contracts/rust-api.md](contracts/rust-api.md). Aqui, os internos.

## Shared (engine.rs, pub(crate)) — `Arc` entre Player, thread de áudio e callback

| Campo | Tipo | Escrito por | Lido por |
|---|---|---|---|
| `requested` | `AtomicU8` (Play/Pause/Stop) | Player | Engine |
| `speed` | `Speed` (AtomicU32) | Player | Wsola |
| `volume_target` | `AtomicU32` (f32) | Player | Engine |
| `looping` | `AtomicBool` | Player | Wsola |
| `seek_request` | `AtomicU64` (f64, NaN = nenhum) | Player | Engine (`swap`) |
| `max_volume`, `bpm`, `duration`, `sample_rate` | imutáveis | open | todos |
| `state` | `AtomicU8` (PlaybackState) | Engine | Player, thread de áudio |
| `position` | `AtomicU64` (f64 s) | Engine | Player |
| `speed_now`, `volume_now` | `AtomicU32` (f32) | Engine | Player |
| `buffer_frames` | `AtomicU32` | Engine | Player |
| `latency_ms` | `AtomicU32` (f32, NaN = desconhecido) | Engine | Player |
| `stream_errors` | `AtomicU64` | callback de erro | Player |
| `speed_clamps`, `volume_clamps`, `seek_clamps` | `AtomicU64` | Player | Player |
| `*_at_limit`, `terminal_warned` | `AtomicBool` (latch do aviso) | Player | Player |
| `done` | `Mutex<bool>` + `Condvar` | thread de áudio | `wait()` |

## Engine (engine.rs, pub(crate)) — vive dentro do callback

- `wsola: Wsola`, `shared: Arc<Shared>`, `fade: f32` (0..1), `fade_step`, `volume: f32` (efetivo), `volume_step`, `pending: Option<Transition>` (pause/stop/seek esperando o fade-out), `state` local.
- `fn process(&mut self, out: &mut [f32])` — sem alocar.

## Wsola (stretch.rs) — mudanças

- `seek(frame: usize)`: reposiciona `ana_pos`, zera overlap, `first_hop = true`.
- `looping: bool` lido por hop; com loop, `sample()` usa índice módulo `frames` e `ana_pos` dá a volta.
- `position_frames() -> f64`.

## Estados

```text
open → Paused ⇄ Playing → Finished (fim sem loop)
          └──────┴────→ Stopped (stop)
Stopped e Finished: terminais; comandos ignorados + aviso único.
```
