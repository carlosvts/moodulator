# Feature Specification: Filtro de timbre (006-tone-filter)

**Feature Branch**: `006-tone-filter`

**Created**: 2026-12-15

**Status**: Draft

**Input**: User description: "Primeira feature pós-marco 6: filtro de timbre em tempo real (D-43). Um eixo `tone` em -1..+1: 0 = som original; negativo = mais abafado (passa-baixa); positivo = mais brilhante/fino (passa-alta). Ressonância ajustável com teto, sem nunca passar do teto de volume. O filtro fica depois do time-stretch. Exposto no core Rust e no binding Python (mesma forma da API, D-36). A demo da mão ganha o eixo horizontal → timbre; a altura continua controlando a velocidade."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Deixar o som mais abafado ou mais brilhante em tempo real (Priority: P1)

Quem programa (em Rust ou Python) chama um único controle de timbre com um número entre -1 e +1 enquanto a música toca. Em 0 a música soa exatamente como antes; indo para -1 ela fica cada vez mais abafada (como ouvida através de uma parede); indo para +1 ela fica cada vez mais fina (só agudos, como num rádio pequeno). A mudança é suave, sem estalos, e não altera velocidade, tom nem volume geral percebido de forma brusca.

**Why this priority**: É a feature. Cumpre o item da visão "mudar o timbre conforme o gesto".

**Independent Test**: Com a música tocando, varrer o timbre de 0 a -1, de -1 a +1 e de volta a 0 (por código), ouvindo a transição contínua e sem estalos; em 0, o som é igual ao de antes da feature.

**Acceptance Scenarios**:

1. **Given** a música tocando com timbre 0, **When** o timbre vai para -1, **Then** os agudos somem gradualmente até restar só a parte grave, em uma transição suave.
2. **Given** timbre -1, **When** o timbre vai para +1, **Then** o som passa pelo original e termina só com médios/agudos, sem estalos nem saltos de volume.
3. **Given** timbre 0, **When** a música toca, **Then** o som é idêntico (dentro de arredondamento) ao de sem filtro.
4. **Given** qualquer timbre, **When** a velocidade, o volume, o seek ou o loop mudam, **Then** o timbre continua aplicado, e esses controles funcionam como antes.

---

### User Story 2 - Dar mais "caráter" ao filtro com ressonância, com segurança (Priority: P2)

Quem programa pode aumentar a ressonância do filtro (um realce perto da frequência de corte, aquele som de "wah"), dentro de um teto. Mesmo com ressonância máxima, o som nunca fica mais alto que o teto de volume definido ao abrir a música.

**Why this priority**: Deixa o timbre mais expressivo para demonstrações; o teto de volume é requisito de segurança (princípio I).

**Independent Test**: Com timbre fora de 0, subir a ressonância do mínimo ao máximo e ouvir o realce aparecer; medir que o nível de saída não passa do teto.

**Acceptance Scenarios**:

1. **Given** timbre -0,5 e ressonância mínima, **When** a ressonância sobe ao máximo, **Then** aparece um realce perto do corte, gradualmente.
2. **Given** qualquer combinação de timbre e ressonância, **When** a música toca, **Then** o nível de saída nunca passa do teto de volume.
3. **Given** um pedido de ressonância fora da faixa, **When** a lib recebe, **Then** limita ao teto e avisa uma vez (como velocidade e volume).

---

### User Story 3 - Ver o timbre no retrato do player (Priority: P2)

O retrato do player (status) mostra o timbre pedido, o timbre atual (durante a transição) e a ressonância, para a camada de cima (Python, máquina de estados, demo) saber o que está tocando.

**Why this priority**: Transparência (princípio VII) e necessário para a demo mostrar o timbre na janela.

**Independent Test**: Pedir timbre -0,8, ler o status durante e depois da transição e ver o pedido e o valor atual convergirem.

**Acceptance Scenarios**:

1. **Given** um pedido de timbre, **When** o status é lido durante a transição, **Then** mostra o pedido e o valor atual a caminho dele.
2. **Given** pedidos fora da faixa, **When** o status é lido, **Then** o contador de valores limitados (clamps) do timbre/ressonância aumentou.

---

### User Story 4 - Mão para a esquerda/direita muda o timbre na demo (Priority: P2)

