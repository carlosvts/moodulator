# Implementation Plan: Robustez do player (003-enhancing)

**Branch**: `003-enhancing` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/003-enhancing/spec.md`

## Summary

Quatro mudanças pequenas no core, antes do binding (D-29 a D-32):

1. **Dispositivo perdido** (D-29): o callback incrementa um contador (`heartbeat`); a thread de áudio, que já acorda a cada 10 ms, verifica se ele anda. Parado por mais de 500 ms (2 s antes do primeiro callback) ou erro `DeviceNotAvailable`/`HostUnavailable` do cpal → solta o stream, estado `DeviceLost`, libera `wait()`.
2. **`rewind_on_end`** (D-30): no fim sem loop, o `Engine` faz `seek(0)`, troca o pedido `Play → Pause` e fica `Paused` em 0 s.
3. **`wait_timeout(Duration) -> bool`** (D-31): `Condvar::wait_timeout_while` no mesmo `done` do `wait()`.
4. **Mensagens** (D-32): módulo interno `src/log.rs` com as macros `warn!`/`error!` → `MOODULATOR[WARN]: …` / `MOODULATOR[ERR]: …`.

## Technical Context

**Language/Version**: Rust, edition 2024

**Primary Dependencies**: cpal 0.18, symphonia 0.6 (sem novas dependências)

**Storage**: N/A

**Testing**: `cargo test`. Watchdog e `rewind_on_end` testados sem dispositivo (lógica pura no `engine.rs`); dispositivo perdido real validado à mão (desligar o fone Bluetooth).

**Target Platform**: Linux (PipeWire/ALSA); Windows/macOS ficam para depois (D-33)

**Project Type**: library (+ `examples/`)

**Performance Goals**: chamadas de controle ≤ 1 ms (inalterado); callback ganha 1 `fetch_add` por buffer

**Constraints**: callback sem alocação, lock, I/O ou print (inalterado); prints só na thread de quem chama, na thread de áudio ou no callback de erro

**Scale/Scope**: 4 mudanças, ~150 linhas + testes

## Constitution Check

- **I. Wellbeing & Safety** — pass: limites do 002 intactos; `rewind_on_end` não toca sozinho (SAFE-002).
- **II. Privacy & Consent** — pass (n/a): nenhum dado de pessoa.
- **III. Inferred State Uncertain** — pass (n/a): o core não infere estados de pessoas; "dispositivo perdido" é uma estimativa por tempo, com tolerância documentada.
- **IV. Explicit Signal Contracts** — pass: heartbeat com limite e comportamento definidos (SIG-001).
- **V. Timing Is a Requirement** — pass: detecção ≤ 510 ms ≤ 1 s (orçamento abaixo).
- **VI. Graceful, Legible Failure** — pass: é o objetivo da feature (estado próprio, mensagem, espera liberada).
- **VII. Transparency & Control** — pass: `wait_timeout`; `DeviceLost` visível no `status()`.
- **VIII. Evaluate With People** — pass: validação técnica pelo Carlos (EVAL-001..003); colegas no marco 4.

Re-check pós-design: sem mudanças.

## Project Structure

### Documentation (this feature)

```text
specs/003-enhancing/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/rust-api.md
└── tasks.md            # /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── lib.rs        # + #[macro_use] mod log; (interno)
├── log.rs        # NOVO (interno): macros warn!/error! com o prefixo MOODULATOR
├── engine.rs     # Shared: + heartbeat, device_lost, rewind_on_end; Engine: rewind; Watchdog (lógica pura)
├── player.rs     # PlaybackState::DeviceLost; PlayerOptions::rewind_on_end; wait_timeout; audio_thread com watchdog
├── decoder.rs    # eprintln → warn!
├── stretch.rs    # sem mudança
└── error.rs      # sem mudança

