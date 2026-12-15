# Research: Reverb (008-reverb)

Decisões do plano. As marcadas "(Carlos)" foram escolhidas por ele em 2026-12-15; as demais são técnicas, dentro do escopo de D-45.

## Algoritmo: FDN de 8 linhas (Carlos)

- **Decision**: Feedback Delay Network escrita à mão em `src/reverb.rs`, sem crate.
  - 8 linhas de atraso com comprimentos primos entre si, de ~25 a ~65 ms (escalados pela taxa: tabela em 48 kHz, `round(n · fs / 48000)`; depois de escalar basta não terem divisor comum pequeno).
  - Matriz de realimentação **Householder** `A = I − (2/N)·1·1ᵀ`: ortogonal (não ganha nem perde energia), custa `O(N)` (soma e subtração), sem multiplicação de matriz cheia.
  - Ganho por linha `g_i = 10^(−3 · d_i / (RT60 · fs))`: dá a duração da cauda (queda de 60 dB) exata por construção (SC-002).
  - **Abafamento**: um passa-baixa de 1 polo dentro de cada linha, com RT60 dos agudos = metade do RT60 dos graves (sala real; tira o brilho metálico).
  - Entrada: média dos canais (mono) com pré-atraso fixo de 10 ms (separa o som direto da sala).
  - Saída: esquerda e direita com vetores de sinal diferentes (`+ − + − ...` e `+ + − − ...`), descorrelacionados: sensação de espaço em estéreo; em mono usa só o primeiro.
- **Rationale**: duração em segundos com fórmula exata, mudança de tamanho só em ganhos (sem "zíper", FR-004), estabilidade garantida pela matriz ortogonal com `g < 1` (FR-006).
- **Alternatives considered**: Freeverb (cauda menos densa e "metálica"; duração empírica); placa de Dattorro (constantes para 29,7 kHz; duração sem relação exata com segundos; modulação exige interpolação). Explicação completa dada ao Carlos.

## Mapeamento do botão `r` (0..1)

- **Decision**:
  - Duração: `RT60(r) = 0,3 · (3,5 / 0,3)^r` s (log de 0,3 s a 3,5 s): SC-002 pede 2–4 s em r = 1 e ≤ 1 s em r = 0,3 (dá 0,63 s).
  - Mistura: `wet(r) = r`, `dry(r) = 1 − 0,35·r` (o som direto recua um pouco com a sala grande).
  - Normalização do molhado: `wet_gain = wet(r) · k / sqrt(E(r))`, onde `E(r) = média_i 1 / (1 − g_i²)` é o ganho de energia da FDN para ruído na entrada; `k` calibrado por teste para o RMS com r = 1 ficar ≤ +3 dB do seco (SC-003).
- **Rationale**: um botão que mexe em tamanho e mistura juntos, monotônico (FR-002), com nível compensado (FR-005).

## Rampa e atualização

- **Decision**: rampa de 200 ms em `r` avançando por bloco de 32 frames (como o filtro, D-43); `g_i`, filtro de abafamento e `wet_gain` recalculados a cada bloco; `dry`/`wet` interpolados por amostra.
- **Rationale**: `g_i` mudando a cada 32 frames não gera zíper (os atrasos não mudam de tamanho); custo de `pow`/`exp` só a cada bloco.

## Seco bit a bit e caminho de bypass

- **Decision**: o reverb fica **desligado** (não processa nada, saída = entrada) quando `r` atual e alvo são 0 **e** a cauda já sumiu (pico do molhado no bloco < 1e-5 ≈ −100 dB). Ao desligar, zera as linhas. Ao religar, entra com a rampa a partir de 0.
- **Rationale**: SC-001 (seco = idêntico) e SC-007 (custo zero com reverb 0).

## Pausa, seek, loop e fim