Na demo da webcam, além da altura da mão controlar a velocidade, a posição horizontal controla o timbre: mão à esquerda = abafado, no centro = original, à direita = brilhante. Sem mão, o timbre volta ao original junto com a velocidade. Uma opção desliga o eixo de timbre para quem quiser só a velocidade.

**Why this priority**: Valida o controle por gesto ao vivo, que é o objetivo de HRI da feature.

**Independent Test**: Rodar a demo, mover a mão na horizontal com a altura parada e ouvir só o timbre mudar; mover na vertical e ouvir só a velocidade mudar; tirar a mão e ouvir os dois voltarem ao normal.

**Acceptance Scenarios**:

1. **Given** a demo rodando e a mão no centro, **When** a mão vai para a esquerda, **Then** o som fica abafado gradualmente, sem mudar a velocidade.
2. **Given** a mão parada, **When** a detecção oscila levemente, **Then** o timbre não "treme" de forma audível.
3. **Given** a mão some, **When** passa o tempo de espera da demo, **Then** timbre e velocidade voltam juntos ao original.
4. **Given** a demo iniciada com o eixo de timbre desligado, **When** a mão se move na horizontal, **Then** o timbre fica em 0.
5. **Given** a demo, **When** a pessoa olha a janela, **Then** vê o timbre atual além da velocidade.

### Edge Cases

- Timbre fora de -1..+1 → limita a -1..+1 e avisa uma vez; NaN/infinito → ignorado com aviso (timbre fica como estava), como os outros controles (D-18/D-21); contador de clamps aumenta.
- Ressonância fora da faixa → limita e avisa uma vez; NaN/infinito → ignorado com aviso.
- Mudanças muito rápidas (30 pedidos/s, como num loop de webcam) → transição contínua, sem estalos, sem acumular atraso.
- Timbre extremo com velocidade extrema (0,25× ou 4×) → continua estável (sem chiado, sem explosão numérica).
- Timbre em 0 por muito tempo → nenhum custo audível nem artefato (o som é o original).
- Música mono, estéreo, ou taxas de amostragem diferentes (44,1 kHz, 48 kHz) → o mesmo timbre soa igual (cortes em Hz não dependem da taxa).
- Pausa/retomada e seek com filtro ativo → sem estalo ao retomar (o estado do filtro não "dispara").
- Player parado/terminado/dispositivo perdido → pedido de timbre ignorado com aviso, como os demais controles.
- Ressonância alta com timbre 0 → sem efeito (filtro desligado em 0).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A lib MUST oferecer um controle de timbre que aceita um número em -1..+1, aplicável a qualquer momento, que retorna na hora (sem esperar o áudio).
- **FR-002**: Timbre 0 MUST produzir o som original (filtro sem efeito).
- **FR-003**: Timbre negativo MUST remover agudos progressivamente (passa-baixa), chegando ao som mais abafado em -1; timbre positivo MUST remover graves progressivamente (passa-alta), chegando ao som mais fino em +1. A frequência de corte MUST variar de forma perceptualmente uniforme ao longo do eixo (escala logarítmica).
- **FR-004**: Mudanças de timbre e ressonância MUST ser suaves (rampa), sem estalos, inclusive a 30 pedidos/s.
- **FR-005**: A lib MUST oferecer um controle de ressonância dentro de uma faixa com teto **Q 4** (realce forte, "wah" evidente: o moodulator não é só musical, é um modulador); o mínimo é o filtro sem realce (Q ≈ 0,707).
- **FR-006**: Para qualquer combinação de timbre e ressonância, o nível de saída MUST NOT passar do teto de volume definido ao abrir (sem ganho líquido do filtro).
- **FR-007**: Valores fora da faixa (timbre, ressonância) MUST ser limitados; NaN e infinito MUST ser ignorados (o valor não muda); nos dois casos, um único aviso por tipo e contagem no status, como os controles existentes.
- **FR-008**: O filtro MUST ficar depois do time-stretch na cadeia, de modo que o timbre não dependa da velocidade.
- **FR-009**: O status MUST incluir timbre pedido, timbre atual e ressonância, e a contagem de clamps desses controles.
- **FR-010**: O binding Python MUST expor os mesmos controles e campos de status, com a mesma forma da API Rust (D-36), stubs (`.pyi`) incluídos.
- **FR-011**: As opções de abertura do player MUST permitir definir o timbre e a ressonância iniciais (padrão: timbre 0, ressonância mínima).
- **FR-012**: Os comportamentos existentes (velocidade, volume, transporte, seek, loop, rewind, dispositivo perdido, avisos) MUST continuar iguais; os testes existentes continuam passando.
- **FR-013**: O processamento do filtro MUST respeitar as regras de tempo real: nada de alocar, bloquear ou fazer I/O no callback de áudio.
- **FR-014**: A demo da mão MUST mapear a posição horizontal da mão para o timbre (esquerda → -1, centro → 0, direita → +1), com a mesma suavização e a mesma volta ao normal sem mão da velocidade, e mostrar o timbre na janela.
- **FR-015**: A demo MUST ter uma opção para desligar o eixo de timbre (timbre fica em 0).
- **FR-016**: MUST existir um exemplo (Rust e Python) que varre o timbre e a ressonância, para ouvir a feature sem câmera.