examples/
└── control_demo.rs  # + wait_timeout e rewind_on_end; imprime DeviceLost
```

**Structure Decision**: `log.rs` é interno (não muda a superfície pública, D-24). O `Watchdog` fica no `engine.rs` como lógica pura para ser testado com instantes simulados, como o `Engine`.

## Complexity Tracking

Sem violações.

## Design

### Dispositivo perdido (US1, D-29)

```text
callback cpal ── heartbeat.fetch_add(1) ──▶ Shared ◀── a cada 10 ms ── audio_thread: Watchdog::check(heartbeat, agora)
callback de erro ── DeviceNotAvailable/HostUnavailable ──▶ device_lost = true ──┘
```

- `Watchdog { last: u64, last_change: Instant, started: bool }`, `check(count, now) -> bool` (`true` = perdido):
  - contador mudou → guarda e `started = true`;
  - sem mudança por `> STARTUP_GRACE` (2 s) antes do primeiro callback, ou `> STALL_LIMIT` (500 ms) depois → perdido.
- Na thread de áudio, perdido (watchdog **ou** `device_lost`):
  1. `drop(stream)` primeiro: depois disso nenhum callback roda, então ninguém sobrescreve o estado;
  2. `state = DeviceLost`;
  3. `error!` uma vez (motivo: "no audio requested for 500 ms" ou "device unavailable");
  4. `mark_done` → `wait()`/`wait_timeout` liberados.
- `DeviceChanged` (rota trocada pelo sistema) **não** é perda: só conta em `stream_errors`, como hoje.
- Correção junto: se o `stop` expira o `STOP_GRACE` (callback morto), o estado hoje fica `Playing`; passa a ser `Stopped` depois do `drop(stream)`.

### `rewind_on_end` (US3, D-30)

No `Engine::process`, quando `wsola.is_finished()`:

| Opção | Loop | Resultado |
|---|---|---|
| — | ligado | nunca chega aqui (WSOLA circular) |
| desligada | desligado | `Finished` (como hoje, D-26) |
| ligada | desligado | `wsola.seek(0)`, `fade = 0`, `requested`: CAS `Play → Pause`, estado `Paused` |

- O CAS (`compare_exchange`) só troca se o pedido ainda for `Play`: um `stop()` concorrente não é sobrescrito.
- O fim natural do WSOLA já termina em silêncio (overlap drenado); `fade = 0` faz o próximo `play()` entrar com fade-in de 10 ms.
- `wait()` sem limite não é liberado (a música não terminou de vez); premissa aceita na spec.

### `wait_timeout` (US2, D-31)

```rust
pub fn wait_timeout(&self, timeout: Duration) -> bool  // true = terminou (Stopped/Finished/DeviceLost)
```

`Condvar::wait_timeout_while(done, timeout, |d| !*d)` e devolve `*done`. `Duration::ZERO` = só consulta.

### Mensagens (US4, D-32)

```rust
// src/log.rs (interno)
macro_rules! warn  { ($($a:tt)*) => { eprintln!("MOODULATOR[WARN]: {}", format_args!($($a)*)) } }
macro_rules! error { ($($a:tt)*) => { eprintln!("MOODULATOR[ERR]: {}",  format_args!($($a)*)) } }
```

Substitui os 5 `eprintln!` da lib (`player.rs` ×4, `decoder.rs` ×1). Exemplos não mudam (spec, Assumptions).

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-001, SIG-002)*

| Stage | Input (type, units, rate) | Output (type, units, rate) | Component | Spec IDs |
|-------|---------------------------|----------------------------|-----------|----------|
| Heartbeat | 1 callback do dispositivo (~86/s com 512 frames a 44,1 kHz) | `heartbeat: AtomicU64` +1 | callback cpal | SIG-001 |
| Erro do dispositivo | `cpal::Error` (kind) | `device_lost: AtomicBool` | callback de erro | SIG-001 |
| Watchdog | heartbeat, lido a 100 Hz | perdido sim/não | `Watchdog` na thread de áudio | SIG-001, TIM-001 |
| Comandos/espera | chamadas do programa | atomics / `Condvar` | `Player` | SIG-002 |

**Missing / out-of-range handling**: heartbeat parado > 500 ms (2 s no início) → `DeviceLost`; comandos depois de terminal → ignorados + aviso único (D-18).

### Timing Budget *(TIM-001..003)*

| Stage | Budget | Measured how | Spec IDs |
|-------|--------|--------------|----------|
| Limite do watchdog | 500 ms | constante `STALL_LIMIT`; teste do `Watchdog` | TIM-001 |
| Período de verificação | ≤ 10 ms | `POLL` existente | TIM-001 |
| `drop(stream)` + `mark_done` | ≤ 10 ms (assumido) | `Instant` no teste manual (quickstart) | TIM-001 |
| **Detecção ponta a ponta** | **≤ 520 ms ≤ 1 s** | tempo entre desligar o fone e `wait_timeout` retornar | TIM-001, SC-001 |
| `wait_timeout` | limite ±50 ms | `Instant` no `control_demo` | TIM-003, SC-003 |
| Chamadas de controle | ≤ 1 ms | inalterado (só atomics) | TIM-003 |

**Pacing/smoothing** *(TIM-002)*: rewind no silêncio do fim natural; próximo `play()` com fade-in de 10 ms.

### Failure Handling *(FAIL-001..003)*

| Failure | Detection | Fallback behavior | Recovery | Surfaced to person how | Spec IDs |
|---------|-----------|-------------------|----------|------------------------|----------|
| Dispositivo some | erro `DeviceNotAvailable`/`HostUnavailable` | solta o stream, `DeviceLost` | programa abre de novo (sem reconexão, D-33) | `MOODULATOR[ERR]` + `status().state` | FAIL-001, FAIL-003 |
| Dispositivo para em silêncio | heartbeat parado > 500 ms | igual | igual | igual | FAIL-001, FAIL-003 |
| Dispositivo lento no início (Bluetooth acordando) | tolerância de 2 s até o 1º callback | nada | — | — | FAIL-002 |
| Rota trocada pelo sistema | `DeviceChanged` | continua tocando | — | `stream_errors` + `MOODULATOR[ERR]` | FAIL-002 |
| Callback morto durante `stop` | `STOP_GRACE` expira | solta o stream | — | estado `Stopped` (antes ficava `Playing`) | FAIL-001 |

### Safety Enforcement *(SAFE-001..003)*

- **Where limits are enforced**: inalterado (`Player::set_*` + `Engine`, D-18/SAFE-002 do 002).
- **Limit values**: inalterados.
- **How verified**: testes do 002 continuam passando; teste novo: depois do rewind, estado `Paused` e nenhum sample não nulo sem novo `play()` (SAFE-002).
- SAFE-003: n/a (D-16).

### Data Handling *(PRIV-001..003)*

- Nenhum dado de pessoa. Mensagens só no stderr local; nada gravado ou enviado.

### Control & Transparency *(CTRL-001..002)*

- **Pause/stop path**: inalterado; `wait_timeout` dá ao programa um jeito de nunca ficar preso.
- **State exposure**: `PlaybackState::DeviceLost` no `status()`; mensagens com prefixo fixo.

### Evaluation Plan *(EVAL-001..003)*

- **Protocol**: Carlos roda o `control_demo` com fone Bluetooth e desliga o fone no meio (10×); depois 1 h com alto-falante, pausando e retomando.
- **Instruments**: saída do terminal e `status()`; tempo de detecção medido no exemplo.
- **Instrumentation needed in the system**: nenhuma além de `status()` e das mensagens.

### Audio Pipeline *(hri-audio)*

- **Format & device**: inalterado (rate/canais do arquivo, f32, dispositivo padrão).
- **Output latency**: inalterada; com Bluetooth ~200 ms (D-27).
- **Real-time constraints**: callback ganha só `heartbeat.fetch_add(1, Relaxed)`; `rewind` usa `Wsola::seek` (sem alocar) e um CAS.
- **Level limiting** *(AUD-001)*: inalterado.
- **Smoothing** *(AUD-002)*: rewind começa pausado; fade-in de 10 ms no próximo `play()`.
- **Underrun handling** *(AUD-003)*: dispositivo perdido → estado próprio; sem tentar tocar em outro dispositivo.
- **Sync** *(AUD-004)*: n/a.
- **Mapping** *(AUD-005)*: n/a no core (D-16).
- **Acoustic context** *(AUD-006)*: inalterado.
