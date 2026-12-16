# Demo: a pose da mão escolhe o humor da música (D-50)

Mostre uma pose para a câmera e, depois de ~1 s com ela firme, a música muda de humor com uma transição de 2 s:

| Pose | Humor | O que muda |
|---|---|---|
| punho fechado | calmo | mais lenta (0,85×), mais abafada, com reverb |
| polegar para cima | alegre | um pouco mais rápida (1,1×), +2 semitons, mais brilhante |
| paz (V) | agitado | mais rápida (1,25×), brilhante, comprimida |
| palma aberta | neutro | a música original |

Sem mão no quadro, volta ao neutro sozinha depois de ~2 s. Cada humor fica pelo menos 3 s antes de trocar de novo; trocar de uma pose para outra leva ~3 s (a pose anterior ainda vale por 2 s). Poses instáveis ou com pouca confiança (< 0,6) não trocam nada. A pose é uma estimativa do detector, não um fato: quem decide é a máquina de estados (`moodulator.mood`).

## Privacidade

- A câmera só liga quando você roda a demo; a janela mostra **CAMERA ON** enquanto captura.
- Nada é gravado nem enviado: as imagens ficam só na memória. A detecção roda no seu computador.
- Avise quem estiver por perto (e possa aparecer no quadro) antes de começar.

## Instalar (uma vez)

Pré-requisito: o ambiente do marco 4 (`.venv` com `moodulator`, ver `moodulator-py/README.md`).

```sh
sudo apt install libgles2                   # Ubuntu/Debian; no Fedora: sudo dnf install mesa-libGLES
sudo usermod -aG video $USER                # acesso à webcam (vale depois de logout/login)
. .venv/bin/activate
pip install -r demo/requirements.txt        # mediapipe (já traz o OpenCV)
bash demo/get_model.sh                      # baixa demo/models/gesture_recognizer.task (~8 MB) e confere o SHA-256
```

## Webcam no WSL (usbipd)

> Testado em 2026-12-15: a webcam chega ao WSL, mas com quadros corrompidos (tela verde ou JPEG cortado), tanto no modo de rede NAT quanto no `mirrored`. Para reação ao vivo, use Linux nativo; no WSL, use `--video`.

O WSL não vê a webcam sozinho. No **PowerShell do Windows**:

```powershell
winget install usbipd
usbipd list                          # ache o BUSID da webcam
usbipd bind --busid <BUSID>          # uma vez, como administrador
usbipd attach --wsl --busid <BUSID>  # a cada vez que o Windows reinicia
```

No WSL, `ls /dev/video*` deve mostrar `/dev/video0`. Se não aparecer (o kernel do WSL pode não ter o driver da webcam, ou a webcam do notebook não ser USB), use um vídeo gravado (abaixo) ou rode em Linux nativo.

## Rodar

```sh
python demo/hand_speed.py --music musics/i-wish-you-love.mp3                 # webcam 0
python demo/hand_speed.py --music musics/i-wish-you-love.mp3 --camera 1      # outra webcam
python demo/hand_speed.py --music musics/i-wish-you-love.mp3 --video demo/videos/mao.mp4
```

| Opção | Efeito |
|---|---|
| `--video ARQ` | usa um vídeo no lugar da câmera |
| `--loop-video` | recomeça o vídeo no fim (senão a demo termina) |
| `--timing` | ao sair, mostra quanto tempo cada etapa levou (leitura, reconhecimento, envio) |

Em sessões Wayland (ex.: Fedora) a demo usa o Qt pelo XWayland (`QT_QPA_PLATFORM=xcb`, padrão da demo), porque o OpenCV do pip não traz o plugin `wayland`. Se a janela ainda não abrir, faltam bibliotecas do X: `sudo dnf install xcb-util-cursor xcb-util-wm xcb-util-image xcb-util-keysyms xcb-util-renderutil libxkbcommon-x11`.

Teclas na janela: **espaço** pausa/retoma, **c** liga/desliga a compressão (0 ↔ 0,7), **1/2/3** forçam um humor (calmo, alegre, agitado; as poses ficam ignoradas até o 0), **0** volta ao neutro e às poses, **q** ou **Esc** sai. Fechar a janela ou Ctrl+C também saem.

## Vídeo de teste

Grave uns 30 s de alguém fazendo as quatro poses (segurando cada uma ~5 s) e tirando a mão do quadro. Salve em `demo/videos/` (fica fora do git: tem imagem de pessoa).

## Como funciona

- `hand_speed.py` (o nome ficou do marco 5): a cada quadro, o reconhecedor de gestos do MediaPipe (`GestureRecognizer`, modo VIDEO, uma mão) devolve a pose mais provável e a confiança; a janela mostra a pose, o humor, a velocidade e as teclas.
- `control.py`: a lógica, sem câmera nem som (testada em `demo/tests/`). `pose_estimate(pose, confiança)` → `(humor, confiança)` ou nada (pose fora do mapa, sem mão); a demo passa isso a `MoodMachine.observe()`, e a máquina decide quando trocar (histerese 0,6/0,4, confirmação de 1 s, mínimo de 3 s por humor, transição de 2 s).
- Histórico: até o D-49 a altura da mão mudava a velocidade, a posição horizontal o timbre, a pinça o tom e a segunda mão o reverb. Ao vivo, duas mãos confundiam e o tom mudava junto com a velocidade (D-50). A lib continua com tudo isso (`set_speed`, `set_pitch`, `set_reverb`…); só a demo mudou.

```sh
pytest demo/tests
```
