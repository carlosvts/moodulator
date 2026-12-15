# Feature Specification: Infraestrutura da primeira versão (011-release-infra)

**Feature Branch**: `011-release-infra`

**Created**: 2026-12-15

**Status**: Draft

**Input**: User description: "Feature de infraestrutura (D-48): primeira versão distribuível do moodulator. CI no GitHub Actions a cada push e pull request (Ubuntu): cargo fmt --check, clippy nos dois crates, cargo test, maturin build + pytest (moodulator-py/tests e demo/tests); testes que precisam de áudio pulam sem dispositivo; o resultado aparece no PR. Release: ao criar a tag vX.Y.Z (SemVer 0.x, começando em 0.1.0; versão só no Cargo.toml, o CI confere que a tag bate), o CI gera wheels Linux x86_64 e aarch64 (abi3, Python >= 3.10) e as anexa a uma Release do GitHub com notas; o repositório continua privado; colegas com acesso instalam com pip a partir do arquivo, sem Rust. Cada wheel é verificada instalando num ambiente limpo e importando (x86_64: também a máquina de estados; aarch64: só importação, sem áudio). Documentação de como instalar a partir da Release e como lançar uma versão. Fora do escopo: licença, repositório público, PyPI, Windows/macOS, testes de áudio no CI."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Toda mudança é checada automaticamente (Priority: P1)

O Carlos (ou um colega) envia código para o repositório ou abre um pull request. Sem rodar nada à mão, ele vê em poucos minutos se a formatação, as checagens de qualidade e os testes de Rust, do binding Python e da demo passaram; no pull request, o resultado aparece junto da mudança.

**Why this priority**: Hoje tudo depende de lembrar de rodar `fmt/clippy/test/pytest` no WSL. Com colegas contribuindo (primeira versão), uma checagem automática evita que algo quebrado chegue ao `main`.

**Independent Test**: Enviar um commit que passa e um que quebra a formatação (num branch de teste) e conferir o resultado em cada um.

**Acceptance Scenarios**:

1. **Given** um push no `main` ou num branch, **When** as checagens terminam, **Then** o commit mostra sucesso ou falha, com o passo que falhou identificável.
2. **Given** um pull request, **When** as checagens terminam, **Then** o resultado aparece no pull request.
3. **Given** um teste que precisa de placa de som ou da música de teste (fora do repositório), **When** ele roda no CI, **Then** é pulado com motivo, sem falhar.
4. **Given** código mal formatado ou com aviso de qualidade, **When** as checagens rodam, **Then** falham.

---

### User Story 2 - Lançar uma versão com uma tag (Priority: P1)

O Carlos sobe a versão no projeto, cria a tag `v0.1.0` e a envia. Sem mais nada, uma Release aparece no GitHub com notas e com os pacotes instaláveis para Linux x86_64 e aarch64, já verificados.

**Why this priority**: É o que torna a lib distribuível para o grupo (D-48) e fecha o critério do MVP (um colega roda a demo).

**Independent Test**: Criar uma tag de ensaio (ex.: pré-lançamento) e conferir a Release, os pacotes e a verificação de cada um.

**Acceptance Scenarios**:

1. **Given** a versão do projeto em 0.1.0, **When** a tag `v0.1.0` é enviada, **Then** uma Release `v0.1.0` é criada com notas e com um pacote para cada plataforma (x86_64 e aarch64).
2. **Given** uma tag que não bate com a versão do projeto (ex.: tag `v0.2.0` com versão 0.1.0), **When** ela é enviada, **Then** nada é publicado e o motivo fica claro.
3. **Given** que as checagens da US1 falham no commit da tag, **When** a tag é enviada, **Then** nada é publicado.
4. **Given** um pacote gerado, **When** a verificação roda, **Then** ele é instalado num ambiente limpo, sem compilador, e importado (x86_64: também a máquina de estados); se falhar, nada é publicado.
5. **Given** uma tag de pré-lançamento (ex.: `v0.1.0-rc.1`), **When** ela é enviada, **Then** a Release sai marcada como pré-lançamento.

