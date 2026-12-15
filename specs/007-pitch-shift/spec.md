# Feature Specification: Pitch shift (007-pitch-shift)

**Feature Branch**: `007-pitch-shift`

**Created**: 2026-12-15

**Status**: Draft

**Input**: User description: "Segunda feature pós-marco 6 (D-44): mudar o tom da música sem mudar a velocidade, e a velocidade sem mudar o tom, de forma independente e em tempo real. Controle em razão de frequência (como a velocidade), faixa de ±12 semitons (0,5..2,0). Técnica: o mesmo time-stretch atual mais reamostragem. Quando a combinação velocidade/tom não for possível, a velocidade pedida vence e o tom efetivo é limitado e informado. Rust e Python com a mesma API. A demo da mão ganha a pinça polegar–indicador para o tom; altura = velocidade e horizontal = timbre continuam."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Mudar o tom sem mudar a velocidade (Priority: P1)

Quem programa (Rust ou Python) pede um tom como razão de frequência (1,0 = original; 2,0 = uma oitava acima; 0,5 = uma oitava abaixo) enquanto a música toca. A música fica mais aguda ou mais grave, no mesmo andamento, com transição suave.

**Why this priority**: É a feature.

**Independent Test**: Com a música tocando a 1×, pedir tom 2,0, 0,5 e 1,0 e ouvir: a melodia sobe e desce uma oitava e o andamento (batida) não muda.

**Acceptance Scenarios**:

1. **Given** a música tocando com tom 1,0, **When** o tom vai para 2,0, **Then** a música soa uma oitava acima, com a mesma velocidade, em transição suave.
2. **Given** tom 2,0, **When** o tom vai para 0,5, **Then** passa continuamente pelo original e termina uma oitava abaixo, sem estalos.
3. **Given** tom 1,0, **When** a música toca, **Then** o som é o mesmo de antes da feature.
4. **Given** um tom diferente de 1,0, **When** a velocidade, o timbre, o volume, o seek ou o loop mudam, **Then** o tom se mantém e esses controles funcionam como antes; a posição informada continua correta.

---

### User Story 2 - Velocidade e tom juntos, com regra clara nos extremos (Priority: P1)

Quem programa combina velocidade e tom livremente. Quando a combinação passa do que o motor consegue fazer com qualidade, a velocidade pedida é sempre respeitada e o tom efetivo é limitado ao possível; o status mostra o tom pedido e o efetivo, e um aviso único é emitido.

**Why this priority**: Sem uma regra clara, pedir velocidade extrema com tom extremo teria resultado imprevisível.

**Independent Test**: Pedir velocidade 0,25 com tom 2,0: o andamento é 0,25× e o status mostra tom efetivo menor que o pedido, com um aviso.

**Acceptance Scenarios**:

1. **Given** velocidade 1,0 e tom 2,0, **When** a velocidade vai para 0,25, **Then** a velocidade efetiva chega a 0,25 e o tom efetivo é reduzido ao máximo possível, sem saltos.
2. **Given** o tom limitado por conflito, **When** a velocidade volta a um valor compatível, **Then** o tom efetivo volta ao pedido, suavemente.
3. **Given** um tom fora de 0,5..2,0, NaN ou infinito, **When** pedido, **Then** é limitado (ou ignorado, se não finito) com aviso único e contado no status, como os demais controles.

---

### User Story 3 - Ver o tom no status (Priority: P2)

O status mostra o tom pedido, o tom efetivo (com rampa e com o limite do conflito) e a contagem de pedidos limitados.

**Why this priority**: Transparência (princípio VII) e necessário para a demo mostrar o tom.

**Independent Test**: Pedir tom 1,5 e ler o status durante e depois da transição.

**Acceptance Scenarios**:

1. **Given** um pedido de tom, **When** o status é lido durante a transição, **Then** mostra o pedido e o efetivo convergindo.
2. **Given** conflito com a velocidade, **When** o status é lido, **Then** o tom efetivo é menor (ou maior) que o pedido e isso é distinguível.

---

### User Story 4 - Pinça muda o tom na demo (Priority: P2)

