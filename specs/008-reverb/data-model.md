# Data Model: Reverb (008-reverb)

## Cadeia de áudio

```text
decodificador → WSOLA (velocidade ÷ tom) → reamostrador (× tom) → filtro de timbre → REVERB → volume × fade → clamp ±1 → saída
```

## Entidades

### Reverb (interno, `src/reverb.rs`)

| Campo | Tipo | Regra |
|---|---|---|
| `lines` | 8 buffers circulares | tamanhos fixos (25–65 ms × fs/48 000), alocados em `new` |
| `predelay` | buffer circular | 10 ms |
| `amount` | rampa 0..1 | 200 ms, avança por bloco de 32 frames |
| `gains[8]`, `damp[8]` | f32 | recalculados por bloco a partir de `RT60(amount)` |
| `dry`, `wet` (+ passos) | f32 | interpolados por amostra |
| `active` | bool | false = bypass (saída = entrada) |
| `tail_peak` | f32 | pico do molhado no bloco (detecção de cauda apagada) |
| `resets` | contador | estados não finitos zerados |

### Estados do reverb

```text
Desligado (bypass) --alvo > 0--> Ativo
Ativo --(alvo = 0, atual = 0, pico da cauda < 1e-5 no bloco)--> Desligado (zera linhas)
Ativo --seek/rewind (som mudo)--> Ativo com linhas zeradas
Ativo --valor não finito--> linhas zeradas, resets += 1
```

### Engine: fim com dreno

```text
Tocando --reamostrador terminou--> Dreno (entrada 0 no reverb; estado Playing; posição = duração)
Dreno --reverb desligado ou 1,5·RT60--> Finished (ou rewind → Paused em 0 s)
Sem reverb ativo: Tocando --fim--> Finished direto (como hoje)
```

### Shared / Status

| Campo | Onde | Regra |
|---|---|---|
| `reverb_target` | `Shared` (atomic) | 0..1, padrão 0; gravado pelo `Player` |
| `reverb_now` | `Shared` (atomic) | publicado pelo callback; `open_with` grava o inicial |
| `reverb_limit` | `LimitTracker` | aviso único + contagem |
| `Status.reverb_target`, `reverb`, `reverb_clamps` | público | pedido, efetivo, clamps |

## Fórmulas

- `RT60(r) = 0,3 · (3,5 / 0,3)^r` s
- `g_i = 10^(−3 · d_i / (RT60 · fs))`; agudos: RT60/2 no passa-baixa da linha
- `dry(r) = 1 − 0,35·r`; `wet(r) = r · k / sqrt(E(r))`, `E(r) = média 1/(1 − g_i²)`
- Saída: `y = clamp(dry·x + wet·fdn_out, −1, 1)` por canal

## Demo

| Entidade | Regra |
|---|---|
| `HandRoles` | associa até 2 mãos aos papéis "principal" e "segunda" pela posição mais próxima da anterior; nova mão vira principal se não houver; segunda só existe com principal; sem promoção |
| Eixo de reverb | `SmoothedAxis(neutral = 0)`, entrada = `palm_height(segunda)`; sem segunda mão → segura 0,5 s, volta a 0 em 2 s |
| `--no-reverb` | reverb fica 0 |