- **Pausa (Carlos)**: congela. O engine já não chama o processamento quando está mudo; como o reverb fica antes do ganho/fade, a cauda sai e entra com o fade de pausa e continua do ponto onde estava. Nada a fazer além da ordem na cadeia.
- **Seek e rewind (Carlos)**: apagam a cauda: `reset()` no mesmo ponto em que o filtro e o reamostrador são zerados (som já mudo).
- **Loop**: a cauda **passa por cima** do recomeço. O loop acontece dentro do WSOLA, sem fade; apagar a cauda ali seria um corte audível (SAFE-003). Spec ajustada (edge case).
- **Fim sem loop (Carlos)**: a cauda soa até sumir. Quando o reamostrador termina, o engine continua chamando o reverb com entrada 0 ("dreno") até o bypass detectar a cauda apagada, e só então vira `Finished` (ou faz o rewind). Teto de segurança do dreno: `1,5 · RT60` atual. Durante o dreno o estado segue `Playing` e a posição fica na duração. `wait()` retorna depois do dreno (até ~5 s com r = 1).

## Teto de volume (até o 009)

- **Decision**: o molhado tem nível compensado (RMS); para o **pico**, o engine mantém o limite atual de ±1,0 depois do volume, e o reverb garante `|seco + molhado| ≤ 1` antes do volume com um clamp na soma. Logo `|saída| ≤ volume ≤ teto` (SC-003).
- **Rationale**: o clamp só age em picos raros (som já no topo + cauda em fase); o limitador transparente do 009 vai substituí-lo. Registrado como dívida consciente.

## Falhas

- **FAIL-002**: a cada bloco, se alguma linha tiver valor não finito, zera as linhas e conta em `resets` (como o filtro). O som segue seco no bloco.

## Desempenho (SC-007)

- Por frame: 8 leituras/escritas, 8 passa-baixas, Householder (~16 somas), 2 produtos de saída por canal. Estimativa < 1 % do tempo real.
- Medida como no 007: A/B intercalado contra o commit anterior para reverb 0 (deve ser ≈ 0, bypass), e `reverb_cpu` (`#[ignore]`) para reverb 1 como fração do tempo real.
- **Proposta para o SC-007**: manter o da spec (r = 0 ≤ +5 %; r = 1 ≤ 10 % do tempo real); confirmar com a medida.

## API

- `set_reverb(amount)`; `PlayerOptions { reverb: 0.0 }`; `Status { reverb_target, reverb, reverb_clamps }`; `REVERB_MIN = 0.0`, `REVERB_MAX = 1.0`. Python idêntico (D-36). Mesmo padrão de clamp/NaN/aviso dos outros.

## Demo: segunda mão (Carlos)

- **Decision**:
  - MediaPipe com `num_hands = 2`.
  - Papéis por continuidade (`HandRoles`, lógica pura em `control.py`): cada mão detectada é associada ao papel cuja última posição da palma está mais perto. Uma mão nova sem papel livre é descartada. Com uma mão só e nenhum papel ativo, ela vira a principal. A segunda mão só vira papel quando a principal já existe.
  - Se a principal some e a segunda fica, a segunda **não** é promovida (evita troca de papéis); o reverb segue com ela e a principal volta ao neutro como hoje.
  - Reverb = `palm_height(segunda)` (mesma margem de 15 %) em `SmoothedAxis(neutral = 0)`: sem segunda mão, segura 0,5 s e volta a 0 em 2 s.
  - HUD: círculo verde na principal ("1"), azul na segunda ("2"), barra de reverb à esquerda, linha `reverb 0.42 (now 0.40)`.
  - `--no-reverb` mantém 0.
- **Rationale**: papéis estáveis (FR-014) sem depender do rótulo esquerda/direita do MediaPipe (que inverte com o espelho e erra com a mão de lado).
- **Custo**: detectar duas mãos roda o modelo de landmarks duas vezes; esperado +3 a +6 ms por quadro, dentro dos 100 ms (TIM-003). Medido com `--timing`.