### Key Entities

- **Timbre (tone)**: número em -1..+1; pedido e atual (durante a rampa).
- **Ressonância**: número dentro da faixa com teto; mínimo = sem realce.
- **Filtro**: estado interno por canal, depois do time-stretch e antes do volume.
- **Status**: ganha timbre pedido/atual, ressonância e clamps.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Com timbre 0, a saída é igual à de sem filtro (diferença máxima por amostra ≤ 1e-6).
- **SC-002**: Em timbre -1, um tom de 5 kHz sai pelo menos 24 dB mais baixo que em timbre 0; em +1, um tom de 100 Hz sai pelo menos 24 dB mais baixo; em ambos, tons na faixa que passa saem a até 3 dB do original.
- **SC-003**: Para qualquer timbre e ressonância (varredura de tons de 20 Hz a 20 kHz), o pico de saída nunca passa do pico de entrada × volume (teto respeitado).
- **SC-004**: Varrer o timbre de -1 a +1 a 30 pedidos/s por 30 s não produz estalos (ouvido do Carlos) nem descontinuidades acima do limite usado nos testes de rampa existentes.
- **SC-005**: A chamada de timbre/ressonância retorna em ≤ 1 ms (pior caso), como os demais controles.
- **SC-006**: O custo do filtro no callback é pequeno: o tempo do callback com filtro ativo aumenta no máximo **10 %** sobre o callback sem filtro e não causa underruns.
- **SC-007**: Na demo, mover a mão na horizontal muda o timbre de forma audível em 10 de 10 movimentos, sem mudar a velocidade; mão parada não faz o timbre tremer.

## Assumptions

- Escopo fechado por D-43: um eixo de timbre (-1..+1), ressonância com teto, filtro depois do time-stretch, demo com eixo horizontal.
- Faixa de corte padrão: passa-baixa até ~200 Hz em -1; passa-alta até ~2 kHz em +1; perto de 0 o corte fica fora da faixa audível (efeito imperceptível). Valores finais no plano.
- Rampa do timbre/ressonância na mesma ordem da rampa de velocidade (~200 ms).
- Mesmo padrão dos controles existentes: valores fora da faixa são limitados com aviso único (D-21), comandos após parada são ignorados com aviso.
- Só Linux (D-33); Python ≥ 3.10 (D-38).
- A demo segue privada e local como no 005 (nada gravado); o eixo horizontal usa a imagem espelhada como a pessoa vê (mão à esquerda da pessoa = esquerda na janela).
- Validação de escuta pelo Carlos; teste com colegas na primeira versão (D-39).

## Human-Robot Interaction *(mandatory)*

### Interaction Context *(Principles I, VIII)*

- **People**: quem programa a lib (Rust/Python); na demo, uma pessoa em frente à webcam e quem estiver por perto ouvindo.
- **Setting**: laboratório/mesa; alto-falante ou fone.
- **Duration & frequency**: demonstrações de minutos; controle contínuo a ~30 pedidos/s na demo.
- **Vulnerable groups**: nenhum esperado.

### Signal Contract *(Principles III, IV)*

