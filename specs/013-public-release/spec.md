# Feature Specification: Abrir o projeto (013-public-release)

**Feature Branch**: `013-public-release`

**Created**: 2026-12-16

**Status**: Draft

**Input**: User description: "Abrir o projeto: deixar o repositório público, com licença e instalação pelo PyPI. Decisões do Carlos: licença MIT (permite distribuir, mas exige o crédito ao autor); o histórico do git fica como está (sem reescrever, mantendo os arquivos antigos e o e-mail dos commits); distribuição pelo PyPI (publicado pelo CI na tag, sem token guardado) além das wheels na Release do GitHub; só a licença e os metadados, sem CONTRIBUTING, SECURITY, código de conduta nem templates de issue."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Qualquer pessoa instala com um comando (Priority: P1)

Alguém de fora do grupo (ou um colega sem acesso ao repositório privado) quer usar a lib. Roda `pip install moodulator` numa máquina Linux x86_64 ou aarch64 com Python ≥ 3.10 e a biblioteca de som do sistema, sem Rust, e `import moodulator` funciona.

**Why this priority**: É o objetivo de abrir o projeto: o grupo e qualquer pesquisador usarem pelo Python (D-02) sem pedir acesso.

**Independent Test**: Num ambiente limpo, `pip install moodulator` (do índice público) e rodar o exemplo mínimo do README.

**Acceptance Scenarios**:

1. **Given** Linux x86_64 ou aarch64, Python ≥ 3.10 e a biblioteca de som do sistema, **When** a pessoa roda `pip install moodulator`, **Then** instala uma versão pronta, sem compilar nada, e `import moodulator` funciona.
2. **Given** uma plataforma sem pacote pronto (Windows, macOS, Linux 32 bits), **When** a pessoa tenta instalar, **Then** o pip falha com a mensagem padrão de "nenhuma versão compatível", sem tentar compilar nem instalar algo quebrado.
3. **Given** uma tag de versão nova, **When** o lançamento termina, **Then** a mesma versão está no índice público e na Release do GitHub, com as mesmas wheels.

---

### User Story 2 - Usar e redistribuir com segurança jurídica, creditando o autor (Priority: P1)

Quem encontra o projeto sabe, sem perguntar, que pode usar, modificar e redistribuir o código (inclusive em outros projetos), desde que mantenha o aviso de copyright do Carlos e o texto da licença.

**Why this priority**: Sem licença, código público continua "todos os direitos reservados": ninguém pode usar legalmente. O crédito ao autor é exigência do Carlos.

**Independent Test**: Conferir que o repositório, o pacote do índice e cada wheel trazem a licença MIT com o aviso de copyright do Carlos, e que os metadados dos pacotes declaram MIT.

**Acceptance Scenarios**:

1. **Given** o repositório público, **When** alguém abre a página, **Then** vê a licença MIT identificada e o arquivo de licença com "Copyright (c) 2026 Carlos Vinícius".
2. **Given** uma wheel baixada do índice ou da Release, **When** alguém inspeciona o pacote, **Then** encontra o texto da licença e o campo de licença MIT nos metadados.
3. **Given** o README, **When** alguém lê até o fim, **Then** encontra a seção de licença dizendo que é MIT e que redistribuições devem manter o aviso.

---

### User Story 3 - O repositório fica público e completo (Priority: P2)

O repositório passa de privado a público. Quem clona consegue rodar os testes e o build com o que está documentado, incluindo o kit de specs que o projeto usa.

**Why this priority**: Abrir o código é o pedido; a instalação pelo índice (US1) funciona mesmo antes disso, mas a referência do pacote aponta para o repositório.

**Independent Test**: Sem nenhuma credencial do Carlos, clonar o repositório (com submódulos), rodar os testes do core e o `pytest` seguindo o README.

**Acceptance Scenarios**:

1. **Given** o repositório público, **When** uma pessoa sem credenciais clona com submódulos, **Then** o clone completa (os submódulos também são acessíveis sem chave).
2. **Given** o clone, **When** a pessoa segue a seção de desenvolvimento do README, **Then** os testes do core e do binding rodam (os que precisam de som ou da música pulam com motivo).
3. **Given** a mudança de visibilidade, **When** ela acontece, **Then** o CI e o lançamento continuam funcionando como antes.

