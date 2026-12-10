# Feature Specification: Robustez do player (003-enhancing)

**Feature Branch**: `003-enhancing`

**Created**: 2026-12-10

**Status**: Draft

**Input**: User description: "Robustez da API Rust do Player antes do marco 4 (não faz parte do marco 4). Escopo fechado pelas decisões D-29 a D-32: dispositivo perdido detectado (watchdog + erro do dispositivo) com novo estado terminal que libera quem espera; opção para voltar ao início pausado ao terminar; esperar com tempo limite; padrão único para mensagens no terminal. Fora do escopo (D-33): compatibilidade de configuração do dispositivo em Windows/macOS e otimizações."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - O programa não trava quando o dispositivo de áudio some (Priority: P1)

Durante uma sessão, o fone Bluetooth desconecta ou a saída de áudio deixa de existir. Hoje o programa que espera o fim da música pode ficar preso para sempre e o retrato continua dizendo "tocando". Com esta feature, a lib percebe que o dispositivo parou, entra num estado "dispositivo perdido", avisa no terminal e libera quem estava esperando, para que o programa (ou o robô) possa reagir.

**Why this priority**: Um programa travado no meio de uma sessão com pessoas é a pior falha possível (FAIL, CTRL); é o único problema da review de 2026-12-10 classificado como obrigatório.

**Independent Test**: Tocar uma música, esperar o fim numa thread e desconectar o dispositivo (ou simular o dispositivo parando de pedir áudio): quem espera é liberado, o retrato mostra "dispositivo perdido" e aparece um único aviso de erro.

**Acceptance Scenarios**:

1. **Given** tocando ou pausado, **When** o dispositivo para de pedir áudio, **Then** em até 1 s o estado vira "dispositivo perdido", quem espera o fim é liberado e o terminal mostra um erro.
2. **Given** tocando, **When** o dispositivo informa que ficou indisponível, **Then** o estado vira "dispositivo perdido" sem esperar o limite de tempo.
3. **Given** "dispositivo perdido", **When** o programa manda tocar, pausar, mudar velocidade etc., **Then** o comando é ignorado com aviso único, como depois de parar.
4. **Given** um dispositivo que funciona normalmente, **When** a música toca, pausa e retoma por 1 h, **Then** o estado "dispositivo perdido" nunca aparece.

---

### User Story 2 - Esperar o fim com tempo limite (Priority: P1)

O programa quer esperar a música acabar, mas sem ficar preso para sempre: espera no máximo N segundos e depois decide o que fazer (checar a visão, desistir, tentar de novo).

**Why this priority**: Complementa a US1 e é o que o binding Python precisa para não prender o programa (D-31).

**Independent Test**: Esperar com limite de 1 s numa música longa → retorna em ~1 s dizendo "não terminou"; esperar com limite depois de parar → retorna na hora dizendo "terminou".

**Acceptance Scenarios**:

1. **Given** tocando uma música longa, **When** espera com limite de 1 s, **Then** retorna em 1 s (±50 ms) indicando que não terminou, e a música continua.
2. **Given** tocando, **When** outra parte do programa para o player durante a espera, **Then** a espera retorna logo indicando que terminou.
3. **Given** já terminado (parado, fim, dispositivo perdido), **When** espera com qualquer limite, **Then** retorna na hora indicando que terminou.
4. **Given** qualquer estado, **When** usa a espera sem limite (já existente), **Then** o comportamento é o mesmo de antes.

---

### User Story 3 - Voltar ao início pausado ao terminar (Priority: P2)

Quem cria o player pode pedir que, ao chegar no fim, a música volte para o começo e fique pausada, esperando o próximo "tocar" (ex.: o robô toca a música de novo quando detecta um gesto), sem precisar abrir o arquivo de novo.

**Why this priority**: Útil em interações repetidas; abrir de novo decodifica o arquivo inteiro (segundos). Não bloqueia a demo.

**Independent Test**: Criar com a opção ligada, pular para 2 s antes do fim e tocar: ao terminar, o retrato mostra "pausado" em 0 s; tocar de novo recomeça do início sem estalo.

**Acceptance Scenarios**:

1. **Given** a opção ligada e loop desligado, **When** a música chega ao fim, **Then** o estado vira "pausado" na posição 0 s, sem estalo.
2. **Given** a situação anterior, **When** manda tocar, **Then** a música recomeça do início.
3. **Given** a opção desligada (padrão), **When** a música chega ao fim, **Then** o estado vira "terminado", como antes (D-26).
4. **Given** a opção ligada e loop ligado, **When** a música chega ao fim, **Then** o loop vale (continua tocando do início).

---

### User Story 4 - Mensagens da lib reconhecíveis no terminal (Priority: P3)

