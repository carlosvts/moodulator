---
description: "Task list for 013-public-release"
---

# Tasks: Abrir o projeto (013-public-release)

**Input**: `specs/013-public-release/` (plan.md, spec.md, research.md, data-model.md, contracts/distribution.md, quickstart.md)

**Tests**: pedidos pelos SCs (SC-002 por teste e verificação da wheel; SC-001, SC-003–SC-006 por execução); tarefas HRI obrigatórias pelo kit.

**Regras**:
- Nada em `src/` muda (SAFE-001).
- Histórico mantido (D-53).
- Ações externas só com aprovação explícita do Carlos, cada uma: push, troca de visibilidade, tag. Isso vale em especial para T014, T015 e T017.
- Configurar o PyPI é tarefa do Carlos (T016): o agente não cria contas nem digita credenciais.

## Phase 1: Setup

- [X] T001 Criar `LICENSE` na raiz com o texto MIT padrão e "Copyright (c) 2026 Carlos Vinícius", e a cópia idêntica `moodulator-py/LICENSE`.
  - Tags: [HRI:CTRL-002]

## Phase 2: Foundational

- [X] T002 Em `Cargo.toml` (raiz):
  - `[workspace.package]`: acrescentar `license = "MIT"` e `repository = "https://github.com/carlosvts/moodulator"`;
  - `[package]` do core: `license.workspace = true`, `repository.workspace = true`, `description` atual (efeitos + detecção de BPM, HRI), `readme = "README.md"`, `keywords = ["audio", "music", "hri", "time-stretch", "bpm"]`, `categories = ["multimedia::audio"]`.
  - Em `moodulator-py/Cargo.toml`: `license.workspace = true`, `repository.workspace = true`; `publish = false` continua.
  - Tags: [HRI:CTRL-002] [HRI:PRIV-002]

## Phase 3: US2 — usar e redistribuir creditando o autor (P1) 🎯 MVP

**Goal**: licença no repositório, nos metadados e dentro de cada wheel.
**Independent test**: `cmp` dos dois `LICENSE` + wheel local com `License-Expression: MIT` e `licenses/LICENSE`.

- [X] T003 [US2] Em `moodulator-py/pyproject.toml` (`[project]`):
  - `description` atual;
  - `readme = "README-pypi.md"`;
  - `license = "MIT"`, `license-files = ["LICENSE"]`;
  - `authors = [{ name = "Carlos Vinícius" }]`, sem e-mail;
  - `keywords`;
  - `classifiers`, sem classificador de licença (research R4);
  - `[project.urls]`: `Repository`, `Issues`, `Changelog` (Releases).
  - Se o `maturin build` recusar `license-files`, subir `requires` do build para a versão mínima que aceita e registrar no research.
  - Tags: [HRI:CTRL-002] [HRI:PRIV-002]
- [X] T004 [P] [US2] Em `moodulator-py/tests/test_api.py`, teste `test_license_files_match`: `LICENSE` da raiz == `moodulator-py/LICENSE` (bytes) e o texto contém "MIT License" e "Carlos Vinícius".
  - Tags: [HRI:CTRL-002]
- [X] T005 [US2] Em `ci/verify-wheel.sh` (modo `with-alsa`), antes de instalar, conferir dentro da wheel com `python -m zipfile -l` e `unzip -p`, falhando com mensagem clara se faltar:
  - existe `*.dist-info/licenses/LICENSE`;
  - o `METADATA` tem `License-Expression: MIT`.
  - Tags: [HRI:SAFE-002]
- [X] T006 [US2] No `README.md` (raiz), criar a seção "License":
  - MIT, © 2026 Carlos Vinícius;
  - redistribuições mantêm o aviso;
  - link para `LICENSE`.

## Phase 4: US1 — instalar com um comando (P1)

**Goal**: `pip install moodulator` publicado pelo CI na tag final.
**Independent test**: depois do lançamento (T017/T018), instalação limpa.

- [X] T007 [US1] Criar `moodulator-py/README-pypi.md`, em inglês, com links absolutos para o GitHub e sem imagens relativas:
  - o que é;
  - requisitos (Linux x86_64/aarch64, Python ≥ 3.10, `libasound2`/`alsa-lib`);
  - `pip install moodulator`;
  - exemplo mínimo: open, play, `set_speed`, `set_bpm` com BPM automático;
  - link para o repositório e a documentação;
  - licença MIT.
