# Implementation Plan: API de controle do player

**Branch**: `002-control-api` | **Date**: 2026-11-07 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/002-control-api/spec.md`

## Summary

Trocar a API bloqueante do marco 2 por um `Player` não bloqueante (D-17) com thread de áudio própria (D-22). Quem chama mexe só em atomics (D-23); o callback roda um `Engine` puro (WSOLA + volume + fades + estado) que publica a telemetria em atomics (D-20, D-25). Falhas de abertura viram `MoodError` (D-18).

## Technical Context

**Language/Version**: Rust, edition 2024 (toolchain 1.95)

**Primary Dependencies**: cpal 0.18, symphonia 0.6 (sem novas dependências)

**Storage**: N/A

**Testing**: `cargo test`; o `Engine` é testado sem dispositivo de áudio. `Player` (cpal) é validado pelos exemplos.

**Target Platform**: Linux (PipeWire/ALSA); compila nas plataformas do cpal

**Project Type**: library (+ `examples/`)

**Performance Goals**: toda chamada da API ≤ 1 ms (TIM-003); callback igual ao marco 2 + custo desprezível (ganho por sample)

**Constraints**: callback sem alocação, lock, I/O ou print; prints só na thread de quem chama ou na thread de áudio

**Scale/Scope**: 1 player = 1 música; vários players ao mesmo tempo funcionam, mas mixagem não é objetivo (pós-marco 6)

## Constitution Check

- **I. Wellbeing & Safety** — pass: teto de volume (≤ 4,0) e faixa de velocidade aplicados dentro da lib; clamp final [−1, 1].
- **II. Privacy & Consent** — pass: nenhum dado de pessoa; telemetria só em memória.
- **III. Inferred State Uncertain** — pass (n/a): o core não infere estados (D-16).
- **IV. Explicit Signal Contracts** — pass: cada controle tem faixa, unidade e comportamento fora da faixa (SIG-001..003).
- **V. Timing Is a Requirement** — pass: orçamento abaixo; latência do dispositivo passa a ser **medida** (`Status::latency_ms`), fechando o D-15.
- **VI. Graceful Failure** — pass: erros de abertura → `Result`; valores ruins → limite + aviso; erros de stream contados.
- **VII. Transparency & Control** — pass: `pause`/`stop` ≤ 100 ms; `status()` mostra alvo vs efetivo e limites.
- **VIII. Evaluate With People** — pass: EVAL-001..003 (1–2 colegas escrevem o loop).

Re-check pós-design: sem mudanças.

## Project Structure

### Documentation (this feature)

```text
specs/002-control-api/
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
├── lib.rs        # pub mod player; pub mod error; mod decoder; mod stretch; mod engine;
├── error.rs      # NOVO (pub): MoodError + Display + Error
├── decoder.rs    # pub(crate); load_music -> Result<RawAudio, MoodError> (sai expect/panic)
├── stretch.rs    # pub(crate); Speed interno; Wsola ganha seek(), loop e posição
├── engine.rs     # NOVO (pub(crate)): Shared (atomics) + Engine (processa um buffer, sem cpal)
└── player.rs     # pub: Player, PlayerOptions, Status, PlaybackState; thread de áudio + cpal

