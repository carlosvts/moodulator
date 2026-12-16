---
description: "Task list for 011-release-infra"
---

# Tasks: Infraestrutura da primeira versão (011-release-infra)

**Input**: `specs/011-release-infra/` (plan.md, spec.md, research.md, data-model.md, contracts/workflows.md, quickstart.md)

**Tests**: os workflows rodam a suíte existente; `ci/smoke.py` testa a wheel instalada; os ensaios do quickstart validam os SCs. Tarefas HRI obrigatórias pelo kit.

**Regras**:
- só infraestrutura, versão, docs e a dica de ALSA mudam (FR-012);
- repositório privado, nada em índice público (FR-011);
- **cada push** (branch ou tag) **precisa de aprovação do Carlos**;
- nenhuma dependência nova na lib.

## Phase 1: Setup (versão única)

- [X] T001 Em `Cargo.toml` (raiz), `[workspace.package] version = "0.1.0"`, e no `[package]` do core `version.workspace = true`. Em `moodulator-py/Cargo.toml`, `version.workspace = true`. Conferir que `cargo metadata` dá `0.1.0` para os dois e que a wheel local sai `moodulator-0.1.0-...` (R6). [HRI:SAFE-001]

## Phase 2: Foundational (CI e segurança do lançamento)

- [X] T002 Criar `.github/workflows/ci.yml` (R5, contrato):
  - gatilhos `push` (branches, sem tags), `pull_request` e `workflow_call`;
  - `concurrency: ci-${{ github.ref }}` com `cancel-in-progress`;
  - `permissions: contents: read`;
  - job `rust`: checkout sem submódulos, `apt-get install -y libasound2-dev`, `dtolnay/rust-toolchain@stable` (rustfmt, clippy), `Swatinem/rust-cache@v2`, `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy -p moodulator-py --all-targets -- -D warnings`, `cargo test`;
  - job `python`: Python 3.10 (`actions/setup-python@v5`), `libasound2-dev`, toolchain + cache, venv com `maturin>=1.16,<2` e `pytest`, `maturin develop --release -m moodulator-py/Cargo.toml`, `pytest -rs moodulator-py/tests demo/tests`.

  [HRI:SIG-001] [HRI:FAIL-002] [HRI:CTRL-002] [HRI:TIM-001]
- [X] T003 Criar `ci/smoke.py` (contrato), saindo com código ≠ 0 em qualquer falha:
  - `__all__` completo e constantes iguais às do contrato 010;
  - `MoodMachine` com player e relógio falsos: troca `ESTIMATE` em ~1 s, `go()` → `FORCED`, valores na faixa;
  - `Player.open("nao/existe.mp3")` → `FileError`;
  - WAV de 0,2 s gerado com o módulo `wave` num diretório temporário: `Player.open` → `DeviceError`, ou abre e `stop()` (aceita os dois, nunca outro erro).

  Imprime `ok` por item. [HRI:SAFE-002] [HRI:FAIL-001]
- [X] T004 Criar `.github/workflows/release.yml` (R7, contrato). Gatilho: tags `v[0-9]+.[0-9]+.[0-9]+*`; `permissions: contents: read`. Jobs:
  - `version`: `cargo metadata --no-deps --format-version 1` → versão do pacote `moodulator` vs `${GITHUB_REF_NAME#v}`; se divergir, falha com mensagem clara;
  - `ci` (`needs: version`, `uses: ./.github/workflows/ci.yml`);
  - `build` (`needs: ci`): matriz `{x86_64: ubuntu-latest, aarch64: ubuntu-24.04-arm}` com `PyO3/maturin-action@v1`, `manylinux: 2_28`, `before-script-linux: dnf install -y alsa-lib-devel` e `args: --release --compatibility manylinux_2_28 --auditwheel warn -m moodulator-py/Cargo.toml --out dist`; upload de `wheel-<arch>` com retenção de 7 dias;
  - `verify` (`needs: build`): mesma matriz;
  - `release` (`needs: verify`): `permissions: contents: write`; baixa os artefatos; `gh release create "$GITHUB_REF_NAME" dist/*.whl --title "$GITHUB_REF_NAME" --generate-notes --verify-tag`, mais `--prerelease` se a tag tiver `-`.

  [HRI:SIG-001] [HRI:SAFE-001] [HRI:SAFE-002] [HRI:FAIL-001] [HRI:PRIV-003] [HRI:CTRL-001] [HRI:AUD-001] [HRI:AUD-002] [HRI:AUD-004]
