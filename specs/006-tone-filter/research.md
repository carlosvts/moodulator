# Research: 006-tone-filter

## Tipo de filtro: SVF TPT (Carlos, 2026-12-15)

- **Decision**: filtro de variáveis de estado "topology-preserving" (Zavalishin, *The Art of VA Filter Design*; Simper, "Linear trapezoidal integrated SVF"), escrito à mão em `src/filter.rs`, sem crate.
- **Rationale**: o caso de uso é modular corte e Q continuamente (gesto a 30 Hz). No SVF TPT o estado (`ic1`, `ic2`) são "cargas de integradores" que continuam válidas quando os coeficientes mudam: sem zipper nem instabilidade. Passa-baixa e passa-alta saem do mesmo cálculo.
- **Alternatives considered**: biquad RBJ (mesmo som parado, mas sensível a modulação rápida); crate `biquad` (mesmo problema + dependência para ~15 linhas).

Equações por amostra (coeficientes `g = tan(π·fc/fs)`, `k = 1/Q`, `a1 = 1/(1 + g(g + k))`, `a2 = g·a1`, `a3 = g·a2`):

```text
v3 = x − ic2
v1 = a1·ic1 + a2·v3          (banda)
v2 = ic2 + a2·ic1 + a3·v3    (passa-baixa)
ic1 = 2·v1 − ic1
ic2 = 2·v2 − ic2
lp = v2
hp = x − k·v1 − v2
```

## Um eixo, dois filtros em série, mistura perto do zero

- **Decision**: por canal, **dois SVF sempre rodando em série**: um passa-baixa (corte movido pelo lado negativo do eixo) e um passa-alta (corte movido pelo lado positivo). Saída `= dry·(1 − m) + wet·m`, com `wet = HP(LP(x))·comp` e `m = min(1, |tone| / 0,05)`.
- **Rationale**:
  - Um filtro só teria que pular o corte de ~20 kHz (lado LP) para ~20 Hz (lado HP) ao cruzar o 0: o estado não combina e sai um estalo. Com dois filtros sempre rodando, o estado de cada um é sempre coerente.
  - Em `tone = 0` a saída é exatamente o sinal seco (SC-001: diferença 0).
  - Lado inativo fica "aberto" (LP em ~20 kHz, HP em 20 Hz): praticamente transparente.
- **Custo**: 2 SVF × canal ≈ 16 multiplicações por amostra estéreo-canal + mistura; `tan()` recalculado a cada 32 frames. Dentro de +10 % (SC-006, medir).

## Mapeamento tone → corte (FR-003)

- **Decision** (escala logarítmica, uniforme para o ouvido):
  - `tone < 0`: LP com `fc = 20 000 · (200 / 20 000)^|tone|` (−1 → 200 Hz); HP parado em 20 Hz.
  - `tone > 0`: HP com `fc = 20 · (2 000 / 20)^tone` (+1 → 2 kHz); LP parado em 20 kHz.
  - Todo corte limitado a `0,45 · fs` (abaixo de Nyquist; 44,1 kHz → ~19,8 kHz).
- **Rationale**: extremos do spec (Assumptions); perto de 0 os cortes ficam fora da faixa audível.

## Ressonância e compensação de ganho (Carlos, 2026-12-15)

- **Decision**: `resonance` = Q em `[1/√2 ≈ 0,707, 4,0]`; o Q aplicado ao filtro ativo cresce com |tone|: `Q_ef = 0,707 + (Q − 0,707)·min(1, |tone| / 0,25)` (sem pico ressonante em 20 kHz/20 Hz perto do zero). O lado inativo fica em 0,707.
- **Compensação**: `wet` multiplicado por `comp = 1 / pico(Q_ef)`, com `pico(Q) = Q / √(1 − 1/(4Q²))` para `Q > 0,707` (senão 1). Garante que nenhum tom sai acima da entrada (SC-003, SAFE-001).
- **Consequência aceita**: com Q 4 o som fora do pico abaixa até ~12 dB.
- **Rede de segurança existente**: o engine já limita cada amostra a ±1,0 depois do ganho.
- **Limite da garantia** (implementação): a compensação garante o teto para tons (resposta em frequência ≤ 1, SC-003). Em sinais com transientes (ataques), um filtro pode dar um pico breve um pouco acima do pico de entrada; o clamp ±1,0 continua valendo.

## Rampa e atualização de coeficientes (FR-004, TIM-002)

- **Decision**: `tone` e `resonance` passam por `Ramp` linear de 200 ms (a mesma estrutura do volume), avançada por frame; coeficientes recalculados a cada `COEF_BLOCK = 32` frames (~0,7 ms a 48 kHz) a partir dos valores atuais da rampa.
- **Rationale**: `tan()` por amostra é caro; o SVF tolera passos pequenos de coeficiente; 32 frames é bem menor que a rampa.

## Estabilidade e falhas (FAIL-002, AUD-003)

- **Decision**: a cada bloco de coeficientes, se algum estado não for finito, zera o estado daquele filtro (e o contador interno de resets sobe; só para testes). Seek aplicado com o som já mudo (fade) também zera os estados.
- **Rationale**: o SVF TPT é estável para `g > 0`, `k > 0`; a checagem protege contra entrada inválida.

## NaN e validação (Carlos, 2026-12-15)

- **Decision**: igual aos outros controles: `set_tone`/`set_resonance` limitam fora da faixa e **ignoram** NaN/inf, com aviso único e contagem (`tone_clamps`, `resonance_clamps`). Em `PlayerOptions`, valores fora da faixa → `MoodError::InvalidOption` (como `max_volume`).

## Nomes da API (Carlos, 2026-12-15)

- `set_tone(x)`, `set_resonance(q)`; `PlayerOptions { tone: 0.0, resonance: 0.707 }`; `Status { tone_target, tone, resonance, tone_clamps, resonance_clamps }`. Python idêntico (D-36).

## Demo: eixo horizontal (FR-014, FR-015)

- **Decision**: `palm_center` já dá `x`; para a câmera usa o `x` **espelhado** (como a pessoa vê). `tone = clip((x − 0,15)/0,70)·2 − 1`. Mesmo One Euro, mesmo limite de variação (3/s) e mesma volta ao neutro (0,5 s + 2 s) que a altura, via uma classe genérica de eixo em `demo/control.py`. `--no-tone` mantém `tone = 0`. A demo usa ressonância moderada fixa (`1,0`, AUD-006).

## Medição de CPU (SC-006)

- **Decision**: teste `#[ignore]` em `src/engine.rs` que mede `Engine::process` com e sem filtro (mesmo áudio sintético, muitos buffers, `--release`) e falha se o aumento passar de 10 %. Rodado à mão: `cargo test --release -- --ignored filter_cpu`.
