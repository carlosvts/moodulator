# Data Model: 003-enhancing

Só as mudanças em relação ao [002](../002-control-api/data-model.md). Tipos públicos: [contracts/rust-api.md](contracts/rust-api.md).

## Shared (engine.rs) — campos novos

| Campo | Tipo | Escrito por | Lido por |
|---|---|---|---|
| `heartbeat` | `AtomicU64` | callback cpal (`fetch_add`) | thread de áudio (watchdog) |
| `device_lost` | `AtomicBool` | callback de erro | thread de áudio |
| `rewind_on_end` | `bool` (imutável) | open | Engine |

`requested` passa a ser escrito também pelo `Engine` (CAS `Play → Pause` no rewind).

## Watchdog (engine.rs, pub(crate)) — vive na thread de áudio

- `last: u64`, `last_change: Instant`, `started: bool`.
- `fn check(&mut self, count: u64, now: Instant) -> bool` — `true` = dispositivo perdido. Lógica pura, testável com instantes simulados.
- Constantes: `STALL_LIMIT = 500 ms`, `STARTUP_GRACE = 2 s`.

## Estados

```text
open → Paused ⇄ Playing → Finished    (fim sem loop, rewind_on_end = false)
          ▲        │
          └────────┘                   (fim sem loop, rewind_on_end = true: Paused em 0 s)
Paused/Playing → Stopped               (stop)
Paused/Playing → DeviceLost            (watchdog ou erro do dispositivo)
Stopped, Finished, DeviceLost: terminais; comandos ignorados + aviso único.
```

`PlaybackState::to_u8`: `DeviceLost = 4`.
