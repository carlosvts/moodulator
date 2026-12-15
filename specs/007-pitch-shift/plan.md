# Implementation Plan: Pitch shift

**Branch**: `007-pitch-shift` (sem branch git; trabalho na `main`) | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/007-pitch-shift/spec.md`

## Summary

O WSOLA passa a esticar por `velocidade ÷ tom`, e um reamostrador próprio (sinc janelado, `src/resample.rs`) lê a saída dele `tom` vezes mais rápido, com o corte encolhendo com o tom (anti-aliasing). Tom 1,0 usa um caminho direto (som original, bit a bit, sem atraso), com crossfade de 10 ms na troca. Rampa de 200 ms por amostra. Regra de conflito: a velocidade vence, o tom efetivo é limitado. API `set_pitch(ratio)` em Rust e Python; demo com a pinça polegar–indicador. Decisões em [research.md](research.md).

## Technical Context

**Language/Version**: Rust 2024; Python ≥ 3.10

**Primary Dependencies**: as existentes. **Nenhuma dependência nova** (rubato avaliado e descartado pelo Carlos).

**Storage**: N/A

**Testing**: `cargo test` (tons sintéticos, frequência medida por cruzamentos de zero/Goertzel, espectro por DFT direta); teste `#[ignore]` de CPU; `pytest`.

**Target Platform**: Linux (D-33)

**Project Type**: biblioteca (+ binding + demo)

**Performance Goals**: chamada ≤ 1 ms; tom 1,0 ≤ +5 % de CPU; tom 2,0 ≤ 10 % do tempo real (SC-007 revisto, research)

**Constraints**: callback sem alocação/trava/I/O; sem atraso extra (o reamostrador lê até 33 frames adiantado da fonte, não atrasa a saída — mudança na implementação, ver research).

**Scale/Scope**: 1 módulo interno novo (`resample`), mudança pequena no `stretch` e no `engine`, ~4 itens públicos novos, 2 exemplos, eixo novo na demo.

## Constitution Check

- **I. Wellbeing & Safety** — pass: tom limitado no `Player` e no engine (SAFE-001); o tom não mexe no ganho e o teto de volume/clamp continuam (SAFE-002, AUD-001); rampa + crossfade (SAFE-003); demo com volume 0,8 (AUD-006).
- **II. Privacy & Consent** — pass: lib sem sensores (PRIV-001); demo com as regras do 005 (PRIV-002).
- **III. Inferred State Uncertain** — pass: só a abertura da pinça (controle explícito), com a confiança já mostrada; nada de emoção (SIG-002, AUD-005).
- **IV. Explicit Signal Contracts** — pass: faixa, conflito, NaN e sem mão definidos em `contracts/api.md`/`data-model.md`.
- **V. Timing Is a Requirement** — pass: orçamento abaixo; sem atraso extra; rampa 200 ms.
- **VI. Graceful, Legible Failure** — pass: inválidos limitados/ignorados com aviso; conflito resolvido sem erro, com aviso e status (FAIL-001/002).
- **VII. Transparency & Control** — pass: `Status.pitch_target`/`pitch`/`pitch_clamps`; HUD; `set_pitch(1.0)` volta ao original (CTRL-001/002).
- **VIII. Evaluate With People** — pass: testes + escuta do Carlos; colegas na primeira versão (EVAL-001..003).

Re-check pós-design: SC-007 revisto (research), aceito pelo Carlos; nenhum princípio violado.

## Project Structure

### Documentation (this feature)

```text
specs/007-pitch-shift/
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
├── resample.rs          # NOVO (interno): tabela sinc/Kaiser, Resampler (ring, rampa, direto + crossfade, dreno)
├── stretch.rs           # Wsola: campo pitch + set_pitch; fator = speed / pitch (0,25..4)
├── engine.rs            # Shared: pitch_target, pitch_now, pitch_limit, pitch_conflict; Engine usa Resampler; fim/seek/rewind
├── player.rs            # set_pitch, PlayerOptions.pitch, Status.pitch_*, PITCH_MIN/MAX, aviso de conflito
└── lib.rs               # mod resample
examples/pitch_sweep.rs  # NOVO
moodulator-py/{src/lib.rs, moodulator.pyi, tests/test_pitch.py, examples/pitch_demo.py}
demo/{control.py (pinch_openness, openness_to_pitch, HandPitchController), hand_speed.py (--no-pitch, HUD), tests/test_control.py}
```

**Structure Decision**: módulo interno novo `resample` (Carlos), como `filter`; API pública só no `Player`.

## Complexity Tracking

Sem violações.

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-xxx)*