| ID | Sensed (what, from whom) | Inferred state (+ confidence) | Output effect | When missing / out of range |
|----|--------------------------|-------------------------------|---------------|-----------------------------|
| **SIG-001** | Pedido de timbre/ressonância vindo do código (lib) | Não se aplica: a lib não infere estado (D-16) | Timbre muda suavemente | Fora da faixa/NaN → limita, avisa uma vez, conta |
| **SIG-002** | Demo: posição horizontal da mão (câmera), da pessoa em frente | Posição horizontal 0..1 + confiança da detecção (do 005); **não** infere emoção nem intenção | Timbre -1..+1 suave | Sem mão/confiança baixa → segura e volta a 0 junto com a velocidade |

### Timing & Pacing *(Principle V)*

- **TIM-001**: Chamada de timbre/ressonância retorna em ≤ 1 ms (SC-005); a mudança começa a ser ouvida na mesma latência do core (~68 ms com alto-falante, D-27).
- **TIM-002**: Toda mudança de timbre/ressonância passa por rampa (~200 ms) sem estalos; na demo, mais a suavização da mão (One Euro + limite de variação, D-41).
- **TIM-003**: Na demo, o timbre volta a 0 no mesmo tempo da velocidade sem mão (segura 0,5 s, volta em 2 s).

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Valores inválidos nunca derrubam nem silenciam o áudio: são limitados (FR-007).
- **FAIL-002**: O filtro nunca pode gerar som instável (ruído, chiado crescente, valores inválidos); se o estado interno ficar inválido, o filtro se reinicia em silêncio seguro (sem estalo) e a música continua.
- **FAIL-003**: Na demo, detecção errada (outra mão, objeto) só move o timbre dentro da faixa, de forma suave e reversível; sem mão, volta ao original.

### Privacy & Consent *(Principle II)*

- **PRIV-001**: A lib não sensoria pessoas; sem dados pessoais.
- **PRIV-002**: Na demo, as mesmas regras do 005: imagens só em memória, nada gravado/enviado, indicador de câmera ativa (005 PRIV-001..003).

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: O timbre volta ao original com um comando (timbre 0) ou parando a música; na demo, as teclas de pausa e saída continuam valendo.
- **CTRL-002**: O status mostra timbre pedido/atual e ressonância (US3); a janela da demo mostra o timbre atual.

### Safety Limits *(Principle I)*

- **SAFE-001**: O nível de saída nunca passa do teto de volume, com qualquer timbre e ressonância (FR-006, SC-003).
- **SAFE-002**: Timbre limitado a -1..+1 e ressonância ao teto, aplicados na lib (independente de quem chama) e de novo na demo.
- **SAFE-003**: Sem mudanças bruscas: rampa na lib + suavização na demo.

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: Validação técnica por testes automáticos (SC-001..SC-003, SC-005, SC-006) e escuta do Carlos (SC-004, SC-007), com o exemplo e ao vivo na demo.
- **EVAL-002**: Amostra de uma pessoa (o Carlos): valida funcionamento, não a experiência de outras pessoas; teste com colegas na primeira versão.
- **EVAL-003**: Critério: SC-001..SC-007 atendidos.

### Audio Output *(hri-audio)*

- **Listening setup**: alto-falante ou fone.
- **AUD-001** *(I)*: Teto de volume respeitado com qualquer timbre/ressonância (SAFE-001); ressonância nunca aumenta o nível acima do teto.
- **AUD-002** *(I, V)*: Sem mudanças bruscas de timbre: rampa + suavização; sem estalos em pausa/seek/loop com filtro ativo.
- **AUD-003** *(VI)*: Filtro estável sob qualquer entrada; estado inválido → reinicia sem estalo (FAIL-002); falhas de dispositivo como antes.
- **AUD-004** *(V)*: Na demo, o timbre acompanha a mão com a mesma latência da velocidade (quadro → comando ≤ 100 ms + core).
- **AUD-005** *(III, VIII)*: Mapeamento esquerda → abafado, direita → brilhante: expressa o gesto da pessoa (controle explícito), não induz estado; validado pela percepção do Carlos.
- **AUD-006** *(I, II)*: Timbres extremos (só graves ou só agudos) podem incomodar quem está perto; o volume fica no teto conservador da demo (0,8) e a ressonância da demo fica moderada por padrão.
