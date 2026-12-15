# Feature Specification: Máquina de estados de humor (010-mood-state-machine)

**Feature Branch**: `010-mood-state-machine`

**Created**: 2026-12-15

**Status**: Draft

**Input**: User description: "Feature pós-marco 6 (D-16, D-47): máquina de estados ("mood") em Python puro dentro do pacote moodulator (ex.: moodulator.mood; pacote misto no maturin, import moodulator continua igual). O usuário define estados com nome e alvos de parâmetros do player (velocidade, volume, timbre, ressonância, tom, reverb, compressão; parâmetro não definido = a máquina não mexe nele) e um estado neutro. Entrada por rótulos com confiança: o código do usuário chama observe(rótulo, confiança 0..1) a cada quadro; a máquina só troca de estado quando a confiança passa de um limiar de entrada por um tempo mínimo, só sai abaixo de um limiar de saída (histerese), fica um tempo mínimo em cada estado e volta ao neutro sem observações por um tempo; go(estado) força um estado. Transição suave entre os parâmetros de um estado e outro (duração configurável), sem saltos; os limites do player continuam valendo. Status/eventos legíveis: estado atual, candidato, confiança, progresso da transição, motivo da troca. Determinística e testável sem áudio (tempo injetável). Exemplo sem câmera com roteiro de observações simuladas (com ruído, para mostrar a histerese) e teclas na demo da mão escolhendo estados. Fora do escopo: detector de rosto/emoção, aprendizado, estados em Rust, múltiplas máquinas sincronizadas."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Ligar um detector a humores musicais sem saber Rust (Priority: P1)

Uma pessoa do grupo tem um detector (de expressão, gesto, postura...) que, a cada quadro, estima rótulos com uma confiança (ex.: "alegre" 0,8). Ela define, em poucas linhas de Python, alguns estados com nome e o som de cada um (ex.: "calmo" = mais lento, mais reverb; "agitado" = mais rápido, mais comprimido) e um estado neutro. A cada quadro, ela repassa as estimativas para a máquina e pede a atualização; a música muda de humor sozinha, de forma suave, e só quando a estimativa é firme.

**Why this priority**: É o objetivo da D-16 e o ponto forte do projeto (HRI a partir do Python). Sem isso, cada projeto do grupo teria de reescrever histerese, temporização e transições.

**Independent Test**: Com um relógio simulado e sem áudio, alimentar a máquina com um roteiro de estimativas e conferir em que estado ela está e quais valores ela manda para o player a cada instante.

**Acceptance Scenarios**:

1. **Given** estados "calmo" e "agitado" e o neutro, **When** o código informa "agitado" com confiança 0,8 a cada quadro por 1 s, **Then** a máquina entra em "agitado" e começa a transição dos parâmetros.
2. **Given** a máquina em "agitado", **When** a confiança de "agitado" cai para 0,5 (entre os limiares de saída e de entrada), **Then** a máquina continua em "agitado".
3. **Given** a máquina em "agitado" há mais que o tempo mínimo, **When** a confiança fica abaixo de 0,4 por 1 s, **Then** a máquina volta ao neutro.
4. **Given** a máquina em qualquer estado, **When** nenhuma estimativa chega por 2 s, **Then** a máquina volta ao neutro (respeitado o tempo mínimo no estado).
5. **Given** um estado que não define reverb, **When** a máquina entra nele, **Then** o reverb volta ao valor neutro; um parâmetro que nenhum estado define nunca é tocado pela máquina.

---

### User Story 2 - Trocas suaves e estáveis, sem "piscar" de humor (Priority: P1)

Quem ouve não deve perceber saltos: cada troca de estado é uma transição gradual (2 s por padrão) de todos os parâmetros. Estimativas ruidosas perto dos limiares não fazem o som ficar trocando de humor.

**Why this priority**: Um robô que muda de humor a cada quadro parece quebrado e cansa quem está perto (princípios I e V). A histerese e a transição são o valor principal da máquina.

**Independent Test**: Roteiro com ruído (confiança oscilando em torno dos limiares) e roteiro com trocas no meio de uma transição; conferir o número de trocas e que nenhum parâmetro salta entre atualizações consecutivas.

**Acceptance Scenarios**:

1. **Given** estimativas oscilando ±0,15 em torno de 0,5 por 60 s, **When** a máquina roda, **Then** nenhuma troca acontece.
2. **Given** uma transição de "calmo" para "agitado" pela metade, **When** a máquina troca para o neutro, **Then** a nova transição começa dos valores atuais, sem salto.
3. **Given** a máquina acabou de entrar num estado, **When** outra estimativa forte aparece antes do tempo mínimo no estado (3 s), **Then** a troca espera esse tempo.