Na demo da webcam, a distância entre a ponta do polegar e a do indicador controla o tom: dedos juntos = grave (0,5), meio-aberto = original, bem abertos = agudo (2,0). Altura continua sendo velocidade e horizontal, timbre. Sem mão, tudo volta ao normal. Uma opção desliga o eixo de tom.

**Why this priority**: Valida o tom por gesto ao vivo (HRI).

**Independent Test**: Com a mão parada no meio do quadro, abrir e fechar a pinça e ouvir só o tom mudar.

**Acceptance Scenarios**:

1. **Given** a demo rodando, **When** a pessoa abre a pinça sem mover a mão, **Then** o tom sobe gradualmente e velocidade e timbre não mudam de forma perceptível.
2. **Given** a pinça parada, **When** a detecção oscila levemente, **Then** o tom não "treme" de forma audível.
3. **Given** a mão perto ou longe da câmera, **When** a pinça tem a mesma abertura, **Then** o tom é o mesmo (a medida não depende do tamanho aparente da mão).
4. **Given** a mão some, **When** passa o tempo de espera da demo, **Then** tom, velocidade e timbre voltam juntos ao normal.
5. **Given** a opção de desligar o tom, **When** a pinça se move, **Then** o tom fica em 1,0.
6. **Given** a demo, **When** a pessoa olha a janela, **Then** vê o tom atual (em razão e semitons).

### Edge Cases

- Tom fora de 0,5..2,0 → limita com aviso; NaN/infinito → ignorado com aviso (D-18/D-21); contador aumenta.
- Velocidade ÷ tom fora da faixa do motor (0,25..4) → velocidade vence, tom efetivo limitado, aviso único por entrada no limite (US2).
- Pedidos a 30 Hz (loop de webcam) → transição contínua, sem estalos nem atraso acumulado.
- Tom alto (até 2,0) → sem chiado de aliasing audível (agudos "dobrados").
- Tom 1,0 por muito tempo → nenhum custo audível nem artefato novo.
- Seek, loop, pausa/retomada, rewind com tom ≠ 1 → posição correta, sem estalo.
- Fim da música com tom ≠ 1 → termina no lugar certo (Finished/rewind/loop como antes), sem cortar o final.
- Combinação com o filtro de timbre (006) → funciona; ordem: tempo/tom → timbre → volume.
- Mono/estéreo, 44,1/48 kHz → mesmo comportamento.
- Player parado/terminado/dispositivo perdido → pedido ignorado com aviso, como os demais controles.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A lib MUST oferecer um controle de tom em razão de frequência (1,0 = original) na faixa 0,5..2,0 (±12 semitons), aplicável a qualquer momento, que retorna na hora.
- **FR-002**: Tom e velocidade MUST ser independentes: mudar o tom não altera o andamento, e mudar a velocidade não altera o tom (dentro da faixa possível, FR-004).
- **FR-003**: Tom 1,0 MUST produzir o mesmo som de antes da feature.
- **FR-004**: Quando a combinação pedida exigir do motor de time-stretch um fator fora da faixa dele, a velocidade pedida MUST ser respeitada e o tom efetivo MUST ser limitado ao valor possível mais próximo do pedido, com aviso único por entrada no limite.
- **FR-005**: Mudanças de tom MUST ser suaves (rampa), sem estalos, inclusive a 30 pedidos/s.
- **FR-006**: Subir o tom MUST NOT introduzir aliasing audível (agudos espelhados); a reamostragem MUST ter proteção anti-aliasing.
- **FR-007**: Valores fora da faixa MUST ser limitados; NaN/infinito MUST ser ignorados; nos dois casos com aviso único e contagem no status (como os controles existentes).
- **FR-008**: Posição, duração, seek, loop, rewind e fim da música MUST continuar corretos com qualquer tom.
- **FR-009**: O status MUST incluir tom pedido, tom efetivo e contagem de clamps de tom.
- **FR-010**: As opções de abertura MUST permitir definir o tom inicial (padrão 1,0).
- **FR-011**: O binding Python MUST expor o mesmo controle, opção e campos de status, com a mesma forma da API Rust (D-36), stubs incluídos.
- **FR-012**: Comportamentos existentes (velocidade, BPM, volume, timbre, transporte, avisos, dispositivo perdido) MUST continuar iguais; testes existentes continuam passando.
- **FR-013**: O processamento MUST respeitar as regras de tempo real: nada de alocar, bloquear ou fazer I/O no callback de áudio.
- **FR-014**: A demo MUST mapear a abertura da pinça polegar–indicador, normalizada pelo tamanho da mão, para o tom (fechada → 0,5; neutra → 1,0; aberta → 2,0, em escala de semitons), com a mesma suavização e volta ao normal sem mão dos outros eixos, e mostrar o tom na janela.
- **FR-015**: A demo MUST ter uma opção para desligar o eixo de tom (tom fica 1,0).
- **FR-016**: MUST existir um exemplo (Rust e Python) que varre o tom, combina com velocidade e mostra o limite do conflito, para ouvir sem câmera.