Quem roda o programa vê no terminal avisos e erros da lib sempre no mesmo formato, identificando que vieram do moodulator e se são aviso ou erro, para separar das mensagens do próprio programa.

**Why this priority**: Facilita depuração por quem não conhece a lib; não muda comportamento.

**Independent Test**: Rodar a demo de controle: todo aviso/erro impresso pela lib começa com o prefixo padrão; nenhum sai em outro formato.

**Acceptance Scenarios**:

1. **Given** um valor fora da faixa, **When** a lib avisa, **Then** a linha começa com `MOODULATOR[WARN]: `.
2. **Given** uma falha do dispositivo, **When** a lib reporta, **Then** a linha começa com `MOODULATOR[ERR]: `.

### Edge Cases

- Dispositivo demora a começar logo após abrir (ex.: fone Bluetooth acordando) → não deve virar "dispositivo perdido" por engano; a tolerância no início é maior que durante a reprodução.
- Computador suspende/hiberna durante a reprodução → ao voltar, o dispositivo pode ter parado; virar "dispositivo perdido" é aceitável.
- O sistema de áudio troca a saída sozinho (ex.: do fone para o alto-falante) sem parar de pedir áudio → não é "dispositivo perdido"; a música continua.
- Falha passageira do stream que não interrompe o pedido de áudio → só contada na telemetria, como hoje.
- Parar durante a espera com limite → a espera retorna como "terminou".
- Limite de espera zero → só consulta, sem esperar.
- Fim da música com a opção de voltar ao início e alguém esperando o fim → a espera não é liberada (a música não terminou de vez); quem precisa usa a espera com limite e consulta o retrato.
- Pular para o fim com a opção de voltar ao início ligada → volta a 0 s pausado.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A lib MUST detectar quando o dispositivo de áudio para de pedir áudio por mais que um limite de tempo e, nesse caso, passar ao estado terminal "dispositivo perdido".
- **FR-002**: A lib MUST também passar a "dispositivo perdido" quando o dispositivo informar que ficou indisponível.
- **FR-003**: Ao entrar em "dispositivo perdido", a lib MUST liberar quem espera o fim, liberar o dispositivo e mostrar um erro no terminal uma única vez.
- **FR-004**: "Dispositivo perdido" MUST aparecer no retrato como um estado próprio, distinto de parado e terminado; comandos depois dele são ignorados com aviso único (como D-18/D-26).
- **FR-005**: MUST existir uma espera com tempo limite que indica se o player terminou (parado, fim ou dispositivo perdido) dentro do limite; a espera sem limite continua existindo.
- **FR-006**: MUST existir uma opção de criação, desligada por padrão, que ao chegar no fim (sem loop) leva o player a "pausado" em 0 s, pronto para tocar de novo, sem estalo.
- **FR-007**: Com essa opção desligada, o fim continua terminal (D-26). Com loop ligado, o loop tem prioridade.
- **FR-008**: Todo aviso e erro que a lib imprime MUST seguir o formato `MOODULATOR[WARN]: <mensagem>` ou `MOODULATOR[ERR]: <mensagem>`, no stderr, sem emoji.
- **FR-009**: Nada desta feature pode fazer as chamadas de controle passarem a esperar o áudio (TIM-003 do 002 continua valendo).

### Key Entities

- **Estado do player**: ganha "dispositivo perdido" (terminal), além de tocando, pausado, parado e terminado.
- **Opções de criação**: ganham "voltar ao início ao terminar" (padrão desligado).
- **Espera**: sem limite (existente) e com limite (nova, diz se terminou).
- **Mensagem da lib**: nível (aviso/erro) + texto, num formato fixo.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Com o dispositivo parando de pedir áudio, o estado "dispositivo perdido" aparece e quem espera é liberado em até 1 s, em 10 de 10 tentativas.
- **SC-002**: Em 1 h de reprodução normal com pausas e retomadas, "dispositivo perdido" aparece 0 vezes.
- **SC-003**: A espera com limite de 1 s retorna em 1 s ±50 ms quando a música não termina, e em ≤ 50 ms depois de parar.
- **SC-004**: Com a opção de voltar ao início, ao fim da música o retrato mostra "pausado" e posição 0 s (±50 ms); tocar de novo recomeça sem estalo audível.
- **SC-005**: 100% das linhas impressas pela lib seguem o formato padrão.
- **SC-006**: Nenhuma chamada de controle passa de 1 ms (mesmo critério do 002).

## Assumptions

