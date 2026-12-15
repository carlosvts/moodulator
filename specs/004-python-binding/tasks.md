# Tasks: Binding Python (004-python-binding)

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/python-api.md](contracts/python-api.md), [quickstart.md](quickstart.md)

**Tests**: incluídos (pytest escolhido no plano, D-39; SCs pedem medições). Testes com dispositivo pulam se abrir der `DeviceError`.

**Convenção**: "binding" = `moodulator-py/src/lib.rs`. O core (`src/`) **não muda**; se alguma tarefa exigir mudar o core, parar e perguntar ao Carlos.

## Phase 1: Setup

- [X] T001 No `Cargo.toml` da raiz, adicionar `[workspace] members = ["moodulator-py"]` e `default-members = ["."]` sem mexer no `[package]`; confirmar que `cargo test` na raiz continua rodando só o core (FR-014)
- [X] T002 Criar `moodulator-py/Cargo.toml`: `name = "moodulator-py"`, `edition = "2024"`, `publish = false`; `[lib] name = "moodulator_py"`, `crate-type = ["cdylib"]`; deps `moodulator = { path = ".." }` e `pyo3 = { version = "0.30", features = ["abi3-py310"] }` (research: nome do módulo, abi3)
- [X] T003 [P] Criar `moodulator-py/pyproject.toml`: `[build-system] requires = ["maturin>=1.16,<2"]`, `build-backend = "maturin"`; `[project] name = "moodulator"`, `requires-python = ">=3.10"`, `dynamic = ["version"]`; `[tool.maturin] module-name = "moodulator"`
- [X] T004 [P] Em `.gitignore`, adicionar `.venv/`, `__pycache__/`, `.pytest_cache/`, `*.so`
- [X] T005 Ambiente de dev (fora do repo): `python3 -m venv .venv`, `pip install "maturin>=1.16,<2" pytest`; registrar no quickstart se algo diferir

## Phase 2: Foundational

- [X] T006 Binding: `#[pymodule(name = "moodulator")] fn moodulator_py(...)` registrando todos os tipos; `create_exception!` para `MoodulatorError(Exception)` e as 5 subclasses; `fn to_pyerr(e: MoodError) -> PyErr` com a tabela do research ("Exceções") e mensagem = `e.to_string()` [HRI:FAIL-003]
- [X] T007 [P] [HRI:SIG-002] [HRI:FAIL-001] Binding: `#[pyclass(eq, frozen)] enum PlaybackState { Playing, Paused, Stopped, Finished, DeviceLost }` + `From<core PlaybackState>` + `fn is_terminal(&self) -> bool` delegando ao core + `__repr__` (`PlaybackState.Playing`) [HRI:CTRL-002]
- [X] T008 Binding: `#[pyclass(get_all, set_all)] PlayerOptions` com `#[new]` só keyword (`#[pyo3(signature = (*, max_volume=..., bpm=None, looping=false, rewind_on_end=false))]`), padrões lidos de `core::PlayerOptions::default()` (não duplicar valores), `__repr__` e conversão para `core::PlayerOptions`
- [X] T009 Binding: `#[pyclass(frozen)] struct Player { inner: core::Player }` com `#[staticmethod] open(path)` e `open_with(path, options)`, erros via `to_pyerr`; sem `#[new]`; docstrings `///` [HRI:SIG-001]
- [X] T010 [HRI:CTRL-001] [HRI:SAFE-002] [HRI:AUD-003] Binding: `stop()` delega ao core; liberar o objeto Python roda o `Drop` do core (som para com fade, thread de áudio encerrada); nenhuma chamada do binding toca em atomics ou no `Engine` diretamente
- [X] T011 [HRI:SAFE-001] [HRI:AUD-001] [HRI:AUD-002] Confirmar por leitura que limites, teto de volume e clamps só existem no core (`src/player.rs`, `src/engine.rs`) e que o binding só repassa valores (nenhum `clamp`/`min`/`max` no binding)
- [X] T012 [HRI:TIM-003] Criar `moodulator-py/examples/control_demo.py` com o helper `timed(fn, *args)` que mede cada chamada com `time.perf_counter_ns()` e guarda o pior caso; imprime `worst API call` no fim
- [X] T013 `maturin develop --release -m moodulator-py/Cargo.toml`; `python -c "import moodulator"` funciona; se o build pedir a feature `extension-module`, adicioná-la e registrar no research (FR-001, FR-013)

**Checkpoint**: `import moodulator`, `moodulator.Player.open(...)` abre, liberar o objeto para o som.

## Phase 3: US1 — tocar e controlar pelo Python (P1) 🎯 MVP

**Independent Test**: script curto toca 3 s, `set_speed(1.5)`, volume, pausa, retoma, `seek(30)`, `stop`; cada comando audível e o script nunca preso.