---

### User Story 3 - Mão e humor juntos (Priority: P2)

O estado dá a **base** de cada parâmetro e o código do usuário dá um **ajuste** em cima, também pela máquina (ex.: a altura da mão acelera ou desacelera em relação à velocidade do humor). Os dois nunca brigam pelo mesmo controle do player.

**Why this priority**: A demo e os projetos do grupo já controlam parâmetros continuamente (gestos). Sem essa composição, ligar a máquina desligaria os gestos (escolha do Carlos: "estado define a base").

**Independent Test**: Com um estado que define velocidade e um ajuste de velocidade variando, conferir o valor enviado ao player: base do estado (com transição) combinada com o ajuste, sempre dentro da faixa do player.

**Acceptance Scenarios**:

1. **Given** o estado "calmo" com velocidade-base 0,85 e um ajuste neutro, **When** a máquina atualiza, **Then** o player recebe a velocidade-base.
2. **Given** a mesma base e um ajuste que acelera, **When** a máquina atualiza, **Then** o player recebe a base combinada com o ajuste, limitada à faixa do player.
3. **Given** um ajuste para um parâmetro que nenhum estado define, **When** a máquina atualiza, **Then** o player recebe o valor neutro combinado com o ajuste.

---

### User Story 4 - Ver e controlar o que a máquina está fazendo (Priority: P2)

Quem usa vê, a qualquer momento, o estado atual, o candidato e há quanto tempo ele está firme, as confianças recentes, o progresso da transição e o motivo da última troca ("estimativa", "sem estimativas", "forçado"). Pode forçar um estado (ex.: por tecla) e devolver o controle à máquina depois.

**Why this priority**: Transparência e controle humano (princípio VII); depurar uma interação sem ver o estado interno é inviável.

**Independent Test**: Forçar um estado, conferir o status e que as estimativas não o tiram dali; devolver o controle e conferir que as regras automáticas voltam a valer.

**Acceptance Scenarios**:

1. **Given** a máquina em modo automático, **When** o código força "calmo", **Then** a transição começa na hora, o motivo é "forçado" e estimativas não tiram a máquina de "calmo".
2. **Given** a máquina forçada, **When** o código devolve o controle, **Then** as regras automáticas voltam a valer a partir das próximas estimativas.
3. **Given** qualquer momento, **When** o código consulta o status, **Then** recebe estado, modo, candidato, confianças, progresso da transição, motivo e contadores de estimativas ignoradas, em texto legível.

---

### User Story 5 - Ver e ouvir sem câmera, e na demo da mão (Priority: P3)

Um exemplo roda um roteiro de estimativas simuladas (com ruído) sobre uma música e imprime o que a máquina decide. Na demo da mão, teclas escolhem estados e a janela mostra o humor atual, com os gestos agindo em cima.

**Why this priority**: Validação de escuta e demonstração; não bloqueia o uso da biblioteca.

**Independent Test**: Rodar o exemplo e conferir a sequência impressa de estados; na demo, apertar as teclas e ver a troca na janela.

**Acceptance Scenarios**:

1. **Given** o exemplo com o roteiro padrão, **When** ele roda, **Then** imprime as trocas de estado com motivo e tempo, e nenhuma troca acontece nos trechos de ruído.
2. **Given** a demo da mão, **When** a pessoa aperta a tecla de um estado, **Then** a música vai para esse humor e a janela mostra o estado e a transição; a tecla de "automático" devolve o controle à máquina.

---

### Edge Cases

