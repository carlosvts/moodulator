# moodulator (Python)

Toque uma música e mude a velocidade (sem mudar o tom), o volume e a posição em tempo real, a partir do Python. O núcleo é em Rust; você não precisa saber Rust.

> Linux x86_64 e aarch64 (ARM 64 bits, ex.: Raspberry Pi 4/5, Jetson), Python ≥ 3.10.

## Instalar a partir da Release (sem Rust)

Cada versão tem uma página em **Releases** no GitHub com dois arquivos `.whl`. O repositório é privado: você precisa ter acesso a ele.

1. A biblioteca de áudio do sistema (ALSA). Quase todo Linux com som já tem:

   ```sh
   sudo apt install libasound2      # Ubuntu/Debian (no Ubuntu 24.04+: libasound2t64)
   sudo dnf install alsa-lib        # Fedora
   ```

2. Baixe a wheel da sua máquina (`uname -m` diz `x86_64` ou `aarch64`), pela página da Release ou com o [`gh`](https://cli.github.com) autenticado:

   ```sh
   gh release download v0.1.0 -R carlosvts/moodulator -p "*$(uname -m)*"
   ```

3. Instale num ambiente virtual e teste:

   ```sh
   python3 -m venv .venv && . .venv/bin/activate
   pip install moodulator-*.whl
   python -c "import moodulator; print('ok', moodulator.SPEED_MAX)"
   ```

Se o `import` disser que *o moodulator precisa da biblioteca de áudio ALSA do sistema*, falta o passo 1. Para a demo da mão, veja `demo/README.md` (precisa também do repositório clonado).

## Desenvolver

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

## BPM automático

```python
p = moodulator.Player.open("musica.mp3")   # sem bpm: a lib estima ao abrir
s = p.status()
print(s.bpm, s.bpm_source, s.bpm_confidence)   # ex.: 108.1 BpmSource.Detected 0.44
p.set_bpm(120)                                   # velocidade = 120 / 108.1
```

- Um BPM global por música, entre 60 e 200, com confiança de 0 a 1.
- Sem pulso claro (fala, som ambiente, silêncio, menos de 10 s), o BPM fica `Unknown`: um aviso `MOODULATOR[WARN]` e `set_bpm` levanta `BpmUnknownError`. Nunca inventa um valor.
- Pode errar por metade ou dobro (ex.: 70 vs 140; prefere o mais perto de 120). Para corrigir, informe: `PlayerOptions(bpm=140)`. O informado sempre vence e pula a análise.
- Custa ~0,1–0,4 s a mais ao abrir uma música de alguns minutos.

## O que existe

| Chamada | O que faz |
|---|---|
| `Player.open(path)` / `Player.open_with(path, PlayerOptions(...))` | abre a música (pausada) |
| `play()`, `pause()`, `stop()` | transporte (`stop` é definitivo) |
| `wait(timeout=None)` | espera terminar; `True` se terminou; Ctrl+C interrompe |
| `set_speed(x)` | 1.0 = original, 0.25 a 4.0 |
| `set_bpm(bpm)` | velocidade = bpm / BPM original. Sem `PlayerOptions(bpm=...)`, a lib estima o BPM ao abrir (`status().bpm_source`, `status().bpm_confidence`); sem pulso claro ele fica desconhecido |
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

Faixas: `md.SPEED_MIN/MAX`, `md.TONE_MIN/MAX`, `md.RESONANCE_MIN/MAX`, `md.PITCH_MIN/MAX`, `md.REVERB_MIN/MAX`, `md.COMPRESSION_MIN/MAX`.

## Máquina de estados de humor (`moodulator.mood`)

Você define humores com o som de cada um; o seu detector (expressão, gesto, postura...) informa a cada quadro estimativas `(rótulo, confiança 0..1)`; a máquina decide quando o humor mudou de verdade e faz a transição.

```python
import moodulator as md
from moodulator.mood import MoodMachine, MoodState

player = md.Player.open_with("musica.mp3", md.PlayerOptions(max_volume=0.8))
mood = MoodMachine(player, [
    MoodState("calmo", speed=0.85, reverb=0.5),
    MoodState("agitado", speed=1.25, compression=0.7),
], "neutro")
player.play()
while True:                          # uma vez por quadro da câmera
    for rotulo, conf in detector():  # o seu detector
        mood.observe(rotulo, conf)
    mood.adjust("speed", fator_da_mao)  # opcional: ajuste em cima do humor
    if troca := mood.update():
        print(troca)                 # neutro -> agitado (estimate, t=...)
```

| Regra (padrão em `MoodConfig`) | |
|---|---|
| Entra num humor | confiança ≥ 0,6 sem parar por 1 s (e maior que a do humor atual) |
| Sai para o neutro | confiança do humor atual < 0,4 por 1 s, ou nenhuma estimativa por 2 s |
| Tempo mínimo num humor | 3 s antes de qualquer troca automática |
| Transição | 2 s, suave, sem saltos (mesmo trocando no meio de outra) |

- Parâmetros: `speed`, `volume`, `tone`, `resonance`, `pitch`, `reverb`, `compression`. O que um humor não define volta ao valor do neutro (o do player quando a máquina foi criada); o que nenhum humor define, a máquina nunca toca.
- `adjust(param, v)`: `speed`, `pitch`, `volume` e `resonance` **multiplicam** a base (neutro 1,0); `tone`, `reverb` e `compression` **somam** (neutro 0,0). O resultado fica sempre na faixa do player.
- `go("calmo")` força um humor e entra em **modo manual** (as estimativas não trocam mais) até `release()`.
- `update()` devolve a troca (`MoodChange`: `previous`, `current`, `reason`, `time`) ou `None`; `status()` mostra estado, modo, candidato, confianças, transição e contadores (`print(mood.status())` dá uma linha legível).
- Nada roda sozinho: sem `update()`, nada muda. Para testes, passe `clock=` (um relógio falso) e tudo fica determinístico.
- Rótulos inválidos ou desconhecidos são ignorados com aviso único; definição errada dá `ValueError` na criação.

**Rótulos são estimativas do seu detector, não fatos sobre a pessoa.** A máquina guarda só a última estimativa de cada rótulo, em memória, por 2 s. Se o seu projeto gravar rótulos, faça isso só com consentimento de quem está sendo observado.

Exemplo sem câmera: `python moodulator-py/examples/mood_demo.py musica.mp3` (detector simulado com ruído; imprime as trocas).

## Erros

Todos herdam de `md.MoodulatorError`:

| Exceção | Quando |
|---|---|
| `FileError` | arquivo não existe ou não abre |
| `FormatError` | formato não suportado / não é áudio |
| `DeviceError` | sem saída de áudio ou falha do dispositivo |
| `BpmUnknownError` | `set_bpm` sem BPM original (não informado e não detectado com confiança) |
| `InvalidOptionError` | opção inválida (ex.: `max_volume=10`) |

Mais exemplos: `moodulator-py/examples/control_demo.py`. Ajuda dentro do Python: `help(md.Player)`.
