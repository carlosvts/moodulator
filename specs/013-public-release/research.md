# Research: Abrir o projeto (013)

## R1 — Licença e onde ela aparece

- **Decision** (Carlos): **MIT**.
  - Arquivo `LICENSE` na raiz com "Copyright (c) 2026 Carlos Vinícius".
  - Metadados:
    - Cargo (core e binding): `license = "MIT"` em `[workspace.package]`, herdado com `license.workspace = true`.
    - `pyproject.toml`: `license = "MIT"` (expressão SPDX, PEP 639) e `license-files`.
- **Licença dentro da wheel**: o PEP 639 proíbe `..` em `license-files`, e o maturin recente resolve arquivos fora da pasta de formas que variam por versão.
  - **Decisão**: uma cópia `moodulator-py/LICENSE` idêntica à da raiz, com um teste em `test_api.py` que garante que as duas são iguais byte a byte.
  - A presença do arquivo é conferida dentro da wheel em `ci/verify-wheel.sh` (SC-002).
- **Classificadores**: com a expressão SPDX, o classificador `License :: OSI Approved :: MIT License` não deve ser usado (as ferramentas novas recusam os dois juntos).
- **Alternatives**:
  - MIT OR Apache-2.0 e Apache-2.0: o Carlos escolheu MIT.
  - Symlink para o `LICENSE` da raiz: não funciona bem no Windows e no build isolado.

## R2 — Publicação no PyPI

- **Decision**: job novo **`pypi`** no `release.yml`.
  - Roda depois de `release` (`needs: release`), só para tags sem `-`: o rc fica só na Release do GitHub (decisão do Carlos, FR-007).
  - Baixa os mesmos artefatos `wheel-*` (as wheels verificadas, SAFE-002) e publica com **`pypa/gh-action-pypi-publish@release/v1`**, por trusted publishing:
    - `permissions: id-token: write` só neste job;
    - `environment: pypi`;
    - sem `username`/`password`.
- **Rationale**:
  - **Sem segredo guardado** (FR-005): o token OIDC dura minutos e só vale para este workflow e este ambiente.
  - **Re-execução**: se só a publicação falhar, "Re-run failed jobs" repete só o `pypi`, sem refazer a tag (FR-006). Se a Release já tiver sido criada, `release` não roda de novo.
  - **Ordem**: Release primeiro, PyPI depois. Assim o PyPI nunca tem uma versão que a Release não tem.
- **Sem sdist**: sem pacote-fonte, plataformas sem wheel recebem o erro padrão do pip em vez de tentar compilar Rust (US1-2, FAIL-001).
- **Repositório privado e trusted publishing**: não confirmamos se funciona com repositório privado. Por isso a ordem é: abrir o repositório primeiro, publicar a 0.2.0 depois.
- **Alternatives**:
  - Token de API como segredo do repositório: segredo de longa duração, que a spec proíbe.
  - Publicar com `maturin upload` no próprio build: publicaria antes da verificação.
  - TestPyPI para os rc: o Carlos preferiu não configurar.

## R3 — Página do PyPI

- **Decision** (Carlos): um **README curto em inglês** só para o pacote: `moodulator-py/README-pypi.md`, com `readme = "README-pypi.md"` no `pyproject.toml`.
  - Conteúdo: o que é, requisitos (Linux x86_64/aarch64, Python ≥ 3.10, ALSA), `pip install moodulator`, um exemplo, BPM automático, link para o repositório e licença MIT.
  - Links absolutos para o GitHub e nenhuma imagem relativa.
- `moodulator-py/README.md` (português) continua sendo a folha de uso no repositório; a seção de instalação passa a começar por `pip install moodulator`.
- **Alternative**: usar o README em português no PyPI (público internacional).

## R4 — Metadados do pacote Python

- **`[project]`**:
  - `description` atualizada;
  - `readme`, `license`, `license-files`;
  - `authors = [{ name = "Carlos Vinícius" }]`, sem e-mail (PRIV-002);
  - `keywords`: audio, music, hri, robotics, time-stretch, bpm, real-time.
  - `classifiers`:
    - `Development Status :: 3 - Alpha`
    - `Intended Audience :: Science/Research`
    - `Operating System :: POSIX :: Linux`
    - `Programming Language :: Python :: 3`
    - `Programming Language :: Rust`
    - `Topic :: Multimedia :: Sound/Audio`
  - `[project.urls]`: `Repository`, `Issues` e `Changelog` (Releases).
- **Cargo**: `description`, `repository`, `readme`, `keywords` e `categories` no core; `publish = false` continua no binding. Publicar no crates.io fica fora do escopo.
- **maturin**: a versão mínima do build passa para `>=1.9` se for preciso para o `license-files` (PEP 639). A conferência é o build.

## R5 — Submódulo

- **Decision**: a URL do `speckit-hri` em `.gitmodules` passa de SSH para HTTPS: `https://github.com/carlosvts/speckit-hri.git`. O repositório já é público.
  - Clones existentes rodam `git submodule sync`; o push do Carlos no submódulo continua possível pela URL de push local, se ele precisar.

## R6 — Abertura (ordem)

1. Tudo no `main` com o CI verde, incluindo `LICENSE`, metadados, job `pypi`, docs e submódulo HTTPS.
2. Revisão final de segredos nos arquivos rastreados (FR-011): grep por padrões de token e chave, e `.env*` ausente.
3. O **Carlos aprova** e a visibilidade muda (`gh repo edit --visibility public --accept-visibility-change-consequences`, ou pela interface).
4. O **Carlos configura o PyPI**: confere que o nome `moodulator` está livre e cadastra um *pending publisher*:
   - owner `carlosvts`, repositório `moodulator`;
   - workflow `release.yml`, ambiente `pypi`.
5. Versão 0.2.0 no `Cargo.toml`, tag `v0.2.0`: Release e PyPI.
6. **Verificação**: `pip install moodulator` num Python limpo (container x86_64 e aarch64) roda o smoke (SC-001); clone anônimo com submódulos + testes (SC-005).

- **Histórico**: fica como está (decisão do Carlos, spec Assumptions).