---

### User Story 3 - Um colega instala sem Rust (Priority: P1)

Um colega do grupo, com acesso ao repositório, baixa o pacote da Release para a sua máquina (PC do laboratório ou computador ARM de um robô), instala com o gerenciador de pacotes do Python e usa `import moodulator` (e a demo) sem instalar Rust nem compilar nada.

**Why this priority**: É o ponto forte do projeto (usar a lib a partir do Python sem saber Rust).

**Independent Test**: Num ambiente Linux limpo (sem Rust), seguir só a documentação e tocar uma música.

**Acceptance Scenarios**:

1. **Given** uma máquina Linux x86_64 com Python ≥ 3.10 e sem Rust, **When** o colega segue o passo a passo, **Then** instala e toca uma música.
2. **Given** um computador ARM 64 bits com Python ≥ 3.10, **When** o colega instala o pacote aarch64, **Then** `import moodulator` funciona.
3. **Given** uma máquina sem a biblioteca de áudio do sistema necessária, **When** o colega importa ou abre o player, **Then** a mensagem diz o que instalar (a documentação também).

---

### User Story 4 - Saber como lançar e como instalar (Priority: P2)

A documentação explica, em português e passo a passo, como instalar a partir da Release e como lançar uma versão (subir a versão, tag, conferir a Release), incluindo o que fazer quando algo falha.

**Why this priority**: Sem isso, só quem configurou o CI sabe lançar; colegas não sabem instalar.

**Independent Test**: Uma pessoa que não participou segue os dois roteiros sem ajuda.

**Acceptance Scenarios**:

1. **Given** a documentação, **When** alguém segue "como instalar", **Then** consegue instalar a versão mais recente.
2. **Given** a documentação, **When** o Carlos segue "como lançar", **Then** sai uma Release sem passos não escritos.

---

### Edge Cases

- Tag criada num commit que não está no `main` → a Release sai do commit da tag (documentado: lançar só a partir do `main`).
- Tag reenviada ou Release já existente para a mesma versão → não sobrescreve pacotes publicados; falha com mensagem clara.
- Falha só na plataforma aarch64 → nada é publicado (Release completa ou nenhuma).
- Push só de documentação → as checagens rodam igual (simples e previsível); duração aceitável.
- Submódulo privado do kit (`speckit-hri`) inacessível no CI → as checagens não dependem dele.
- Cota de minutos do CI (repositório privado) → as checagens precisam caber num uso mensal razoável (SC-005).
- Pull request de um branch com checagens canceladas por um push mais novo → só o resultado mais recente conta.
- Tag sem o prefixo `v` ou fora do formato de versão → ignorada pelo lançamento.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A cada push no `main` e a cada pull request (ajuste de 2026-12-15, aprovado pelo Carlos: push em qualquer branch rodava o CI em dobro num branch com PR; branch sem PR roda à mão), o sistema de integração MUST rodar: checagem de formatação, checagem de qualidade (avisos tratados como erro) do core e do binding, testes do core, construção do pacote Python e testes do binding e da demo.
- **FR-002**: O resultado MUST aparecer no commit e no pull request, com o passo que falhou identificável.
- **FR-003**: Testes que dependem de dispositivo de áudio ou da música de teste (fora do repositório) MUST ser pulados com motivo no CI, sem falhar; nenhum outro teste pode ser pulado só por estar no CI.
- **FR-004**: Enviar uma tag `vX.Y.Z` (SemVer, opcionalmente com sufixo de pré-lançamento) MUST disparar o lançamento; o lançamento MUST falhar sem publicar nada se a tag não bater com a versão única do projeto ou se as checagens do FR-001 falharem.
- **FR-005**: O lançamento MUST gerar pacotes instaláveis para Linux x86_64 e Linux aarch64, que funcionam em qualquer Python ≥ 3.10 e não exigem Rust nem compilador na máquina de quem instala.
- **FR-006**: Cada pacote MUST ser verificado antes de publicar: instalação num ambiente limpo e importação; no x86_64, também a máquina de estados (com um player falso, sem áudio). Qualquer falha impede a publicação de todos.
- **FR-007**: O lançamento MUST criar uma Release no GitHub com o nome da versão, notas geradas a partir das mudanças desde a versão anterior e os pacotes anexados; tags de pré-lançamento MUST gerar Release marcada como pré-lançamento.
- **FR-008**: Uma Release existente MUST NOT ser sobrescrita.
- **FR-009**: A versão MUST existir num só lugar no projeto (o pacote Python a lê de lá), começando em 0.1.0.
- **FR-010**: A documentação MUST explicar, em português, como instalar a partir da Release (incluindo o pré-requisito de áudio do sistema e a escolha do pacote pela plataforma) e como lançar uma versão (incluindo o que fazer quando o lançamento falha).
- **FR-011**: O repositório MUST continuar privado; nada é publicado em índices públicos.
- **FR-012**: O código da lib, do binding e da demo MUST continuar igual (só infraestrutura, versão e documentação mudam); os testes existentes continuam passando localmente.

