# Feature Specification: Limitador e compressor (009-limiter-compressor)

**Feature Branch**: `009-limiter-compressor`

**Created**: 2026-12-15

**Status**: Draft

**Input**: User description: "Feature pós-marco 6 (D-45, D-46): limitador e compressor em tempo real no moodulator. Limitador sempre ligado, no fim da cadeia (depois do volume), teto fixo em 0 dBFS: substitui o clipping duro de hoje e só atua onde ele aconteceria (volume > 1 até max_volume 4, ressonância do filtro, reverb); com volume ≤ 1 numa música que não passa do topo, a saída continua igual ao original; transparente (sem distorção audível, sem bombeamento), sem latência perceptível. Compressão opcional por um botão set_compression(0..1): 0 = desligada (bit a bit), 1 = bem comprimida (som mais denso/constante); limiar, razão e ganho de compensação andam juntos; rampa suave, sem estalos; o nível percebido não salta ao ligar. Disponível em Rust e Python (PlayerOptions, Status com redução de ganho atual para feedback, como set_reverb), fora da faixa limitado com aviso, NaN ignorado. Comportamento em pausa/seek/loop/fim coerente com o resto. Demo da mão: sem gesto novo; uma tecla (ex.: c) alterna compressão 0 ↔ 0,7, com linha no HUD. Orçamento de CPU a definir. Fora do escopo: teto configurável, parâmetros clássicos (threshold/ratio/attack/release), multibanda, sidechain, máquina de estados (D-16)."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Aumentar o volume sem distorcer (Priority: P1)

Quem programa abre o player com teto de volume acima de 1 (ex.: 2) e sobe o volume, ou usa ressonância alta e reverb. Hoje, quando a saída passaria do máximo digital, ela é cortada "na marra" e distorce. Com a feature, a proteção no fim da cadeia segura os picos de forma suave: a música fica mais alta sem chiado de recorte, e nunca passa do máximo.

**Why this priority**: Segurança auditiva (princípio I) e qualidade: é a parte "sempre ligada" e protege todos os outros efeitos.

**Independent Test**: Tocar um trecho alto com volume 2 e comparar com a versão de antes: sem distorção de recorte audível, pico de saída no máximo digital.

**Acceptance Scenarios**:

1. **Given** volume 2 e um trecho alto, **When** a música toca, **Then** os picos são segurados no máximo digital sem distorção de recorte audível e sem "bombeamento".
2. **Given** volume ≤ 1 e uma música que não chega ao máximo, **When** a música toca, **Then** o som é o mesmo de antes da feature.
3. **Given** ressonância alta (006) ou reverb 1 (008) num trecho alto, **When** a saída passaria do máximo, **Then** a proteção segura os picos do mesmo jeito.
4. **Given** qualquer combinação de velocidade, tom, timbre, reverb, volume e compressão, **When** a música toca, **Then** o pico de saída nunca passa do máximo digital.

---

### User Story 2 - Deixar o som mais denso com um botão (Priority: P1)

Quem programa pede uma quantidade de compressão de 0 a 1. Com 0 nada muda; aumentando, as partes baixas e altas da música ficam mais próximas (som mais "constante", útil em ambiente barulhento ou alto-falante pequeno), sem o nível geral saltar ao ligar.

**Why this priority**: É a parte "opcional" pedida no D-45/D-46.

**Independent Test**: Com a música tocando, pedir compressão 0,5, 1 e 0 e ouvir: diferença entre partes baixas e altas diminui, o volume médio não salta, e volta ao original sem estalo.

**Acceptance Scenarios**:

1. **Given** compressão 0, **When** a compressão vai para 1, **Then** as partes baixas e altas ficam audivelmente mais próximas, com transição suave e sem salto de nível.
2. **Given** compressão 1, **When** volta a 0, **Then** o som volta suavemente ao original.
3. **Given** compressão 0, **When** a música toca, **Then** o som é o mesmo de antes da feature.
4. **Given** compressão > 0, **When** velocidade, tom, timbre, reverb, volume, pausa, seek, loop ou fim acontecem, **Then** esses controles funcionam como antes e a posição continua correta.

