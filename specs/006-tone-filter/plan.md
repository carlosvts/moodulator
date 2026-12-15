# Implementation Plan: Filtro de timbre

**Branch**: `006-tone-filter` (sem branch git; trabalho na `main`, como nos marcos anteriores) | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/006-tone-filter/spec.md`

## Summary

Um eixo `tone` (-1..+1) e uma ressonância (Q 0,707..4) controlam, em tempo real, dois filtros SVF TPT em série (passa-baixa + passa-alta) por canal, aplicados depois do WSOLA e antes do volume, no callback. Rampa de 200 ms nos parâmetros, coeficientes recalculados a cada 32 frames, mistura seca/filtrada perto de 0 (timbre 0 = som original exato) e compensação de ganho pelo pico do Q (o nível nunca passa do teto). API `set_tone`/`set_resonance` + campos em `PlayerOptions`/`Status`, espelhada no Python. A demo da mão ganha o eixo horizontal → timbre (`--no-tone` desliga). Decisões em [research.md](research.md).

## Technical Context

**Language/Version**: Rust 2024 (core e binding); Python ≥ 3.10 (binding, demo)

**Primary Dependencies**: as existentes (cpal, symphonia, PyO3 0.30, maturin, mediapipe na demo). **Nenhuma dependência nova**: o SVF é escrito à mão (`src/filter.rs`).

**Storage**: N/A

**Testing**: `cargo test` (unitários do filtro e do engine, com áudio sintético: tons senoidais); teste `#[ignore]` de CPU em `--release`; `pytest` (binding e `demo/control.py`).

**Target Platform**: Linux (D-33)

**Project Type**: biblioteca (+ binding Python + demo)

**Performance Goals**: chamada ≤ 1 ms (SC-005); filtro ≤ +10 % no tempo do callback (SC-006)

**Constraints**: callback sem alocação, trava ou I/O (FR-013): estados em arrays fixos (`MAX_CH = 8`); `tan()` só a cada 32 frames.

**Scale/Scope**: 1 módulo novo interno (`filter`), ~6 itens públicos novos, 2 exemplos, extensão da demo.

## Constitution Check

- **I. Wellbeing & Safety** — pass: compensação de ganho pelo pico do Q + clamp ±1,0 existente; tone/Q limitados no `Player` e de novo no engine (SAFE-001..003, AUD-001); demo com Q moderado (1,0) e volume 0,8 (AUD-006).
- **II. Privacy & Consent** — pass: a lib não sensoria; a demo mantém as regras do 005 (PRIV-001/002).
- **III. Inferred State Uncertain** — pass: nenhum estado inferido novo; a demo usa só a posição da mão (controle explícito), com a confiança já mostrada (SIG-002, AUD-005).
- **IV. Explicit Signal Contracts** — pass: faixas, rampa, NaN e comportamento sem mão definidos em `contracts/api.md` e `data-model.md`.
- **V. Timing Is a Requirement** — pass: orçamento abaixo dentro do TIM-001 e do ≤ 100 ms do 005; rampa de 200 ms (TIM-002).
- **VI. Graceful, Legible Failure** — pass: valores inválidos limitados/ignorados com aviso; estado do filtro não finito → reinício silencioso (FAIL-002).
- **VII. Transparency & Control** — pass: `Status` com tone/ressonância/clamps; HUD mostra o timbre; `set_tone(0)` volta ao original (CTRL-001/002).
- **VIII. Evaluate With People** — pass: testes automáticos + escuta do Carlos; colegas na primeira versão (EVAL-001..003).

Re-check pós-design: sem mudanças.

## Project Structure

### Documentation (this feature)

```text
specs/006-tone-filter/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/api.md
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── filter.rs            # NOVO (pub(crate)): Svf (TPT), ToneFilter (2 SVF/canal, rampas, mistura, compensação)
├── engine.rs            # Shared: tone_target, resonance_target, tone_now, limites; Engine chama ToneFilter; reset no seek
├── player.rs            # set_tone, set_resonance, PlayerOptions{tone,resonance}, Status{...}, constantes, validate
└── lib.rs               # mod filter (privado)
examples/tone_sweep.rs   # NOVO
moodulator-py/
├── src/lib.rs           # set_tone, set_resonance, campos em PlayerOptions/Status
├── moodulator.pyi       # stubs
├── examples/tone_demo.py  # NOVO
└── tests/test_tone.py   # NOVO
demo/
├── control.py           # eixo genérico (SmoothedAxis) + HandToneController; HandSpeedController reaproveita
├── hand_speed.py        # x espelhado → tone; --no-tone; HUD
└── tests/test_control.py  # testes do eixo de timbre
```

**Structure Decision**: o filtro é interno (`pub(crate) mod filter`), como `stretch`; a API pública fica toda no `Player` (estilo `moodulator::player::...`). Sem módulo público novo.

## Complexity Tracking

Sem violações.

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-xxx)*

