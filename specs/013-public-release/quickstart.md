# Quickstart: validar a abertura do projeto (013)

## 1. Antes de abrir (WSL ou CI)

```sh
cmp LICENSE moodulator-py/LICENSE                       # idênticos
cargo metadata --no-deps --format-version 1 | grep -o '"license":"MIT"' | sort -u
maturin build --release -m moodulator-py/Cargo.toml -o /tmp/wh
unzip -l /tmp/wh/*.whl | grep -i license                # dist-info/licenses/LICENSE
unzip -p /tmp/wh/*.whl '*/METADATA' | grep -E 'License-Expression|Project-URL'
pytest moodulator-py/tests demo/tests
```

Revisão de segredos (FR-011):

```sh
git ls-files | grep -E '\.env|\.pem|id_rsa'
git grep -nE 'ghp_|pypi-AgE|AKIA'
```

Esperado: nada.

## 2. Abrir (Carlos)

1. Aprovar a troca de visibilidade (FR-010).
2. Configurar o PyPI:
   1. Em pypi.org, conferir que `moodulator` está livre.
   2. Em *Your account → Publishing → Add a pending publisher (GitHub)*, cadastrar: owner `carlosvts`, repository `moodulator`, workflow `release.yml`, environment `pypi`.
3. Clone anônimo (SC-005):

   ```sh
   git clone --recursive https://github.com/carlosvts/moodulator /tmp/m && cd /tmp/m && cargo test
   ```

## 3. Lançar a 0.2.0

Seguir `docs/lancamento.md`: versão 0.2.0 → tag `v0.2.0`. Esperado: Release + job `pypi` verdes; a página `pypi.org/project/moodulator` mostra o README em inglês e "License: MIT".

## 4. Instalação limpa (SC-001)

```sh
docker run --rm python:3.12-slim sh -c "apt-get update -qq && apt-get install -yqq libasound2 >/dev/null && time pip install -q moodulator && python -c 'import moodulator; print(moodulator.BpmSource.Detected)'"
```

Repetir em aarch64 (máquina ARM ou `--platform linux/arm64`). Esperado: menos de 2 min, sem compilar.

## Resultado

### Antes de abrir (2026-12-16, WSL)

- `cmp LICENSE moodulator-py/LICENSE`: idênticos; `cargo metadata`: `"license":"MIT"` nos 2 crates.
- Wheel local (maturin 1.16.0): `dist-info/licenses/LICENSE` presente; METADATA com `License-Expression: MIT`, `License-File: LICENSE`, `Author: Carlos Vinícius` (sem e-mail), 3 `Project-URL`, descrição longa = `README-pypi.md`. A checagem nova do `ci/verify-wheel.sh` passa nessa wheel.
- `cargo fmt --check`, clippy `-D warnings` (2 crates): ok. `cargo test`: 108 passed, 7 ignored. `pytest` (binding + demo): 119 passed. `ci/smoke.py`: ok.
- Submódulo por HTTPS: `git ls-remote` sem credenciais responde.
- Segredos (FR-011): nenhum arquivo `.env`/`.pem`/chave rastreado; o `git grep` de padrões de token só acha os próprios comandos de busca nas specs; `.claude/` rastreado = só `skills/`.
- `git diff -- src/`: vazio (SAFE-001).

### Pendente

- T013 push + CI no `main` (aprovação), T014 abrir (aprovação), T015 clone anônimo, T016 PyPI (Carlos), T017–T022 lançamento 0.2.0 e verificações, T023–T025 fechamento.