---

### User Story 3 - Ver a compressão e a proteção no status (Priority: P2)

O status mostra a compressão pedida e a efetiva (com rampa), a contagem de pedidos limitados e quanto o som está sendo reduzido agora (pela compressão e pela proteção de pico). As opções de abertura permitem definir a compressão inicial.

**Why this priority**: Transparência (princípio VII): quem usa precisa saber quando a proteção está agindo (ex.: volume alto demais).

**Independent Test**: Abrir com compressão 0,5 e ler o status antes de tocar; tocar com volume 3 e ver a redução de pico no status.

**Acceptance Scenarios**:

1. **Given** um pedido de compressão, **When** o status é lido durante a transição, **Then** mostra pedido e efetivo convergindo.
2. **Given** volume alto num trecho alto, **When** o status é lido, **Then** mostra a redução que a proteção está aplicando; num trecho baixo, mostra redução zero.
3. **Given** valor fora de 0..1, NaN ou infinito, **When** pedido, **Then** é limitado (ou ignorado, se não finito), com aviso único e contagem, como os demais controles.

---

### User Story 4 - Alternar a compressão na demo (Priority: P3)

Na demo da webcam, uma tecla alterna a compressão entre desligada e um valor fixo (0,7). A janela mostra a compressão atual e a redução que está acontecendo. Os gestos não mudam.

**Why this priority**: Permite comparar ao vivo sem gesto novo (D-46).

**Independent Test**: Com a demo rodando, apertar a tecla algumas vezes e ouvir/ver a mudança.

**Acceptance Scenarios**:

1. **Given** a demo rodando, **When** a pessoa aperta a tecla, **Then** a compressão alterna entre 0 e 0,7 com transição suave, e a janela mostra o novo valor.
2. **Given** a compressão ligada, **When** os gestos mudam velocidade, timbre, tom e reverb, **Then** tudo funciona como antes.
3. **Given** a demo, **When** a pessoa olha a janela, **Then** vê a compressão atual e a redução de ganho.

### Edge Cases