- [X] T014 [US1] [HRI:SIG-001] [HRI:TIM-001] [HRI:TIM-002] Binding: `play`, `pause`, `set_speed(f32)`, `set_volume(f32)`, `set_looping(bool)`, `seek(f64)` delegando ao core, com docstrings iguais às do Rust
- [X] T015 [US1] Binding: `set_bpm(f32)` delegando ao core; `Err(BpmUnknown)` → `BpmUnknownError` (a música continua)
- [X] T016 [US1] [HRI:TIM-003] `moodulator-py/examples/control_demo.py`: mesmo roteiro de `examples/control_demo.rs` (play, pause, 100× `set_volume(2.0)`, rampa, seek, `set_bpm`, loop perto do fim, `seek(99999)`, `wait(1.0)`, stop, segundo player com `rewind_on_end`), todas as chamadas via `timed`; imprimir o retrato 2×/s
- [X] T017 [P] [US1] `moodulator-py/tests/conftest.py`: fixture `player` que abre `musics/i-wish-you-love.mp3` com `max_volume=0.8` e dá `pytest.skip` em `DeviceError`; caminhos relativos à raiz do repo
- [X] T018 [US1] `moodulator-py/tests/test_player.py`: transporte (estado após `open` = `Paused` em 0 s, `play` → `Playing`, `pause` → `Paused`, `stop` → `Stopped`); inteiros aceitos em `set_speed(1)`/`seek(30)`; tipo errado (`set_speed("x")`) → `TypeError`

## Phase 4: US2 — retrato no Python (P1)

**Independent Test**: tocar, ler `status()` várias vezes, comparar `state` com `PlaybackState.*`.

- [X] T019 [US2] [HRI:CTRL-002] Binding: `#[pyclass(frozen, get_all)] Status` com os 15 campos do core (`state, position, duration, speed_target, speed, volume_target, volume, max_volume, bpm, stream_errors, buffer_frames, latency_ms, speed_clamps, volume_clamps, seek_clamps`), `From<core::Status>`, `__repr__`; `Player.status()`
- [X] T020 [US2] `moodulator-py/tests/test_player.py`: `status()` tem os 15 campos com os tipos do contrato; `state == PlaybackState.Playing` após `play`; `is_terminal()` falso em `Playing`/`Paused`, verdadeiro em `Stopped`

## Phase 5: US3 — esperar sem prender o programa (P1)

**Independent Test**: `wait(1.0)` tocando → `False` em ~1 s; Ctrl+C em `wait()` → `KeyboardInterrupt` em ≤ 1 s; outra thread anda durante a espera.

- [X] T021 [US3] [HRI:TIM-003] [HRI:CTRL-001] [HRI:FAIL-002] Binding: `wait(timeout: Option<f64> = None) -> bool` conforme `plan.md` ("`wait(timeout)`"): `NaN`/`inf` → `ValueError`; `<= 0` → só consulta; fatias de até 100 ms com `py.detach(|| inner.wait_timeout(fatia))`; `py.check_signals()?` entre fatias
- [X] T022 [US3] `moodulator-py/tests/test_wait.py`: `wait(1.0)` tocando → `False` em 1 s ±50 ms; após `stop` → `True` em ≤ 50 ms; `wait(0)` e `wait(-1)` só consultam; `wait(float("nan"))` → `ValueError`
- [X] T023 [US3] `moodulator-py/tests/test_wait.py`: thread que manda `SIGINT` ao próprio processo (`signal.raise_signal`/`os.kill`) 300 ms depois; `wait()` sem limite levanta `KeyboardInterrupt` em ≤ 1 s; repetir 10× (SC-003); durante a espera, uma segunda thread Python incrementa um contador (deve andar)

## Phase 6: US4 — erros com tipos próprios (P2)

**Independent Test**: provocar cada erro sem dispositivo e conferir tipo e base.

- [X] T024 [P] [US4] `moodulator-py/tests/test_errors.py` (sem dispositivo): caminho inexistente → `FileError`; arquivo que não é áudio (`Cargo.toml`) → `FormatError`; `PlayerOptions(max_volume=10.0)` → `InvalidOptionError`; todas são `MoodulatorError`; `issubclass` das 5 com a base; mensagem não vazia
- [X] T025 [US4] `moodulator-py/tests/test_errors.py` (com dispositivo, fixture `player`): `set_bpm(120)` sem `bpm` → `BpmUnknownError`, e o estado continua o mesmo

## Phase 7: US5 — instalar sem Rust (P2)

**Independent Test**: instalar a wheel num venv novo e rodar o script da US1 (nesta máquina; outras máquinas adiadas, D-39).

- [X] T026 [US5] `maturin build --release -m moodulator-py/Cargo.toml`; conferir que o nome da wheel tem `cp310-abi3`; em um venv novo, `pip install target/wheels/moodulator-*.whl` e `python -c "import moodulator"` (SC-005 local)
- [X] T027 [US5] Confirmar o caminho de dev: mudar uma docstring, `maturin develop`, ver a mudança no `help()` sem recriar o venv (US5.3); desfazer a mudança

