# Research: 004-python-binding

Versões conferidas em 2026-12-15: **PyO3 0.30.1** (crates.io), **maturin 1.16.0** (PyPI). Python local: 3.14.4; glibc do WSL: 2.43.

## Layout do workspace (D-35)

- **Decision**: o `Cargo.toml` da raiz continua sendo o core e ganha `[workspace] members = ["moodulator-py"]` e `default-members = ["."]`. O binding fica em `moodulator-py/` (Carlos, 2026-12-15).
- **Rationale**: diff mínimo; `src/`, `examples/` e caminhos dos docs não mudam. Com `default-members = ["."]`, `cargo test`/`cargo clippy` na raiz continuam só no core, sem Python (FR-014).
- **Alternatives considered**: mover tudo para `crates/` (simétrico, mas move arquivos e quebra caminhos dos docs).

## Nome do módulo vs. nome do crate

- **Decision**: crate `moodulator-py`, `[lib] name = "moodulator_py"`, `crate-type = ["cdylib"]`; o módulo Python se chama `moodulator` por `#[pymodule(name = "moodulator")]` e `[tool.maturin] module-name = "moodulator"`.
- **Rationale**: o crate do binding depende do crate `moodulator`; se a lib também se chamasse `moodulator`, os nomes colidiriam no Rust. O nome que o Python vê vem do `module-name`/`#[pymodule(name)]`.
- **Alternatives considered**: renomear a dependência (`core = { package = "moodulator", ... }`): funciona, mas `core` também é o nome do crate padrão do Rust (confuso).

## Versão do PyO3 e abi3 (D-38)

- **Decision**: `pyo3 = { version = "0.30", features = ["abi3-py310"] }`.
- **Rationale**: 0.30 é a atual; nomes novos desde 0.26: `Python::attach` (antigo `with_gil`) e `Python::detach` (antigo `allow_threads`). `abi3-py310` → uma wheel para CPython ≥ 3.10 (D-38). O maturin define `PYO3_BUILD_EXTENSION_MODULE` sozinho, então a feature `extension-module` não é necessária (conferido em 2026-12-15: build ok sem ela).
- **Alternatives considered**: sem abi3 (uma wheel por versão de Python).

## Wheel e glibc

- **Decision**: por enquanto, a wheel é gerada localmente (`maturin build --release`) e usada só pelo Carlos. Compatibilidade com glibc mais antiga (manylinux) fica para quando houver uma primeira versão para outras pessoas (Carlos, 2026-12-15).
- **Rationale**: uma wheel compilada no WSL (glibc 2.43) só instala com glibc ≥ 2.43 (não roda em Ubuntu 22.04/24.04). Como ninguém mais vai usar agora, resolver isso já seria custo sem uso.
- **Alternatives considered** (para quando voltar): imagem Docker manylinux_2_28 do maturin (traz Pythons 3.10–3.14); `maturin build --zig`; compilar no Linux nativo mais antigo.
- **Build local** (2026-12-15): `maturin build` tenta "reparar" a wheel copiando a `libasound` para dentro dela (precisa de `patchelf`). Não queremos isso (a ALSA carrega plugins do sistema, ex. o pulse do WSLg). Por isso a wheel local usa `--compatibility linux` (tag `linux_x86_64`, sem reparo): a `libasound` vem do sistema.
- **Consequência**: a validação "mesmo arquivo em duas versões de Python" (SC-005) e o teste com colegas (US6, SC-007) dependem desse passo; ver Assumptions no plano.

## `wait(timeout)` com Ctrl+C e sem travar outras threads (FR-006)

- **Decision**: `wait` solta o interpretador (`py.detach`) e espera em fatias de até 100 ms com `Player::wait_timeout`; entre as fatias, `py.check_signals()?`. Ctrl+C vira `KeyboardInterrupt` em ≤ ~100 ms. Sem limite: repete até terminar.
- **Rationale**: `wait()` do Rust bloqueia sem acordar; se o interpretador ficasse preso nele, nem Ctrl+C nem outras threads Python rodariam. Fatias de 100 ms custam ~10 acordadas/s, desprezível.
- **Alternatives considered**: `wait()` direto com interpretador solto (outras threads ok, mas Ctrl+C só depois do fim); thread auxiliar + evento Python (mais código).
- **Limites**: `timeout` negativo → 0 (só consulta, como na spec); `NaN` ou infinito → `ValueError` (o `Duration` do Rust não aceita).

