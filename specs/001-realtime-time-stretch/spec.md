# Feature Specification: Velocidade em tempo real sem mudar o tom

**Feature Branch**: `001-realtime-time-stretch`

**Created**: 2026-11-07

**Status**: Ready for plan

**Input**: User description: "Marco 2: alterar velocidade/BPM em tempo real (time-stretch), sem mudar o tom. Critério de pronto: mudar o BPM durante a reprodução sem alterar o tom e sem estalos audíveis."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Tocar uma música numa velocidade fixa sem mudar o tom (Priority: P1)

Quem usa a lib escolhe uma velocidade (ex.: 1,25×) antes de tocar; a música toca mais rápida (ou mais lenta), com o mesmo tom (a voz não fica "de esquilo").

**Why this priority**: É o núcleo do marco 2; sem isso, mudar em tempo real não faz sentido.

**Independent Test**: Tocar o mesmo arquivo em 1,0× e em 1,25× e comparar: a duração cai ~20% e o tom percebido é o mesmo.

**Acceptance Scenarios**:

1. **Given** um arquivo de música, **When** é tocado em 1,0×, **Then** soa igual ao marco 1.
2. **Given** um arquivo de música, **When** é tocado em 1,5×, **Then** termina em ~2/3 do tempo original e o tom não muda.
3. **Given** um arquivo de música, **When** é tocado em 0,75×, **Then** dura ~4/3 do original e o tom não muda.

---

### User Story 2 - Mudar a velocidade durante a reprodução (Priority: P2)

Enquanto a música toca, outro trecho do programa (no futuro: o robô ou o loop de visão) altera a velocidade. A mudança é ouvida rapidamente, sem estalo e sem interromper o som.

**Why this priority**: É o que habilita o uso em HRI (marco 5).

**Independent Test**: Exemplo que toca um arquivo e alterna a velocidade a cada poucos segundos (ex.: 1,0 → 1,5 → 0,75 → 1,0); ouvir se há estalos ou cortes.

**Acceptance Scenarios**:

1. **Given** uma música tocando em 1,0×, **When** a velocidade passa para 1,5×, **Then** a mudança começa dentro de TIM-001, desliza conforme TIM-002 e não há estalo.
2. **Given** uma música tocando, **When** a velocidade é alterada muitas vezes por segundo (ex.: a cada frame de vídeo), **Then** o áudio continua sem falhas.

---

### Edge Cases

- Velocidade pedida fora da faixa permitida → é limitada (clamp) ao extremo mais próximo, nunca rejeitada com erro em pleno áudio.
- Valor inválido (NaN, infinito, ≤ 0) → ignorado; mantém-se a última velocidade válida.
- Fim do arquivo durante uma mudança de velocidade → reprodução termina normalmente, sem estalo.
- Arquivo mono e estéreo → ambos funcionam.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: O sistema MUST tocar áudio numa velocidade ajustável sem alterar o tom.
- **FR-002**: O sistema MUST permitir alterar a velocidade durante a reprodução, a partir de outro ponto do programa, sem interromper o som.
- **FR-003**: Velocidade 1,0× MUST soar equivalente à reprodução sem time-stretch.
- **FR-004**: A velocidade MUST ficar restrita à faixa de SAFE-001; valores fora dela são limitados, e valores inválidos são ignorados.
- **FR-005**: Mudanças de velocidade MUST NOT produzir estalos, cortes ou silêncios audíveis.
- **FR-006**: O exemplo do marco 1 (tocar arquivo) MUST continuar funcionando.

### Key Entities

- **Velocidade**: razão de reprodução (1,0 = original; 2,0 = duas vezes mais rápido). Mudar o BPM equivale a mudar essa razão (BPM novo = BPM original × velocidade).

## Success Criteria *(mandatory)*

- **SC-001**: Em 0,25×, 0,5×, 1,0×, 1,5×, 2,0× e 4,0×, a duração da reprodução fica a ±2% de (duração original ÷ velocidade).
- **SC-002**: O tom percebido não muda em nenhuma velocidade da faixa (teste de escuta; opcionalmente, frequência dominante de um tom puro de teste fica a ±1%).
- **SC-003**: Num teste de 60 s alternando a velocidade a cada 2 s, não há estalos nem cortes audíveis.
- **SC-004**: Num teste alterando a velocidade 30 vezes por segundo (ritmo de um loop de webcam) por 30 s, o áudio não falha.

## Clarifications

