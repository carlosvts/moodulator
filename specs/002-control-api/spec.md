# Feature Specification: API de controle do player

**Feature Branch**: `002-control-api`

**Created**: 2026-11-07

**Status**: Ready for plan

**Input**: User description: "Marco 3: API Rust limpa e pequena, só de modulação de áudio (desacoplada da visão). O player não bloqueia: a lib cuida da thread de áudio, quem chama (ex.: loop de visão em Python) só chama funções. Controles: velocidade (BPM opcional), pause/resume, stop, volume com teto, loop/posição/seek e telemetria."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Tocar sem travar o programa e mudar a velocidade a cada frame (Priority: P1)

Uma pessoa do grupo, que só sabe cuidar da visão, abre uma música, manda tocar e segue no seu próprio loop (ex.: 30 frames/s), pedindo uma velocidade nova a cada frame. Ela não precisa criar threads.

**Why this priority**: É o caso de uso central do MVP (demo do marco 5).

**Independent Test**: Exemplo com um loop principal que muda a velocidade 30×/s enquanto imprime algo; o loop nunca espera o áudio, e o áudio nunca falha.

**Acceptance Scenarios**:

1. **Given** um arquivo válido, **When** a pessoa manda tocar, **Then** a chamada retorna imediatamente e o som começa.
2. **Given** a música tocando, **When** o loop pede uma velocidade nova a cada frame, **Then** cada pedido retorna sem esperar e a velocidade muda conforme o marco 2.
3. **Given** a música tocando, **When** o programa só quer esperar o fim, **Then** existe uma forma de esperar até a música acabar.

---

### User Story 2 - Pausar, retomar e parar (Priority: P1)

A pessoa (ou o robô) pode pausar e retomar de onde parou, ou parar de vez.

**Why this priority**: Controle humano a qualquer momento (CTRL-001) é obrigatório.

**Independent Test**: Tocar, pausar por 3 s, retomar (continua do mesmo ponto), parar (silêncio e recursos liberados).

**Acceptance Scenarios**:

1. **Given** tocando, **When** pausa, **Then** o som para sem estalo e a posição congela.
2. **Given** pausado, **When** retoma, **Then** continua do mesmo ponto, sem estalo.
3. **Given** tocando ou pausado, **When** para, **Then** o som termina sem estalo e o dispositivo de áudio é liberado.

---

### User Story 3 - Volume com teto (Priority: P2)

A pessoa ajusta o volume (ex.: mais baixo quando ninguém está na frente da câmera). Quem cria o player define um teto; pedidos acima dele ficam no teto, a música continua e um aviso aparece no terminal.

**Why this priority**: Segurança auditiva (princípio I) e caso de uso comum de HRI.

**Independent Test**: Pedir volumes crescentes 30×/s até passar do teto: o volume para no teto, a música não para e o aviso aparece uma única vez.

**Acceptance Scenarios**:

1. **Given** teto 0,8, **When** pede 0,5, **Then** o volume vai para 0,5 suavemente.
2. **Given** teto 0,8, **When** pede 2,0 repetidas vezes, **Then** o volume fica em 0,8, a música continua e o terminal mostra um aviso só (até o valor sair do teto e voltar).

---

### User Story 4 - Telemetria (Priority: P2)

A pessoa consulta, quando quiser (ex.: a cada frame), um retrato do player: estado, posição, duração, velocidade e volume (pedidos e efetivos), BPM atual (se conhecido), saúde do áudio e quantas vezes valores foram limitados.

**Why this priority**: Transparência (CTRL-002), depuração e coleta de dados para avaliação; fecha a medição de latência deixada em aberto no D-15.

**Independent Test**: Exemplo que imprime o retrato 2×/s enquanto muda velocidade e volume; os valores batem com o que se ouve.

**Acceptance Scenarios**:

1. **Given** tocando, **When** consulta, **Then** recebe o retrato na hora, sem esperar o áudio.
2. **Given** uma mudança de velocidade em andamento, **When** consulta, **Then** vê o alvo pedido e o valor efetivo no meio da rampa.
3. **Given** um pedido acima do teto, **When** consulta, **Then** o contador de limitações de volume aumentou.

---

### User Story 5 - Loop, posição e seek (Priority: P3)

A pessoa pode deixar a música repetindo, saber a posição atual e pular para um ponto (em segundos).

**Why this priority**: Útil em sessões longas de interação; não bloqueia a demo.

**Independent Test**: Com loop ligado, a música volta ao início sem estalo; seek para 30 s faz a posição ir para 30 s.

**Acceptance Scenarios**:

1. **Given** loop ligado, **When** a música acaba, **Then** recomeça do início sem estalo e o estado continua "tocando".
2. **Given** tocando, **When** pede seek para 30 s, **Then** o som continua a partir de 30 s sem estalo.
3. **Given** uma música de 180 s, **When** pede seek para 500 s, **Then** a posição fica limitada ao fim e um aviso aparece.

---

### User Story 6 - Andamento em BPM, opcional (Priority: P3)

