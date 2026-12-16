# Feature Specification: Detecção automática de BPM (012-bpm-detection)

**Feature Branch**: `012-bpm-detection`

**Created**: 2026-12-16

**Status**: Draft

**Input**: User description: "Detecção automática de BPM (pós-marco 6). Hoje set_bpm só funciona se o usuário informa o BPM original nas PlayerOptions; senão dá BpmUnknownError. Decisões do Carlos: (1) Ao abrir a música, se bpm não foi informado, a lib estima um BPM global da música (uma vez, fora do caminho de tempo real do áudio), e set_bpm passa a funcionar com o valor estimado; o BPM informado pelo usuário sempre vence a estimativa. O status mostra o BPM e se ele foi informado ou detectado, com a confiança da estimativa. (2) Se a estimativa não tiver confiança suficiente (fala, som ambiente, música sem pulso claro, andamento que muda), o BPM fica desconhecido: set_bpm continua dando BpmUnknownError e aparece um aviso único com o prefixo MOODULATOR[WARN]; nunca inventa um BPM. (3) Escopo: um BPM global por música, faixa 60–200 BPM; sem posição das batidas (beat grid) e sem andamento variável ao longo da música (ideias futuras). Disponível em Rust e em Python (mesmos nomes). Abrir a música não pode ficar perceptivelmente mais lento para uma música típica de ~4 min. Fora do escopo: beat grid, andamento variável, detecção em tempo real durante a reprodução, mudanças na demo."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Mudar o BPM sem saber o BPM original (Priority: P1)

Quem programa (ou o robô) abre uma música qualquer sem informar o BPM e pede "toque a 100 BPM". Hoje isso falha com "BPM original desconhecido". Com a feature, a lib estima o andamento da música ao abrir e o pedido funciona: a música passa a tocar a ~100 BPM.

**Why this priority**: É o motivo da feature: tirar do usuário a tarefa de descobrir e digitar o BPM de cada música.

**Independent Test**: Abrir uma faixa com pulso claro e BPM conhecido, sem informar o BPM; conferir que o BPM estimado está próximo do conhecido e que pedir um BPM-alvo muda a velocidade na proporção certa.

**Acceptance Scenarios**:

1. **Given** uma música com pulso claro, aberta sem BPM informado, **When** a abertura termina, **Then** o status mostra um BPM estimado, a origem "detectado" e a confiança.
2. **Given** o BPM estimado E, **When** o usuário pede o BPM-alvo A, **Then** a velocidade passa a A/E, como já acontece com o BPM informado.
3. **Given** a mesma música aberta duas vezes, **When** cada abertura termina, **Then** a estimativa é a mesma nas duas.

---

### User Story 2 - Nunca inventar um BPM (Priority: P1)

O usuário abre um áudio sem pulso claro (fala, som ambiente, silêncio, música de andamento livre). A lib não deve "chutar" um BPM: fica desconhecido, avisa uma vez e o pedido de BPM falha como hoje, com mensagem clara. Quem usa a lib pode então informar o BPM ou usar velocidade direto.

**Why this priority**: Princípio III (estimativa é incerta) e VI (falha legível): um BPM inventado faria o robô acelerar ou frear a música errado sem ninguém saber por quê.

**Independent Test**: Abrir silêncio, ruído e um tom contínuo sem BPM informado; conferir BPM desconhecido, um aviso e erro ao pedir BPM.

**Acceptance Scenarios**:

1. **Given** um áudio sem pulso claro, **When** a abertura termina, **Then** o status mostra BPM desconhecido (origem "desconhecido", com a confiança obtida) e aparece um único aviso `MOODULATOR[WARN]` explicando que o BPM não foi detectado e como informá-lo.
2. **Given** BPM desconhecido, **When** o usuário pede um BPM, **Then** recebe o mesmo erro de "BPM desconhecido" de hoje; a música continua tocando sem mudança.
3. **Given** BPM desconhecido, **When** o usuário muda a velocidade direto, **Then** funciona normalmente.

