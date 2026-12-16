# Implementation Plan: Abrir o projeto

**Branch**: `013-public-release` (sem branch git; trabalho na `main`) | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/013-public-release/spec.md`

## Summary

A 013 abre o projeto em quatro frentes:

- **Licença MIT**: `LICENSE` na raiz, uma cópia idêntica no pacote Python (vai dentro das wheels) e a licença declarada nos metadados Cargo e PyPI.
- **Publicação no PyPI** por trusted publishing: um job `pypi` no `release.yml`, depois da Release, só para tags finais e com as mesmas wheels verificadas.
- **Página do PyPI**: README curto em inglês.
- **Repositório completo para quem clona**: submódulo por HTTPS.

Depois de tudo isso no `main` com o CI verde, o Carlos aprova a troca de visibilidade, configura o PyPI e lança a 0.2.0. As decisões estão em [research.md](research.md).

## Technical Context

**Language/Version**: Rust 2024; Python ≥ 3.10; GitHub Actions

**Primary Dependencies**:
- Nada novo no código.
- Action nova: `pypa/gh-action-pypi-publish@release/v1` (oficial da PyPA, mantém a regra "actions oficiais, versões fixas" do 011).

**Storage**: N/A

**Testing**:
- `test_api.py`: as duas cópias do `LICENSE` são iguais.
- `ci/verify-wheel.sh`: a wheel contém `LICENSE` e os metadados `License-Expression: MIT`.
- CI atual.
- Instalação pelo PyPI depois do lançamento.

**Target Platform**: Linux x86_64/aarch64 (como no 011)

**Project Type**: infraestrutura de distribuição + documentação

**Performance Goals**: instalação pronta em < 2 min (SC-001); o lançamento continua por volta de ~5 min, mais ~1 min do PyPI.

**Constraints**:
- Sem segredo guardado.
- Nada de áudio muda.
- Ações externas (visibilidade, PyPI, tag, push) só com aprovação do Carlos.

**Scale/Scope**:
- 2 arquivos de licença.
- Metadados em 3 manifestos.
- 1 README novo.
- 1 job no workflow.
- 1 linha em `.gitmodules`.
- Docs: README, `moodulator-py/README`, `lancamento.md`, `marcos.md`, `escopo_mvp.md`, `decisoes.md`.

## Constitution Check

- **I. Wellbeing & Safety** — pass: nenhum código de áudio muda (SAFE-001); o pacote publicado é o verificado (SAFE-002).
- **II. Privacy & Consent** — pass: nenhum dado de pessoa; nenhum e-mail novo nos metadados; o histórico é mantido por decisão explícita do Carlos (PRIV-002); sem segredos (PRIV-003).
- **III. Inferred State Uncertain** — pass: não se aplica (sem inferência).
- **IV. Explicit Signal Contracts** — pass: contrato de distribuição em `contracts/distribution.md`.
- **V. Timing Is a Requirement** — pass: não muda tempos de áudio; instalação < 2 min (TIM-001).
- **VI. Graceful, Legible Failure** — pass: plataforma sem wheel → erro padrão do pip; falha no PyPI → repetível sem refazer a tag (FAIL-001..003).
- **VII. Transparency & Control** — pass: visibilidade, PyPI e tag ficam com o Carlos (CTRL-001); licença e origem visíveis (CTRL-002).
- **VIII. Evaluate With People** — pass: instalação limpa + clone anônimo (EVAL-001..003).

Re-check pós-design: nenhuma violação. Fica um risco aceito pelo Carlos: o histórico com as músicas removidas e o e-mail.

## Project Structure

### Documentation (this feature)

```text
specs/013-public-release/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/distribution.md
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
LICENSE                          # NOVO: MIT, Copyright (c) 2026 Carlos Vinícius
Cargo.toml                       # [workspace.package] license/repository; core: description, readme, keywords, categories; versão 0.2.0 no lançamento
.gitmodules                      # speckit-hri por HTTPS
.github/workflows/release.yml    # job pypi (needs: release; só tags sem '-'; id-token: write; environment: pypi)
ci/verify-wheel.sh               # confere LICENSE e License-Expression dentro da wheel
moodulator-py/
├── LICENSE                      # NOVO: cópia idêntica (vai na wheel)
├── README-pypi.md               # NOVO: página do PyPI, em inglês
├── Cargo.toml                   # license.workspace, repository.workspace
├── pyproject.toml               # readme, license, license-files, authors, keywords, classifiers, urls
├── README.md                    # instalação: pip install moodulator primeiro
└── tests/test_api.py            # LICENSE da raiz == do pacote
README.md                        # instalação via pip; seção License
docs/lancamento.md               # passo do PyPI + configuração única
docs/{marcos,escopo_mvp,decisoes}.md
```

**Structure Decision**: sem módulos novos. Tudo é metadado, workflow e documentação.

## Complexity Tracking

Sem violações.

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-xxx)*

| Stage | Input (type, units, rate) | Output (type, units, rate) | Component | Spec IDs |
|-------|---------------------------|----------------------------|-----------|----------|
| Não se aplica | — | — | — | SIG-001 (feature de distribuição; não sensoria nem infere nada) |

**Missing / out-of-range handling**: não se aplica.

### Timing Budget *(TIM-xxx)*

| Stage | Budget | Measured how (metric, percentile) | Spec IDs |
|-------|--------|-----------------------------------|----------|
| `pip install moodulator` + exemplo | < 2 min | cronômetro numa máquina ou container limpo, x86_64 e aarch64 | TIM-001 |
| **End-to-end** | **< 2 min** | idem | TIM-001 |

**Pacing/smoothing**: não se aplica.

### Failure Handling *(FAIL-xxx)*

| Failure | Detection | Fallback behavior | Recovery | Surfaced to person how | Spec IDs |
|---------|-----------|-------------------|----------|------------------------|----------|
| Plataforma sem wheel | pip não acha wheel compatível | nada é instalado | usar Linux x86_64/aarch64 | erro padrão do pip | FAIL-001 |
| PyPI recusa ou cai | job `pypi` falha | a Release do GitHub fica | re-run do job | estado do workflow + log | FAIL-002, FAIL-003 |
| Versão repetida no PyPI | PyPI recusa o arquivo | nada sobrescrito | subir a versão | log do job | FAIL-002 |
| Tag rc | `-` no nome | job `pypi` pulado | — | job "skipped" | FAIL-003 |

### Safety Enforcement *(SAFE-xxx)*

- **Where limits are enforced**: inalterado (`player`/`engine`/`limiter`).
- **Limit values**: inalterados.
- **How verified**:
  - `git diff` sem mudança em `src/` (SAFE-001).
  - O job `pypi` baixa os artefatos do `build`, os mesmos que o `verify` testou (SAFE-002).

### Data Handling *(PRIV-xxx)*

- **Data flow**: código e wheels vão para o GitHub (público) e o PyPI.
- **Storage & retention**:
  - Versões no PyPI são permanentes (podem ser "yanked", não apagadas).
  - O histórico do git fica como está (decisão do Carlos).
- **Consent & indicators**: a abertura é aprovada explicitamente pelo Carlos (FR-010).

### Control & Transparency *(CTRL-xxx)*

- **Pause/stop path**:
  - A publicação só acontece com uma tag final.
  - O ambiente `pypi` permite exigir aprovação manual no GitHub, se o Carlos quiser (opcional, configuração dele).
- **State exposure**: a licença aparece na página do GitHub (detectada pelo `LICENSE`), na página do PyPI e nos metadados.

### Evaluation Plan *(EVAL-xxx)*

- **Protocol**: depois do lançamento, `pip install moodulator` em containers limpos (x86_64 e aarch64 no CI, ou à mão) e numa máquina do Carlos ou de um colega. Clone anônimo com submódulos e testes.
- **Instruments**: tempo de instalação; checklist do quickstart.
- **Instrumentation needed in the system**: nenhuma.

### Audio Pipeline *(hri-audio)*

- **Format & device**: inalterados.
- **Output latency**: inalterada.
- **Real-time constraints**: inalteradas.
- **Level limiting** *(AUD-001)*: inalterado.
- **Smoothing** *(AUD-002)*: inalterado.
- **Underrun handling** *(AUD-003)*: inalterado.
- **Mapping** *(AUD-005)*: não se aplica.
