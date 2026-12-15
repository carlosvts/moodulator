# Feature Specification: Reverb (008-reverb)

**Feature Branch**: `008-reverb`

**Created**: 2026-12-15

**Status**: Draft

**Input**: User description: "Feature pós-marco 6 (D-45): reverb em tempo real no moodulator. Um botão set_reverb(0..1): 0 = seco (som original, bit a bit), 1 = sala grande e bem molhada; tamanho da sala e mistura andam juntos. Rampa suave ao mudar, sem estalos; a cauda do reverb continua de forma natural depois de pausar/seek (definir comportamento). Nunca passa do teto de volume. Disponível em Rust e Python (PlayerOptions, Status, como set_tone/set_pitch), valores fora da faixa limitados com aviso, NaN ignorado. Posição na cadeia: depois do time-stretch/pitch e do filtro de timbre, antes do volume. A demo da mão ganha um gesto novo para o reverb (qual gesto: decidir na spec). Orçamento de CPU a definir. Fora do escopo: limitador/compressor (009), presets, impulso por convolução, máquina de estados (D-16)."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Pôr a música numa sala (Priority: P1)

Quem programa (Rust ou Python) pede uma quantidade de reverb de 0 a 1 enquanto a música toca. Com 0 a música soa como antes; aumentando, ela ganha ambiente, de uma sala pequena a um salão grande e bem "molhado", com transição suave.

**Why this priority**: É a feature.

**Independent Test**: Com a música tocando, pedir reverb 0,3, 1,0 e 0 e ouvir: ambiente leve, salão grande, e de volta ao som original sem estalos.

**Acceptance Scenarios**:

1. **Given** a música tocando com reverb 0, **When** o reverb vai para 1,0, **Then** a música ganha um ambiente grande e bem audível, com transição suave.
2. **Given** reverb 1,0, **When** o reverb vai para 0, **Then** o ambiente diminui suavemente até o som original; a cauda que já existia se apaga sem corte brusco.
3. **Given** reverb 0, **When** a música toca, **Then** o som é o mesmo de antes da feature.
4. **Given** reverb diferente de 0, **When** velocidade, tom, timbre, volume, loop ou fim mudam, **Then** esses controles funcionam como antes e a posição informada continua correta.
5. **Given** reverb alto, **When** a música é pausada, retomada ou pulada (seek), **Then** o comportamento da cauda segue a regra de pausa/seek (FR-008) e não há estalo.

---

### User Story 2 - Volume seguro com qualquer reverb (Priority: P1)

Com qualquer quantidade de reverb, o volume nunca passa do teto definido ao abrir, e o nível percebido não "explode" ao aumentar o reverb.

**Why this priority**: Segurança auditiva (princípio I); o reverb soma energia ao sinal.

**Independent Test**: Tocar um trecho alto com reverb 1,0 e volume no teto e medir o pico de saída.

**Acceptance Scenarios**:

1. **Given** volume no teto e reverb 1,0, **When** a música toca seus trechos mais altos, **Then** o pico de saída não passa do teto.
2. **Given** reverb indo de 0 a 1, **When** se compara o nível percebido, **Then** ele não sobe de forma brusca (compensação de nível).

---

### User Story 3 - Ver o reverb no status e configurar ao abrir (Priority: P2)

O status mostra o reverb pedido, o efetivo (com rampa) e a contagem de pedidos limitados; as opções de abertura permitem definir o reverb inicial.

**Why this priority**: Transparência (princípio VII) e necessário para a demo mostrar o valor.

**Independent Test**: Abrir com reverb 0,5, ler o status antes de tocar; pedir 1,0 e ler o status durante a transição.

**Acceptance Scenarios**:

1. **Given** um pedido de reverb, **When** o status é lido durante a transição, **Then** mostra o pedido e o efetivo convergindo.
2. **Given** um valor fora de 0..1, NaN ou infinito, **When** pedido, **Then** é limitado (ou ignorado, se não finito), com aviso único e contagem no status, como os demais controles.

---

### User Story 4 - Gesto muda o reverb na demo (Priority: P2)

Na demo da webcam, a **altura da segunda mão** controla o reverb: embaixo = seco, em cima = sala grande. A mão principal continua controlando velocidade (altura), timbre (horizontal) e tom (pinça). Se a segunda mão não aparece, o reverb volta a 0 (seco), mesmo com a mão principal no quadro. Sem nenhuma mão, tudo volta ao normal. Uma opção desliga o eixo de reverb.

