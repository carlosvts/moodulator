# Data Model: Máquina de estados de humor (010)

Tudo em Python, `moodulator/mood.py`. Nomes de API em inglês (como o resto da lib); docs em português.

## Parâmetros

| Nome | Setter do player | Faixa | Combinação base+ajuste | Ajuste neutro | Interpolação | Neutro na criação |
|------|------------------|-------|------------------------|---------------|--------------|-------------------|
| `speed` | `set_speed` | `SPEED_MIN..SPEED_MAX` (0,25..4) | × | 1,0 | log | `status().speed_target` |
| `volume` | `set_volume` | `0..status().max_volume` | × | 1,0 | linear | `status().volume_target` |
| `tone` | `set_tone` | `TONE_MIN..TONE_MAX` (−1..1) | + | 0,0 | linear | `status().tone_target` |
| `resonance` | `set_resonance` | `RESONANCE_MIN..RESONANCE_MAX` (0,7071..4) | × | 1,0 | log | `status().resonance` |
| `pitch` | `set_pitch` | `PITCH_MIN..PITCH_MAX` (0,5..2) | × | 1,0 | log | `status().pitch_target` |
| `reverb` | `set_reverb` | `REVERB_MIN..REVERB_MAX` (0..1) | + | 0,0 | linear | `status().reverb_target` |
| `compression` | `set_compression` | `COMPRESSION_MIN..COMPRESSION_MAX` (0..1) | + | 0,0 | linear | `status().compression_target` |

## MoodState (dataclass congelada)

- `name: str`: não vazio, único na máquina.
- `speed, volume, tone, resonance, pitch, reverb, compression: float | None`: `None` = não define.
- Validação na criação: finito e dentro da faixa fixa. O volume só é checado contra `max_volume` na máquina.

## MoodConfig (dataclass congelada)

| Campo | Padrão | Regra |
|-------|--------|-------|
| `enter` | 0,6 | 0 < enter ≤ 1 |
| `exit` | 0,4 | 0 ≤ exit < enter |
| `confirm` | 1,0 s | ≥ 0 |
| `min_stay` | 3,0 s | ≥ 0 |
| `no_estimates` | 2,0 s | > 0 (também é a validade de uma estimativa) |
| `transition` | 2,0 s | ≥ 0 |

## MoodMachine (estado interno)

- `player`, `states` (por nome, na ordem de definição), `neutral` (nome), `config` e `clock`.
- `estimates: dict[label, (confidence, t)]`: última estimativa de cada rótulo conhecido.
- `state` (nome), `manual: bool`, `entered_at` (instante da última troca, base do `min_stay`).
- `candidate`, `candidate_since`; `below_since` (início do período abaixo de `exit`).
- Transição: `start_values`, `end_values` (base por parâmetro controlado), `t0`.
- `adjustments: dict[param, float]`; `controlled: set[param]`; `last_sent: dict[param, float]`.
- `last_change: MoodChange | None`; `last_update_t`.
- Contadores: `unknown_labels`, `invalid_estimates`, `invalid_adjustments`. Os avisos já dados ficam num conjunto, para cada um sair uma vez só.

## MoodChange (dataclass congelada)

- `previous: str`, `current: str`, `reason: ChangeReason`, `time: float`.

## ChangeReason (Enum)

- `ESTIMATE`: um rótulo ficou firme acima de `enter`.
- `BELOW_EXIT`: o estado atual caiu abaixo de `exit`.
- `NO_ESTIMATES`: nenhuma estimativa válida.
- `FORCED`: `go()`.

## MoodStatus (dataclass congelada)

- `state`, `manual`, `candidate: str | None`, `candidate_for: float` (s), `confidences: dict[str, float]` (só as válidas), `transition: float` (0..1; 1 = parado), `values: dict[str, float]` (finais enviados), `last_change: MoodChange | None`, `unknown_labels`, `invalid_estimates`, `invalid_adjustments: int`.

## Transições de estado da máquina

```text
          ESTIMATE (firme, min_stay)            go(x) → FORCED
 neutro ─────────────────────────────▶ A ──────────────────────▶ x (manual)
   ▲   ◀── BELOW_EXIT / NO_ESTIMATES ──┘                         │
   │                                                     release()│ (automático;
   └──────────── ESTIMATE pode ir de A direto a B ──────────────── ┘  regras voltam)
```