### Key Entities

- **Tom (pitch)**: razão de frequência 0,5..2,0; pedido e efetivo.
- **Fator de esticamento**: velocidade ÷ tom efetivo, sempre dentro da faixa do motor.
- **Reamostrador**: lê o áudio esticado na razão do tom, com anti-aliasing.
- **Status**: ganha tom pedido, efetivo e clamps.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Com tom 1,0, a saída é a mesma de antes da feature (atraso extra, se houver, fixo e ≤ 1 ms): diferença máxima por amostra ≤ 1e-6 depois de alinhar. *(Implementado sem atraso: igual bit a bit.)*
- **SC-002**: Um tom de 440 Hz tocado com tom 2,0 sai a 880 Hz ±1 %, com 0,5 a 220 Hz ±1 %, e com 1,5 a 660 Hz ±1 %, em velocidades 0,5, 1,0 e 2,0.
- **SC-003**: Com tom ≠ 1,0, a posição informada após 10 s de reprodução fica a ±50 ms da esperada pela velocidade (o tom não muda o andamento).
- **SC-004**: Com tom 2,0, um tom de entrada de 15 kHz (que sairia acima de Nyquist) não produz componente espelhada acima de −40 dB em relação ao sinal na banda.
- **SC-005**: Varrer o tom de 0,5 a 2,0 a 30 pedidos/s por 30 s não produz estalos (escuta do Carlos) nem descontinuidades acima do limite dos testes de rampa existentes.
- **SC-006**: A chamada de tom retorna em ≤ 1 ms (pior caso).
- **SC-007**: Com tom 1,0, o custo no callback aumenta no máximo 5 % em relação a antes da feature; com tom 2,0, processar 1 s de áudio leva no máximo 100 ms (10 % do tempo real) na máquina de desenvolvimento, sem underruns. *(Revisto no plano e aceito pelo Carlos em 2026-12-15: com tom alto o time-stretch trabalha em dobro.)*
- **SC-008**: Na demo, abrir/fechar a pinça muda o tom de forma audível em 10 de 10 movimentos sem mudar velocidade e timbre de forma perceptível; pinça parada não faz o tom tremer.

## Assumptions

- Escopo fechado por D-44: WSOLA + reamostragem, razão 0,5..2,0, velocidade vence no conflito, pinça na demo.
- Faixa do motor de time-stretch: 0,25..4 (a atual); não é ampliada.
- Rampa do tom na mesma ordem das outras (~200 ms).
- O tom não afeta `set_bpm` (BPM é andamento = velocidade).
- Qualidade: a mesma do time-stretch atual (leve "eco" em mudanças grandes é aceito); preservação de formantes (voz natural) está fora do escopo.
- Orçamento de CPU (SC-007): tom 1,0 quase sem custo; tom 2,0 limitado a 10 % do tempo real (revisto no plano).
- Só Linux (D-33); Python ≥ 3.10 (D-38).
- A demo segue privada e local como no 005/006.
- Validação de escuta pelo Carlos; colegas na primeira versão (D-39).

## Human-Robot Interaction *(mandatory)*

### Interaction Context *(Principles I, VIII)*

- **People**: quem programa a lib; na demo, uma pessoa em frente à webcam e quem está perto.
- **Setting**: laboratório/mesa; alto-falante ou fone.
- **Duration & frequency**: demonstrações de minutos; ~30 pedidos/s na demo.
- **Vulnerable groups**: nenhum esperado.