- Compressão fora de 0..1 → limita com aviso; NaN/infinito → ignorado com aviso (D-18/D-21); contador aumenta.
- Pedidos de compressão a 30 Hz → transição contínua, sem estalos nem "zíper".
- Volume no máximo permitido (4) num trecho alto → proteção reduzindo muito (até ~12 dB): pico no máximo digital, som mais "achatado", mas sem chiado de recorte nem estalos.
- Pico isolado muito rápido (ex.: batida seca) acima do máximo → segurado sem passar; sem estalo.
- Proteção agindo por muito tempo e depois o sinal cai → o ganho volta ao normal de forma suave, sem "respiração" audível.
- Pausa → a proteção e a compressão congelam junto com a música e continuam ao retomar; seek/rewind → começam do zero no trecho novo (sem redução "herdada" do trecho antigo), ainda sem nunca passar do máximo; loop → continuam por cima do recomeço; fim → a cauda do reverb (008) também passa pela proteção.
- Stop → para tudo com o fade de sempre.
- Silêncio longo com compressão 1 → não levanta ruído de fundo de forma audível (sem "chiado" crescendo nas pausas da música).
- Compressão com ganho de compensação + volume alto → a proteção segura o resultado; pico no máximo digital.
- Mono/estéreo, 44,1/48 kHz → mesmo comportamento; em estéreo, os dois canais são reduzidos juntos (a imagem estéreo não "anda").
- Estado interno inválido (valor não finito) → detectado e zerado; o áudio segue, sem passar do máximo.
- Player parado/terminado/dispositivo perdido → pedido ignorado com aviso, como os demais controles.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A lib MUST ter uma proteção de pico **sempre ligada** no fim da cadeia (depois do volume) que garante que a saída nunca passa do teto `min(1, max_volume)` (nunca acima de 0 dBFS; com `max_volume` < 1, o próprio teto de volume), substituindo o corte duro atual. *(Ajuste na implementação, D-46: mantém a garantia do 008.)*
- **FR-002**: A proteção MUST ser transparente: quando o sinal não chega ao máximo, a saída é a mesma de antes da feature (no máximo com um atraso fixo imperceptível); quando chega, reduz o ganho de forma suave, sem distorção de recorte audível e sem bombeamento.
- **FR-003**: A proteção MUST tratar os canais juntos (mesma redução em todos), preservando a imagem estéreo.
- **FR-004**: A lib MUST oferecer um controle de compressão 0..1 (0 = desligada; 1 = bem comprimida), aplicável a qualquer momento, que retorna na hora; limiar, razão e compensação de nível andam juntos, de forma contínua e monotônica.
- **FR-005**: Compressão 0 MUST produzir o mesmo som de antes da feature (com a proteção de pico inativa quando o sinal não chega ao máximo).
- **FR-006**: Mudanças de compressão MUST ser suaves (rampa), sem estalos nem "zíper", inclusive a 30 pedidos/s; o nível percebido MUST NOT saltar ao ligar ou desligar (compensação de nível).
- **FR-007**: Valores fora da faixa MUST ser limitados; NaN/infinito MUST ser ignorados; nos dois casos com aviso único e contagem no status.
- **FR-008**: Na **pausa**, proteção e compressão congelam junto com a música; no **seek/rewind**, recomeçam sem redução herdada; no **loop**, continuam; no **fim**, a cauda do reverb também passa pela proteção. Em todos os casos, sem estalo e sem passar do máximo.
- **FR-009**: Posição, duração, seek, loop, rewind e fim MUST continuar corretos com qualquer compressão e qualquer redução de pico.
- **FR-010**: O status MUST incluir compressão pedida e efetiva, contagem de clamps de compressão e a redução de ganho atual (compressão e proteção de pico); as opções de abertura MUST permitir definir a compressão inicial (padrão 0). O teto da proteção não é configurável (D-46).
- **FR-011**: O binding Python MUST expor o mesmo controle, opção e campos de status, com a mesma forma da API Rust (D-36), stubs incluídos.
- **FR-012**: Comportamentos existentes (velocidade, BPM, tom, volume e seu teto, timbre, reverb, transporte, avisos, dispositivo perdido) MUST continuar iguais; testes existentes continuam passando.
- **FR-013**: O processamento MUST respeitar as regras de tempo real: nada de alocar, bloquear ou fazer I/O no callback de áudio.
- **FR-014**: A demo MUST ter uma tecla que alterna a compressão entre 0 e 0,7 e MUST mostrar na janela a compressão atual e a redução de ganho; os gestos não mudam.
- **FR-015**: MUST existir um exemplo (Rust e Python) que mostra a proteção com volume acima de 1, varre a compressão, e mostra pedidos fora da faixa, para ouvir sem câmera.

### Key Entities

