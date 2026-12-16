# Data Model: Abrir o projeto (013)

Sem entidades de código. Os "dados" são metadados de distribuição.

| Item | Onde | Valor |
|---|---|---|
| Licença (texto) | `LICENSE`, `moodulator-py/LICENSE` (idênticos) | MIT, "Copyright (c) 2026 Carlos Vinícius" |
| Licença (metadado) | `[workspace.package] license`; `pyproject [project] license` | `"MIT"` (SPDX) |
| Arquivo de licença no pacote | `pyproject [project] license-files` | `["LICENSE"]` |
| Repositório | `[workspace.package] repository`; `[project.urls] Repository` | `https://github.com/carlosvts/moodulator` |
| Autor | `pyproject [project] authors` | `{ name = "Carlos Vinícius" }` (sem e-mail) |
| Versão | `[workspace.package] version` | `0.2.0` no primeiro lançamento público |
| Página do PyPI | `pyproject [project] readme` | `README-pypi.md` (inglês) |
| Publicador confiável | PyPI (conta do Carlos) | owner `carlosvts`, repo `moodulator`, workflow `release.yml`, ambiente `pypi` |
| Submódulo | `.gitmodules` | `https://github.com/carlosvts/speckit-hri.git` |
