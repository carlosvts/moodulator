# Data Model: 001-realtime-time-stretch

## Speed (público)

Handle clonável compartilhado entre a thread que controla e o callback.

- Conteúdo: `Arc<AtomicU32>` com os bits de um `f32` (alvo de velocidade).
- Validação em `set(v)`: ignora se `!v.is_finite() || v <= 0.0`; senão `clamp(0.25, 4.0)`.
- Constantes: `Speed::MIN = 0.25`, `Speed::MAX = 4.0`.

## Wsola (pub(crate))

Estado do time-stretch, criado fora do callback e movido para dentro dele.

| Campo | Significado |
|---|---|
| `input` | samples interleaved do arquivo (posse do `Vec<f32>` do `RawAudio`) |
| `channels` | número de canais |
| `window` | Hann periódica de `N` pontos (pré-calculada) |
| `out_buf` | `Hs × channels` samples prontos para o callback |
| `out_read` | posição de leitura em `out_buf` |
| `overlap` | segunda metade do último trecho janelado (`Hs × channels`) |
| `ana_pos` | posição da entrada, em frames (`f64`, fracionária) |
| `prev_start` | início (frames) do último trecho copiado |
| `speed` / `current` / `ramp_target` / `ramp_step` | handle, velocidade efetiva e estado da rampa |
| `finished` | entrada e overlap esgotados |

Transições: `Tocando` → (entrada acabou e overlap drenado) → `Terminado` (só zeros; callback notifica fim).