- **Máximo digital (0 dBFS)**: maior valor que a saída pode ter; é o teto da proteção de pico. Diferente do **teto de volume** (`max_volume`, até 4), que limita o ganho pedido.
- **Proteção de pico (limitador)**: sempre ligada; reduz o ganho só quando a saída passaria do teto `min(1, max_volume)`.
- **Compressão**: quantidade 0..1; pedido e efetivo; aproxima partes baixas e altas.
- **Redução de ganho**: quanto (em dB) o som está sendo reduzido agora pela compressão e pela proteção.
- **Status**: ganha compressão pedida, efetiva, clamps e redução de ganho atual.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Com compressão 0 e um sinal que nunca chega ao máximo digital, a saída é idêntica à de antes da feature (diferença máxima por amostra ≤ 1e-6), desconsiderando um atraso fixo de no máximo 5 ms.
- **SC-002**: Com qualquer combinação de controles (volume até 4, ressonância máxima, reverb 1, compressão 0..1) e sinais de teste no topo do arquivo (ruído, tons, batidas secas), o pico de saída nunca passa de `min(1, max_volume)` em 60 s.
- **SC-003**: Um tom puro 6 dB acima do máximo (volume 2) sai com distorção harmônica total ≤ 1 % (o corte duro de hoje dá ~20 %) e com nível estável (variação ≤ 0,5 dB depois de 100 ms).
- **SC-004**: Com compressão 1, um sinal que alterna trechos a −30 dBFS e −6 dBFS sai com diferença de nível entre eles reduzida no mínimo à metade (24 dB → ≤ 12 dB); a diferença diminui de forma monotônica com o botão.
- **SC-005**: Ligar a compressão (0 → 1) numa música muda o nível médio (RMS) em no máximo ±3 dB.
- **SC-006**: Varrer a compressão de 0 a 1 e de volta a 30 pedidos/s por 30 s, e tocar com volume 3, não produz estalos (escuta do Carlos) nem descontinuidades acima do limite dos testes de rampa existentes.
- **SC-007**: A chamada de compressão retorna em ≤ 1 ms (pior caso).
- **SC-008**: Com compressão 0 e sem picos, o custo no callback aumenta no máximo 5 % em relação a antes da feature; com compressão 1 e proteção agindo, o callback inteiro usa no máximo 10 % do tempo real na máquina de desenvolvimento, sem underruns. (Proposta; confirmar no plano.)
- **SC-009**: Na demo, a tecla alterna a compressão em 10 de 10 apertos, com a janela mostrando o valor e a redução, sem mudar os eixos dos gestos.

## Assumptions

- Escopo fechado por D-45/D-46: proteção sempre ligada com teto fixo em 0 dBFS (sem opção); compressão por um botão 0..1; demo com tecla, sem gesto.
- A proteção pode usar um atraso fixo pequeno (≤ 5 ms) para enxergar picos antes de chegarem; ter ou não esse atraso é decisão do plano. Ele soma à latência do core (~68 ms, D-27) sem mudar a percepção.
- Ordem da cadeia: tempo/tom → timbre → reverb → volume → compressão → proteção de pico. O plano confirma se a compressão vem antes ou depois do volume e se a proteção interna do reverb (008) continua necessária.
- A proteção atua em amostras (picos entre amostras, "true peak", ficam fora do escopo).
- Rampa da compressão na mesma ordem das outras (~200 ms).
- Orçamento de CPU proposto (SC-008), a confirmar no plano depois de medir.
- Só Linux (D-33); Python ≥ 3.10 (D-38).
- A demo segue privada e local como no 005..008; tecla `c` (a confirmar no plano se não conflitar).
- Validação de escuta pelo Carlos; colegas na primeira versão (D-39).

## Human-Robot Interaction *(mandatory)*

### Interaction Context *(Principles I, VIII)*

- **People**: quem programa a lib; na demo, uma pessoa em frente à webcam e quem está perto do alto-falante.
- **Setting**: laboratório/mesa; alto-falante ou fone.
- **Duration & frequency**: demonstrações de minutos; compressão muda raramente (tecla), volume a ~30 pedidos/s na demo.
- **Vulnerable groups**: nenhum esperado; a proteção beneficia quem ouve de fone.

### Signal Contract *(Principles III, IV)*

| ID | Sensed (what, from whom) | Inferred state (+ confidence) | Output effect | When missing / out of range |
|----|--------------------------|-------------------------------|---------------|-----------------------------|
| **SIG-001** | Pedido de compressão vindo do código | Não se aplica (a lib não infere estado, D-16) | Dinâmica muda suavemente | Fora da faixa → limita; NaN → ignora; aviso e contagem |
| **SIG-002** | Demo: tecla apertada pela pessoa | Não se aplica: comando explícito, sem inferência | Compressão alterna 0 ↔ 0,7 | Sem tecla → nada muda |
| **SIG-003** | Nível do próprio sinal de áudio (não de pessoas) | Não se aplica | Proteção reduz ganho só acima do máximo | Sinal inválido → estado zerado, saída segura |

