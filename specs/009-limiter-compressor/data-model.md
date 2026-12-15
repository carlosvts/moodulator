# Data Model: Limitador e compressor (009)

## Cadeia de áudio

```text
decodificador → WSOLA → reamostrador → filtro de timbre → reverb → COMPRESSOR → × volume → LIMITADOR (2 ms) → × fade → guarda final (NaN → 0, clamp ±1) → saída
```

Mudanças em relação ao 008: o clamp do reverb sai; o fade sai de antes do clamp para depois do limitador; o clamp final vira guarda de segurança.

## Entidades

### Limiter (interno, `src/limiter.rs`)

| Campo | Tipo | Regra |
|---|---|---|
| `delay` | anel de `L·canais` f32 | `L = round(0,002·fs)`, alocado em `new` |
| `need` | anel de `L+1` | mínimo da janela só é calculado (varredura de `L+1`) quando algum `need < 1` está na janela; senão vale 1 |
| `rel` | f64 | desce na hora; sobe após hold de 10 ms com soltura de 150 ms (f64: em f32 a soltura trava perto de 1) |
| `avg_ring`, `avg_sum` | anel `L+1`, f64 | média móvel de `rel` |
| `unity` | bool | sem redução na janela → ganho exatamente 1.0 |
| `block_min_gain` | f32 | menor ganho no buffer (status) |
| `resets` | contador | estados não finitos zerados (testes) |

Regras: saída ≤ `ceiling = min(1, max_volume)` em módulo por construção; mesmo ganho para todos os canais; `reset()` zera tudo; `latency() = L`.

### Compressor (interno, `src/compressor.rs`)

| Campo | Tipo | Regra |
|---|---|---|
| `amount` | rampa 0..1 | 200 ms, por bloco de 32 frames |
| `threshold_db`, `ratio`, `makeup_db` | f32 | de `amount`: `T = −6 − 24c`, `R = 1 + 3c`, `M = k·(−T)(1 − 1/R)` |
| `env` | f32 | envoltória de pico, ataque 10 ms, soltura 150 ms |
| `active` | bool | false = bypass (saída = entrada) |
| `block_max_reduction_db` | f32 | maior redução no buffer (status; sem contar `M`) |
| `resets` | contador | estados não finitos zerados |

Estados: `Desligado --alvo > 0--> Ativo`; `Ativo --(alvo = atual = 0)--> Desligado (zera env)`; `seek/rewind → env = 0`; `não finito → reset, resets += 1`.

### Shared / Status (novos campos)

| Campo | Onde | Regra |
|---|---|---|
| `compression_target` | `Shared` (atomic) | 0..1, limitado no `Player` e de novo no engine |
| `compression_now`, `compression_reduction_db`, `limiter_reduction_db` | `Shared` (publicados por buffer) | ≥ 0 |
| `compression_limit` | `LimitTracker` | aviso único + contagem |
| `Status.compression_target`, `compression`, `compression_clamps`, `compression_reduction_db`, `limiter_reduction_db` | API | espelham os acima |
| `PlayerOptions.compression` | API | 0..1, padrão 0; inválido → `InvalidOption` |

### Engine

| Campo | Regra |
|---|---|
| `compressor`, `limiter` | criados em `Engine::new` |
| `end_flush` | depois do dreno do reverb, `L` frames para esvaziar o atraso do limitador antes de `Finished`/rewind |

Seek/rewind: `compressor.reset()`, `limiter.reset()` junto de `reverb.reset()`.