---

### User Story 3 - O BPM informado sempre vence (Priority: P2)

Quem já sabe o BPM (ou corrige uma estimativa errada, ex.: metade ou dobro) informa o valor ao abrir. A lib usa esse valor e não gasta tempo estimando.

**Why this priority**: Mantém o comportamento atual intacto e dá a saída para erros de estimativa.

**Independent Test**: Abrir com BPM informado; conferir origem "informado", valor exato e tempo de abertura igual ao de antes.

**Acceptance Scenarios**:

1. **Given** BPM informado, **When** a abertura termina, **Then** o status mostra esse valor com origem "informado", sem estimativa nem aviso.
2. **Given** BPM informado, **When** a música abre, **Then** a abertura não fica mais lenta do que antes da feature.

---

### User Story 4 - O mesmo em Python (Priority: P2)

Quem usa a lib pelo Python vê a mesma informação (BPM, origem, confiança) no status e o mesmo comportamento, com os mesmos nomes.

**Why this priority**: D-02: o grupo usa a lib pelo Python.

**Independent Test**: Repetir as histórias 1–3 pelo Python.

**Acceptance Scenarios**:

1. **Given** Python, **When** uma música com pulso claro é aberta sem BPM, **Then** o status traz BPM, origem e confiança com os mesmos nomes da API Rust, e pedir BPM funciona.
2. **Given** Python e um áudio sem pulso, **When** o usuário pede um BPM, **Then** recebe a exceção de BPM desconhecido de hoje.

---

### Edge Cases

- Áudio muito curto para estimar com segurança (ex.: menos de ~10 s de som): BPM desconhecido, com aviso.
- Ambiguidade de metade/dobro (ex.: 70 ou 140): a lib escolhe um dos dois de forma determinística e documentada; o usuário corrige informando o BPM. Estimativas fora de 60–200 são trazidas para a faixa por dobro/metade quando possível; senão, desconhecido.
- Andamento que muda ao longo da música: se não houver um andamento dominante claro, desconhecido; se houver, vale o dominante.
- Introdução ou final sem batida (silêncio, fala, pad): não devem impedir a estimativa da parte com pulso.
- Música em loop, seek, pausa: não mudam o BPM estimado (é uma propriedade do arquivo).
- O status mostra o BPM atual (original × velocidade) como hoje; origem e confiança se referem ao BPM original.
- Arquivos que já abrem com erro (formato, arquivo inexistente) continuam com os mesmos erros; a estimativa nunca causa erro de abertura.
- Falha interna da estimativa (valor inválido): tratada como "desconhecido", nunca derruba a abertura.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Ao abrir uma música sem BPM informado, a lib MUST estimar um único BPM global da música, uma vez, antes de a abertura terminar e fora do processamento de áudio em tempo real.
- **FR-002**: O BPM informado pelo usuário MUST sempre ter prioridade; com ele, nenhuma estimativa é feita.
- **FR-003**: A estimativa MUST ficar na faixa de 60 a 200 BPM; valores fora dela MUST ser trazidos para a faixa por dobro/metade ou tratados como desconhecidos.
- **FR-004**: Cada estimativa MUST vir com uma confiança de 0 a 1. Abaixo de um limiar fixo e documentado, o BPM MUST ficar desconhecido.
- **FR-005**: Com BPM desconhecido após tentar estimar, a lib MUST emitir exatamente um aviso com prefixo `MOODULATOR[WARN]` por abertura, dizendo que o BPM não foi detectado e que pode ser informado nas opções.
- **FR-006**: Com BPM estimado com confiança, o pedido de BPM MUST funcionar exatamente como com BPM informado (velocidade = alvo / original, com os mesmos limites de velocidade de hoje).
- **FR-007**: Com BPM desconhecido, o pedido de BPM MUST falhar com o mesmo erro de hoje; a mensagem MUST mencionar que a detecção não teve confiança e como informar o BPM.
- **FR-008**: O status MUST mostrar, além do BPM atual de hoje, a origem do BPM original (informado, detectado ou desconhecido) e a confiança da estimativa (sem valor quando o BPM foi informado).
- **FR-009**: A estimativa MUST ser determinística: o mesmo arquivo produz o mesmo BPM e a mesma confiança.
- **FR-010**: Falhas da estimativa MUST resultar em BPM desconhecido, nunca em erro de abertura nem em valores inválidos no status.
- **FR-011**: Tudo MUST estar disponível em Rust e em Python com os mesmos nomes; os tipos de Python (stubs) e a documentação MUST refletir os campos novos.
- **FR-012**: A ajuda/documentação MUST explicar a detecção, a confiança, a ambiguidade de metade/dobro e como corrigir informando o BPM.