| Stage | Input | Output | Component | Spec IDs |
|-------|-------|--------|-----------|----------|
| Pedido | `set_tone(f32)`, `set_resonance(f32)` do código | alvo limitado em atomics | `player.rs` | SIG-001 |
| Rampa | alvos (por buffer) | tone/Q atuais (por frame, 200 ms) | `filter::ToneFilter` | SIG-001, TIM-002 |
| Filtro | amostras do WSOLA (fs, N canais) | amostras filtradas, mesmo formato | `filter::ToneFilter` | SIG-001 |
| Demo: captura/detecção | quadros 640×480 ~30 Hz | palma (x, y) + confiança | `demo/hand_speed.py` (005) | SIG-002 |
| Demo: mapeamento | x espelhado 0..1 | tone -1..+1 suavizado (One Euro, 3/s) | `demo/control.py` | SIG-002 |

**Missing / out-of-range handling**: `Player` limita/ignora NaN com aviso (FR-007); engine limita de novo; demo: sem mão → segura 0,5 s e volta a 0 em 2 s.

### Timing Budget *(TIM-xxx)*

| Stage | Budget | Measured how | Spec IDs |
|-------|--------|--------------|----------|
| Chamada `set_tone`/`set_resonance` | ≤ 1 ms | pior caso no exemplo (`timed()`), como no 002/004 | TIM-001 |
| Até o callback ler | ≤ 1 buffer (~10–20 ms) | já coberto pelo ~68 ms do core (D-27) | TIM-001 |
| Rampa | 200 ms (intencional) | teste de rampa no engine | TIM-002 |
| Demo: quadro → comando | ≤ 100 ms (como 005; tone no mesmo laço, custo desprezível) | `--timing` | AUD-004 |
| Demo: volta ao neutro | 0,5 s + 2 s | teste em `demo/tests` | TIM-003 |

**Pacing/smoothing**: rampa linear na lib; One Euro + limite de 3 alturas/s (agora também "posições/s") na demo.

### Failure Handling *(FAIL-xxx)*

| Failure | Detection | Fallback | Recovery | Surfaced | Spec IDs |
|---------|-----------|----------|----------|----------|----------|
| Valor fora da faixa / NaN | `check()` no `Player` | limita / ignora | próximo pedido válido | aviso único + `*_clamps` | FAIL-001 |
| Estado do filtro não finito | checagem a cada 32 frames | zera o estado do SVF | imediato | contador interno (testes) | FAIL-002, AUD-003 |
| Detecção errada na demo | — | timbre dentro da faixa, suave | mão some → neutro | HUD | FAIL-003 |

### Safety Enforcement *(SAFE-xxx)*

- **Where limits are enforced**: no engine (independente de quem chama e da demo): clamp de tone/Q, compensação `1/pico(Q)` e clamp ±1,0 por amostra; de novo no `Player` e na demo.
- **Limit values**: tone -1..+1; Q 0,707..4,0; corte ≤ 0,45·fs; volume ≤ `max_volume` (inalterado).
- **How verified**: teste de varredura de tons 20 Hz–20 kHz × tones × Qs: pico de saída ≤ pico de entrada (SC-003); teste de valores extremos/NaN (SAFE-002); teste de rampa sem saltos (SAFE-003).

### Data Handling *(PRIV-xxx)*

- **Data flow**: lib: só amostras de áudio e números de controle (PRIV-001). Demo: igual ao 005 (PRIV-002).
- **Storage & retention**: nada persistido.
- **Consent & indicators**: indicador de câmera do 005 mantido.

### Control & Transparency *(CTRL-xxx)*

- **Pause/stop path**: `set_tone(0)` (volta ao original em 200 ms), `pause`/`stop` (fade de 10 ms); na demo, espaço/q/Esc como antes (CTRL-001).
- **State exposure**: `Status.tone_target`, `tone`, `resonance`, `tone_clamps`, `resonance_clamps`; HUD mostra tone (CTRL-002).

### Evaluation Plan *(EVAL-xxx)*

- **Protocol**: Carlos ouve `tone_sweep` (Rust e Python) e usa a demo ao vivo no Fedora (EVAL-001/002); colegas na primeira versão (D-39).
- **Instruments**: SC-001..SC-003, SC-005, SC-006 por teste; SC-004 e SC-007 por escuta.
- **Instrumentation needed**: o `--timing` da demo e o `Status`; nada novo.

### Audio Pipeline *(hri-audio)*

- **Format & device**: inalterado (f32 interleaved, taxa do arquivo, cpal).
- **Output latency**: inalterado (~68 ms, D-27); o SVF não adiciona atraso de bloco.
- **Real-time constraints**: `ToneFilter` pré-alocado em `Engine::new` (arrays fixos); sem `Vec`, trava ou log no callback.
- **Level limiting** *(AUD-001)*: compensação pelo pico do Q + clamp de volume e ±1,0 existentes.
- **Smoothing** *(AUD-002)*: rampa de 200 ms; mistura seca/filtrada em |tone| < 0,05; reset do estado só com o som mudo (seek); pausa mantém o estado (retoma com fade-in).
- **Underrun handling** *(AUD-003)*: inalterado; filtro estável + reset em estado inválido.
- **Mapping** *(AUD-005, AUD-004, AUD-006)*: tone → corte log (LP 20 kHz→200 Hz; HP 20 Hz→2 kHz); Q efetivo cresce com |tone| até 0,25; demo: x espelhado esquerda→-1, direita→+1, Q 1,0, volume 0,8; mesma latência da velocidade.
