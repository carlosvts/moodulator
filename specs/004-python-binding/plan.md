# Implementation Plan: Binding Python (004-python-binding)

**Branch**: `004-python-binding` | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/004-python-binding/spec.md`

## Summary

Um crate novo, `moodulator-py/`, no mesmo workspace do core (D-35), expõe a API do `Player` ao Python com PyO3 0.30 e abi3 ≥ 3.10 (D-36, D-38). O core não muda. Cada tipo Python embrulha ou copia o tipo do core; os erros viram 5 categorias de exceção sob `MoodulatorError` (D-37). `wait(timeout)` solta o interpretador e espera em fatias de 100 ms para atender Ctrl+C. Build com maturin: `maturin develop` no dia a dia e wheel abi3 local; wheel para glibc antiga e teste com colegas ficam para a primeira versão (research, "Wheel e glibc").

## Technical Context

**Language/Version**: Rust edition 2024 (core e binding); Python ≥ 3.10 (CPython, abi3)

**Primary Dependencies**: core inalterado (cpal 0.18, symphonia 0.6). Binding: `pyo3 0.30` (feature `abi3-py310`). Ferramentas só de desenvolvimento (venv, fora da wheel): `maturin >=1.16,<2`, `pytest`.

**Storage**: N/A

**Testing**: `cargo test` (core, sem Python); `pytest` em `moodulator-py/tests/` contra o módulo instalado por `maturin develop`; testes com dispositivo pulam sem saída de áudio.

**Target Platform**: Linux x86_64 (WSL2/WSLg e Linux nativo); Windows/macOS fora (D-33)

**Project Type**: library (core) + extensão Python (binding) + `examples/`

**Performance Goals**: chamadas de controle do Python ≤ 1 ms (SC-002); Ctrl+C em `wait` ≤ 1 s (alvo de projeto: ~100 ms)

**Constraints**: callback de áudio intocado (sem alocação, lock, I/O); a thread de áudio nunca usa o interpretador; o binding não reimplementa regras do core

**Scale/Scope**: 1 crate novo (~300 linhas Rust), `.pyi`, ~10 testes pytest, 1 exemplo Python, 1 folha de instruções

## Constitution Check

- **I. Wellbeing & Safety** — pass: limites de volume/velocidade só no core e sem atalho no binding (SAFE-001); liberar o player para o som (SAFE-002).
- **II. Privacy & Consent** — pass (n/a): nenhum dado de pessoa; teste com colegas só anota observações de uso (PRIV-003).
- **III. Inferred State Uncertain** — pass (n/a): binding não infere estados (D-16).
- **IV. Explicit Signal Contracts** — pass: contrato Python 1:1 com o Rust (`contracts/python-api.md`); tipos e conversões definidos (SIG-001).
- **V. Timing Is a Requirement** — pass: orçamento abaixo (chamadas ≤ 1 ms; Ctrl+C ≤ ~100 ms ≤ 1 s; `wait` ±50 ms).
- **VI. Graceful, Legible Failure** — pass: exceções tipadas com o motivo; `DeviceLost` e mensagens `MOODULATOR[...]` chegam ao Python.
- **VII. Transparency & Control** — pass: `status()` completo; Ctrl+C e `stop()` sempre funcionam (CTRL-001).
- **VIII. Evaluate With People** — pass: no marco 4, validação técnica pelo Carlos; protocolo com colegas definido (EVAL-001..003) e adiado para a primeira versão por decisão (D-39).

Re-check pós-design: sem mudanças.

## Project Structure

### Documentation (this feature)

```text
specs/004-python-binding/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/python-api.md
└── tasks.md            # /speckit-tasks
```

### Source Code (repository root)

```text
Cargo.toml                 # + [workspace] members = ["moodulator-py"], default-members = ["."]
src/                       # core: sem mudança
examples/                  # exemplos Rust: sem mudança
moodulator-py/             # NOVO
├── Cargo.toml             # crate moodulator-py; [lib] name = "moodulator_py", cdylib; deps: moodulator (path ".."), pyo3
├── pyproject.toml         # build-backend maturin; name = "moodulator"; requires-python >= 3.10; module-name = "moodulator"
├── moodulator.pyi         # stubs escritos à mão a partir de contracts/python-api.md
├── py.typed
├── src/lib.rs             # #[pymodule(name = "moodulator")]: Player, PlayerOptions, Status, PlaybackState, exceções
├── tests/                 # pytest
│   ├── test_errors.py     # exceções sem dispositivo (arquivo, formato, opção)
│   ├── test_api.py        # nomes do contrato vs. módulo e .pyi (SC-006)
│   └── test_player.py     # com dispositivo (pula sem): transporte, status, wait, Ctrl+C
├── examples/control_demo.py
└── README.md              # folha curta para colegas: instalar, tocar, mudar velocidade (FR-016)
.gitignore                 # + .venv/, __pycache__/, *.so
```

**Structure Decision**: core na raiz + `moodulator-py/` (Carlos, 2026-12-15). Um arquivo `src/lib.rs` basta no binding (~300 linhas); dividir só se crescer. `default-members = ["."]` mantém `cargo test` na raiz sem Python.

## Complexity Tracking

Sem violações.

## Design

### Tipos

| Python | Rust no binding | Notas |
|---|---|---|
| `Player` | `#[pyclass(frozen)] struct Player { inner: core::Player }` | `open`/`open_with` como `#[staticmethod]`; sem `#[new]` |
| `PlayerOptions` | `#[pyclass(get_all, set_all)]` com `#[new]` só keyword, padrões do `PlayerOptions::default()` | convertido em `core::PlayerOptions` no `open_with` |
| `Status` | `#[pyclass(frozen, get_all)]`, `From<core::Status>` | `__repr__` |
| `PlaybackState` | `#[pyclass(eq, frozen)] enum` + `is_terminal()` | `From<core::PlaybackState>` |
| exceções | `create_exception!(moodulator, ...)` | `fn to_pyerr(MoodError) -> PyErr` com a tabela do research |