---

### Edge Cases

- **Nome no índice público já ocupado**: o lançamento não pode publicar com outro nome sem decisão do Carlos; o plano confere a disponibilidade antes.
- **Tag que já existe no índice** (ex.: relançar a mesma versão): o índice recusa e o lançamento falha de forma clara, sem quebrar a Release do GitHub já criada. A ordem dos passos é definida no plano.
- **Publicação no índice falha depois da Release do GitHub**: a Release fica e a publicação pode ser repetida sem refazer a tag.
- **A versão 0.1.0 já existe só na Release do GitHub**: a primeira versão no índice público é a próxima (0.2.0, que já inclui a detecção de BPM da 012).
- **Histórico com arquivos antigos** (as músicas `musics/` removidas em 2026-12-15) e e-mail nos commits: ficam como estão, por decisão do Carlos (ver Assumptions).
- **Documentos em português** (specs, docs, comentários): ficam como estão; o README principal já está em inglês.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: O repositório MUST ter um arquivo de licença MIT na raiz, com "Copyright (c) 2026 Carlos Vinícius".
- **FR-002**: Os metadados do core Rust, do binding e do pacote Python MUST declarar a licença MIT, o link do repositório e uma descrição atual (inclui efeitos e detecção de BPM). O pacote Python MUST ter README, palavras-chave e classificadores (Linux, Python 3, licença).
- **FR-003**: Cada wheel e o pacote publicado MUST incluir o texto da licença.
- **FR-004**: O README MUST ter uma seção de licença e trocar a instalação principal para `pip install moodulator`, mantendo a opção de baixar da Release.
- **FR-005**: Ao enviar uma tag de versão, o CI MUST publicar no índice público as mesmas wheels verificadas da Release, sem segredo de longa duração guardado no repositório (autenticação de curta duração emitida para o próprio CI).
- **FR-006**: A publicação no índice MUST só acontecer depois de todos os passos atuais do lançamento passarem (versão, CI, build, verificação), e MUST poder ser repetida sem refazer a tag se só ela falhar.
- **FR-007**: Lançamentos de teste (tags com sufixo, ex.: `-rc.1`) MUST NOT ir para o índice público principal.
- **FR-008**: Os submódulos MUST ser clonáveis sem credenciais.
- **FR-009**: A documentação de lançamento MUST descrever a configuração única do índice (feita pelo Carlos na conta dele) e o novo passo de publicação.
- **FR-010**: O repositório MUST ficar público só depois de FR-001 a FR-009 estarem no `main` com o CI verde, e a mudança de visibilidade MUST ser feita com aprovação explícita do Carlos.
- **FR-011**: Uma revisão do conteúdo atual do repositório MUST confirmar que não há segredos (tokens, chaves, senhas) em arquivos rastreados antes de abrir.

### Key Entities

- **Licença**: texto MIT + aviso de copyright do autor; aparece no repositório, nos metadados e dentro de cada pacote.
- **Pacote publicado**: o mesmo conjunto de wheels da Release (x86_64 e aarch64), com nome `moodulator` e a versão do workspace.
- **Publicador confiável**: a configuração no índice que autoriza só o workflow de lançamento deste repositório a publicar.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Numa máquina Linux limpa (x86_64 e aarch64), `pip install moodulator` + o exemplo mínimo do README funcionam em menos de 2 minutos, sem compilar.
- **SC-002**: 100 % dos artefatos distribuídos (wheels no índice e na Release) contêm o texto da licença com o aviso de copyright.
- **SC-003**: O lançamento de uma versão publica no índice e na Release a partir de uma única tag, sem passos manuais além dos já documentados.
- **SC-004**: Uma tag de teste (`-rc`) não aparece no índice público principal.
- **SC-005**: Uma pessoa sem credenciais clona o repositório com submódulos e roda os testes seguindo só o README.
- **SC-006**: Nenhum segredo encontrado nos arquivos rastreados na revisão antes de abrir.

