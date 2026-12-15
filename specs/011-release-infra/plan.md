# Implementation Plan: Infraestrutura da primeira versão

**Branch**: `011-release-infra` | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/011-release-infra/spec.md`

## Summary

São dois workflows no GitHub Actions:
- **`ci.yml`:** roda a cada push e PR, checando Rust, binding e demo.
- **`release.yml`:** roda numa tag `vX.Y.Z`. Confere a versão, reaproveita o CI, gera wheels `manylinux_2_28` para x86_64 e aarch64 (runner ARM nativo; ALSA do sistema, não empacotada), verifica cada wheel em Pythons limpos e cria a Release privada com notas.

No código, as mudanças são pequenas:
- a versão passa a morar no workspace;
- o `__init__.py` dá uma dica clara quando falta a `libasound`.

Os docs ganham o passo a passo de instalação e de lançamento.

## Technical Context

**Language/Version**: YAML (GitHub Actions); Python ≥ 3.10 (verificação); Rust stable (edition 2024)

**Primary Dependencies**: só do CI, todas com versão fixada:
- `actions/checkout@v4`, `actions/upload-artifact@v4` e `actions/download-artifact@v4`;
- `dtolnay/rust-toolchain@stable` e `Swatinem/rust-cache@v2`;
- `PyO3/maturin-action@v1`;
- containers `manylinux_2_28` e `python:3.x-slim`;
- `gh`.

Nada novo na lib.

**Storage**: artefatos do Actions (7 dias) e Releases do GitHub

**Testing**:
- os workflows rodam a suíte existente;
- `ci/smoke.py` testa a wheel instalada;
- os ensaios do quickstart cobrem o resto.

**Target Platform**: wheels para Linux x86_64 e aarch64 com glibc ≥ 2.28 e `libasound.so.2`; runners `ubuntu-latest` e `ubuntu-24.04-arm`

**Project Type**: infraestrutura de build/release de uma biblioteca

**Performance Goals**: checagens ≤ 15 min (p50 ≤ 10); da tag à Release ≤ 40 min

**Constraints**:
- repositório privado: cota de 2.000 min/mês, com folga ≥ 30 %;
- sem segredos extras;
- tudo ou nada no lançamento.

**Scale/Scope**: 2 workflows, 1 script de fumaça, 1 doc novo, ajustes em 3 docs, 2 `Cargo.toml` e o `__init__.py`

## Constitution Check

- **I. Wellbeing & Safety** — pass: a wheel publicada contém o código testado (mesmo commit, checagens verdes), e os limites de volume e o limitador não mudam (SAFE-001/002, AUD-001).
- **II. Privacy & Consent** — pass: o repo e as Releases continuam privados; nenhum vídeo, modelo ou música no git nem nos artefatos; só o `GITHUB_TOKEN`, com `write` apenas no job `release` (PRIV-001..003).
- **III. Inferred State Uncertain** — pass (não se aplica): sem inferência (SIG-001, AUD-005).
- **IV. Explicit Signal Contracts** — pass: `contracts/workflows.md` define gatilhos, formato da tag e falhas.
- **V. Timing Is a Requirement** — pass: orçamento de tempo do CI abaixo; o áudio não muda (TIM-001, AUD-004).
- **VI. Graceful, Legible Failure** — pass: tudo ou nada, passo que falhou visível, pulados com motivo, dica de ALSA (FAIL-001..003, AUD-003).
- **VII. Transparency & Control** — pass: só uma tag dispara o lançamento; os logs mostram o que rodou e o que pulou; uma Release pode ser apagada à mão (CTRL-001/002).
- **VIII. Evaluate With People** — pass: ensaios de lançamento, mais instalação e lançamento seguindo só os docs (EVAL-001..003).

Re-check pós-design: a wheel depende da `libasound` do sistema (não é manylinux "pura"), uma decisão consciente, já que o PyPI está fora do escopo (R1). Nenhuma violação.

## Project Structure

### Documentation (this feature)

```text
specs/011-release-infra/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/workflows.md
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
.github/workflows/
├── ci.yml                         # push/PR/workflow_call: jobs rust e python
└── release.yml                    # tag: version → ci → build (matriz) → verify (matriz) → release
ci/
└── smoke.py                       # teste de fumaça da wheel instalada (sem áudio)
Cargo.toml                         # [workspace.package] version = "0.1.0"; core: version.workspace = true
moodulator-py/Cargo.toml           # version.workspace = true
moodulator-py/python/moodulator/__init__.py   # dica de ALSA no ImportError
docs/lancamento.md                 # novo: como lançar e o que fazer quando falha
moodulator-py/README.md            # "Instalar a partir da Release"
README.md                          # badge de CI + link de instalação
docs/arquitetura.md                # seção CI e lançamento
```

**Structure Decision**: workflows padrão do GitHub em `.github/workflows/`; scripts do CI em `ci/` (fora da lib e da wheel).

## Complexity Tracking

Sem violações.

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-xxx)*

| Stage | Input | Output | Component | Spec IDs |
|-------|-------|--------|-----------|----------|
| Push/PR | commit enviado | checagens `rust` + `python` | `ci.yml` | SIG-001 |
| Tag | `vX.Y.Z[-pré]` enviada | conferência de versão | `release.yml` (`version`) | SIG-001 |
| Build | commit da tag, checagens verdes | 2 wheels (artefatos) | `release.yml` (`build`) | SIG-001 |
| Verificação | wheels | instalação + fumaça em Pythons limpos | `release.yml` (`verify`), `ci/smoke.py` | SIG-001, SAFE-002 |
| Publicação | tudo verde | Release com notas e wheels | `release.yml` (`release`) | SIG-001 |

**Missing / out-of-range handling**:
- uma tag fora do padrão não dispara nada;
- tag ≠ versão faz o job `version` falhar;
- uma Release existente faz o `release` falhar sem sobrescrever.

### Timing Budget *(TIM-xxx)*

| Stage | Budget | Measured how | Spec IDs |
|-------|--------|--------------|----------|
| Job `rust` | ≤ 8 min (cache) | duração no Actions | TIM-001 |
| Job `python` (em paralelo) | ≤ 8 min | duração no Actions | TIM-001 |
| Checagens (máximo dos dois) | ≤ 15 min; p50 ≤ 10 | 3+ pushes | TIM-001, SC-001 |
| Lançamento: version + ci + build + verify + release | ~1 + 10 + 10 + 4 + 1 ≈ 26 min (≤ 40) | ensaio com `-rc.1` | TIM-001, SC-002 |

A soma (~26 min) fica abaixo de 40 min mesmo com a primeira execução sem cache (+~8 min).

### Failure Handling *(FAIL-xxx)*

| Failure | Detection | Fallback | Recovery | Surfaced | Spec IDs |
|---------|-----------|----------|----------|----------|----------|
| Checagem, build ou verificação falha | `needs` em cadeia | nada é publicado | corrigir, apagar a tag e lançar de novo (`docs/lancamento.md`) | job vermelho com o passo | FAIL-001 |
| Sem dispositivo ou música no CI | `DeviceError` / arquivo ausente | `pytest.skip` com motivo | — | `pytest -rs` lista os pulados | FAIL-002 |
| Falta `libasound` na máquina do colega | `ImportError` citando `libasound` | relança com a dica de instalação | instalar o pacote do sistema | mensagem + doc | FAIL-003 |

### Safety Enforcement *(SAFE-xxx)*

- **Where limits are enforced**:
  - `needs` do `release.yml`: `release` só roda depois de `version`, `ci`, `build` e `verify` de todas as plataformas;
  - `gh release create --verify-tag` usa o commit da tag.
- **Limit values**: nenhum limite de áudio muda (SAFE-001, AUD-001).
- **How verified**:
  - ensaios do quickstart (tag errada, Release repetida);
  - `ci/smoke.py` em cada plataforma e em 2 Pythons (SAFE-002).

### Data Handling *(PRIV-xxx)*

- **Data flow**: só código e wheels. `musics/`, `demo/videos/` e `demo/models/` continuam fora do git e, por isso, fora do CI (PRIV-002).
- **Storage & retention**: artefatos por 7 dias; Releases privadas até alguém apagar (PRIV-001).
- **Consent & indicators**: não se aplica (nenhuma pessoa é sensoriada). Segredos: só o `GITHUB_TOKEN`, com o mínimo de permissão (PRIV-003).

### Control & Transparency *(CTRL-xxx)*

- **Pause/stop path** (CTRL-001):
  - só uma tag dispara o lançamento;
  - um workflow pode ser cancelado pela página do Actions;
  - uma Release ou tag pode ser apagada à mão.
- **State exposure** (CTRL-002):
  - status por job e por passo no commit e no PR;
  - `pytest -rs` lista os pulados;
  - o log do `--auditwheel warn` mostra a dependência da `libasound`.

### Evaluation Plan *(EVAL-xxx)*

- **Protocol**: os ensaios do quickstart (EVAL-001); instalação limpa e lançamento do 0.1.0 pelo Carlos seguindo só os docs (EVAL-002).
- **Instruments**: SC-001..SC-003 e SC-005 pelos logs e durações do Actions; SC-004 e SC-006 por uso. Critério: SC-001..SC-006 atendidos (EVAL-003).
- **Instrumentation needed**: nenhuma além do Actions.

### Audio Pipeline *(hri-audio)*

- **Format & device**: inalterado. A wheel usa a ALSA do sistema, então os plugins PipeWire/Pulse continuam funcionando (R1).
- **Output latency** *(AUD-004)*: inalterada (mesmo código, mesmo build `--release`).
- **Real-time constraints**: inalteradas.
- **Level limiting** *(AUD-001)*: inalterado; a wheel é o código testado.
- **Smoothing** *(AUD-002)*: inalterado. O Carlos ouve com a wheel da Release (quickstart 3).
- **Underrun handling** *(AUD-003)*: inalterado; sem ALSA, a dica de instalação; sem dispositivo, o `DeviceError` de hoje.
- **Mapping** *(AUD-005, AUD-006)*: não se aplica (nada muda no mapeamento nem no que se ouve).