### Timing & Pacing *(Principle V)*

- **TIM-001**: Chamada de compressão retorna em ≤ 1 ms (SC-007); a mudança é ouvida na latência do core (~68 ms, D-27) mais o atraso fixo da proteção, se houver (≤ 5 ms).
- **TIM-002**: Mudanças de compressão passam por rampa (~200 ms); a proteção reage a picos antes que passem do máximo e solta o ganho de forma suave (sem bombeamento).
- **TIM-003**: Na demo, apertar a tecla muda a compressão dentro da rampa; nenhum gesto fica mais lento por causa da feature (quadro → comando ≤ 100 ms como antes).

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Valores inválidos nunca derrubam nem silenciam o áudio (FR-007).
- **FAIL-002**: Estado interno inválido de compressão ou proteção é detectado e zerado sem derrubar o áudio; a saída continua sem passar do máximo.
- **FAIL-003**: Se a proteção falhar em segurar algum valor (ex.: não finito), um último corte duro garante que nada acima do máximo nem inválido chegue ao dispositivo.

### Privacy & Consent *(Principle II)*

- **PRIV-001**: A lib não sensoria pessoas; sem dados pessoais. A proteção "olha" só o próprio áudio.
- **PRIV-002**: Na demo, as mesmas regras do 005 (imagens só em memória, nada gravado/enviado, indicador de câmera).

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: A compressão desliga com um comando (0) ou pela tecla na demo; stop e pausa continuam valendo. A proteção não pode ser desligada (segurança), mas não age em sinais abaixo do máximo.
- **CTRL-002**: O status e a janela da demo mostram a compressão e a redução de ganho atual, para quem usa saber quando a proteção está agindo.

### Safety Limits *(Principle I)*

- **SAFE-001**: Compressão limitada a 0..1 na lib (independente de quem chama) e de novo no motor.
- **SAFE-002**: A saída nunca passa de `min(1, max_volume)`, com qualquer combinação de controles (FR-001, SC-002).
- **SAFE-003**: Sem mudanças bruscas: rampa na compressão, reação suave da proteção; o ganho de compensação nunca leva a saída acima do máximo.

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: Validação técnica por testes automáticos (SC-001..SC-005, SC-007, SC-008) e escuta do Carlos (SC-006, SC-009).
- **EVAL-002**: Amostra de uma pessoa (o Carlos); colegas na primeira versão.
- **EVAL-003**: Critério: SC-001..SC-009 atendidos.

### Audio Output *(hri-audio)*

- **Listening setup**: alto-falante ou fone.
- **AUD-001** *(I)*: Pico de saída nunca acima de 0 dBFS (SAFE-002); teto de volume respeitado.
- **AUD-002** *(I, V)*: Sem estalos nem bombeamento audível ao comprimir, ao proteger, em pausa/seek/loop/fim.
- **AUD-003** *(VI)*: Proteção e compressão estáveis (sem oscilar, sem levantar ruído de fundo de forma audível); falhas de dispositivo como antes.
- **AUD-004** *(V)*: Atraso acrescentado ≤ 5 ms; a demo continua com quadro → comando ≤ 100 ms + core.
- **AUD-005** *(III, VIII)*: A compressão é controle explícito (código ou tecla), não induz estado; o efeito é validado pela percepção do Carlos.
- **AUD-006** *(I, II)*: Compressão alta deixa a música mais "alta" na média e pode cansar quem está perto; a demo mantém o teto de volume conservador (0,8) e a compensação de nível evita salto ao ligar.