Quem conhece o BPM original da música informa ao criar o player e pode pedir o andamento em BPM. Quem não conhece usa só a velocidade.

**Why this priority**: A maioria das pessoas do grupo não pensa em BPM; é conveniência.

**Independent Test**: Criar com BPM 120, pedir 150 BPM → velocidade efetiva 1,25. Sem BPM informado, pedir BPM devolve um erro claro.

**Acceptance Scenarios**:

1. **Given** BPM original 120, **When** pede 150 BPM, **Then** a velocidade vai para 1,25 e o retrato mostra ~150 BPM.
2. **Given** sem BPM informado, **When** pede um BPM, **Then** recebe um erro dizendo que o BPM original não foi informado, e a música continua igual.

### Edge Cases

- Valor de controle fora da faixa (velocidade, volume, seek) → limitado, aviso único no terminal, contador na telemetria; a música nunca para por isso.
- Valor inválido (NaN, infinito) → ignorado, aviso, contador.
- Comando depois de `stop` → ignorado com aviso (não é erro).
- Arquivo inexistente, formato não suportado, sem faixa de áudio, sem dispositivo, dispositivo sem configuração compatível → erro devolvido a quem chama, sem crash.
- Fim da música sem loop → estado "terminado"; quem espera o fim é liberado.
- Falha do stream durante a reprodução → contada na telemetria e avisada no terminal.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Abrir/tocar MUST retornar sem esperar a reprodução; o áudio roda por conta da lib.
- **FR-002**: Todos os controles e a consulta de telemetria MUST retornar sem esperar o áudio e poder ser chamados a qualquer taxa (≥ 30×/s).
- **FR-003**: MUST haver: tocar, pausar, retomar, parar, velocidade, volume, loop on/off, seek (segundos), esperar o fim, retrato de telemetria.
- **FR-004**: Andamento em BPM MUST estar disponível só quando o BPM original foi informado; senão, o pedido devolve erro.
- **FR-005**: Falhas de abertura (arquivo, formato, dispositivo) MUST virar erro devolvido, com tipo identificável (arquivo, formato, dispositivo, BPM desconhecido).
- **FR-006**: Valores de controle fora da faixa MUST ser limitados, sem interromper o som, com aviso no terminal uma vez por entrada no limite.
- **FR-007**: O teto de volume MUST ser definido na criação, entre 0 e 4,0 (padrão 1,0 = nível do arquivo).
- **FR-008**: Pause, retomada, stop, seek e volta do loop MUST NOT produzir estalos.
- **FR-009**: As funções de tocar do marco 2 são removidas; existe uma única forma de tocar (o player). O handle de velocidade deixa de ser público.
- **FR-010**: Comandos depois de parar MUST ser ignorados com aviso único, sem erro.

### Key Entities

- **Player**: uma música aberta e seu controle; dono da reprodução.
- **Opções de criação**: teto de volume, BPM original (opcional), loop.
- **Retrato (status)**: estado (tocando/pausado/parado/terminado), posição e duração (s), velocidade alvo/efetiva, volume alvo/efetivo, BPM atual (se conhecido), saúde do áudio (falhas, buffer, latência), contadores de limitação.
- **Erro**: tipo de falha devolvido a quem chama.

## Success Criteria *(mandatory)*

- **SC-001**: Num loop de 30 Hz por 60 s mudando velocidade e volume e consultando o retrato a cada frame, nenhuma chamada demora mais que 1 ms e o áudio não falha.
- **SC-002**: Pause/retomada continuam a ±50 ms da posição em que pausou.
- **SC-003**: Seek leva a posição a ±50 ms do alvo.
- **SC-004**: Em 100 pedidos acima do teto, o volume efetivo nunca passa do teto e o terminal mostra exatamente 1 aviso.
- **SC-005**: Todas as falhas de abertura listadas nos Edge Cases devolvem erro, nenhuma derruba o programa.
- **SC-006**: Uma pessoa do grupo escreve o loop da US1 lendo só o exemplo, sem criar threads.

## Clarifications

### Session 2026-11-07

- Q: Controles do marco 3? → A: pause/resume, stop, volume com teto, loop/posição/seek e telemetria.
- Q: Andamento? → A: `set_speed`; BPM opcional, informado na criação; sem BPM, pedido em BPM devolve erro.
- Q: Erros? → A: depende: falhas de abertura/dispositivo viram erro; valores de controle fora da faixa são limitados, avisados no terminal e a música continua.
- Q: Bloqueio? → A: não bloqueia; a lib cuida da thread de áudio.
- Q: Estilo? → A: métodos no player.
- Q: Telemetria? → A: retrato por consulta com estado/posição/duração, velocidade/volume efetivos, saúde do áudio e eventos de limite.
- Q: Teto de volume? → A: configurável na criação, máximo absoluto 4,0 (+12 dB).
- Q: Aviso de limite? → A: uma vez por entrada no limite.
- Q: Rampa de volume? → A: ~200 ms.
- Q: API do marco 2? → A: remover; `Speed` vira interno.
- Q: Comando após stop? → A: ignorado com aviso único.
- Q: Papel do core? → A: só modulação de áudio, desacoplada da visão; a máquina de estados que reage à visão (o "mood") fica no Python.