**Why this priority**: Valida o reverb por gesto ao vivo (HRI).

**Independent Test**: Com a mão principal parada no meio do quadro, subir e descer a segunda mão e ouvir só o ambiente mudar.

**Acceptance Scenarios**:

1. **Given** a demo rodando com a mão principal parada, **When** a pessoa sobe a segunda mão aos poucos, **Then** o reverb aumenta gradualmente e velocidade, timbre e tom não mudam de forma perceptível.
2. **Given** a segunda mão parada, **When** a detecção oscila levemente, **Then** o reverb não "treme" de forma audível.
3. **Given** a segunda mão sai do quadro, **When** passa o tempo de espera da demo, **Then** o reverb volta a 0 e os eixos da mão principal não mudam.
4. **Given** as duas mãos saem, **When** passa o tempo de espera, **Then** reverb, velocidade, timbre e tom voltam juntos ao normal.
5. **Given** as duas mãos no quadro, **When** elas se cruzam ou trocam de lugar, **Then** os papéis (principal e segunda) não trocam de forma brusca: nenhum eixo salta.
6. **Given** a opção de desligar o reverb, **When** a segunda mão se move, **Then** o reverb fica em 0.
7. **Given** a demo, **When** a pessoa olha a janela, **Then** vê qual mão é a principal, qual é a segunda e o reverb atual.

### Edge Cases

- Reverb fora de 0..1 → limita com aviso; NaN/infinito → ignorado com aviso (D-18/D-21); contador aumenta.
- Pedidos a 30 Hz (loop de webcam) → transição contínua, sem estalos, sem "zíper" ao mudar o tamanho da sala.
- Reverb indo a 0 → a cauda já existente se apaga suavemente; depois de apagada, o som volta a ser idêntico ao original.
- Pausa e retomada com reverb > 0 → a cauda congela e continua ao retomar; seek e rewind → cauda antiga apagada; loop → a cauda passa por cima do recomeço (apagar ali seria um corte, não há fade); sem estalo (FR-008).
- Demo com só uma mão → é a principal; o reverb fica em 0. Segunda mão aparece → o reverb sobe a partir de 0, sem salto.
- Demo: mãos se cruzando ou uma tapando a outra → papéis mantidos pela posição anterior; se a detecção trocar, nenhum eixo salta (limite de variação).
- Fim da música com reverb > 0 → a música termina no lugar certo (Finished/rewind/loop como antes); a cauda do último trecho não é cortada de forma brusca.
- Stop → para tudo, inclusive a cauda (com o fade de parada de sempre).
- Combinação com timbre (006) e tom (007) → funciona; ordem: tempo/tom → timbre → reverb → volume.
- Mono/estéreo, 44,1/48 kHz → mesmo comportamento; em estéreo o reverb pode dar sensação de espaço, em mono continua audível.
- Trecho alto + reverb 1,0 + volume no teto → sem passar do teto e sem distorção audível de recorte.
- Reverb alto por muito tempo → estável (não cresce sem fim, não fica com zumbido nem ruído novo).
- Player parado/terminado/dispositivo perdido → pedido ignorado com aviso, como os demais controles.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A lib MUST oferecer um controle de reverb na faixa 0..1 (0 = seco; 1 = sala grande e bem molhada), aplicável a qualquer momento, que retorna na hora.
- **FR-002**: O controle MUST mover juntos o tamanho percebido da sala (duração da cauda) e a quantidade de ambiente na mistura, de forma contínua e monotônica.
- **FR-003**: Reverb 0 (pedido e efetivo, com a cauda já apagada) MUST produzir o mesmo som de antes da feature.
- **FR-004**: Mudanças de reverb MUST ser suaves (rampa), sem estalos nem "zíper", inclusive a 30 pedidos/s.
- **FR-005**: Com qualquer reverb, o pico de saída MUST NOT passar do teto de volume, e o nível percebido MUST NOT subir de forma brusca ao aumentar o reverb (compensação de nível).
- **FR-006**: O reverb MUST ser estável: sem crescer sem fim, sem oscilação própria audível, sem valores inválidos na saída.
- **FR-007**: Valores fora da faixa MUST ser limitados; NaN/infinito MUST ser ignorados; nos dois casos com aviso único e contagem no status (como os controles existentes).
- **FR-008**: Na **pausa**, a cauda MUST congelar junto com a música (some com o fade de pausa e continua de onde estava ao retomar). No **seek** (e no rewind), a cauda do trecho antigo MUST ser apagada: o trecho novo começa limpo. No **loop**, a cauda passa por cima do recomeço. No **fim** sem loop, a cauda MUST soar até sumir antes de o player terminar. Em qualquer caso, sem estalo.
- **FR-009**: Posição, duração, seek, loop, rewind e fim da música MUST continuar corretos com qualquer reverb.
- **FR-010**: O status MUST incluir reverb pedido, reverb efetivo e contagem de clamps de reverb; as opções de abertura MUST permitir definir o reverb inicial (padrão 0).
- **FR-011**: O binding Python MUST expor o mesmo controle, opção e campos de status, com a mesma forma da API Rust (D-36), stubs incluídos.
- **FR-012**: Comportamentos existentes (velocidade, BPM, tom, volume, timbre, transporte, avisos, dispositivo perdido) MUST continuar iguais; testes existentes continuam passando.
- **FR-013**: O processamento MUST respeitar as regras de tempo real: nada de alocar, bloquear ou fazer I/O no callback de áudio.
- **FR-014**: A demo MUST detectar até duas mãos, manter os papéis "principal" e "segunda" estáveis entre quadros, mapear a altura da segunda mão para o reverb 0..1 (com a mesma suavização, limite de variação e volta ao normal dos outros eixos), voltar o reverb a 0 quando a segunda mão não aparece, e mostrar na janela as duas mãos e o reverb.
- **FR-015**: A demo MUST ter uma opção para desligar o eixo de reverb (reverb fica 0).
- **FR-016**: MUST existir um exemplo (Rust e Python) que varre o reverb, mostra pausa/seek com cauda e pedidos fora da faixa, para ouvir sem câmera.