- Rótulo que não corresponde a nenhum estado → ignorado, contado no status, aviso único.
- Confiança fora de 0..1 → limitada; NaN/infinito → estimativa ignorada; contados no status.
- Vários rótulos no mesmo quadro acima do limiar → vale o de maior confiança como candidato; empate → mantém o candidato atual.
- Candidato muda no meio do tempo de confirmação → a contagem recomeça para o novo candidato.
- Estimativa para o estado atual chegando enquanto outro candidato sobe → o outro só vence se passar do limiar de entrada pelo tempo de confirmação **e** estiver acima da confiança do estado atual.
- Atualização chamada com tempo igual ou anterior ao da última → nada avança (sem erro); relógio que pula para frente (ex.: pausa do processo) → as transições terminam de uma vez; as rampas do próprio player (~200 ms) evitam estalo (ajuste do plano, R5).
- Atualizações muito espaçadas (ex.: 1 por segundo) → o comportamento por tempo continua correto, só com menos passos.
- Player parado, com dispositivo perdido ou terminado → a máquina continua funcionando e não lança erro na atualização; o player ignora/avisa como hoje.
- Código do usuário chama `set_*` direto num parâmetro que a máquina controla → vale a última chamada até a próxima atualização da máquina, que reaplica o valor dela (documentado).
- Definição de estado com valor fora da faixa do player, nome repetido, parâmetro desconhecido ou limiares incoerentes (saída ≥ entrada) → erro claro na criação, não durante a música.
- Duração de transição 0 → troca imediata (o player ainda aplica as próprias rampas, sem estalo).
- Forçar um estado inexistente → erro claro; forçar o estado atual → só muda o modo e o motivo.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A lib MUST oferecer, no pacote Python, uma máquina de estados de humor ligada a um player, escrita em Python e importável sem mudar o `import moodulator` de hoje (D-47).
- **FR-002**: O usuário MUST poder definir estados com nome e valores-base para qualquer subconjunto dos parâmetros do player: velocidade, volume, timbre, ressonância, tom, reverb e compressão; e um estado neutro (que também pode definir valores).
- **FR-003**: Para cada parâmetro que **algum** estado define, o valor neutro MUST ser o do estado neutro ou, se ele não define, o valor do player quando a máquina foi criada. Estados que não definem esse parâmetro usam o valor neutro. Parâmetros que **nenhum** estado define (nem ajuste, FR-010) MUST NOT ser tocados pela máquina.
- **FR-004**: O código do usuário MUST poder informar estimativas `(rótulo, confiança 0..1)` a qualquer momento, várias por quadro; a estimativa de um rótulo vale até chegar outra do mesmo rótulo ou ficar mais velha que o tempo sem estimativas.
- **FR-005**: Troca automática MUST seguir histerese: um rótulo vira estado quando sua confiança fica ≥ limiar de entrada, sem interrupção, pelo tempo de confirmação, e acima da confiança do estado atual; o estado atual só cai para o neutro quando sua confiança fica abaixo do limiar de saída pelo tempo de confirmação, ou quando não chegam estimativas pelo tempo sem estimativas. Toda troca automática MUST respeitar o tempo mínimo no estado.
- **FR-006**: Padrões (escolha do Carlos, "calmo"): entrada 0,6; saída 0,4; confirmação 1 s; tempo mínimo no estado 3 s; sem estimativas 2 s; transição 2 s. Todos MUST ser configuráveis na criação.
- **FR-007**: O usuário MUST poder forçar um estado; a máquina entra nele na hora (sem confirmação nem tempo mínimo) e fica em modo manual, em que estimativas não causam trocas, até o usuário devolver o controle (modo automático).
- **FR-008**: Cada troca MUST iniciar uma transição gradual de todos os parâmetros controlados, dos valores **atuais** (mesmo no meio de outra transição) até os do novo estado, na duração configurada, sem saltos entre atualizações.
- **FR-009**: A máquina MUST aplicar os valores ao player só quando o código pede uma atualização (ex.: a cada quadro), com o tempo atual; MUST NOT usar thread nem temporizador próprio. O tempo MUST poder ser fornecido pelo código (relógio injetável) para testes determinísticos.
- **FR-010**: O código MUST poder definir um **ajuste** por parâmetro, que a máquina combina com a base do estado (com transição) antes de mandar ao player; o ajuste neutro não muda nada; o valor final MUST ficar dentro da faixa do player. A forma de combinar cada parâmetro (multiplicar ou somar) é definida no plano.
- **FR-011**: Mesmas estimativas, ajustes e tempos MUST produzir a mesma sequência de estados e de valores enviados (determinismo).
- **FR-012**: O status MUST mostrar: estado atual, modo (automático/manual), candidato e há quanto tempo está firme, últimas confianças por rótulo, progresso da transição (0..1), valores atuais por parâmetro, motivo e instante da última troca, e contadores de estimativas ignoradas (rótulo desconhecido, confiança inválida). O status MUST deixar claro que os rótulos são estimativas, não fatos sobre a pessoa.
- **FR-013**: O código MUST poder saber de cada troca (de, para, motivo, instante), sem precisar comparar status a cada quadro.
- **FR-014**: Definições inválidas (FR edge cases) MUST gerar erro claro na criação; estimativas inválidas MUST ser ignoradas com aviso único e contagem, sem derrubar nada.
- **FR-015**: A máquina MUST NOT mudar o core em Rust nem a API do player; o binding continua igual para quem não usa a máquina; testes existentes continuam passando.
- **FR-016**: MUST existir um exemplo sem câmera com roteiro de estimativas simuladas (com ruído) tocando uma música, e a demo da mão MUST ter teclas que forçam estados e uma tecla que devolve o modo automático, com a janela mostrando estado, modo e transição; os gestos passam a ser ajustes sobre a base do estado.
- **FR-017**: A documentação MUST explicar, em português e com um exemplo curto, como definir estados, ligar um detector e ler o status.

