# Contrato: API Python da máquina de estados (010)

`import moodulator` continua igual. Novidades: as constantes de faixa no módulo e o submódulo `moodulator.mood`.

## Constantes (binding, só adição)

```python
moodulator.SPEED_MIN, moodulator.SPEED_MAX              # 0.25, 4.0
moodulator.TONE_MIN, moodulator.TONE_MAX                # -1.0, 1.0
moodulator.RESONANCE_MIN, moodulator.RESONANCE_MAX      # 0.7071..., 4.0
moodulator.PITCH_MIN, moodulator.PITCH_MAX              # 0.5, 2.0
moodulator.REVERB_MIN, moodulator.REVERB_MAX            # 0.0, 1.0
moodulator.COMPRESSION_MIN, moodulator.COMPRESSION_MAX  # 0.0, 1.0
```

Rust: `moodulator::player::SPEED_MIN/SPEED_MAX` (`pub const`, novos).

## moodulator.mood

```python
from moodulator.mood import MoodMachine, MoodState, MoodConfig, MoodChange, ChangeReason, MoodStatus

@dataclass(frozen=True)
class MoodState:
    name: str
    speed: float | None = None
    volume: float | None = None
    tone: float | None = None
    resonance: float | None = None
    pitch: float | None = None
    reverb: float | None = None
    compression: float | None = None

@dataclass(frozen=True)
class MoodConfig:
    enter: float = 0.6
    exit: float = 0.4
    confirm: float = 1.0
    min_stay: float = 3.0
    no_estimates: float = 2.0
    transition: float = 2.0

class ChangeReason(Enum):
    ESTIMATE = "estimate"
    BELOW_EXIT = "below_exit"
    NO_ESTIMATES = "no_estimates"
    FORCED = "forced"

@dataclass(frozen=True)
class MoodChange:
    previous: str
    current: str
    reason: ChangeReason
    time: float

class MoodMachine:
    def __init__(self, player, states: Iterable[MoodState], neutral: MoodState | str = "neutral",
                 *, config: MoodConfig = MoodConfig(), clock: Callable[[], float] = time.monotonic): ...
    def observe(self, label: str, confidence: float) -> None: ...
    def adjust(self, param: str, value: float) -> None: ...
    def update(self) -> MoodChange | None: ...
    def go(self, state: str) -> MoodChange | None: ...
    def release(self) -> None: ...
    def status(self) -> MoodStatus: ...
    @property
    def state(self) -> str: ...
```

### Semântica

- `neutral`: um `MoodState` (pode definir valores) ou o nome de um estado vazio, criado automaticamente. `states` não precisa incluir o neutro. Se incluir um estado com o mesmo nome do neutro, é erro.
- `__init__`:
  - lê `player.status()` uma vez (valores neutros e `max_volume`);
  - não chama nenhum `set_*`;
  - a máquina começa no neutro, automática, sem transição;
  - `ValueError` para definição inválida (R9).
- `observe(label, confidence)`:
  - guarda a estimativa com `clock()`;
  - rótulo desconhecido → ignorado, aviso único por rótulo, `unknown_labels += 1`;
  - confiança NaN ou infinita → ignorada, `invalid_estimates += 1`;
  - fora de 0..1 → limitada, sem contar;
  - não envia nada ao player.
- `adjust(param, value)`:
  - `param` em `speed`, `volume`, `tone`, `resonance`, `pitch`, `reverb`, `compression`; outro nome → `ValueError`;
  - valor não finito, ou ≤ 0 nos multiplicativos → ignorado, `invalid_adjustments += 1`, aviso único;
  - o efeito vem no próximo `update()`.
- `update()`:
  - aplica as regras (R3) e a transição (R5) e envia os valores que mudaram (R7);
  - devolve a troca ou `None`;
  - nunca lança por estado do player.
- `go(state)`:
  - troca na hora, motivo `FORCED`, e entra em modo manual;
  - inicia a transição;
  - devolve a troca, ou `None` se já estava nesse estado (o modo vira manual mesmo assim);
  - estado inexistente → `ValueError`.
- `release()`: volta ao automático e zera as contagens de candidato e de saída.
- `status()`: retrato atual (`MoodStatus`); `str(status)` é uma linha legível, por exemplo:

```text
mood agitado (auto) 63% | candidato calmo 0.4s | conf agitado=0.42 calmo=0.71 | ignorados 0/0/0
```

### Uso típico

```python
import moodulator
from moodulator.mood import MoodMachine, MoodState

player = moodulator.Player.open("musica.mp3")
mood = MoodMachine(player, [
    MoodState("calmo", speed=0.85, reverb=0.5),
    MoodState("agitado", speed=1.25, compression=0.7),
])
player.play()
while True:
    for label, conf in detector.read():   # estimativas do seu detector
        mood.observe(label, conf)
    mood.adjust("speed", hand_factor)     # opcional
    if change := mood.update():
        print(change)
```