### Key Entities

- **BPM original**: andamento da música sem mudança de velocidade; tem valor (ou nenhum), origem e confiança.
- **Origem do BPM**: informado (pelo usuário), detectado (estimado com confiança) ou desconhecido (sem informação ou sem confiança).
- **Confiança**: número de 0 a 1 que diz o quanto a estimativa é confiável; comparada a um limiar fixo.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Em faixas sintéticas com batida regular entre 60 e 200 BPM, a estimativa fica a até ±2 % do BPM real em 100 % dos casos (sem erro de metade/dobro quando o BPM real está entre 80 e 160).
- **SC-002**: Em silêncio, ruído, tom contínuo e faixas sintéticas sem pulso, o BPM fica desconhecido em 100 % dos casos (nenhum BPM inventado).
- **SC-003**: Em músicas reais com BPM de referência conhecido (conjunto do Carlos, ao menos 5 faixas), a estimativa fica a até ±4 % da referência ou de sua metade/dobro em pelo menos 4 de 5; sem confiança vira desconhecido, nunca valor errado com origem "detectado" em mais de 1 de 5.
- **SC-004**: Abrir uma música de ~4 min sem BPM informado leva no máximo 1 s a mais do que antes da feature, na máquina do Carlos, com build de release.
- **SC-005**: Abrir com BPM informado não fica mais lento do que antes (diferença dentro do ruído de medição).
- **SC-006**: Pedir um BPM com BPM detectado produz a velocidade esperada (alvo/original) com o mesmo tempo de chamada de hoje (≤ 1 ms).
- **SC-007**: A mesma música aberta 10 vezes produz sempre o mesmo BPM e a mesma confiança.
- **SC-008**: Todos os testes existentes continuam passando; o CI fica verde.

## Assumptions

- A estimativa usa a música inteira já decodificada na abertura (o core decodifica tudo antes de tocar); nenhuma análise acontece durante a reprodução.
- Não há opção para desligar a detecção: quem não quiser o custo informa o BPM. Se o plano medir um custo acima de SC-004, a questão volta ao Carlos.
- Para a ambiguidade de metade/dobro, a preferência é pelo valor mais próximo da faixa típica de música popular (~80–160); a regra exata e o limiar de confiança são definidos no plano e documentados.
- O conjunto de músicas reais para SC-003 é escolhido pelo Carlos (arquivos locais, fora do git); os BPMs de referência vêm de fonte pública ou contagem manual.
- A demo não muda (fora do escopo); a máquina de estados (010) não muda.
- Sem dependência nova sem aprovação do Carlos no plano (regra do projeto); a escolha entre crate existente e implementação própria é decisão do plano.

## Human-Robot Interaction *(mandatory)*

### Interaction Context *(Principles I, VIII)*

- **People**: quem programa a lib (pesquisadores do grupo); indiretamente, quem ouve a música que o robô controla.
- **Setting**: laboratório/mesa; alto-falante ou fone.
- **Duration & frequency**: a estimativa roda uma vez por abertura de música; pedidos de BPM podem vir a dezenas por segundo (pipeline de visão).
- **Vulnerable groups**: nenhum esperado.