### Session 2026-11-07

- Q: Faixa de velocidade? → A: 0,25×–4,0× (SAFE-001)
- Q: Latência máxima? → A: ≤ 100 ms (TIM-001)
- Q: Salto ou rampa? → A: rampa suave de ~200 ms (TIM-002)

## Assumptions

- O controle no marco 2 vem do próprio código (exemplo Rust); visão/robô só entra no marco 5.
- Apenas uma faixa toca por vez (mixagem é pós-marco 6).
- O arquivo inteiro pode ser decodificado antes de tocar, como no marco 1.
- Artefatos leves em transientes (bateria) são aceitáveis (D-10), e maiores perto dos extremos 0,25× e 4,0×.

## Human-Robot Interaction *(mandatory)*

### Interaction Context *(Principles I, VIII)*

- **People**: no marco 2, só o desenvolvedor ouvindo; no uso final, uma pessoa interagindo com o robô e possíveis pessoas ao redor.
- **Setting**: laboratório/mesa de trabalho.
- **Duration & frequency**: testes de minutos.
- **Vulnerable groups**: nenhum esperado no marco 2.

### Signal Contract *(Principles III, IV)*

| ID | Sensed (what, from whom) | Inferred state (+ confidence) | Output effect | When missing / out of range |
|----|--------------------------|-------------------------------|---------------|-----------------------------|
| **SIG-001** | Nenhum sensor: velocidade definida pelo programa (no futuro, derivada da visão) | Não se aplica no marco 2 (nenhum estado humano é inferido) | Velocidade da música muda, tom mantido | Sem novo valor → mantém a última velocidade; fora da faixa → clamp; inválido → ignorado |

### Timing & Pacing *(Principle V)*

- **TIM-001**: A mudança de velocidade começa a ser ouvida em até 100 ms depois de pedida.
- **TIM-002**: A velocidade nunca salta: desliza até o novo valor numa rampa de ~200 ms. Se um novo valor chega no meio da rampa, a rampa segue a partir da velocidade atual rumo ao novo alvo.

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Sem atualização de velocidade → a música segue na última velocidade válida.
- **FAIL-002**: Valor errado dentro da faixa produz apenas uma mudança de andamento, reversível no próximo valor.
- **FAIL-003**: Falha do dispositivo de áudio é reportada como erro ao programa (não é silenciosa).

### Privacy & Consent *(Principle II)*

- **PRIV-001**: Não se aplica: o marco 2 não captura dados de pessoas.
- **PRIV-002**: Não se aplica (sem sensoriamento).
- **PRIV-003**: Não se aplica (nenhum dado derivado de pessoas).

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: O programa pode encerrar a reprodução a qualquer momento (pause/stop explícitos ficam para o marco 3).
- **CTRL-002**: O programa pode consultar a velocidade atual.

### Safety Limits *(Principle I)*

- **SAFE-001**: A velocidade fica sempre entre 0,25× e 4,0×, independentemente do valor pedido.
- **SAFE-002**: Não se aplica no marco 2 (nenhuma emoção é inferida ou mostrada).

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: Teste de escuta pelo Carlos (e, se possível, 1–2 colegas do grupo) com 2–3 músicas de estilos diferentes.
- **EVAL-002**: Instrumento informal (sim/não para "tom mudou?" e "ouviu estalo?"); limite: amostra pequena e não cega.
- **EVAL-003**: Ninguém relata mudança de tom nem estalos (liga a SC-002 e SC-003).

### Audio Output *(hri-audio)*

- **Listening setup**: fones ou caixa do notebook; no lab, outras pessoas podem ouvir.
- **AUD-001** *(I)*: O time-stretch não aumenta o volume: o nível de pico na saída não passa do nível de pico do arquivo original em mais de 1 dB.
- **AUD-002** *(I, V)*: Mudança de velocidade não gera mudança brusca de volume nem onsets súbitos.
- **AUD-003** *(VI)*: Cortes e estalos são falhas; ao fim do arquivo o som termina limpo.
- **AUD-004** *(V)*: Não se aplica no marco 2: o áudio não acompanha eventos visuais (entra no marco 5).
- **AUD-005** *(III, VIII)*: Não se aplica no marco 2: não há mapeamento estado → som ainda (o mapeamento expressão → BPM é do marco 5).
- **AUD-006** *(I, II)*: Ambiente de lab; volume definido pelo sistema operacional; a lib não revela estado algum de pessoas.