## Assumptions

- O core é só modulação de áudio, desacoplado da visão: não conhece câmera, emoção nem "mood" (D-16).
- Uma música por player; mixagem de várias faixas é pós-marco 6.
- A música inteira é decodificada ao abrir (como nos marcos 1–2).
- Volume e velocidade usam rampas suaves (ver TIM-002).
- Esta API ainda é Rust; o binding Python é o marco 4, mas a API é desenhada para mapear 1:1.

## Human-Robot Interaction *(mandatory)*

### Interaction Context *(Principles I, VIII)*

- **People**: desenvolvedores do grupo (quem chama a API); no uso final, pessoa interagindo com o robô e quem estiver por perto.
- **Setting**: laboratório.
- **Duration & frequency**: sessões de minutos a ~1 h (loop).
- **Vulnerable groups**: nenhum esperado no marco 3.

### Signal Contract *(Principles III, IV)*

| ID | Sensed (what, from whom) | Inferred state (+ confidence) | Output effect | When missing / out of range |
|----|--------------------------|-------------------------------|---------------|-----------------------------|
| **SIG-001** | Pedido de velocidade (razão) ou BPM, vindo do programa | Não se aplica: o core só modula áudio; inferir estados é da máquina de estados no Python | Andamento muda com rampa | Sem pedido → mantém; fora da faixa → limite + aviso; inválido → ignorado + aviso |
| **SIG-002** | Pedido de volume (0..teto), vindo do programa | Não se aplica | Volume muda com rampa | Igual ao SIG-001 |
| **SIG-003** | Comandos (tocar, pausar, retomar, parar, seek, loop) | Não se aplica | Estado/posição mudam sem estalo | Seek fora da duração → limite + aviso; comando após parar → ignorado + aviso |

### Timing & Pacing *(Principle V)*

- **TIM-001**: Velocidade e volume começam a mudar em ≤ 100 ms; pausar e parar ficam em silêncio em ≤ 100 ms.
- **TIM-002**: Velocidade e volume: rampa de ~200 ms. Pause/stop/seek/loop: fade curto para não estalar.
- **TIM-003**: Toda chamada da API retorna em ≤ 1 ms (SC-001).

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Sem pedidos novos → mantém os últimos valores.
- **FAIL-002**: Pedido errado (fora da faixa) → limitado, avisado, contado; a música continua.
- **FAIL-003**: Falha do stream → contada na telemetria e avisada no terminal (nunca silenciosa).
- **FAIL-004**: Falha ao abrir → erro devolvido com tipo identificável.

### Privacy & Consent *(Principle II)*

- **PRIV-001**: Não se aplica: a lib não captura dados de pessoas.
- **PRIV-002**: Não se aplica (sem sensoriamento).
- **PRIV-003**: A telemetria fica só em memória, dentro do processo; a lib não grava nem envia nada.

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: Pausar e parar disponíveis a qualquer momento, efeito em ≤ 100 ms.
- **CTRL-002**: O retrato mostra o que a lib está fazendo (estado, valores pedidos vs efetivos, limites atingidos).

### Safety Limits *(Principle I)*

- **SAFE-001**: Velocidade sempre entre 0,25× e 4,0× (marco 2).
- **SAFE-002**: Volume efetivo nunca passa do teto definido na criação; o teto nunca passa de 4,0. Aplicado dentro da lib, independente de quem chama.
- **SAFE-003**: Não se aplica: nenhuma emoção é inferida ou mostrada.

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: 1–2 pessoas do grupo (que não conhecem Rust) escrevem o loop da US1 a partir do exemplo.
- **EVAL-002**: Observação + pergunta aberta ("o que foi confuso?"); amostra pequena. Repetir no Python (marco 4), que é o público real.
- **EVAL-003**: Conseguem sem ajuda e sem threads (SC-006).

### Audio Output *(hri-audio)*

- **Listening setup**: fones ou caixa; no lab, outros ouvem.
- **AUD-001** *(I)*: Nível de saída nunca passa de teto × nível do arquivo; clamp final em [−1, 1] mantido.
- **AUD-002** *(I, V)*: Volume muda por rampa (TIM-002), sem saltos.
- **AUD-003** *(VI)*: Pause, stop, seek e loop sem estalos (fade curto); falhas de stream contadas.
- **AUD-004** *(V)*: Não se aplica: o áudio ainda não acompanha eventos visuais.
- **AUD-005** *(III, VIII)*: Não se aplica ao core: o mapeamento estado → som (o "mood") fica na camada Python, numa máquina de estados que reage à visão (marcos 4–5). O core só expõe controles de áudio.
- **AUD-006** *(I, II)*: Teto de volume configurável para o ambiente; a lib não revela estado de pessoas.
