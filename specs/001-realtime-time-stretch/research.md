# Research: 001-realtime-time-stretch

## Algoritmo

- **Decision**: WSOLA (Waveform Similarity Overlap-Add), implementação própria (D-10).
- **Rationale**: domínio do tempo, sem FFT, custo previsível por hop, fácil de deixar sem alocação.
- **Alternatives considered**: signalsmith-stretch (C++/FFI), phase vocoder próprio (mais complexo, som "phasey").

### Como funciona (resumo)

1. A saída anda em passos fixos `Hs` (hop de síntese). A entrada anda `Ha = Hs × velocidade`.
2. Para cada hop, o ideal seria copiar o trecho da entrada em `pos_entrada`. Mas copiar trechos "cortados" em pontos arbitrários gera estalos/fase errada.
3. WSOLA procura, numa janela de tolerância `±Δ` ao redor de `pos_entrada`, o deslocamento `δ` cujo trecho mais se parece (correlação cruzada) com a **continuação natural** do trecho anterior (`início_anterior + Hs`).
4. O trecho escolhido é multiplicado por uma janela Hann e somado (overlap-add) à saída. Com 50% de overlap, as janelas somam 1 → volume constante.
5. Como a forma de onda é preservada localmente, o tom não muda; só o andamento.

## Parâmetros iniciais (ajustáveis na implementação)

| Parâmetro | Valor | Motivo |
|---|---|---|
| Tamanho da janela `N` | 2048 frames (~46 ms @ 44,1 kHz) | cobre períodos graves de música |
| Hop de síntese `Hs` | `N/2` = 1024 | 50% overlap (Hann soma 1) |
| Tolerância `Δ` | 512 frames | margem para alinhar fase |
| Comprimento comparado | 512 frames, canais somados | reduz custo da busca |

Custo aproximado da busca: (2Δ+1) × 512 ≈ 525 k multiplicações por hop (~23 ms) → ~23 M/s. Folgado em `--release`; em debug pode falhar — exemplos devem rodar com `--release`.

Se o sample rate for diferente de 44,1 kHz, os valores em frames continuam os mesmos (a duração em ms muda um pouco); aceitável no marco 2.

## Comunicação com o callback

- **Decision**: `f32` em `AtomicU32` via `to_bits`/`from_bits`, `Ordering::Relaxed` (D-11).
- **Rationale**: um único escalar; não há outros dados que precisem ser vistos em ordem junto com ele.

## Rampa

- **Decision**: linear por hop, ~200 ms → `ceil(0,2 × rate / Hs)` hops (~9 a 44,1 kHz).
- **Alternatives considered**: suavização exponencial (nunca "chega"; mais difícil de testar contra TIM-002).