### Key Entities

- **Reverb**: quantidade 0..1; pedido e efetivo.
- **Cauda**: som que continua depois do sinal original (eco difuso da "sala"); sua duração cresce com o reverb.
- **Status**: ganha reverb pedido, efetivo e clamps.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Com reverb 0 (e sem cauda pendente), a saída é idêntica à de antes da feature (diferença máxima por amostra ≤ 1e-6).
- **SC-002**: Um estalo curto (impulso) com reverb 1,0 gera uma cauda que cai 60 dB em 2 a 4 s; com reverb 0,3, em até 1 s. A duração cresce de forma monotônica com o reverb.
- **SC-003**: Com volume no teto, reverb 1,0 e um sinal no nível máximo do arquivo por 10 s, o pico de saída não passa do teto; o nível médio (RMS) com reverb 1,0 fica a no máximo +3 dB do nível com reverb 0.
- **SC-004**: Varrer o reverb de 0 a 1 e de volta a 30 pedidos/s por 30 s não produz estalos (escuta do Carlos) nem descontinuidades acima do limite dos testes de rampa existentes.
- **SC-005**: Ruído/silêncio de entrada por 60 s com reverb 1,0 não produz saída crescente nem oscilação: a saída cai abaixo de −90 dBFS em até 10 s depois do fim do sinal.
- **SC-006**: A chamada de reverb retorna em ≤ 1 ms (pior caso).
- **SC-007**: Com reverb 0, o custo no callback aumenta no máximo 5 % em relação a antes da feature; com reverb 1,0, o callback inteiro usa no máximo 10 % do tempo real na máquina de desenvolvimento, sem underruns. (Proposta; confirmar no plano.)
- **SC-008**: Na demo, subir/descer a segunda mão muda o reverb de forma audível em 10 de 10 movimentos sem mudar velocidade, timbre e tom de forma perceptível; segunda mão parada não faz o reverb tremer; tirar a segunda mão leva o reverb a 0 e não mexe nos outros eixos.

## Assumptions

