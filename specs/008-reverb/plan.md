# Implementation Plan: Reverb

**Branch**: `008-reverb` (sem branch git; trabalho na `main`) | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/008-reverb/spec.md`

## Summary

Reverb algorítmico por FDN de 8 linhas com matriz Householder (Carlos), escrito à mão em `src/reverb.rs`, entre o filtro de timbre e o volume. Um botão `r` 0..1 move juntos a duração da cauda (RT60 de 0,3 a 3,5 s) e a mistura, com nível compensado e rampa de 200 ms. Reverb 0 desliga o processamento (som idêntico, custo zero). Pausa congela a cauda, seek/rewind a apagam, loop a deixa passar, e no fim a cauda soa até sumir antes de `Finished` (Carlos). API `set_reverb(amount)` em Rust e Python; na demo, a altura da segunda mão controla o reverb. Decisões em [research.md](research.md).

## Technical Context

**Language/Version**: Rust 2024; Python ≥ 3.10

**Primary Dependencies**: as existentes. **Nenhuma dependência nova**.

**Storage**: N/A

**Testing**: `cargo test` (impulso → RT60 medido por integração de Schroeder; RMS com ruído; pico com sinal no topo; estabilidade com 60 s); teste `#[ignore]` de CPU; `pytest`.

**Target Platform**: Linux (D-33)

**Project Type**: biblioteca (+ binding + demo)

**Performance Goals**: chamada ≤ 1 ms; reverb 0 ≤ +5 % de CPU (bypass); reverb 1 ≤ 10 % do tempo real no callback inteiro.

**Constraints**: callback sem alocação/trava/I/O; sem latência extra no som seco.

**Scale/Scope**: 1 módulo interno novo (`reverb`), mudança pequena no `engine` (cadeia, reset, dreno no fim), ~4 itens públicos novos, 2 exemplos, segunda mão na demo.

## Constitution Check

- **I. Wellbeing & Safety** — pass: reverb limitado na lib e no engine (SAFE-001); nível compensado e pico ≤ teto (SAFE-002, AUD-001); rampa e cauda sem cortes (SAFE-003); demo no volume 0,8 (AUD-006).
- **II. Privacy & Consent** — pass: lib sem sensores (PRIV-001); demo com as regras do 005, mesmo com duas mãos (PRIV-002).
- **III. Inferred State Uncertain** — pass: só a altura de uma mão (controle explícito) e papéis por posição; nada de emoção (SIG-002, AUD-005).
- **IV. Explicit Signal Contracts** — pass: faixa, NaN, sem segunda mão e troca de mãos definidos em `contracts/api.md`/`data-model.md`.
- **V. Timing Is a Requirement** — pass: orçamento abaixo; sem latência extra; custo de detectar 2 mãos medido.
- **VI. Graceful, Legible Failure** — pass: inválidos limitados/ignorados com aviso; estado não finito zerado (FAIL-001/002).
- **VII. Transparency & Control** — pass: `Status.reverb_target/reverb/reverb_clamps`; HUD; `set_reverb(0)` e `stop` (CTRL-001/002).
- **VIII. Evaluate With People** — pass: testes + escuta do Carlos; colegas na primeira versão (EVAL-001..003).

Re-check pós-design: o clamp da soma seco+molhado é uma proteção dura até o limitador do 009 (dívida registrada no research); não viola princípio.

## Project Structure

### Documentation (this feature)

```text
specs/008-reverb/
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
├── reverb.rs            # NOVO (interno): FDN 8 linhas, Householder, abafamento, rampa, bypass, reset
├── engine.rs            # Shared: reverb_target, reverb_now, reverb_limit; Engine: reverb na cadeia, reset em seek/rewind, dreno no fim
├── player.rs            # set_reverb, PlayerOptions.reverb, Status.reverb_*, REVERB_MIN/MAX
└── lib.rs               # mod reverb
examples/reverb_sweep.rs # NOVO
moodulator-py/{src/lib.rs, moodulator.pyi, tests/test_reverb.py, examples/reverb_demo.py}
demo/{control.py (HandRoles, height_to_reverb), hand_speed.py (num_hands=2, --no-reverb, HUD), tests/test_control.py}
```

**Structure Decision**: módulo interno novo `reverb`, como `filter` e `resample`; API pública só no `Player`.

## Complexity Tracking

Sem violações.

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-xxx)*

| Stage | Input | Output | Component | Spec IDs |
|-------|-------|--------|-----------|----------|
| Pedido | `set_reverb(f32)` | alvo limitado (atomic) | `player.rs` | SIG-001 |
| Rampa + coeficientes | alvo (por buffer) | `r` atual, RT60, ganhos (por bloco de 32) | `reverb::Reverb` | SIG-001, TIM-002 |
| Processar | frame depois do timbre | seco + molhado, clamp ±1 | `reverb::Reverb` | SIG-001, SAFE-002 |
| Demo: mãos | landmarks de até 2 mãos (~30 Hz) | papéis principal/segunda | `demo/control.py::HandRoles` | SIG-002 |
| Demo: mapeamento | altura da segunda mão | reverb 0..1 suavizado | `demo/control.py` | SIG-002 |