## Assumptions

- **Histórico mantido como está** (decisão do Carlos): os arquivos de música removidos em 2026-12-15 continuam acessíveis no histórico do git e o e-mail do Carlos aparece nos commits. O Carlos foi informado do risco de direitos autorais da música e do e-mail público, e escolheu não reescrever.
- Só licença e metadados: sem CONTRIBUTING, SECURITY, código de conduta nem templates de issue (decisão do Carlos); podem vir depois.
- O Carlos cria a conta no índice público, confere o nome `moodulator` e cadastra o publicador confiável; o agente não cria contas nem digita credenciais.
- A primeira versão no índice é a 0.2.0 (inclui a 012). A 0.1.0 fica só na Release do GitHub.
- crates.io, Windows e macOS continuam fora do escopo.
- A visibilidade é trocada pelo Carlos (ou pelo agente, com aprovação explícita, no fim).

## Human-Robot Interaction *(mandatory)*

### Interaction Context *(Principles I, VIII)*

- **People**: pesquisadores e desenvolvedores que instalam a lib; nenhuma pessoa é sensoriada por esta feature.
- **Setting**: máquinas de desenvolvimento e de laboratório (Linux).
- **Duration & frequency**: instalação ocasional; lançamento a cada versão.
- **Vulnerable groups**: nenhum.

### Signal Contract *(Principles III, IV)*

| ID | Sensed (what, from whom) | Inferred state (+ confidence) | Output effect | When missing / out of range |
|----|--------------------------|-------------------------------|---------------|-----------------------------|
| **SIG-001** | Não se aplica: a feature é de distribuição, não sensoria nem infere nada | Não se aplica | Não se aplica | Não se aplica |

### Timing & Pacing *(Principle V)*

- **TIM-001**: Não muda nenhum tempo do áudio nem da API; a instalação pronta (sem compilar) fica abaixo de 2 min (SC-001).

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Plataforma sem pacote → erro padrão do pip, nada é instalado quebrado (US1-2).
- **FAIL-002**: Falha na publicação → a Release do GitHub continua valendo e a publicação pode ser repetida (FR-006).
- **FAIL-003**: Falhas aparecem no log do CI e no estado do workflow, como hoje.

### Privacy & Consent *(Principle II)*

- **PRIV-001**: Nenhum dado de pessoas é coletado ou publicado pela lib. A demo continua sem gravar nem enviar imagens.
- **PRIV-002**: O que fica público do autor: nome no aviso de copyright e nos metadados (escolha do Carlos), e o e-mail já presente no histórico (mantido por decisão dele). Nenhum e-mail novo é adicionado aos metadados.
- **PRIV-003**: Nenhum segredo vai para o repositório; a publicação usa autenticação de curta duração do CI (FR-005, FR-011).

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: Abrir o repositório e cada publicação são ações explícitas do Carlos (tag e aprovação da visibilidade).
- **CTRL-002**: Licença, versão e origem do pacote ficam visíveis no repositório, no índice e nos metadados.

### Safety Limits *(Principle I)*

- **SAFE-001**: Nenhuma mudança nos limites de áudio (teto de volume, limitador, faixas); a feature não toca no código de áudio.
- **SAFE-002**: O pacote publicado é byte a byte o que a verificação testou (as mesmas wheels).

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: Um colega (ou o Carlos numa máquina limpa) instala pelo índice e roda o exemplo (SC-001).
- **EVAL-002**: Amostra pequena (1–2 pessoas); serve de sanidade, não de estudo.
- **EVAL-003**: Critério: SC-001, SC-005 atendidos.

### Audio Output *(hri-audio)*

- **Listening setup**: inalterado.
- **AUD-001** *(I)*: Não se aplica: nenhuma mudança no áudio (SAFE-001).
- **AUD-002** *(I, V)*: Não se aplica (idem).
- **AUD-003** *(VI)*: Não se aplica (idem).
- **AUD-004** *(V)*: Não se aplica (idem).
- **AUD-005** *(III, VIII)*: Não se aplica: sem mapeamento de estado.
- **AUD-006** *(I, II)*: Não se aplica (idem).