### Key Entities

- **Estado (humor)**: nome + valores-base para alguns parâmetros do player.
- **Estado neutro**: estado de repouso; para onde a máquina volta sem estimativas firmes.
- **Estimativa**: rótulo + confiança 0..1 + instante; hipótese vinda de um detector externo, nunca um fato sobre a pessoa.
- **Candidato**: rótulo com estimativa firme que pode virar o próximo estado; tem um tempo de confirmação acumulado.
- **Transição**: caminho gradual dos valores atuais aos do novo estado; tem progresso 0..1.
- **Ajuste**: valor por parâmetro dado pelo código (ex.: gesto), combinado com a base.
- **Troca**: evento de, para, motivo (estimativa, sem estimativas, saída abaixo do limiar, forçado, devolvido ao automático) e instante.
- **Configuração**: limiares, tempos e duração da transição.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Com estimativas oscilando ±0,15 em torno de 0,5 por 60 s (30 por segundo), a máquina faz 0 trocas; com uma estimativa a 0,8 sustentada, a troca acontece em 1 s ± 1 quadro.
- **SC-002**: Sem estimativas, a máquina volta ao neutro em 2 s ± 1 quadro (ou ao fim do tempo mínimo no estado, o que vier depois).
- **SC-003**: Em todas as trocas dos testes (inclusive no meio de transições), nenhum parâmetro muda entre duas atualizações consecutivas a 30 por segundo mais do que 1,5× o passo de uma transição linear completa na duração configurada; a transição termina em 2 s ± 1 quadro.
- **SC-004**: O mesmo roteiro rodado duas vezes produz sequências idênticas de estados e de valores enviados.
- **SC-005**: Com 10 estados e 5 rótulos por quadro, informar estimativas e atualizar leva ≤ 1 ms por quadro no pior caso (60 s a 30 por segundo).
- **SC-006**: O player nunca recebe da máquina valor fora da faixa: com qualquer combinação de base e ajuste nos testes, os contadores de clamps do player continuam 0.
- **SC-007**: Um exemplo completo (3 estados ligados a um detector simulado) cabe em ≤ 20 linhas de Python de usuário, e o Carlos o lê e entende sem consultar o código da máquina.
- **SC-008**: Na demo, as teclas de estado acertam em 10 de 10 apertos, a janela mostra estado, modo e transição, e os gestos continuam mudando o som; quadro → comando continua ≤ 100 ms (p50).
- **SC-009**: Na escuta do Carlos (exemplo e demo), as trocas soam graduais, sem estalos, e nenhum trecho de ruído faz o humor "piscar".

## Assumptions

- Escopo fechado por D-16/D-47: Python puro no pacote (pacote misto no maturin: módulo nativo interno, `import moodulator` igual); entrada por rótulos com confiança; exemplo com roteiro + teclas na demo; sem detector novo.
- Composição base + ajuste e tempos padrão "calmos" escolhidos pelo Carlos nesta spec.
- **Forçar um estado prende a máquina em modo manual até devolver o controle** (Carlos, D-47): sem isso, a regra "sem estimativas por 2 s → neutro" desfaria a tecla da demo em 2 s.
- Velocidade cobre o BPM (o BPM continua no player, fora da máquina); volume da máquina respeita `max_volume` do player.
- A máquina não guarda nada em disco; estimativas ficam só em memória, só as recentes.
- Uma máquina por player; várias máquinas sincronizadas ficam fora do escopo.
- Só Linux (D-33); Python ≥ 3.10 (D-38).
- Validação de escuta pelo Carlos; colegas na primeira versão (D-39).

## Human-Robot Interaction *(mandatory)*

### Interaction Context *(Principles I, VIII)*

- **People**: quem programa com a lib (grupo de pesquisa); na demo, uma pessoa em frente à webcam e quem está perto do alto-falante.
- **Setting**: laboratório/mesa; alto-falante ou fone.
- **Duration & frequency**: demonstrações de minutos; estimativas a ~30 por segundo; trocas de humor raras (segundos a minutos).
- **Vulnerable groups**: nenhum esperado; trocas graduais e estáveis evitam desconforto para quem ouve.

### Signal Contract *(Principles III, IV)*

