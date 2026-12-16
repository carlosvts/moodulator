# Contrato de distribuição (013)

## Lançamento (`.github/workflows/release.yml`)

| Tag | Jobs | Release do GitHub | PyPI |
|---|---|---|---|
| `vX.Y.Z` | version → ci → build → verify → release → **pypi** | normal | publica as 2 wheels |
| `vX.Y.Z-algo` (ex.: `-rc.1`) | version → ci → build → verify → release; `pypi` **pulado** | pré-release | nada |

Job `pypi`:

- `needs: release`; `if: ${{ !contains(github.ref_name, '-') }}`;
- `environment: { name: pypi, url: https://pypi.org/p/moodulator }`;
- `permissions: { id-token: write }` (só neste job);
- passos: baixar os artefatos `wheel-*` para `dist/` → `pypa/gh-action-pypi-publish@release/v1` (sem usuário nem senha).

Garantias:

- Só publica o que o `verify` testou.
- Nunca publica sem a Release.
- Re-run do job falho repete só a publicação.

## Pacote (`moodulator` no PyPI)

- Wheels: `moodulator-X.Y.Z-cp310-abi3-manylinux_2_28_{x86_64,aarch64}.whl`.
- Sem sdist.
- Metadados (`METADATA` dentro da wheel):
  - `License-Expression: MIT`;
  - `License-File: LICENSE`;
  - `Requires-Python: >=3.10`;
  - `Project-URL: Repository, https://github.com/carlosvts/moodulator`;
  - descrição longa = `README-pypi.md`.
- Arquivo: `moodulator-X.Y.Z.dist-info/licenses/LICENSE`, igual ao `LICENSE` da raiz.

## Repositório

- `LICENSE` na raiz, detectado pelo GitHub como MIT.
- Submódulo `speckit-hri` clonável por HTTPS, sem credenciais.
- O README tem a seção "License" e instala com `pip install moodulator`.
