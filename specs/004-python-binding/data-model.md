# Data Model: 004-python-binding

O binding não tem estado próprio: cada tipo Python embrulha ou copia o tipo do core. Assinaturas em [contracts/python-api.md](contracts/python-api.md).

| Python | Core (`moodulator::...`) | Relação | Mutável? |
|---|---|---|---|
| `Player` | `player::Player` | embrulha (dono); `Drop` do core para o som | não (`frozen`; métodos `&self`) |
| `PlayerOptions` | `player::PlayerOptions` | cópia; convertida ao chamar `open_with` | sim (atributos) |
| `Status` | `player::Status` | cópia a cada `status()` | não |
| `PlaybackState` | `player::PlaybackState` | espelho das 5 variantes | não |
| `MoodulatorError` + 5 | `error::MoodError` | conversão `MoodError → PyErr` (tabela no research) | — |

## Validação

- Tipos: o PyO3 converte (`float` ← `float`/`int`; `bool` ← `bool`); tipo errado → `TypeError` antes do core.
- Faixas e opções: só o core valida (`InvalidOption`, limites com aviso), para não duplicar regras (FR-004).
- `wait(timeout)`: `None` → sem limite; `<= 0` → 0; `NaN`/`inf` → `ValueError` (único teste feito no binding).

## Estados

Os do core (002 + 003), sem mudança:

```text
open ─▶ Paused ◀──▶ Playing ──fim──▶ Finished          (terminal)
           │           │    └─fim + rewind_on_end─▶ Paused em 0 s
           └── stop ───┴──▶ Stopped                    (terminal)
   dispositivo perdido (qualquer estado não terminal) ─▶ DeviceLost (terminal)
```