### `wait(timeout)`

```text
wait(timeout=None):
  limite = None | max(timeout, 0) (NaN/inf → ValueError)
  loop:
    fatia = min(100 ms, restante)
    terminou = py.detach(|| inner.wait_timeout(fatia))   # interpretador solto
    if terminou: return True
    if restante == 0: return False
    py.check_signals()?                                  # Ctrl+C → KeyboardInterrupt
```

### Build

- `maturin develop --release -m moodulator-py/Cargo.toml` (venv na raiz, `.venv/`).
- `maturin build --release -m moodulator-py/Cargo.toml` → `target/wheels/moodulator-0.1.0-cp310-abi3-<plataforma>.whl`. Na máquina de build a tag é a da glibc local; manylinux fica para depois.

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-001, SIG-002)*

| Stage | Input (type, units, rate) | Output (type, units, rate) | Component | Spec IDs |
|-------|---------------------------|----------------------------|-----------|----------|
| Chamada Python | `float`/`int`/`bool`, até ~30 Hz (loop de visão) | tipos Rust (`f32`, `f64`, `bool`) ou `TypeError` | conversão do PyO3 | SIG-001 |
| Controle | valor Rust | atomics do core (limites + aviso) | `core::Player` | SIG-001 |
| Retrato | atomics do core | `Status` Python (cópia) | binding | SIG-001 |
| Dispositivo | pedidos de áudio | `DeviceLost` (003) | core | SIG-002 |

**Missing / out-of-range handling**: tipo errado → `TypeError` (PyO3); fora da faixa → core limita e avisa; comando após terminal → core ignora e avisa; `wait` com `NaN`/`inf` → `ValueError`.

### Timing Budget *(TIM-001..003)*

| Stage | Budget | Measured how | Spec IDs |
|-------|--------|--------------|----------|
| Conversão de argumentos + chamada | ≤ 50 µs | `time.perf_counter_ns` no `control_demo.py`, pior caso | TIM-003 |
| Chamada do core | ≤ 111 µs medido (D-27) | idem | TIM-003 |
| **Chamada de controle do Python** | **≤ 1 ms** | pior caso em 30 s a 30 Hz | TIM-003, SC-002 |
| Pedido → audível | ~68 ms (core, D-27) + ≤ 1 ms | inalterado | TIM-001 |
| Fatia do `wait` | 100 ms | constante | TIM-003 |
| **Ctrl+C → `KeyboardInterrupt`** | **≤ 100 ms + check ≤ 1 s** | `pytest` com `signal`/`os.kill` 10× | TIM-003, SC-003 |
| `wait(1.0)` | 1 s ±50 ms | `pytest` com `perf_counter` | TIM-003, SC-003 |