- [X] T008 [US1] Em `.github/workflows/release.yml`, criar o job `pypi` conforme `contracts/distribution.md`:
  - `needs: release`;
  - `if: ${{ !contains(github.ref_name, '-') }}`;
  - `environment: { name: pypi, url: https://pypi.org/p/moodulator }`;
  - `permissions: { id-token: write }`;
  - `actions/download-artifact@v4` com `pattern: wheel-*` e `merge-multiple: true` para `dist/`;
  - `pypa/gh-action-pypi-publish@release/v1`.
  - Atualizar o comentário do topo: publica também no PyPI; rc só na Release.
  - Tags: [HRI:SAFE-002] [HRI:FAIL-002] [HRI:FAIL-003] [HRI:CTRL-001]
- [X] T009 [P] [US1] Instalação:
  - `README.md` (raiz): "Quick start (Python)" passa a começar por `pip install moodulator` (requisitos: Python ≥ 3.10 e ALSA do sistema), com a wheel da Release como alternativa e o build do código para desenvolvimento.
  - `moodulator-py/README.md`: mesma ordem, em português.
  - Tags: [HRI:FAIL-001]
- [X] T010 [P] [US1] Em `docs/lancamento.md`:
  - passo 6 "PyPI" no "O que acontece sozinho";
  - seção "Configuração única do PyPI (Carlos)": nome livre + pending publisher, com os valores de `data-model.md`;
  - "se só o PyPI falhar → Re-run failed jobs";
  - "versões no PyPI não podem ser substituídas (só *yank*)";
  - "rc não vai ao PyPI".
  - Tags: [HRI:FAIL-002] [HRI:CTRL-001]

## Phase 5: US3 — repositório público e completo (P2)

**Goal**: clone anônimo com submódulos funciona; o repositório fica público com aprovação.
**Independent test**: `git clone --recursive` por HTTPS sem credenciais + `cargo test`.

- [X] T011 [US3] Em `.gitmodules`, mudar a URL do `speckit-hri` para `https://github.com/carlosvts/speckit-hri.git` e rodar `git submodule sync`.
  - Conferir com `git ls-remote https://github.com/carlosvts/speckit-hri.git`, sem credenciais.
- [X] T012 [US3] Revisão de segredos (FR-011):
  - `git ls-files | grep -E '\.env|\.pem|id_rsa|credentials'`;
  - `git grep -nE 'ghp_|github_pat_|pypi-AgE|AKIA|BEGIN (RSA|OPENSSH) PRIVATE'`;
  - conferir `.claude/` rastreado (só skills).
  - Registrar o resultado no quickstart.
  - Tags: [HRI:PRIV-003] [HRI:PRIV-001]
- [ ] T013 [US3] Rodar fmt, clippy (os 2 crates), `cargo test`, `maturin build --release` + checagens da seção 1 do quickstart e `pytest`.
  - Commit local; **pedir aprovação** para o push; depois do push, CI verde no `main`.
  - Tags: [HRI:SAFE-001]
- [ ] T014 [US3] **Com aprovação explícita do Carlos**: `gh repo edit carlosvts/moodulator --visibility public --accept-visibility-change-consequences`, ou ele faz pela interface. Conferir com `gh repo view --json visibility`.
  - Tags: [HRI:CTRL-001]
- [ ] T015 [US3] Clone anônimo (SC-005): `git -c credential.helper= clone --recursive https://github.com/carlosvts/moodulator <tmp>`, depois `cargo test` e `pytest -rs` no clone, seguindo só o README. Registrar no quickstart.
  - Tags: [HRI:EVAL-001]

## Phase 6: Lançamento público e verificação HRI

- [ ] T016 Carlos, na conta dele no PyPI: conferir que o nome `moodulator` está livre e cadastrar o *pending publisher* (owner `carlosvts`, repo `moodulator`, workflow `release.yml`, ambiente `pypi`).
  - Se o nome estiver ocupado, parar e decidir outro nome com ele.
  - Tags: [HRI:CTRL-001]
- [ ] T017 **Com aprovação do Carlos**: versão `0.2.0` em `[workspace.package]`, `cargo check` (lock), commit e push; tag `v0.2.0` e push da tag (passo a passo do `docs/lancamento.md`). Acompanhar o workflow até o `pypi` verde.
  - Tags: [HRI:CTRL-001] [HRI:FAIL-003]
- [ ] T018 [P] Instalação limpa pelo PyPI (SC-001, TIM-001): `docker run python:3.10-slim` e `python:3.13-slim`, com `libasound2` e `time pip install moodulator`, depois `ci/smoke.py`; em x86_64 local e aarch64 (`--platform linux/arm64`, se houver emulação, ou um job manual no runner ARM).
  - Registrar os tempos no quickstart.
  - Tags: [HRI:TIM-001] [HRI:EVAL-001] [HRI:EVAL-003]
