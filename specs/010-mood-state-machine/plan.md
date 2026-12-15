# Implementation Plan: Máquina de estados de humor

**Branch**: `010-mood-state-machine` | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/010-mood-state-machine/spec.md`

## Summary

A feature é uma máquina de estados de humor em Python puro, `moodulator.mood` (D-16, D-47). O código informa estimativas `(rótulo, confiança)`, e a máquina decide o estado com histerese, confirmação, tempo mínimo e volta ao neutro. A troca é uma transição suave (smoothstep) dos parâmetros do player, combinando a base do estado com os ajustes do código.

Para isso o pacote vira misto no maturin (`moodulator._core` + `__init__.py`), e o binding passa a exportar as constantes de faixa. O core de áudio não muda, e o exemplo e a demo usam teclas para escolher o estado.

## Technical Context

**Language/Version**: Python ≥ 3.10 (máquina); Rust edition 2024 (só as constantes novas e o nome do módulo nativo)

**Primary Dependencies**: nenhuma nova; maturin (build) e PyO3 já usados; biblioteca padrão (`dataclasses`, `enum`, `math`, `time`, `sys`)

**Storage**: N/A (nada persistido)

**Testing**: pytest (relógio e player falsos, sem áudio, mais um teste com player real); `cargo test` inalterado

**Target Platform**: Linux (D-33), WSL para desenvolvimento

**Project Type**: biblioteca (Rust + binding Python) + demo

**Performance Goals**: `observe` + `update` ≤ 1 ms por quadro com 10 estados e 5 rótulos (SC-005)

**Constraints**:
- determinística, com relógio injetável;
- sem thread nem temporizador;
- não pode tocar no callback de áudio (nada muda no core).

**Scale/Scope**:
- ~400 linhas de Python (`mood.py`);
- ~300 linhas de testes;
- mudanças pequenas no binding e na demo.

## Constitution Check

- **I. Wellbeing & Safety** — pass: os valores ficam na faixa do player (verificados na criação e limitados a cada atualização), o volume fica ≤ `max_volume` e as trocas são graduais; os estados da demo são moderados (SAFE-001..003, AUD-001, AUD-006).
- **II. Privacy & Consent** — pass: a máquina só recebe rótulos e números, guarda só as estimativas recentes e não persiste nada; a demo não ganha inferência nova (PRIV-001..003).
- **III. Inferred State Uncertain** — pass: rótulos tratados como estimativas com confiança; a troca exige histerese e confirmação; o status deixa claro que é estimativa (SIG-001, AUD-005).
- **IV. Explicit Signal Contracts** — pass: `contracts/api.md` define as faixas, os inválidos e a ausência de estimativas.
- **V. Timing Is a Requirement** — pass: orçamento abaixo (confirmação de 1 s proposital, `update` ≤ 1 ms, forçar ≤ 1 quadro).
- **VI. Graceful, Legible Failure** — pass: detector parado leva ao neutro de forma gradual; inválidos são ignorados e contados; definição errada falha na criação (FAIL-001..004).
- **VII. Transparency & Control** — pass: `go`/`release`, troca devolvida pelo `update`, `MoodStatus` e linha no HUD (CTRL-001..003).
- **VIII. Evaluate With People** — pass: testes automáticos, mais escuta e uso do Carlos (EVAL-001..003).

Re-check pós-design: o relógio que pula termina a transição de uma vez (R5), o que ajusta o edge case da spec. A suavização de áudio fica com as rampas do player (~200 ms), então AUD-002 continua atendido. Nenhuma violação.

## Project Structure

### Documentation (this feature)

```text
specs/010-mood-state-machine/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/api.md
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
src/player.rs                       # + pub const SPEED_MIN/SPEED_MAX
moodulator-py/
├── Cargo.toml                      # inalterado
├── pyproject.toml                  # module-name = "moodulator._core", python-source = "python"
├── src/lib.rs                      # #[pymodule(name = "_core")], + constantes de faixa
├── python/moodulator/
│   ├── __init__.py                 # reexporta _core (+ __all__), importa mood
│   ├── _core.pyi                   # = moodulator.pyi atual (movido) + constantes
│   ├── py.typed
│   └── mood.py                     # MoodMachine, MoodState, MoodConfig, MoodChange, ChangeReason, MoodStatus
├── examples/mood_demo.py           # roteiro com ruído sobre uma música
└── tests/
    ├── test_api.py                 # + constantes, + submódulo mood
    └── test_mood.py                # relógio/player falsos; 1 teste com player real