- Escopo fechado pelas decisões D-29 a D-32; D-33 (compatibilidade de dispositivo em Windows/macOS, otimizações) fica fora.
- Não faz parte do marco 4; a API fica estável antes do binding.
- Detecção por duas vias (D-29): o dispositivo parar de pedir áudio (limite proposto ~500 ms durante a reprodução, maior logo após abrir) e o aviso de indisponível do próprio dispositivo. Os valores exatos ficam no plano.
- Ao perder o dispositivo, não há reconexão automática (seria parte do problema adiado em D-33); o programa decide o que fazer, por exemplo abrir de novo.
- A lib não diferencia no retrato "pausado pelo programa" de "pausado porque voltou ao início": quem chama sabe se pausou.
- Com a opção de voltar ao início, a espera sem limite só retorna com parar ou dispositivo perdido.
- As mensagens dos exemplos (`examples/`) não são da lib e não precisam seguir o formato.

## Human-Robot Interaction *(mandatory)*

### Interaction Context *(Principles I, VIII)*

- **People**: desenvolvedores do grupo (quem chama a API); no uso final, pessoa interagindo com o robô e quem estiver por perto.
- **Setting**: laboratório; saída por alto-falante ou fone (inclusive Bluetooth).
- **Duration & frequency**: sessões de minutos a ~1 h.
- **Vulnerable groups**: nenhum esperado.

### Signal Contract *(Principles III, IV)*

| ID | Sensed (what, from whom) | Inferred state (+ confidence) | Output effect | When missing / out of range |
|----|--------------------------|-------------------------------|---------------|-----------------------------|
| **SIG-001** | Pedidos de áudio do dispositivo de saída (não de pessoas) | Não se aplica a pessoas; a lib estima "dispositivo vivo/perdido" pelo tempo sem pedidos | Estado "dispositivo perdido", espera liberada | Sem pedidos além do limite → dispositivo perdido |
| **SIG-002** | Comandos e espera vindos do programa | Não se aplica | Igual ao 002; espera pode ter limite | Comando após estado terminal → ignorado + aviso |

### Timing & Pacing *(Principle V)*

- **TIM-001**: Dispositivo perdido é reconhecido em ≤ 1 s (SC-001).
- **TIM-002**: Voltar ao início ao terminar não produz salto audível; o fim natural da música já termina em silêncio.
- **TIM-003**: Chamadas de controle continuam ≤ 1 ms; a espera com limite respeita o limite com ±50 ms.

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Dispositivo some → estado próprio, erro visível, programa nunca fica preso.
- **FAIL-002**: Falso positivo (dispositivo lento, não morto) → tolerância maior no início; em reprodução, o limite é várias vezes maior que um ciclo normal do dispositivo.
- **FAIL-003**: A pessoa/desenvolvedor percebe a degradação pelo retrato ("dispositivo perdido", contador de falhas) e por uma linha `MOODULATOR[ERR]`.

### Privacy & Consent *(Principle II)*

- **PRIV-001**: Não se aplica: a lib não captura dados de pessoas.
- **PRIV-002**: Não se aplica (sem sensoriamento de pessoas).
- **PRIV-003**: Mensagens vão só para o terminal local; nada é gravado ou enviado.

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: O programa nunca perde o controle por um dispositivo morto (espera liberada; espera com limite disponível).
- **CTRL-002**: O retrato distingue parado, terminado e dispositivo perdido; mensagens da lib são identificáveis.

### Safety Limits *(Principle I)*

- **SAFE-001**: Limites de velocidade e volume do 002 continuam valendo; nada aqui os altera.
- **SAFE-002**: Voltar ao início não muda o volume nem toca sozinho: só toca de novo com um pedido explícito.
- **SAFE-003**: Não se aplica: nenhuma emoção é inferida ou mostrada.

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: Validação técnica pelo Carlos (desconectar o fone Bluetooth durante a reprodução); o teste com colegas segue no marco 4 (D-27).
- **EVAL-002**: Observação direta do terminal e do retrato; amostra de um dispositivo Bluetooth e um alto-falante.
- **EVAL-003**: SC-001 e SC-002 atendidos nessa validação.

### Audio Output *(hri-audio)*

- **Listening setup**: fone (inclusive Bluetooth) ou caixa; no lab, outros ouvem.
- **AUD-001** *(I)*: Sem mudança no nível de saída; teto do 002 mantido.
- **AUD-002** *(I, V)*: Sem mudanças bruscas introduzidas; voltar ao início começa pausado.
- **AUD-003** *(VI)*: Ao perder o dispositivo, o som já parou por causa externa; a lib não tenta tocar em outro lugar. Voltar ao início sem estalo.
- **AUD-004** *(V)*: Não se aplica: o áudio ainda não acompanha eventos visuais.
- **AUD-005** *(III, VIII)*: Não se aplica ao core (mapeamento estado → som fica no Python, D-16).
- **AUD-006** *(I, II)*: Sem mudança; a lib não revela estado de pessoas.