examples/
├── play_file.rs    # migra: open + play + wait
├── play_speed.rs   # migra: open + set_speed + play + wait
├── speed_sweep.rs  # migra: loop de 30 Hz no main, sem thread (US1)
└── control_demo.rs # NOVO: pause/resume, volume no teto, seek, loop, status 2×/s (US2–US6)
```

**Structure Decision**: segue D-04/D-06/D-24. `engine.rs` é interno e existe para separar a lógica de áudio (testável) da cola com o cpal.

## Complexity Tracking

Sem violações.

## Design

### Threads

```text
thread de quem chama (ex.: loop Python)        thread de áudio (D-22)             callback cpal
Player::set_speed/... ── escreve atomics ──▶  Shared (Arc)  ◀── lê/publica ──  Engine::process(out)
Player::status()      ◀─ lê atomics ──────────┘
Player::wait()        ◀─ Condvar "done" ──────  dorme 10 ms; ao ver Stopped/Finished: dropa o stream, notifica
```

- `Player::open_with`: valida opções (→ `InvalidOption`), decodifica (→ erros de arquivo), cria `Shared`, cria a thread de áudio, que escolhe a config e monta o stream; o resultado (Ok/Err) volta por `mpsc::sync_channel(1)`. Só depois `open` retorna.
- `Player` = `Arc<Shared>` + `JoinHandle`. `Drop` do `Player` faz `stop()` e espera a thread (sem deixar áudio órfão).
- Mutex/Condvar existem só entre a thread de áudio e quem chama `wait()`; o callback nunca os toca.

### Engine (callback)

Por buffer: lê pedidos (estado, volume alvo, seek pendente via `swap`, loop), atualiza a máquina de estados, gera samples com o `Wsola`, aplica ganho = fade × volume efetivo, clamp [−1, 1] e publica telemetria.

Estados (`PlaybackState`): `Paused` (inicial após `open`) ⇄ `Playing`; `Playing`/`Paused` → `Stopped` (fim definitivo); `Playing` → `Finished` (fim do arquivo sem loop). `Stopped`/`Finished` são terminais.

| Transição | Como evita estalo |
|---|---|
| play / pause / stop | fade linear de 10 ms antes de silenciar / ao começar |
| seek | fade-out 10 ms → `Wsola::seek` → fade-in 10 ms |
| loop | `Wsola` lê a entrada de forma circular; a busca do WSOLA alinha o fim com o começo, sem fade |
| volume / velocidade | rampas de ~200 ms (por sample no volume, por hop na velocidade) |

### Avisos e limites (D-18)

- `set_*` roda na thread de quem chama: valida, limita, incrementa o contador e, se acabou de **entrar** no limite (`AtomicBool` "no limite" passou de false→true), faz `eprintln!`. Sair do limite rearma o aviso.
- Comando com estado terminal: aviso único (latch próprio), sem efeito.
- Erros do stream: callback de erro do cpal incrementa `stream_errors` e faz `eprintln!` (não é o callback de áudio).

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-001..003)*

| Stage | Input (type, units, rate) | Output (type, units, rate) | Component | Spec IDs |
|-------|---------------------------|----------------------------|-----------|----------|
| Pedido | `f32` velocidade / BPM / volume, `f64` seek (s), comandos; qualquer taxa | alvo validado e limitado em atomic | `Player::set_*` | SIG-001..003, SAFE-001/002 |
| Rampa/fade | alvos, lidos por buffer | velocidade/volume efetivos, envelope de fade | `Engine` | TIM-002, AUD-002/003 |
| Stretch | samples + velocidade | samples | `Wsola` | SIG-001 |
| Saída | samples × ganho | dispositivo, clamp [−1,1] | callback | AUD-001 |
| Telemetria | estado interno, `OutputCallbackInfo` | atomics → `Status` | `Engine` / `Player::status` | CTRL-002, FAIL-003 |

**Missing / out-of-range handling**: velocidade fora de [0,25; 4] → limite; volume fora de [0; teto] → limite; seek fora de [0; duração] → limite; NaN/inf → ignorado. Sempre: contador + aviso único por entrada no limite.

### Timing Budget *(TIM-001, TIM-003)*

| Stage | Budget | Measured how | Spec IDs |
|-------|--------|--------------|----------|
| Chamada da API | ≤ 1 ms (na prática µs: só atomics) | `Instant` no exemplo `speed_sweep`, pior caso | TIM-003 |
| Velocidade: até o hop ler + hop tocando | ≤ 46 ms | cálculo (marco 2) | TIM-001 |
| Volume/pause/stop: até o próximo buffer | ≤ 1 buffer (~10–20 ms) + fade 10 ms | cálculo | TIM-001 |
| Dispositivo | ≤ 30 ms (assumido) → **medido** em `latency_ms` | `playback − callback` do cpal, exibido no `control_demo` | TIM-001 |
| **End-to-end (pior: velocidade)** | **≤ 76 ms ≤ 100 ms** | soma + `latency_ms` medido | TIM-001 |

**Pacing/smoothing** *(TIM-002)*: rampa linear de ~200 ms para velocidade (por hop, marco 2) e volume (por sample).

### Failure Handling *(FAIL-001..004)*

| Failure | Detection | Fallback behavior | Recovery | Surfaced to person how | Spec IDs |
|---------|-----------|-------------------|----------|------------------------|----------|
| Sem pedidos | n/a | mantém últimos valores | próximo pedido | n/a | FAIL-001 |
| Pedido fora da faixa | validação em `set_*` | limite | sair do limite rearma aviso | `eprintln` único + contador | FAIL-002 |
| Erro de stream | callback de erro do cpal | continua se o backend continuar | — | `eprintln` + `stream_errors` | FAIL-003 |
| Falha ao abrir | decoder / cpal | `open` devolve `Err` | quem chama decide | `MoodError` com mensagem | FAIL-004 |

### Safety Enforcement *(SAFE-001..003)*

- **Where limits are enforced**: `Player::set_*` (limite do pedido) **e** `Engine` (ganho efetivo ≤ teto e clamp [−1,1]), independentes de quem chama.
- **Limit values**: velocidade 0,25–4,0; volume 0–teto; teto 0–4,0 (padrão 1,0).
- **How verified**: testes do `Engine` com pedidos extremos/NaN; SC-004 (100 pedidos acima do teto → 1 aviso, volume ≤ teto).
- SAFE-003: n/a (D-16).

### Data Handling *(PRIV-001..003)*

- Nenhum dado de pessoa. Telemetria só em atomics na memória do processo; nada é gravado nem enviado.

### Control & Transparency *(CTRL-001..002)*

- **Pause/stop path**: `pause()`/`stop()` escrevem um atomic; o próximo buffer faz fade de 10 ms → silêncio em ≤ ~30 ms.
- **State exposure**: `status()` com alvo vs efetivo, estado, contadores.

### Evaluation Plan *(EVAL-001..003)*

- **Protocol**: 1–2 colegas sem Rust leem `examples/speed_sweep.rs` e escrevem um loop parecido.
- **Instruments**: observação + "o que foi confuso?"; repetir no Python (marco 4).
- **Instrumentation needed in the system**: nenhuma além do `status()`.

### Audio Pipeline *(hri-audio)*

- **Format & device**: rate/canais do arquivo, f32, dispositivo padrão (como no marco 2).
- **Output latency**: medida por callback (`latency_ms`), tamanho do buffer em `buffer_frames`.
- **Real-time constraints**: `Engine` e `Wsola` pré-alocam tudo; callback só usa atomics `Relaxed` (estado/seek com `Acquire/Release` onde há dados dependentes).
- **Level limiting** *(AUD-001)*: ganho efetivo ≤ teto; clamp [−1,1] no fim.
- **Smoothing** *(AUD-002)*: rampa de volume 200 ms.
- **Underrun handling** *(AUD-003)*: fades em transições; erros de stream contados.
- **Sync** *(AUD-004)*: n/a.
- **Mapping** *(AUD-005)*: n/a no core (D-16).
- **Acoustic context** *(AUD-006)*: teto configurável por cenário.