**Pacing/smoothing** *(TIM-002)*: rampas do core (~200 ms), sem mudança.

### Failure Handling *(FAIL-001..003)*

| Failure | Detection | Fallback behavior | Recovery | Surfaced to person how | Spec IDs |
|---------|-----------|-------------------|----------|------------------------|----------|
| Arquivo não abre / não é áudio | `MoodError` no `open` | nenhum player criado | script corrige o caminho | `FileError`/`FormatError` com motivo | FAIL-002, FAIL-003 |
| Opção inválida | `InvalidOption` | idem | script corrige | `InvalidOptionError` | FAIL-002 |
| Sem saída de áudio | `MoodError` de dispositivo | idem | script tenta de novo | `DeviceError` | FAIL-002 |
| Dispositivo perdido tocando | core (003) | `DeviceLost`, `wait` volta `True` | script abre de novo | `status().state`, `MOODULATOR[ERR]` | FAIL-001 |
| Tipo errado | PyO3 | nada chega ao core | script corrige | `TypeError` | FAIL-002 |
| Pânico no Rust | PyO3 converte em `PanicException` | interpretador não cai | — | exceção | FAIL-002 |

### Safety Enforcement *(SAFE-001..003)*

- **Where limits are enforced**: só no core (`Player::set_*` + `Engine`); o binding só repassa. Nenhum acesso aos atomics fora do `core::Player`.
- **Limit values**: os do core (velocidade 0,25–4,0; volume ≤ `max_volume` ≤ 4,0; rampas ~200 ms).
- **How verified**: `pytest` envia `set_volume(100)`, `set_speed(1e9)`, `NaN` e confere `status()` dentro das faixas (SAFE-001); script que sai tocando → processo termina e som para (SAFE-002). SAFE-003: n/a.

### Data Handling *(PRIV-001..003)*

- **Data flow**: caminho do arquivo (do script) → core; nada sai do processo.
- **Storage & retention**: nada persistido; mensagens só no stderr local.
- **Consent & indicators**: n/a neste marco (sem sensoriamento). No teste com colegas, só anotações de uso, sem dados pessoais.

### Control & Transparency *(CTRL-001..002)*

- **Pause/stop path**: `pause()`/`stop()` com fade de 10 ms (core); Ctrl+C durante `wait` em ≤ ~100 ms; sair do script → `Drop` para o som.
- **State exposure**: `status()` com todos os campos; `PlaybackState` comparável; `repr` legível; `help()` com docstrings.

### Evaluation Plan *(EVAL-001..003)*

- **Protocol**: 2–4 colegas do grupo, sessão única de ~30–60 min; recebem a lib e `moodulator-py/README.md`; tarefa: tocar uma música e mudar velocidade/volume com o próprio script. **Adiado para a primeira versão** (D-39), junto com a wheel para glibc antiga.
- **Instruments**: observação + "o que foi confuso?"; tempo até o primeiro som. Amostra pequena e por conveniência (só acha atritos).
- **Instrumentation needed in the system**: nenhuma.
- **Agora**: validação técnica pelo Carlos (quickstart).

### Audio Pipeline *(hri-audio)*

- **Format & device**: inalterado (core).
- **Output latency**: inalterada (~68 ms com alto-falante; ~200 ms com Bluetooth; WSLg pior, D-27 e T019 do 003).
- **Real-time constraints**: o binding não toca no callback; a thread de áudio não usa o interpretador.
- **Level limiting** *(AUD-001)*: teto do core, sem atalho pelo Python.
- **Smoothing** *(AUD-002)*: rampas do core.
- **Underrun handling** *(AUD-003)*: core (003); liberar o player para o som com fade.
- **Sync** *(AUD-004)*: n/a (marco 5).
- **Mapping** *(AUD-005)*: n/a (D-16; fica no script Python de quem usa).
- **Acoustic context** *(AUD-006)*: inalterado.

## Assumptions

- O teste com colegas (US6, SC-007) e a parte "sem Rust / duas versões de Python" do SC-005 ficam para a primeira versão, junto com a wheel para glibc antiga (Carlos, 2026-12-15, D-39). O marco 4 fecha com a validação técnica do quickstart.