- [ ] T019 [P] Conferir a página do PyPI e o pacote (SC-002, SC-003):
  - a página mostra o README em inglês e "License: MIT";
  - as 2 wheels do PyPI têm o mesmo SHA-256 das anexadas à Release (`pip download` + `gh release download` + `sha256sum`).
  - Tags: [HRI:SAFE-002] [HRI:CTRL-002]
- [ ] T020 [P] SC-004: confirmar no `release.yml` e no histórico do ensaio 011 que tags com `-` pulam o `pypi`. Se o Carlos aprovar, fazer um ensaio `v0.2.1-rc.1` e apagar depois.
  - Tags: [HRI:FAIL-003]
- [ ] T021 [P] SAFE-001: `git diff v0.1.0 -- src/` mostra só a 012 (nada da 013 em código de áudio); os testes de engine e limitador continuam verdes.
  - Tags: [HRI:SAFE-001] [HRI:AUD-001] [HRI:AUD-002] [HRI:AUD-003] [HRI:AUD-004] [HRI:AUD-005] [HRI:AUD-006]
- [ ] T022 Um colega (ou o Carlos numa máquina limpa) instala com `pip install moodulator` e roda o exemplo do README (EVAL-002).
  - Tags: [HRI:EVAL-002]

## Phase 7: Polish

- [ ] T023 [P] Atualizar o estado:
  - `docs/marcos.md`: linha 013;
  - `docs/escopo_mvp.md`: "repositório público, licença e PyPI: **feito**";
  - `README.md` "Status": versão pública e badge do PyPI.
- [ ] T024 [P] Registrar em `docs/feedback-speckit.md` o atrito do kit: tarefas que dependem de ação externa ou de outra pessoa (contas, visibilidade) não têm marcação própria no template.
- [ ] T025 Preencher o "Resultado" do quickstart, marcar as tarefas, commit; push com aprovação.

## Dependencies & Execution Order

- **Ordem das fases**:
  - T001 → T002 → US2 (T003–T006) → US1 (T007–T010) → US3 (T011–T013) → T014 (aprovação) → T015.
  - Lançamento: T016 (Carlos) → T017 (aprovação) → T018/T019/T020 em paralelo.
  - T021 pode rodar a qualquer momento depois de T013.
  - T022 depois de T017; Polish no fim.
- **Ordens obrigatórias**:
  - T003 antes de T005 (os metadados precisam existir para a checagem da wheel).
  - T007 antes de T013 (o `readme` aponta para o arquivo).
- **Paralelas**: T004 ∥ T006; T009 ∥ T010; T018 ∥ T019 ∥ T020 ∥ T021.

## Parallel Example: US1

```text
T007 (README-pypi) e T008 (job pypi) → em paralelo: T009 (READMEs) e T010 (lancamento.md)
```

## Implementation Strategy

1. **MVP** = T001–T006: licença em todo lugar (o que mais importa juridicamente), testável localmente.
2. US1 (PyPI pronto no workflow e docs) e US3 (submódulo, segredos), checagens e commit; push com aprovação.
3. Abrir (aprovação) → PyPI (Carlos) → 0.2.0 (aprovação) → verificações.

## Cobertura HRI

| ID | Implementação | Verificação |
|---|---|---|
| SIG-001 | não se aplica (sem sensoriamento) | não se aplica |
| TIM-001 | wheels prontas, sem sdist (T008) | T018 |
| FAIL-001 | sem sdist; requisitos no README (T009) | T018 (plataforma suportada) e revisão do README |
| FAIL-002 | job separado, repetível (T008, T010) | T017 (re-run, se preciso) |
| FAIL-003 | rc pulado, logs do workflow (T008) | T020 |
| PRIV-001 | sem dados de pessoas | T012 |
| PRIV-002 | autor sem e-mail nos metadados (T002, T003) | T019 (página e METADATA) |
| PRIV-003 | trusted publishing, sem token (T008) | T012 |
| CTRL-001 | aprovações em T013, T014, T017; publicador do Carlos (T016) | T014, T017 |
| CTRL-002 | `LICENSE` + metadados (T001–T003) | T004, T019 |
| SAFE-001 | nenhuma mudança em `src/` | T021 |
| SAFE-002 | `pypi` usa os artefatos verificados (T005, T008) | T019 |
| EVAL-001/002/003 | protocolo no quickstart | T015, T018, T022 |
| AUD-001..006 | não se aplica (áudio inalterado) | T021 |