| ID | Sensed (what, from whom) | Inferred state (+ confidence) | Output effect | When missing / out of range |
|----|--------------------------|-------------------------------|---------------|-----------------------------|
| **SIG-001** | Estimativas `(rótulo, confiança)` produzidas por um detector do usuário sobre uma pessoa (fora da lib) | Hipótese de humor/estado com a confiança informada; só vira estado com histerese e confirmação | Transição gradual para o som do estado | Sem estimativas por 2 s → neutro; confiança fora da faixa → limitada; NaN/rótulo desconhecido → ignorado e contado |
| **SIG-002** | Comando explícito do código ou tecla da demo (forçar estado / devolver automático) | Não se aplica: comando, sem inferência | Estado forçado na hora, modo manual | Estado inexistente → erro claro |
| **SIG-003** | Ajustes contínuos do código (ex.: gestos da demo) | Não se aplica | Base do estado ± ajuste, dentro da faixa | Ajuste inválido → ignorado, aviso único |

### Timing & Pacing *(Principle V)*

- **TIM-001**: Estimativa firme → início audível da troca em ≤ confirmação (1 s padrão) + um quadro + latência do core (~68 ms, D-27).
- **TIM-002**: Forçar um estado → transição começa na próxima atualização (≤ 1 quadro).
- **TIM-003**: Transições de 2 s (padrão); tempo mínimo no estado 3 s; volta ao neutro após 2 s sem estimativas.
- **TIM-004**: Estimativas + atualização ≤ 1 ms por quadro (SC-005); a demo mantém quadro → comando ≤ 100 ms.

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Detector parou ou perdeu a pessoa → sem estimativas → volta gradual ao neutro em 2 s (degradação suave e previsível).
- **FAIL-002**: Estimativas inválidas ou rótulos desconhecidos nunca derrubam a máquina nem a música; ficam contados no status.
- **FAIL-003**: Player parado, terminado ou com dispositivo perdido → a máquina não lança erro na atualização; o estado fica visível no status do player como hoje.
- **FAIL-004**: Definição inválida falha na criação, com mensagem que diz qual estado/parâmetro está errado.

### Privacy & Consent *(Principle II)*

- **PRIV-001**: A máquina não sensoria ninguém: recebe só rótulos e números do código do usuário; guarda só as estimativas recentes, em memória; nada gravado nem enviado.
- **PRIV-002**: A documentação orienta: rótulos são estimativas do detector, não identificam a pessoa e não devem ser guardados sem consentimento (responsabilidade de quem integra o detector).
- **PRIV-003**: Na demo, as mesmas regras do 005 (imagens só em memória, nada gravado/enviado, indicador de câmera); nenhuma inferência nova sobre a pessoa.

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: Quem usa pode forçar um estado, devolver o automático e parar de usar a máquina a qualquer momento; pausa e stop do player continuam valendo.
- **CTRL-002**: O status (e a janela da demo) mostra estado, modo, candidato, confiança, transição e motivo da última troca, deixando claro que são estimativas.
- **CTRL-003**: Cada troca é anunciada ao código (FR-013) para registro ou exibição.

### Safety Limits *(Principle I)*

- **SAFE-001**: Valores enviados ao player ficam sempre dentro das faixas do player (verificado na criação para as bases e limitado em cada atualização para base + ajuste); o player limita de novo, de forma independente.
- **SAFE-002**: Sem mudanças bruscas vindas da máquina: toda troca é gradual (FR-008); o volume do estado nunca passa do `max_volume` do player.
- **SAFE-003**: Sem oscilação de humor: histerese, confirmação e tempo mínimo no estado (FR-005).

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: Validação técnica por testes automáticos com relógio simulado (SC-001..SC-006) e escuta/uso do Carlos (SC-007..SC-009).
- **EVAL-002**: Amostra de uma pessoa (o Carlos); colegas na primeira versão (D-39).
- **EVAL-003**: Critério: SC-001..SC-009 atendidos.

### Audio Output *(hri-audio)*

- **Listening setup**: alto-falante ou fone.
- **AUD-001** *(I)*: Nenhum estado leva o volume acima do teto do player; a saída continua protegida pelo limitador do 009.
- **AUD-002** *(I, V)*: Trocas sem estalos nem saltos de parâmetro (transição + rampas do player).
- **AUD-003** *(VI)*: Sem "piscar" de humor com estimativas ruidosas (SC-001); perda do detector leva ao neutro de forma gradual.
- **AUD-004** *(V)*: Latência de troca dominada pela confirmação (1 s), proposital para estabilidade; forçar é imediato.
- **AUD-005** *(III, VIII)*: O som muda por estimativas, não por fatos sobre a pessoa; o efeito percebido é validado pela escuta do Carlos.
- **AUD-006** *(I, II)*: Estados da demo moderados (sem extremos de velocidade, tom ou volume) para não incomodar quem está perto.