### Signal Contract *(Principles III, IV)*

| ID | Sensed (what, from whom) | Inferred state (+ confidence) | Output effect | When missing / out of range |
|----|--------------------------|-------------------------------|---------------|-----------------------------|
| **SIG-001** | O próprio arquivo de áudio (não pessoas) | Estimativa do andamento da música, com confiança 0..1 (não é estado humano) | Habilita o pedido de BPM; nada muda no som por si só | Sem confiança → BPM desconhecido, aviso, pedido de BPM falha como hoje |
| **SIG-002** | Pedido de BPM vindo do código | Não se aplica: comando explícito | Velocidade = alvo/original, com rampa e limites de hoje | BPM desconhecido → erro; fora da faixa de velocidade → limitado com aviso (como hoje) |

### Timing & Pacing *(Principle V)*

- **TIM-001**: A estimativa acrescenta no máximo 1 s à abertura de uma música de ~4 min (SC-004); com BPM informado, nada é acrescentado.
- **TIM-002**: O pedido de BPM retorna em ≤ 1 ms e a mudança de velocidade segue a rampa de hoje (sem mudança brusca).

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Sem pulso claro, curto demais ou estimativa inválida → BPM desconhecido, nunca valor inventado (FR-004, FR-010).
- **FAIL-002**: Uma estimativa errada (ex.: metade/dobro) leva no máximo a uma velocidade errada dentro dos limites de hoje (0,25–4,0), reversível; o usuário corrige informando o BPM.
- **FAIL-003**: A pessoa percebe a degradação pelo aviso `MOODULATOR[WARN]`, pela origem e confiança no status e pela mensagem do erro.

### Privacy & Consent *(Principle II)*

- **PRIV-001**: A lib não sensoria pessoas; a análise é do arquivo de áudio, local, sem nada enviado nem gravado.
- **PRIV-002**: Não se aplica consentimento: não há captura de pessoas nesta feature.
- **PRIV-003**: O resultado (BPM, confiança) fica só em memória enquanto o player existe.

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: Quem usa a lib pode sempre substituir a estimativa informando o BPM, ou ignorá-la usando velocidade direto; pausa e stop continuam valendo.
- **CTRL-002**: O status mostra o BPM, a origem e a confiança, para quem usa saber de onde veio o valor.

### Safety Limits *(Principle I)*

- **SAFE-001**: Pedido de BPM com BPM estimado continua limitado à faixa de velocidade de hoje (0,25–4,0), independente da estimativa.
- **SAFE-002**: A estimativa nunca é apresentada como certa: sempre vem com origem e confiança.

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: Validação técnica por testes automáticos com faixas sintéticas (SC-001, SC-002, SC-005–SC-008) e medição de tempo (SC-004).
- **EVAL-002**: Conjunto real de ao menos 5 músicas do Carlos com BPM de referência (SC-003); amostra pequena, só para sanidade.
- **EVAL-003**: Escuta do Carlos: pedir o BPM da referência numa música detectada e conferir, de ouvido, que a velocidade não muda perceptivelmente.

### Audio Output *(hri-audio)*

- **Listening setup**: alto-falante ou fone.
- **AUD-001** *(I)*: Nenhuma mudança no nível de saída; teto de volume e proteção (009) continuam valendo.
- **AUD-002** *(I, V)*: Mudanças de velocidade por BPM usam a rampa de hoje; nenhuma mudança brusca nova.
- **AUD-003** *(VI)*: A estimativa acontece antes de tocar; não pode causar falhas nem cortes no áudio em reprodução.
- **AUD-004** *(V)*: Não se aplica: sem sincronia com batidas (beat grid fora do escopo).
- **AUD-005** *(III, VIII)*: A feature não mapeia estado humano para som; só converte BPM-alvo em velocidade. Validada pela escuta do Carlos (EVAL-003).
- **AUD-006** *(I, II)*: Sem efeito no contexto acústico além do que a velocidade já fazia.