| Stage | Input | Output | Component | Spec IDs |
|-------|-------|--------|-----------|----------|
| Pedido | `set_pitch(f32)` | alvo limitado (atomic); aviso de conflito | `player.rs` | SIG-001 |
| Conflito + rampa | alvo, velocidade pedida (por buffer) | tom efetivo por amostra (200 ms) | `resample::Resampler` | SIG-001, TIM-002 |
| Esticar | amostras da música, fator `v ÷ tom` | saída do WSOLA | `stretch::Wsola` | SIG-001 |
| Reamostrar | saída do WSOLA | amostras com tom × `tom` | `resample::Resampler` | SIG-001 |
| Demo: pinça | landmarks 0, 4, 8, 9 (~30 Hz) | abertura normalizada 0..1 | `demo/control.py` | SIG-002 |
| Demo: mapeamento | abertura | tom 0,5..2,0 (semitons, zona morta) suavizado | `demo/control.py` | SIG-002 |

**Missing / out-of-range handling**: `Player` limita/ignora (FR-007); engine limita de novo + conflito; demo: sem mão → segura e volta a 1,0.

### Timing Budget *(TIM-xxx)*

| Stage | Budget | Measured how | Spec IDs |
|-------|--------|--------------|----------|
| Chamada `set_pitch` | ≤ 1 ms | pior caso no exemplo (`timed()`) | TIM-001 |
| Até o callback ler | ≤ 1 buffer | coberto pelos ~68 ms do core (D-27) | TIM-001 |
| Atraso do reamostrador | 0 (lê até `H` = 33 frames adiantado da fonte) | teste `pitch_one_is_original`: saída = entrada | TIM-001 |
| Rampa | 200 ms | teste de rampa | TIM-002 |
| Demo: quadro → comando | ≤ 100 ms (pinça no mesmo laço, custo desprezível) | `--timing` | AUD-004 |
| Demo: volta ao neutro | 0,5 s + 2 s | teste em `demo/tests` | TIM-003 |

**Pacing/smoothing**: rampa por amostra no reamostrador; crossfade 10 ms direto ↔ reamostrado; One Euro + 3/s na demo.

### Failure Handling *(FAIL-xxx)*

| Failure | Detection | Fallback | Recovery | Surfaced | Spec IDs |
|---------|-----------|----------|----------|----------|----------|
| Valor fora da faixa / NaN | `check()` no `Player` | limita / ignora | próximo pedido válido | aviso + `pitch_clamps` | FAIL-001 |
| Conflito com a velocidade | `v ÷ tom` fora de 0,25..4 | tom efetivo limitado, com rampa | volta sozinho quando a velocidade permite | aviso único + `pitch ≠ pitch_target` | FAIL-002 |
| Pinça errada na demo | — | tom dentro da faixa, suave | mão some → neutro | HUD | FAIL-003 |

### Safety Enforcement *(SAFE-xxx)*

- **Where limits are enforced**: no engine (independente do `Player` e da demo): clamp do tom, regra de conflito, fator do WSOLA limitado a 0,25..4; ganho DC do sinc normalizado = 1; teto de volume e clamp ±1,0 inalterados.
- **Limit values**: tom 0,5..2,0; fator 0,25..4; núcleo até 33 frames de cada lado.
- **How verified**: testes de alvo absurdo gravado direto em `Shared` (SAFE-001), pico de saída ≤ pico de entrada × volume com qualquer tom (SAFE-002), saltos entre amostras na varredura (SAFE-003).

### Data Handling *(PRIV-xxx)*

- **Data flow**: lib: amostras e números (PRIV-001). Demo: como no 005 (PRIV-002).
- **Storage & retention**: nada persistido.
- **Consent & indicators**: indicador de câmera do 005.

### Control & Transparency *(CTRL-xxx)*

- **Pause/stop path**: `set_pitch(1.0)` (volta em 200 ms), `pause`/`stop` como antes; teclas da demo (CTRL-001).
- **State exposure**: `Status.pitch_target`, `pitch`, `pitch_clamps`; HUD com razão e semitons (CTRL-002).

### Evaluation Plan *(EVAL-xxx)*

- **Protocol**: Carlos ouve `pitch_sweep` (Rust/Python) e usa a demo ao vivo no Fedora (EVAL-001/002); colegas na primeira versão.
- **Instruments**: SC-001..SC-004, SC-006, SC-007 por teste; SC-005 e SC-008 por escuta.
- **Instrumentation needed**: `--timing` e `Status`; nada novo.

### Audio Pipeline *(hri-audio)*

- **Format & device**: inalterado.
- **Output latency**: inalterada (~68 ms do core); o reamostrador não atrasa a saída.
- **Real-time constraints**: `Resampler` e tabela alocados em `Engine::new`; sem alocação/log no callback.
- **Level limiting** *(AUD-001)*: soma dos pesos normalizada (ganho 1); teto e clamp do engine.
- **Smoothing** *(AUD-002)*: rampa por amostra; crossfade de 10 ms; fim/seek com fade do engine e reset do reamostrador com som mudo.
- **Underrun handling** *(AUD-003)*: inalterado; anti-aliasing pelo corte `min(1, 1/tom)·0,97` (SC-004).
- **Mapping** *(AUD-004, AUD-005, AUD-006)*: pinça fechada → 0,5, neutra → 1,0, aberta → 2,0 (semitons, zona morta ±1); mesma latência dos outros eixos; volume da demo 0,8.