- [X] T005 Job `verify` em `release.yml`. Em cada arquitetura, com `docker run` montando `dist/` e `ci/`:
  - (a) `python:3.10-slim` + `apt-get install -y libasound2` + `pip install dist/*.whl` + `python ci/smoke.py`;
  - (b) o mesmo em `python:3.13-slim`;
  - (c) `python:3.10-slim` **sem** `libasound2`: `python -c "import moodulator"` tem de falhar com a dica (grep por `apt install libasound2`).

  [HRI:SAFE-002] [HRI:FAIL-003] [HRI:AUD-003]

## Phase 3: US1 — toda mudança é checada (P1) 🎯 MVP

**Goal**: push e PR com checagens visíveis.
**Independent test**: push de um branch de teste; PR.

- [X] T006 [US1] Conferir localmente o que o CI roda:
  - `cargo clippy --all-targets -- -D warnings` nos dois crates sem avisos;
  - `pytest -rs` lista só pulados por "música ausente" ou "sem dispositivo";
  - simular com `musics/` renomeada temporariamente e conferir que nada falha.

  [HRI:FAIL-002] [HRI:PRIV-002]
- [X] T007 [US1] Push de um branch `011-release-infra` (aprovação do Carlos): jobs `rust` e `python` verdes; anotar as durações (SC-001) [HRI:SIG-001] [HRI:TIM-001] [HRI:CTRL-002]
- [X] T008 [US1] Três ensaios no branch (commits revertidos depois): formatação quebrada → `fmt` falha; variável sem uso → clippy falha; `assert False` num teste Python → `pytest` falha. Depois, abrir um PR e conferir o resultado nele (SC-001) [HRI:FAIL-001] [HRI:EVAL-001]

## Phase 4: US2 — lançar com uma tag (P1)

**Goal**: tag → Release com wheels verificadas, ou nada.
**Independent test**: ensaio `v0.1.0-rc.1` no branch de teste.

- [X] T009 [US2] Versão `0.1.0-rc.1` no workspace (commit no branch). Tag `v0.1.0-rc.1` e push (aprovação do Carlos) → Release de pré-lançamento com 2 wheels (`0.1.0rc1`), em ≤ 40 min; anotar a duração (SC-002) [HRI:SAFE-001] [HRI:TIM-001] [HRI:EVAL-001]
- [X] T010 [US2] Ensaios negativos (SC-003):
  - (a) tag `v0.1.1-rc.1` com a versão em `0.1.0-rc.1` → `version` falha, sem Release;
  - (b) apagar só a tag `v0.1.0-rc.1` (a Release fica) e repetir → `release` falha, sem sobrescrever.

  Depois apagar as Releases e tags de ensaio e voltar a versão para `0.1.0`. [HRI:FAIL-001] [HRI:SAFE-002] [HRI:CTRL-001] [HRI:EVAL-001]

## Phase 5: US3 — colega instala sem Rust (P1)

**Goal**: instalação a partir da Release, com dica quando falta ALSA.
**Independent test**: container limpo; máquina com som.

- [X] T011 [US3] Em `moodulator-py/python/moodulator/__init__.py`: `try: from ._core import (...)` / `except ImportError as e:` → se `"libasound"` está em `str(e)`, `raise ImportError(<dica do contrato>) from e`; senão `raise`. Teste local que simula o erro com monkeypatch de `importlib` (ou que confere só a mensagem) em `moodulator-py/tests/test_api.py`. [HRI:FAIL-003] [HRI:AUD-003]
- [X] T012 [US3] Conferência local no WSL, se houver Docker: `maturin build` dentro do `manylinux_2_28` como no CI, e `smoke.py` em `python:3.10-slim`. Sem Docker, fica coberto pelo T009 (registrar). [HRI:SAFE-002] — Feito pelo CI (job verify, x86_64 e aarch64), sem build Docker local.
- [ ] T013 [US3] Carlos: instalar a wheel da Release de ensaio numa máquina com som (Fedora), sem usar o venv de desenvolvimento, seguindo só a doc; tocar uma música e ouvir (SC-004, AUD-002) [HRI:AUD-001] [HRI:AUD-002] [HRI:AUD-004] [HRI:EVAL-002]

