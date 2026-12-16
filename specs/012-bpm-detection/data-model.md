# Data Model: Detecção automática de BPM (012)

## TempoEstimate (interno, `src/tempo.rs`)

| Campo | Tipo | Regra |
|---|---|---|
| `bpm` | `Option<f32>` | `Some` só se confiança ≥ limiar, ≥ 10 s com som e valor finito em 60–200 |
| `confidence` | `f32` | 0..1, sempre finito (0 em silêncio ou falha) |

Constantes documentadas no módulo:
- `MIN_BPM = 60` e `MAX_BPM = 200`;
- `PRIOR_CENTER = 120` e `PRIOR_SIGMA = 1.0` oitava;
- `CONFIDENCE_THRESHOLD = 0.30` (calibrável, R3);
- `MIN_SOUND_S = 10`;
- `WINDOW_S = 0.093` (janela ~93 ms, potência de 2) e `HOP = 512`;
- `FRAME_FLOOR = 5.0` (piso por quadro do fluxo).

## BpmSource (público, `player.rs`; Python `moodulator.BpmSource`)

| Valor | Quando | `Status.bpm` | `Status.bpm_confidence` | `set_bpm` |
|---|---|---|---|---|
| `Given` | `options.bpm` informado | informado × velocidade | `None` | funciona |
| `Detected` | sem `bpm`, estimativa confiável | estimado × velocidade | `Some(c)`, c ≥ limiar | funciona |
| `Unknown` | sem `bpm`, sem confiança | `None` | `Some(c)`, c < limiar | `BpmUnknown` |

Transições: nenhuma. A origem é fixada na abertura e não muda com seek, loop, pausa nem velocidade.

## Status (campos novos)

- `bpm_source: BpmSource`
- `bpm_confidence: Option<f32>`

O campo existente `bpm: Option<f32>` mantém o sentido de hoje (original × velocidade efetiva).