### Key Entities

- **Checagem (CI)**: conjunto de passos que roda a cada push/PR; resultado passou/falhou por passo.
- **Versão**: número SemVer 0.x, único no projeto.
- **Tag de lançamento**: `vX.Y.Z[-pré]` que dispara o lançamento.
- **Pacote (wheel)**: arquivo instalável por plataforma (x86_64, aarch64), para Python ≥ 3.10.
- **Release**: página no GitHub com nome da versão, notas e pacotes.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: As checagens de um push terminam em ≤ 15 min (p50 ≤ 10 min) e acusam uma quebra de formatação, de qualidade ou de teste introduzida de propósito em 3 de 3 ensaios.
- **SC-002**: Da tag enviada à Release publicada, sem intervenção: ≤ 40 min.
- **SC-003**: Tag que não bate com a versão, ou falha de verificação de qualquer plataforma: 0 pacotes publicados (3 ensaios).
- **SC-004**: Numa máquina Linux x86_64 limpa, sem Rust, uma pessoa que não participou segue a documentação e toca uma música em ≤ 10 min; no aarch64 (ou na verificação do CI), `import moodulator` funciona.
- **SC-005**: Um mês típico (≈ 60 pushes e 2 lançamentos) cabe na cota gratuita de minutos do CI para repositório privado, com folga ≥ 30 %.
- **SC-006**: O Carlos lança uma versão seguindo só a documentação, sem passos não escritos.

## Assumptions

- Escopo fechado por D-48: Releases no GitHub com repositório privado; CI de Rust + Python + demo; x86_64 e aarch64; SemVer 0.x, versão única, tag = versão. Licença, repositório público, PyPI e Windows/macOS ficam para depois.
- Colegas têm acesso ao repositório (convidados) e baixam o pacote pela página da Release.
- A biblioteca de áudio do sistema (ALSA) é pré-requisito da máquina de quem instala, como hoje; se ela vai dentro do pacote ou não é decisão do plano (com o risco de não achar os plugins de áudio do sistema).
- A forma de gerar o aarch64 (compilação cruzada ou emulação) e o ambiente de build compatível com várias distribuições ficam para o plano.
- O submódulo do kit (`speckit-hri`) não é necessário para construir nem testar.
- A cota gratuita de minutos do plano atual do GitHub vale para o repositório privado; o plano confirma os números.
- Áudio e câmera não são testados no CI; a escuta e a demo ao vivo continuam manuais (Carlos).

## Human-Robot Interaction *(mandatory)*

### Interaction Context *(Principles I, VIII)*

