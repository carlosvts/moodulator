# Research: Infraestrutura da primeira versão (011)

As decisões de projeto foram confirmadas pelo Carlos em 2026-12-15 (D-48): ALSA do sistema, runner ARM nativo, dica no `__init__.py`, actions oficiais com versões fixas.

## R1 — ALSA: a do sistema, wheel manylinux_2_28

- **Decision**: build dentro do container `manylinux_2_28` (AlmaLinux 8, glibc 2.28), com `alsa-lib-devel` instalado só para compilar. `maturin build --release --compatibility manylinux_2_28 --auditwheel warn`: a `libasound.so.2` **não** é empacotada; quem instala precisa dela no sistema (`libasound2`/`libasound2t64` no Debian/Ubuntu, `alsa-lib` no Fedora).
- **Rationale**:
  - glibc 2.28 cobre Ubuntu 20.04+, Debian 10+, Fedora, Raspberry Pi OS e Jetson (L4T);
  - a `libasound` do sistema acha os plugins do PipeWire/PulseAudio;
  - uma `libasound` empacotada procura plugins em caminhos fixos da máquina de build (caso conhecido no [pyo #139](https://github.com/belangeo/pyo/issues/139)).
- **Consequência**: a wheel não é manylinux "pura" (o PyPI recusaria), mas PyPI está fora do escopo (D-48). O `--auditwheel warn` registra no log a dependência externa sem falhar.
- **Alternatives**: empacotar com `repair` (risco de ficar sem som); build no Ubuntu 22.04 com tag `linux` (glibc ≥ 2.35, exclui sistemas mais antigos).

## R2 — aarch64 em runner ARM nativo

- **Decision**: matriz de build e verificação com `ubuntu-latest` (x86_64) e `ubuntu-24.04-arm` (aarch64). Desde [2026-01-29](https://github.blog/changelog/2026-01-29-arm64-standard-runners-are-now-available-in-private-repositories) os runners arm64 padrão valem para repositórios privados e contam na cota gratuita (2 vCPUs no privado). O container `manylinux_2_28` de aarch64 roda nativo.
- **Rationale**: os mesmos passos e os mesmos testes de fumaça nas duas plataformas (inclusive a máquina de estados), sem emulação.
- **Alternatives**: QEMU (5–10× mais lento, mais minutos); compilação cruzada (`libasound` de ARM no sysroot, frágil; a verificação ainda exigiria ARM).

## R3 — Dica quando falta a libasound

- **Decision**: em `moodulator/__init__.py`, envolver `from ._core import ...` num `try/except ImportError as e`. Se a mensagem citar `libasound`, relança `ImportError` com:

  > o moodulator precisa da biblioteca de áudio ALSA do sistema: `sudo apt install libasound2` (Ubuntu/Debian; `libasound2t64` no 24.04+) ou `sudo dnf install alsa-lib` (Fedora)

  com `from e`. Qualquer outro `ImportError` passa igual.
- **Verification**: no CI, instalar a wheel num container sem `libasound2` e conferir a mensagem (FAIL-003).

## R4 — Peças do CI

- **Decision**: actions com versão fixada pela tag maior:
  - `actions/checkout@v4`, sem submódulos (o `speckit-hri` é privado e não é necessário);
  - `dtolnay/rust-toolchain@stable` com `rustfmt` e `clippy`;
  - `Swatinem/rust-cache@v2`;
  - `PyO3/maturin-action@v1` (containers manylinux, `before-script-linux`);
  - `actions/upload-artifact@v4` e `download-artifact@v4`;
  - `gh` (já vem no runner) para criar a Release.
- **Toolchain**: `stable` (edition 2024 exige ≥ 1.85). O `Cargo.lock` já está no repo, então as versões das dependências são as testadas.
- **Alternatives**: só shell (mais YAML, sem cache, mais lento).

## R5 — Workflow de CI (`.github/workflows/ci.yml`)

- **Gatilhos**:
  - `push` só no `main` (ajuste pós-ensaio: em qualquer branch, um branch com PR rodava duas vezes); tags não (o lançamento chama este workflow);
  - `workflow_dispatch` (rodar à mão num branch sem PR);
  - `pull_request`;
  - `workflow_call` (reuso pelo release).
- `concurrency` por ref com `cancel-in-progress` (FR, edge case: só o mais recente conta).
- **Job `rust`** (`ubuntu-latest`):
  - `apt-get install libasound2-dev`;
  - `cargo fmt --all --check`;
  - `cargo clippy --all-targets -- -D warnings`;
  - `cargo clippy -p moodulator-py --all-targets -- -D warnings`;
  - `cargo test`.
- **Job `python`** (`ubuntu-latest`, Python 3.10, o mínimo):
  - `libasound2-dev`;
  - venv com `maturin` e `pytest`;
  - `maturin develop --release -m moodulator-py/Cargo.toml`;
  - `pytest -rs moodulator-py/tests demo/tests` (`-rs` lista os pulados e o motivo, CTRL-002).
- **Sem áudio**: o runner não tem placa de som, então `Player.open` dá `DeviceError` e os testes com `open_or_skip` pulam. A música (`musics/`) não está no git, então eles pulam pelo motivo "música ausente" antes. Os testes do core usam sinais sintéticos; os de música real são `#[ignore]`.
- **Duração estimada**: com cache, ~4–6 min por job, em paralelo.

## R6 — Versão única

- **Decision**: `[workspace.package] version = "0.1.0"` no `Cargo.toml` da raiz. `moodulator` e `moodulator-py` usam `version.workspace = true`. O `pyproject` já usa `dynamic = ["version"]`, e o maturin lê o `Cargo.toml` do binding, que herda do workspace.
- **Pré-lançamento**: tag `v0.1.0-rc.1` ↔ versão Cargo `0.1.0-rc.1`; o maturin converte para PEP 440 (`0.1.0rc1`) no nome da wheel.
- **Conferência**: job `version` no release. Lê a versão com `cargo metadata --no-deps --format-version 1` (pacote `moodulator`) e compara com `${GITHUB_REF_NAME#v}`; se divergir, falha com "tag vX ≠ versão Y do Cargo.toml".

## R7 — Workflow de lançamento (`.github/workflows/release.yml`)

- **Gatilho**: `push` de tags `v[0-9]+.[0-9]+.[0-9]+*`; outras tags são ignoradas.
- **Jobs**: `version` → `ci` (`uses: ./.github/workflows/ci.yml`) → `build` (matriz x86_64/aarch64) → `verify` (matriz) → `release`.
  - `needs` em cadeia: qualquer falha impede o `release` (tudo ou nada, FR-004/FR-006).
- **`build`**:
  - `PyO3/maturin-action` com `manylinux: 2_28`;
  - `before-script-linux: dnf install -y alsa-lib-devel`;
  - `args: --release --compatibility manylinux_2_28 --auditwheel warn -m moodulator-py/Cargo.toml --out dist`;
  - upload do artefato `wheel-<arch>`.
- **`verify`**, no mesmo tipo de runner da arquitetura:
  1. `docker run python:3.10-slim`: `apt-get install libasound2` (o nome no bookworm), `pip install dist/*.whl`, e o script `ci/smoke.py`, que:
     - importa e confere as constantes;
     - roda a `MoodMachine` com player falso (troca por estimativa e `go`);
     - abre um arquivo inexistente (espera `FileError`);
     - abre um arquivo existente (espera `DeviceError`, sem som; vale como "abre e falha limpo").
  2. Mesmo em `python:3.13-slim` (abi3 em outro Python).
  3. `python:3.10-slim` **sem** `libasound2`: `import moodulator` → `ImportError` com a dica (R3).
- **`release`** (`ubuntu-latest`, `permissions: contents: write`):
  - baixa os artefatos;
  - `gh release create "$TAG" dist/*.whl --title "$TAG" --generate-notes --verify-tag`, mais `--prerelease` se a tag tiver `-`;
  - `gh` falha se a Release já existe, então nada é sobrescrito (FR-008).
- **Permissões**: `contents: read` por padrão; `write` só no job `release`, com o `GITHUB_TOKEN` do próprio repositório (PRIV-003). Nenhum segredo extra.

## R8 — Cota de minutos (SC-005)

- **Plano GitHub Free**: 2.000 min/mês para repositório privado, Linux x64 e arm64 a 1× (a confirmar na conta; [billing](https://docs.github.com/en/billing/managing-billing-for-github-actions/about-billing-for-github-actions)).
- **Por push**: 2 jobs de ~5 min = ~10 min cobrados. 60 pushes = ~600 min.
- **Por lançamento**: ci ~10 + build 2×~8 + verify 2×~3 + release ~1 = ~35 min. 2 lançamentos = ~70 min.
- **Total**: ~670 min/mês, cerca de 34 % da cota; folga de ~66 % (≥ 30 %). Pushes só de docs rodam igual (spec).
- Primeira execução sem cache: ~2× mais.

## R9 — Documentação

- `docs/lancamento.md` (novo): como lançar (subir a versão no `Cargo.toml` do workspace, commit no `main`, tag, push da tag, conferir a Release) e o que fazer quando falha (apagar a tag local e remota, corrigir, lançar de novo com a mesma versão se a Release não saiu).
- `moodulator-py/README.md`: "Instalar a partir da Release":
  - pré-requisito `libasound2`/`alsa-lib`;
  - qual arquivo baixar (`x86_64` ou `aarch64`, com `uname -m`);
  - baixar com `gh release download vX.Y.Z -p '*x86_64*'` (acesso ao repositório privado) ou pela página;
  - `pip install moodulator-*.whl`.
- `README.md`: badge de CI e um link para a instalação.
- `docs/arquitetura.md`: seção CI e lançamento.
