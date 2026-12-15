# Research: 007-pitch-shift

## Técnica: WSOLA + reamostragem (D-44)

- **Decision**: o WSOLA estica por `velocidade ÷ tom`; um reamostrador lê a saída do WSOLA `tom` vezes mais rápido. Resultado: a entrada anda `velocidade` por amostra de saída (andamento certo) e as frequências saem multiplicadas por `tom`.
- **Rationale**: reaproveita o WSOLA validado; um motor só para velocidade e tom.
- **Alternatives considered**: phase vocoder (dependência de FFT, borra transientes), signalsmith-stretch (C++, substituiria o WSOLA), granular (som robótico). Ver conversa de 2026-12-15.

## Reamostrador: sinc janelado escrito à mão (Carlos, 2026-12-15)

- **Decision**: `src/resample.rs` (interno), interpolação por sinc com janela de Kaiser, tabela pré-calculada; o corte encolhe com o tom (`fc = min(1, 1/tom) · 0,97`), o que já é o anti-aliasing (FR-006).
- **Rationale**: o Carlos preferiu não ficar preso a uma crate. A crate `rubato` (avaliada: Rust puro, MIT, boa) processa em blocos, traria 6 crates transitivas, e em tom 1,0 não devolve o som original (passa-baixa + atraso), o que exigiria contorno de qualquer jeito.
- **Alternatives considered**: `rubato` (acima); cúbica + SVF em cascata (não chega a −40 dB perto do corte, SC-004).

Detalhes:

- `Z = 16` cruzamentos de zero de cada lado do protótipo; janela Kaiser `β = 8,6`; tabela com `L = 256` pontos por cruzamento (interpolação linear entre pontos), ~4 096 floats, calculada uma vez em `new`.
- Núcleo no instante fracionário `t` (em amostras de entrada): `h(k) = fc · sinc(fc · (k − t)) · w((k − t) · fc / Z)` para `|k − t| ≤ Z / fc`. Meia-largura máxima `H = ceil(Z / fc_min) = ceil(16 / (0,97 · 0,5)) = 33` amostras → até 66 taps (tom 2,0); 33 taps com tom ≤ 1.
- Normalização: soma dos pesos de cada saída dividida por ela mesma (ganho DC = 1, sem ondulação por fase).
- **Sem atraso** (mudado na implementação): o plano previa a leitura `H` amostras atrás do que já entrou. Na implementação a leitura começa no primeiro frame real e o reamostrador puxa até `H = 33` frames *adiantados* da fonte (o lado direito do núcleo); as `H` posições antes do início repetem o primeiro frame (sem degrau depois de seek/rewind). Resultado: saída alinhada com a entrada, sem atraso, e o fade-in do engine continua junto do começo do som. O caminho direto e o reamostrado leem o mesmo buffer na mesma posição.

## Tom 1,0: caminho direto + crossfade (SC-001)

- **Decision**: com tom atual e pedido = 1,0, a saída é a amostra do buffer na posição inteira de leitura : bit a bit igual à saída do WSOLA, sem atraso. Na implementação ganhou um caminho rápido (tom 1,0 parado e sem crossfade: só copia a amostra), para o custo ficar dentro do SC-007. Ao sair de 1,0 ou voltar a ele, crossfade linear de 10 ms entre o caminho direto e o reamostrado (os dois leem o mesmo buffer, na mesma posição). Ao entrar no caminho direto, a posição de leitura é arredondada (erro < 0,5 amostra, escondido pelo crossfade).
- **Rationale**: tom 1,0 é o caso comum; sem custo de sinc e sem mudar o som.
- **SC-001** passa a ler: "com tom 1,0, a saída é a do caminho sem reamostragem atrasada de um número fixo de amostras (≤ 1 ms)".

## Rampa do tom e ligação com o WSOLA

- **Decision**: o tom tem rampa linear de 200 ms **por amostra** no reamostrador (troca de frequência contínua, sem "degraus"). Antes de puxar amostras do WSOLA, o reamostrador informa o tom atual (`wsola.set_pitch(tom)`); o WSOLA usa `fator = velocidade_atual ÷ tom` a cada hop (limitado a 0,25..4 por segurança).
- **Rationale**: a rampa de velocidade continua por hop (como hoje); a diferença momentânea entre o fator do WSOLA e o tom do reamostrador dura no máximo um hop (~23 ms) e só durante rampas.

## Regra de conflito: velocidade vence (D-44, FR-004)

- `tom_efetivo_alvo = clamp(tom_pedido, velocidade_pedida / 4, velocidade_pedida / 0,25) ∩ [0,5, 2,0]`.
- Calculado no callback (uma vez por buffer, a partir dos atomics) e também na thread de quem chama, só para o aviso: `set_pitch` e `set_speed` verificam e avisam uma vez por entrada no conflito (`LimitTracker` próprio, `pitch_conflict`). O conflito não conta em `pitch_clamps` (que é só pedido fora da faixa); fica visível em `Status.pitch ≠ Status.pitch_target`.

## Fim, seek, loop, rewind

- Fim: quando o WSOLA termina, o reamostrador continua entregando o que tem no buffer (alimentando zeros) até a leitura passar o último dado; só então o engine marca `Finished`/rewind. Nada do fim é cortado.
- Seek e rewind (com o som já mudo): `resampler.reset()` zera o buffer e a posição.
- Loop: continua no WSOLA, transparente para o reamostrador.

## SC-007 (CPU): orçamento revisto

- Com tom 2,0 o WSOLA gera o dobro de hops por segundo (fator = velocidade ÷ 2), e a busca de correlação dele é a parte mais cara do callback; além disso o sinc tem até 66 taps por canal. "+25 % sobre tom 1,0" não é atingível com tom 2,0.
- **Decision (aceita pelo Carlos, 2026-12-15)**: SC-007 vira duas metas: (a) tom 1,0 custa no máximo +5 % sobre antes da feature; (b) com tom 2,0 o callback usa no máximo 10 % do tempo real (processar 1 s de áudio leva ≤ 100 ms) na máquina de desenvolvimento. Hoje (006) o callback usa ~1,8 % do tempo real.

## API (Carlos, 2026-12-15)

- `set_pitch(ratio)`; `PlayerOptions { pitch: 1.0 }`; `Status { pitch_target, pitch, pitch_clamps }`; `PITCH_MIN = 0.5`, `PITCH_MAX = 2.0`. Python idêntico (D-36). Sem helper de semitons.

## Demo: pinça polegar–indicador (D-44)

- **Decision**: abertura `o = dist(ponta do polegar 4, ponta do indicador 8) / dist(pulso 0, base do dedo médio 9)` (independe da distância à câmera); valor do eixo `v = clip((o − 0,15) / (1,05 − 0,15))`; semitons `st = 24·v − 12` com zona morta de ±1 semitom em volta de 0 (vira 0); `tom = 2^(st/12)`. Neutro do eixo `v = 0,5` (o ≈ 0,6). Mesmo `SmoothedAxis` (One Euro + 3/s + segura 0,5 s + volta em 2 s). `--no-pitch` mantém 1,0. HUD mostra razão e semitons.
- **Calibração**: `0,15` e `1,05` são chutes iniciais; ajustar no teste ao vivo (T de validação) e registrar.