### Signal Contract *(Principles III, IV)*

| ID | Sensed (what, from whom) | Inferred state (+ confidence) | Output effect | When missing / out of range |
|----|--------------------------|-------------------------------|---------------|-----------------------------|
| **SIG-001** | Pedido de tom vindo do código | Não se aplica (a lib não infere estado, D-16) | Tom muda suavemente, andamento igual | Fora da faixa → limita; NaN → ignora; conflito → velocidade vence; aviso e contagem |
| **SIG-002** | Demo: abertura da pinça polegar–indicador (câmera), da pessoa em frente | Abertura 0..1 normalizada pelo tamanho da mão + confiança da detecção (005); **não** infere emoção nem intenção | Tom 0,5..2,0 suave | Sem mão/confiança baixa → segura e volta a 1,0 com os outros eixos |

### Timing & Pacing *(Principle V)*

- **TIM-001**: Chamada de tom retorna em ≤ 1 ms (SC-006); a mudança começa a ser ouvida na latência do core (~68 ms, D-27) (a reamostragem não acrescenta atraso).
- **TIM-002**: Toda mudança de tom passa por rampa (~200 ms) sem estalos; na demo, mais a suavização da mão (One Euro + limite de variação).
- **TIM-003**: Na demo, o tom volta a 1,0 no mesmo tempo dos outros eixos sem mão (segura 0,5 s, volta em 2 s).

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Valores inválidos nunca derrubam nem silenciam o áudio (FR-007).
- **FAIL-002**: Combinação impossível com a velocidade não gera erro nem salto: o tom efetivo é limitado com rampa (FR-004).
- **FAIL-003**: Na demo, detecção errada da pinça só move o tom dentro da faixa, de forma suave e reversível; sem mão, volta ao original.

### Privacy & Consent *(Principle II)*

- **PRIV-001**: A lib não sensoria pessoas; sem dados pessoais.
- **PRIV-002**: Na demo, as mesmas regras do 005 (imagens só em memória, nada gravado/enviado, indicador de câmera).

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: O tom volta ao original com um comando (tom 1,0) ou parando a música; na demo, teclas de pausa e saída continuam valendo.
- **CTRL-002**: O status mostra tom pedido e efetivo (US3); a janela da demo mostra o tom atual.

### Safety Limits *(Principle I)*

- **SAFE-001**: Tom limitado a 0,5..2,0 na lib (independente de quem chama) e de novo na demo.
- **SAFE-002**: O tom não altera o volume: o nível de saída continua limitado pelo teto definido ao abrir.
- **SAFE-003**: Sem mudanças bruscas: rampa na lib + suavização na demo; conflito com a velocidade resolvido com rampa.

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: Validação técnica por testes automáticos (SC-001..SC-004, SC-006, SC-007) e escuta do Carlos (SC-005, SC-008).
- **EVAL-002**: Amostra de uma pessoa (o Carlos); colegas na primeira versão.
- **EVAL-003**: Critério: SC-001..SC-008 atendidos.

### Audio Output *(hri-audio)*

- **Listening setup**: alto-falante ou fone.
- **AUD-001** *(I)*: Teto de volume respeitado com qualquer tom (SAFE-002).
- **AUD-002** *(I, V)*: Sem mudanças bruscas de tom; sem estalos em pausa/seek/loop/fim com tom ≠ 1.
- **AUD-003** *(VI)*: Sem aliasing audível com tom alto (FR-006); reamostragem estável; falhas de dispositivo como antes.
- **AUD-004** *(V)*: Na demo, o tom acompanha a pinça com a mesma latência dos outros eixos (quadro → comando ≤ 100 ms + core).
- **AUD-005** *(III, VIII)*: Mapeamento pinça fechada → grave, aberta → agudo: expressa o gesto da pessoa (controle explícito), não induz estado; validado pela percepção do Carlos.
- **AUD-006** *(I, II)*: Tons extremos (voz de "esquilo"/"monstro") podem incomodar quem está perto; a demo mantém o volume no teto conservador (0,8).