**Missing / out-of-range handling**: `Player` limita/ignora (FR-007); engine limita de novo; demo: sem segunda mão → segura e volta a 0.

### Timing Budget *(TIM-xxx)*

| Stage | Budget | Measured how | Spec IDs |
|-------|--------|--------------|----------|
| Chamada `set_reverb` | ≤ 1 ms | pior caso no exemplo (`timed()`) | TIM-001 |
| Até o callback ler | ≤ 1 buffer | coberto pelos ~68 ms do core (D-27) | TIM-001 |
| Latência do reverb | 0 no seco (pré-atraso de 10 ms só no molhado) | teste de bypass/SC-001 | TIM-001 |
| Rampa | 200 ms | teste de rampa | TIM-002 |
| Demo: quadro → comando com 2 mãos | ≤ 100 ms (esperado +3 a +6 ms na detecção) | `--timing` | TIM-003, AUD-004 |
| Demo: volta a 0 sem segunda mão | 0,5 s + 2 s | teste em `demo/tests` | TIM-003 |

**Pacing/smoothing**: rampa por bloco (ganhos) + interpolação por amostra (mistura); One Euro + 3/s na demo.

### Failure Handling *(FAIL-xxx)*

| Failure | Detection | Fallback | Recovery | Surfaced | Spec IDs |
|---------|-----------|----------|----------|----------|----------|
| Valor fora da faixa / NaN | `check()` no `Player` | limita / ignora | próximo pedido válido | aviso + `reverb_clamps` | FAIL-001 |
| Estado interno não finito | checagem por bloco | zera linhas, bloco seco | segue processando | contador interno `resets` (testes) | FAIL-002 |
| Mão trocada / falsa na demo | papéis por posição | eixos limitados e suaves | sem segunda mão → reverb 0 | HUD (1/2) | FAIL-003 |

### Safety Enforcement *(SAFE-xxx)*

- **Where limits are enforced**: no engine, independente do `Player` e da demo: clamp de `r` a 0..1; `g_i < 1` sempre (RT60 limitado a 3,5 s); clamp de seco+molhado a ±1 antes do volume; teto de volume e clamp final inalterados.
- **Limit values**: `r` 0..1; RT60 0,3..3,5 s; dreno do fim ≤ 1,5·RT60.
- **How verified**: alvo absurdo gravado direto em `Shared` (SAFE-001); pico com sinal no topo e r = 1 (SAFE-002, SC-003); saltos entre amostras na varredura (SAFE-003); 60 s de ruído com r = 1 (SC-005).

### Data Handling *(PRIV-xxx)*

- **Data flow**: lib: amostras e números (PRIV-001). Demo: como no 005, agora com até 2 mãos (PRIV-002).
- **Storage & retention**: nada persistido.
- **Consent & indicators**: indicador de câmera do 005.

### Control & Transparency *(CTRL-xxx)*

- **Pause/stop path**: `set_reverb(0)` (cauda some naturalmente); `stop` corta tudo com o fade de parada; teclas da demo (CTRL-001).
- **State exposure**: `Status.reverb_target`, `reverb`, `reverb_clamps`; HUD com papéis das mãos e valor (CTRL-002).

### Evaluation Plan *(EVAL-xxx)*

- **Protocol**: Carlos ouve `reverb_sweep` (Rust/Python) e usa a demo ao vivo no Fedora (EVAL-001/002); colegas na primeira versão.
- **Instruments**: SC-001..SC-003, SC-005..SC-007 por teste; SC-004 e SC-008 por escuta.
- **Instrumentation needed**: `--timing` e `Status`; nada novo.

### Audio Pipeline *(hri-audio)*

- **Format & device**: inalterado.
- **Output latency**: inalterada (~68 ms do core); o seco não tem atraso.
- **Real-time constraints**: `Reverb` e linhas alocados em `Engine::new`; `pow`/`exp` só a cada 32 frames; sem alocação/log no callback.
- **Level limiting** *(AUD-001)*: molhado normalizado por energia; clamp da soma a ±1; teto e clamp do engine.
- **Smoothing** *(AUD-002)*: rampa de 200 ms; ganhos por bloco sem mudar tamanho de atraso; pausa/seek com o fade do engine; fim com dreno da cauda.
- **Underrun handling** *(AUD-003)*: inalterado; estabilidade por matriz ortogonal e `g < 1` (FR-006).
- **Mapping** *(AUD-004, AUD-005, AUD-006)*: segunda mão embaixo → 0, em cima → 1 (mesma margem de 15 % da altura); mesma latência dos outros eixos; volume da demo 0,8.