## `Player` compartilhável entre threads

- **Decision**: `#[pyclass(frozen)] struct Player { inner: moodulator::player::Player }`; todos os métodos usam `&self`.
- **Rationale**: o `Player` do core já é `Send + Sync` (D-22); com `frozen` não há checagem de empréstimo em tempo de execução, e chamadas de várias threads Python são seguras.
- **Liberação** (FR-010): ao coletar o objeto, o `Drop` do core para o áudio (fade de 10 ms) e junta a thread de áudio. A thread de áudio nunca usa o interpretador, então não há deadlock.

## Retrato e estado

- **Decision**: `Status` como `#[pyclass(frozen, get_all)]` com os mesmos campos (cópia do `Status` do core); `PlaybackState` como enum `#[pyclass(eq, frozen)]` com variantes `Playing`, `Paused`, `Stopped`, `Finished`, `DeviceLost` e método `is_terminal()`; `__repr__` legível em `Status`, `PlayerOptions` e `PlaybackState`.
- **Rationale**: 1:1 com o Rust (D-36); comparar `s.state == PlaybackState.Playing` sem texto (US2).
- **Alternatives considered**: dict (sem autocompletar); `enum.Enum` em Python (exigiria código Python no pacote).

## Opções de criação

- **Decision**: `PlayerOptions(max_volume=1.0, bpm=None, looping=False, rewind_on_end=False)` (`#[pyclass(get_all, set_all)]`, construtor só com palavras-chave e os padrões do core) e `Player.open_with(path, options)` (Carlos, 2026-12-15).
- **Rationale**: 1:1 com o Rust (D-36). Os padrões vêm do `PlayerOptions::default()` do core, para não duplicar.

## Exceções (D-37)

- **Decision**: 5 categorias (Carlos, 2026-12-15), criadas com `create_exception!`:

  | Python | Base | Variantes do `MoodError` |
  |---|---|---|
  | `MoodulatorError` | `Exception` | (base) |
  | `FileError` | `MoodulatorError` | `FileNotFound` |
  | `FormatError` | `MoodulatorError` | `UnsupportedFormat`, `NoAudioTrack`, `Decode` |
  | `DeviceError` | `MoodulatorError` | `NoOutputDevice`, `UnsupportedDeviceConfig`, `Stream` |
  | `BpmUnknownError` | `MoodulatorError` | `BpmUnknown` |
  | `InvalidOptionError` | `MoodulatorError` | `InvalidOption` |

- **Rationale**: agrupa pelo que o script faz a respeito; a mensagem é o `Display` do core (diz o motivo exato).
- **Alternatives considered**: uma por variante (9 nomes, colide com `FileNotFoundError` do Python); herdar também de `OSError`/`ValueError` (herança múltipla).

## Documentação no `help()` e no editor (FR-015)

- **Decision**: docstrings via `///` nos itens do binding (o PyO3 as expõe ao `help()`), mais um `moodulator.pyi` escrito à mão em `moodulator-py/`. O maturin monta o pacote `moodulator/` com `__init__.py`, o `.pyi` e um `py.typed` gerado por ele (conferido em 2026-12-15; não precisa de `py.typed` no repo).
- **Rationale**: a geração automática de stubs do PyO3 (`experimental-inspect`) ainda é experimental.
- **Risco**: o `.pyi` pode divergir do código; um teste compara os nomes do `.pyi` com `dir(moodulator)` (SC-006).

## Testes Python

- **Decision**: `pytest` só no venv de desenvolvimento (Carlos, 2026-12-15), em `moodulator-py/tests/`. Testes que precisam de dispositivo são pulados se abrir der `DeviceError`.
- **Rationale**: erros de arquivo, formato e opção acontecem antes de abrir o dispositivo (o core valida as opções e decodifica antes): dá para testar sem som.

## Mensagens no stderr (FR-011)

- **Decision**: nada muda; o core escreve no stderr do processo, e o Python herda.
- **Limitação**: no Jupyter, o stderr de código nativo aparece no terminal do servidor, não na célula. Fora do escopo (o uso alvo é script).