## Phase 8: US6 — teste com colegas (P3)

Adiada para a primeira versão (D-39): sem tarefas neste marco.

## Phase 9: HRI Verification

- [X] T028 [P] [HRI:SAFE-001] [HRI:AUD-001] [HRI:AUD-002] `moodulator-py/tests/test_safety.py`: `set_volume(100)`, `set_speed(1e9)`, `set_speed(float("nan"))`, `seek(-5)` → `status()` dentro das faixas do core (volume ≤ `max_volume`, velocidade 0,25–4,0) e contadores de clamp incrementados
- [X] T029 [P] [HRI:SAFE-002] [HRI:AUD-003] [HRI:CTRL-001] `moodulator-py/tests/test_safety.py`: subprocesso Python que abre, toca e sai sem `stop` → processo termina em ≤ 2 s com código 0
- [X] T030 [HRI:TIM-003] [HRI:TIM-001] [HRI:TIM-002] [HRI:SIG-001] Rodar `control_demo.py` e uma variante de 30 s a 30 Hz mudando a velocidade: pior chamada ≤ 1 ms (SC-002); comandos audíveis e rampas iguais às do Rust (SC-001, escuta do Carlos); registrar em `quickstart.md` — medição 32,5 µs / 147,5 µs / 241,8 µs; escuta ok (Carlos, 2026-12-15)
- [ ] T031 [HRI:FAIL-001] [HRI:FAIL-002] [HRI:FAIL-003] [HRI:SIG-002] **Manual (Carlos, junto com T017 do 003)**: desligar o fone Bluetooth durante `wait()` no Python → `wait` devolve `True`, `status().state == PlaybackState.DeviceLost`, linha `MOODULATOR[ERR]`; registrar em `quickstart.md`
- [X] T032 [HRI:FAIL-003] Conferir que as linhas da lib no stderr, rodando pelo Python, começam com `MOODULATOR[WARN]: `/`MOODULATOR[ERR]: ` (FR-011); registrar em `quickstart.md`
- [X] T033 [P] [HRI:PRIV-001] [HRI:PRIV-002] [HRI:PRIV-003] [HRI:SAFE-003] [HRI:AUD-004] [HRI:AUD-005] [HRI:AUD-006] Confirmar n/a / inalterado (sem dados de pessoas, nada gravado ou enviado, sem inferência, mapeamento no script de quem usa) em `quickstart.md`
- [X] T034 [HRI:EVAL-001] [HRI:EVAL-002] [HRI:EVAL-003] Validação técnica do Carlos pelo `quickstart.md` (EVAL-001); registrar no `quickstart.md` que EVAL-002/003 (colegas) ficam para a primeira versão (D-39)

## Phase 10: Polish

- [X] T035 [P] `moodulator-py/moodulator.pyi` a partir de `contracts/python-api.md` (FR-015); o `py.typed` é gerado pelo maturin (research)
- [X] T036 [P] `moodulator-py/tests/test_api.py`: todo nome do contrato existe em `dir(moodulator)`/nos tipos, e o `.pyi` declara os mesmos nomes (SC-006)
- [X] T037 [P] `moodulator-py/README.md`: folha curta (criar venv, instalar a wheel ou `maturin develop`, tocar, mudar velocidade, tabela de exceções) (FR-016)
- [X] T038 `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test` (raiz) e `cargo clippy -p moodulator-py --all-targets`; `pytest moodulator-py/tests`; atualizar `docs/arquitetura.md` (crate do binding), `docs/marcos.md` (marco 4) e "Resultado" do `quickstart.md`

## Dependencies & Execution Order

T001 → T002/T003/T004 → T005 → Phase 2 (T006 → T007/T008 → T009 → T010/T011/T012 → T013) → US1 (T014–T018) → US2 (T019–T020) e US4 (T024–T025) em paralelo → US3 (T021–T023) → US5 (T026–T027) → HRI (T028–T034) → Polish (T035–T038).

- Tudo do binding está em um arquivo (`moodulator-py/src/lib.rs`): as tarefas de binding são sequenciais entre si.
- US3 depende de US2 (os testes usam `status()`).
- T031 é manual e depende do Linux nativo com fone; pode ficar pendente sem bloquear o resto.

## Parallel Opportunities

- T003 e T004 com T002.
- Testes em arquivos diferentes: T017 (conftest) com T014–T015; T024 (sem dispositivo) logo depois de T006/T008/T009.
- T028, T029, T033 entre si; T035, T036, T037 entre si.

## Implementation Strategy

MVP = Phases 1–3 (US1): `import moodulator` e controlar a música pelo Python. Depois US2 (retrato) e US3 (wait com Ctrl+C), que a demo do marco 5 precisa. US4 e US5 completam o marco; US6 fica para a primeira versão.
