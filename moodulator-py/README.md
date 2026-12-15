# moodulator (Python)

Toque uma música e mude a velocidade (sem mudar o tom), o volume e a posição em tempo real, a partir do Python. O núcleo é em Rust; você não precisa saber Rust.

> Só Linux x86_64 por enquanto, com Python ≥ 3.10.

## Instalar

Com a wheel (arquivo `.whl`), num ambiente virtual:

```sh
python3 -m venv .venv && . .venv/bin/activate
pip install moodulator-*.whl
```

Para quem desenvolve a lib (precisa de Rust, `pkg-config` e `libasound2-dev`), na raiz do repositório:

```sh
pip install "maturin>=1.16,<2" pytest
maturin develop --release -m moodulator-py/Cargo.toml
```

## Tocar e mudar a velocidade

```python
import time
import moodulator as md

player = md.Player.open("musica.mp3")   # abre pausado em 0 s
player.play()
time.sleep(3)
player.set_speed(1.5)                   # 50% mais rápido, mesmo tom
player.set_volume(0.5)
player.set_tone(-0.6)      # timbre: -1 abafado, 0 original, +1 brilhante
player.set_resonance(2.0)  # realce perto do corte (0.707 a 4.0)
player.set_pitch(1.5)      # tom +7 semitons, mesma velocidade (0.5 a 2.0)
player.set_reverb(0.6)     # ambiente: 0 seco, 1 salão grande
player.set_compression(0.7)  # som mais denso: 0 desligada, 1 bem comprimida
time.sleep(3)
player.stop()
```

Num loop (ex.: de visão computacional), é só chamar `set_speed`/`set_volume` a cada frame: as chamadas voltam na hora e a música muda com rampa suave.

## O que existe

| Chamada | O que faz |
|---|---|
| `Player.open(path)` / `Player.open_with(path, PlayerOptions(...))` | abre a música (pausada) |
| `play()`, `pause()`, `stop()` | transporte (`stop` é definitivo) |
| `wait(timeout=None)` | espera terminar; `True` se terminou; Ctrl+C interrompe |
| `set_speed(x)` | 1.0 = original, 0.25 a 4.0 |
| `set_bpm(bpm)` | precisa de `PlayerOptions(bpm=...)` |
| `set_volume(v)` | 0.0 a `max_volume` |
| `set_tone(x)` | -1.0 a 1.0 (0 = original), rampa de 200 ms |
| `set_resonance(q)` | 0.707 a 4.0; nunca passa do teto de volume |
| `set_pitch(r)` | razão de frequência 0.5 a 2.0 (1.0 = original; semitons: `2 ** (st / 12)`); se não couber com a velocidade, a velocidade vence (`status().pitch`) |
| `set_reverb(r)` | 0.0 a 1.0 (0 = seco); pausa congela a cauda, seek apaga, no fim ela soa até sumir (`wait()` demora um pouco mais) |
| `set_compression(c)` | 0.0 a 1.0 (0 = desligada); antes do volume. O limitador de pico é sempre ligado (teto `min(1, max_volume)`): `status().limiter_reduction_db` > 0 = volume alto demais |
| `set_looping(b)`, `seek(segundos)` | loop e posição |
| `status()` | retrato: `state`, `position`, `duration`, `speed`, `volume`... |

`PlayerOptions(max_volume=1.0, bpm=None, looping=False, rewind_on_end=False)`; `rewind_on_end=True` faz a música voltar ao início pausada quando acaba.

Compare o estado com `md.PlaybackState`: `Playing`, `Paused`, `Stopped`, `Finished`, `DeviceLost` (os três últimos são terminais: `status().state.is_terminal()`).

Valores fora da faixa não são erro: a lib limita e avisa uma vez no terminal (`MOODULATOR[WARN]: ...`).

## Erros

Todos herdam de `md.MoodulatorError`:

| Exceção | Quando |
|---|---|
| `FileError` | arquivo não existe ou não abre |
| `FormatError` | formato não suportado / não é áudio |
| `DeviceError` | sem saída de áudio ou falha do dispositivo |
| `BpmUnknownError` | `set_bpm` sem `bpm` nas opções |
| `InvalidOptionError` | opção inválida (ex.: `max_volume=10`) |

Mais exemplos: `moodulator-py/examples/control_demo.py`. Ajuda dentro do Python: `help(md.Player)`.