- Escopo fechado por D-45: um botão 0..1, limitador e compressão ficam para o 009; demo com a altura da segunda mão (sem segunda mão = seco); pausa congela a cauda e seek a apaga.
- Reverb algorítmico (sem impulso gravado/convolução); sem presets.
- A demo passa a detectar até duas mãos (no 005 era uma só, para estabilidade): a estabilidade fica garantida pelos papéis por continuidade de posição (FR-014), e o custo extra de detecção entra no orçamento de 100 ms.
- Rampa do reverb na mesma ordem das outras (~200 ms).
- O reverb vem depois de tempo/tom e timbre e antes do volume e da proteção de teto.
- Até o 009 existir, a proteção de teto continua sendo a atual; o reverb compensa o próprio nível para não depender dela.
- Orçamento de CPU proposto (SC-007), a confirmar no plano depois de medir.
- Só Linux (D-33); Python ≥ 3.10 (D-38).
- A demo segue privada e local como no 005/006/007.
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
| **SIG-001** | Pedido de reverb vindo do código | Não se aplica (a lib não infere estado, D-16) | Ambiente muda suavemente | Fora da faixa → limita; NaN → ignora; aviso e contagem |
| **SIG-002** | Demo: altura da segunda mão da pessoa em frente à câmera (até duas mãos detectadas) | Altura 0..1 + confiança da detecção (005); papéis "principal/segunda" por continuidade de posição; **não** infere emoção nem intenção | Reverb 0..1 suave | Sem segunda mão → segura e volta a 0; sem nenhuma mão → tudo volta ao normal |

### Timing & Pacing *(Principle V)*

- **TIM-001**: Chamada de reverb retorna em ≤ 1 ms (SC-006); a mudança começa a ser ouvida na latência do core (~68 ms, D-27).
- **TIM-002**: Toda mudança de reverb passa por rampa (~200 ms) sem estalos; na demo, mais a suavização da mão (One Euro + limite de variação).
- **TIM-003**: Na demo, sem a segunda mão o reverb volta a 0 no mesmo tempo dos outros eixos (segura 0,5 s, volta em 2 s); a cauda que já soava se apaga naturalmente. Detectar duas mãos não pode estourar o orçamento quadro → comando (≤ 100 ms).

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Valores inválidos nunca derrubam nem silenciam o áudio (FR-007).
- **FAIL-002**: Estado interno inválido do reverb (ex.: valor não finito) é detectado e zerado sem derrubar o áudio, com o som seguindo seco.
- **FAIL-003**: Na demo, detecção errada (mão trocada, segunda mão falsa) só move os eixos dentro da faixa, de forma suave e reversível; sem segunda mão, o reverb volta a 0.

### Privacy & Consent *(Principle II)*

- **PRIV-001**: A lib não sensoria pessoas; sem dados pessoais.
- **PRIV-002**: Na demo, as mesmas regras do 005 (imagens só em memória, nada gravado/enviado, indicador de câmera).

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: O reverb volta ao seco com um comando (reverb 0) ou parando a música (stop corta também a cauda); na demo, teclas de pausa e saída continuam valendo.
- **CTRL-002**: O status mostra reverb pedido e efetivo (US3); a janela da demo mostra o reverb atual.

### Safety Limits *(Principle I)*

- **SAFE-001**: Reverb limitado a 0..1 na lib (independente de quem chama) e de novo na demo.
- **SAFE-002**: O reverb nunca leva a saída acima do teto de volume e compensa o próprio nível (FR-005).
- **SAFE-003**: Sem mudanças bruscas: rampa na lib + suavização na demo; cauda nunca cortada de forma brusca (exceto pelo fade de stop).

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: Validação técnica por testes automáticos (SC-001..SC-003, SC-005..SC-007) e escuta do Carlos (SC-004, SC-008).
- **EVAL-002**: Amostra de uma pessoa (o Carlos); colegas na primeira versão.
- **EVAL-003**: Critério: SC-001..SC-008 atendidos.

### Audio Output *(hri-audio)*

- **Listening setup**: alto-falante ou fone.
- **AUD-001** *(I)*: Teto de volume respeitado com qualquer reverb (SAFE-002).
- **AUD-002** *(I, V)*: Sem mudanças bruscas de ambiente; sem estalos em pausa/seek/loop/fim com reverb > 0.
- **AUD-003** *(VI)*: Reverb estável, sem crescer nem oscilar (FR-006); falhas de dispositivo como antes.
- **AUD-004** *(V)*: Na demo, o reverb acompanha a segunda mão com a mesma latência dos outros eixos (quadro → comando ≤ 100 ms + core), já contando a detecção de duas mãos.
- **AUD-005** *(III, VIII)*: O gesto é controle explícito da pessoa, não induz estado; o mapeamento é validado pela percepção do Carlos.
- **AUD-006** *(I, II)*: Reverb muito alto deixa a música "embolada" e pode cansar quem está perto; a demo mantém o volume no teto conservador (0,8).