## Phase 6: US4 — documentação (P2)

- [X] T014 [P] [US4] Criar `docs/lancamento.md` (R9):
  - pré-condições: `main` verde, CHANGELOG nas notas automáticas;
  - passos: subir `[workspace.package] version`, commit no `main`, `git tag vX.Y.Z`, `git push origin vX.Y.Z`, acompanhar no Actions e conferir a Release;
  - pré-lançamento com `-rc.N`;
  - quando falha: ver o job vermelho; se a Release não saiu, apagar a tag local e remota, corrigir e lançar de novo com a mesma versão; se saiu errada, apagar a Release e a tag à mão e subir a versão;
  - cota de minutos.

  [HRI:CTRL-001] [HRI:FAIL-001]
- [X] T015 [P] [US4] Em `moodulator-py/README.md`, seção "Instalar a partir da Release": pré-requisito ALSA por distro, `uname -m`, `gh release download ... -p "*$(uname -m)*"` ou a página, venv, `pip install`, e a mensagem de erro sem ALSA. Em `README.md`: badge do CI (privado: aparece para quem tem acesso) e link para a instalação. [HRI:PRIV-001] [HRI:FAIL-003]
- [X] T016 [P] [US4] Em `docs/arquitetura.md`, seção "CI e lançamento" (workflows, `ci/`, wheel manylinux_2_28 com a ALSA do sistema, versão no workspace); atualizar `docs/marcos.md` (linha 011) e `docs/escopo_mvp.md` (CI + wheels feito; PyPI e licença depois) [HRI:PRIV-001] [HRI:AUD-005] [HRI:AUD-006]

## Phase 7: Verificação HRI

- [X] T017 Conferir PRIV-002: `git ls-files` sem mídia, música, vídeo ou modelo; artefatos do Actions só com wheels; nenhum segredo nos logs [HRI:PRIV-002] [HRI:PRIV-003]
- [X] T018 Medir SC-005: somar os minutos do branch de teste e do ensaio de lançamento e projetar o mês típico (60 pushes + 2 lançamentos) contra a cota da conta (`gh api` de billing, se disponível, ou a página) [HRI:TIM-001]
- [X] T019 Lançar `v0.1.0` (aprovação do Carlos para merge/push no `main` e para a tag), com o Carlos seguindo só o `docs/lancamento.md` (SC-006) [HRI:EVAL-002] [HRI:EVAL-003] [HRI:CTRL-001]
- [X] T020 Conferir CTRL-002 e AUD-005/006 (não se aplicam: nada muda no mapeamento nem no que se ouve); fechar EVAL-003 com a tabela SC-001..SC-006 em `quickstart.md` ("Resultado") [HRI:CTRL-002] [HRI:AUD-005] [HRI:AUD-006] [HRI:EVAL-003]

## Phase 8: Polish

- [X] T021 `cargo fmt --all --check`, clippy `-D warnings` nos dois crates, `cargo test`, `maturin develop --release`, `pytest moodulator-py/tests demo/tests`; reportar resultados reais
- [X] T022 Marcar tarefas `[X]` e registrar fricções do kit em `docs/feedback-speckit.md`, se houver

## Dependencies

- T001 → T002–T005 (workflows) → US1 (T006–T008) → US2 (T009–T010) → US3 (T011–T013; T011 antes do T009 para a verificação (c) passar) → US4 (T014–T016) → Verificação → Polish.
- **Ordem prática**: T001, T002–T005, T011, T006, T014–T016, e depois os pushes (T007–T010, cada um com aprovação), T013, T017–T020.

## Parallel examples

- T002, T003 e T011 juntos (arquivos diferentes); depois T004–T005.
- T014, T015 e T016 juntos.

## Implementation strategy

MVP = Phases 1–3: versão única e CI verde em push e PR. Depois vêm lançamento com ensaio, instalação, docs e o lançamento do 0.1.0.