- **People**: o Carlos (lança) e colegas do grupo (instalam e contribuem); nenhuma pessoa é sensoriada por esta feature.
- **Setting**: repositório no GitHub, máquinas do laboratório e computadores de robôs.
- **Duration & frequency**: checagens a cada push; lançamentos ocasionais (poucos por mês).
- **Vulnerable groups**: nenhum; a feature não interage com quem ouve a música.

### Signal Contract *(Principles III, IV)*

| ID | Sensed (what, from whom) | Inferred state (+ confidence) | Output effect | When missing / out of range |
|----|--------------------------|-------------------------------|---------------|-----------------------------|
| **SIG-001** | Push, pull request e tag enviados por quem contribui | Não se aplica: eventos explícitos, sem inferência | Checagens; lançamento para tags válidas | Tag fora do formato → ignorada; tag ≠ versão → lançamento falha com motivo |

### Timing & Pacing *(Principle V)*

- **TIM-001**: Checagens de um push em ≤ 15 min (SC-001); lançamento completo em ≤ 40 min (SC-002). Nenhuma mudança no tempo real do áudio.

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Qualquer falha de checagem, de construção ou de verificação impede a publicação (tudo ou nada) e deixa claro o passo que falhou.
- **FAIL-002**: Falta de dispositivo de áudio ou da música no CI resulta em teste pulado com motivo, nunca em falha nem em sucesso falso de um teste que não rodou sem avisar.
- **FAIL-003**: Na máquina do colega, falta da biblioteca de áudio do sistema gera mensagem com o que instalar.

### Privacy & Consent *(Principle II)*

- **PRIV-001**: O repositório e as Releases continuam privados; nada vai para índices públicos.
- **PRIV-002**: O CI não usa nem guarda dados de pessoas: nenhum vídeo, imagem ou gravação entra no repositório ou nos artefatos (as pastas de vídeos e modelos da demo continuam fora do git); a música de teste também fica fora.
- **PRIV-003**: Segredos do CI limitados ao necessário para criar a Release no próprio repositório; nada exposto em logs.

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: Só uma tag enviada por quem tem acesso dispara um lançamento; nada é publicado por push comum. Uma Release pode ser apagada à mão pelo Carlos.
- **CTRL-002**: Cada checagem e lançamento mostra o que rodou, o que foi pulado (e por quê) e o resultado.

### Safety Limits *(Principle I)*

- **SAFE-001**: Os pacotes publicados contêm exatamente o código testado (mesmo commit da tag, checagens verdes); os limites de segurança da lib (teto de volume, limitador, faixas) não mudam.
- **SAFE-002**: Nenhum pacote é publicado sem verificação de instalação e importação em cada plataforma.

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: Ensaio de lançamento com uma tag de pré-lançamento (SC-002, SC-003) e checagens com quebras de propósito (SC-001).
- **EVAL-002**: Um colega (ou o Carlos numa máquina limpa) instala seguindo só a documentação (SC-004); o Carlos lança seguindo só a documentação (SC-006).
- **EVAL-003**: Critério: SC-001..SC-006 atendidos.

### Audio Output *(hri-audio)*

- **Listening setup**: inalterado; o CI não toca som.
- **AUD-001** *(I)*: Teto de volume e limitador inalterados nos pacotes (mesmo código testado).
- **AUD-002** *(I, V)*: Sem mudança no caminho de áudio; o pacote instalado se comporta como o build local (verificado pela escuta do Carlos com o pacote da Release).
- **AUD-003** *(VI)*: Sem a biblioteca de áudio do sistema ou sem dispositivo, os erros continuam os de hoje (mensagem clara, `DeviceError`).
- **AUD-004** *(V)*: Latência do core inalterada.
- **AUD-005** *(III, VIII)*: Não se aplica: a feature não infere estados nem muda o mapeamento.
- **AUD-006** *(I, II)*: Não se aplica: nada muda no que quem está perto ouve.