demo/
├── control.py                      # MOOD_STATES, MOOD_KEYS
├── hand_speed.py                   # teclas 1/2/3/0, gestos → adjust(), update() por quadro, HUD
└── tests/test_control.py           # estados válidos; neutro + ajustes = valores de hoje
```

**Structure Decision**:
- A máquina fica no pacote Python. O Rust só ganha constantes e o nome do módulo nativo.
- A demo troca as chamadas `set_*` diretas por `adjust()` + `update()`, menos a pausa e o stop.

## Complexity Tracking

Sem violações. A mudança de layout do pacote é o padrão do maturin e não muda `import moodulator`.

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-xxx)*

| Stage | Input | Output | Component | Spec IDs |
|-------|-------|--------|-----------|----------|
| Estimativa | `observe(label, conf)` do detector do usuário | estimativa válida (limitada) ou ignorada e contada | `MoodMachine.observe` | SIG-001 |
| Decisão | estimativas válidas + relógio | estado (histerese, confirmação, mínimo, sem estimativas) | `MoodMachine.update` (R3) | SIG-001 |
| Comando | `go(estado)` / `release()`; teclas 1/2/3/0 na demo | estado forçado, modo manual/automático | `MoodMachine.go/release`, `demo/hand_speed.py` | SIG-002 |
| Ajuste | `adjust(param, v)`; gestos e tecla `c` na demo | ajuste válido ou ignorado | `MoodMachine.adjust` | SIG-003 |
| Transição | base inicial e final, progresso | base atual (smoothstep, log/linear) | `MoodMachine.update` (R5) | SIG-001, SIG-002 |
| Composição | base × ou + ajuste | valor final limitado à faixa | `MoodMachine.update` (R6) | SIG-003, SAFE-001 |
| Envio | valor final | `player.set_*` só se mudou | `MoodMachine.update` (R7) | — |

**Missing / out-of-range handling**:
- Estimativas expiram em 2 s, e sem nenhuma a máquina volta ao neutro.
- Confiança fora da faixa é limitada; NaN, infinito e rótulos desconhecidos são ignorados e contados.
- Ajustes inválidos são ignorados e contados.
- O player limita de novo, de forma independente.

### Timing Budget *(TIM-xxx)*

| Stage | Budget | Measured how | Spec IDs |
|-------|--------|--------------|----------|
| Confirmação de estimativa | 1 s (padrão, proposital) | teste com relógio falso, ±1 quadro | TIM-001, TIM-003 |
| Quadro até `update` | ≤ 33 ms (30 por segundo) | demo `--timing` | TIM-001, TIM-002 |
| `observe` + `update` | ≤ 1 ms | teste de 60 s com 10 estados e 5 rótulos | TIM-004 |
| `set_*` → callback | core ~68 ms (D-27) | inalterado | TIM-001 |
| Transição | 2 s; mínimo no estado 3 s; sem estimativas 2 s | testes com relógio falso | TIM-003 |

Soma até começar a ouvir uma troca por estimativa: 1 s + 33 ms + 1 ms + 68 ms ≈ 1,1 s (a confirmação domina, de propósito). Forçar: 33 + 1 + 68 ≈ 0,1 s. A demo continua com quadro → comando ≤ 100 ms (`update` soma ≤ 1 ms).

### Failure Handling *(FAIL-xxx)*

| Failure | Detection | Fallback | Recovery | Surfaced | Spec IDs |
|---------|-----------|----------|----------|----------|----------|
| Detector parou ou perdeu a pessoa | sem estimativa válida por 2 s | transição para o neutro | próxima estimativa firme | `last_change.reason = NO_ESTIMATES` | FAIL-001 |
| Estimativa ou ajuste inválido, rótulo desconhecido | checagem em `observe`/`adjust` | ignora | próxima chamada válida | aviso único + contadores | FAIL-002 |
| Player parado, terminado ou com dispositivo perdido | — (o player ignora `set_*` com aviso) | a máquina segue sem lançar | quem usa reabre o player | status do player | FAIL-003 |
| Definição inválida | validação no construtor | não cria a máquina | corrigir a definição | `ValueError` com estado e parâmetro | FAIL-004 |

### Safety Enforcement *(SAFE-xxx)*

- **Where limits are enforced**:
  - na máquina, independente do detector: validação das bases na criação e limitação de base + ajuste a cada `update`;
  - de novo no `Player` e no engine, independentes da máquina;
  - o limitador do 009 segura o pico.
- **Limit values**: as faixas exportadas (R2); volume ≤ `max_volume`.
- **Gradualidade** (SAFE-002): toda troca é uma transição de 2 s (smoothstep); volume ≤ `max_volume`.
- **Estabilidade** (SAFE-003): histerese 0,6/0,4, confirmação de 1 s, mínimo de 3 s.
- **How verified**:
  - SC-006: combinações extremas de base + ajuste, com os contadores de clamp do player em 0;
  - SC-003: passo máximo entre atualizações;
  - SC-001: roteiro ruidoso com 0 trocas.

### Data Handling *(PRIV-xxx)*

- **Data flow**: detector do usuário → `observe(rótulo, número)` → decisão → parâmetros de áudio. Nenhuma imagem ou identidade entra na máquina (PRIV-001).
- **Storage & retention**: só a última estimativa de cada rótulo, em memória, válida por 2 s; nada em disco. A documentação orienta sobre consentimento ao guardar rótulos (PRIV-002).
- **Consent & indicators**: a demo segue as regras do 005 (indicador de câmera; nada gravado nem enviado), sem inferência nova (PRIV-003).

### Control & Transparency *(CTRL-xxx)*

- **Pause/stop path** (CTRL-001):
  - `go()`/`release()`;
  - teclas `1/2/3/0` na demo;
  - parar de chamar `update()` congela a máquina (o player mantém os últimos valores);
  - `pause`/`stop` do player continuam valendo.
- **State exposure** (CTRL-002, CTRL-003):
  - `MoodStatus` e o `str()` legível;
  - `update()` e `go()` devolvem a `MoodChange`;
  - linha `mood ...` no HUD.

### Evaluation Plan *(EVAL-xxx)*

- **Protocol**: o Carlos roda o exemplo (`mood_demo.py`) e a demo com as teclas, e ouve as trocas (EVAL-001/002). Colegas entram na primeira versão; amostra de uma pessoa (EVAL-002).
- **Instruments**:
  - SC-001..SC-006 por testes;
  - SC-007 por leitura do exemplo;
  - SC-008 e SC-009 por uso e escuta.

  Critério de aceite: SC-001..SC-009 atendidos (EVAL-003).
- **Instrumentation needed**: `MoodStatus`; trocas impressas no exemplo; `--timing` da demo.

### Audio Pipeline *(hri-audio)*

- **Format & device**: inalterado (o core não muda).
- **Output latency** *(AUD-004)*: core ~68 ms. A troca por estimativa espera a confirmação de 1 s, de propósito; forçar é imediato.
- **Real-time constraints**: nada no callback muda; a máquina roda no laço do usuário (Python), fora do áudio.
- **Level limiting** *(AUD-001)*: volume dos estados ≤ `max_volume`, base × ajuste limitado; o limitador do 009 garante o pico.
- **Smoothing** *(AUD-002)*: smoothstep de 2 s na máquina mais as rampas do player (~200 ms). Mesmo um relógio que pula ou `transition = 0` não clica.
- **Underrun handling** *(AUD-003)*: inalterado. Contra o humor "piscando": histerese, confirmação e mínimo no estado; perder o detector leva ao neutro de forma gradual.
- **Mapping** *(AUD-005, AUD-006)*:
  - estados moderados na demo (velocidade 0,85..1,25, tom +2 semitons, compressão 0,7);
  - estimativas como hipóteses, validadas pela escuta do Carlos.
