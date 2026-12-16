# Demo: a altura da mão controla a velocidade da música (marco 5); a pinça, o tom (007); a segunda mão, o reverb (008); a tecla c, a compressão (009); as teclas 1/2/3, o humor (010)

Levante a mão e a música acelera (até 2×); abaixe e ela desacelera (até 0,5×); com a mão no meio, toca normal. O tom não muda. Sem mão no quadro, a velocidade volta sozinha ao normal em ~2,5 s.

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
bash demo/get_model.sh                      # baixa demo/models/hand_landmarker.task (~7,5 MB) e confere o SHA-256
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
| `--no-pitch` | desliga a pinça: o tom fica no original |
| `--no-reverb` | desliga a segunda mão: o reverb fica em 0 (seco) |
| `--timing` | ao sair, mostra quanto tempo cada etapa levou e a latência estimada mão → som |

Em sessões Wayland (ex.: Fedora) a demo usa o Qt pelo XWayland (`QT_QPA_PLATFORM=xcb`, padrão da demo), porque o OpenCV do pip não traz o plugin `wayland`. Se a janela ainda não abrir, faltam bibliotecas do X: `sudo dnf install xcb-util-cursor xcb-util-wm xcb-util-image xcb-util-keysyms xcb-util-renderutil libxkbcommon-x11`.

Teclas na janela: **espaço** pausa/retoma, **c** liga/desliga a compressão (0 ↔ 0,7), **1/2/3** escolhem um humor (calmo, alegre, agitado; os gestos continuam agindo em cima dele), **0** volta ao neutro automático, **q** ou **Esc** sai. Fechar a janela ou Ctrl+C também saem.

## Vídeo de teste

Grave uns 20 s de alguém subindo e descendo a mão devagar e depressa, e tirando a mão do quadro. Salve em `demo/videos/` (fica fora do git: tem imagem de pessoa). Com o mesmo vídeo, a demo pede sempre as mesmas velocidades.

## Como funciona

- `control.py`: a lógica, sem câmera nem som (testada em `demo/tests/`). Altura do centro da palma → filtro One Euro (tira o tremor sem atrasar o movimento) → limite de 3 alturas/s (nada de saltos) → velocidade `2 ** (2h − 1)`.
- Timbre (006): a lib tem `set_tone`, mas a demo não usa mais a posição horizontal da mão (D-49: mexia no som o tempo todo e atrapalhava ouvir a música). O timbre fica no valor do humor.
- Tom (007): abertura da pinça = distância entre as pontas do polegar e do indicador ÷ tamanho da palma (não depende da distância à câmera) → mesmo filtro, limite e volta ao neutro → de -12 a +12 semitons (fechada = uma oitava abaixo, meio aberta = original, bem aberta = uma oitava acima), com zona morta de ±1 semitom em volta do original. Os limites da abertura (0,15 e 1,05) ainda vão ser calibrados ao vivo.
- Reverb (008): a demo detecta até duas mãos. A primeira que aparece é a principal ("1" na janela: velocidade e tom); a outra é a segunda ("2"): a altura dela vai de seco (embaixo) a salão grande (em cima). Os papéis seguem a posição de cada mão, então cruzar as mãos não troca os papéis; a segunda nunca vira principal. Sem a segunda mão, o reverb volta a 0 em ~2,5 s.
- `hand_speed.py`: lê a câmera, detecta a mão com o MediaPipe, passa os gestos à máquina de humor (que chama `set_speed`, `set_pitch`, `set_reverb`...) a cada quadro e desenha a janela: indicador da câmera, mãos, barras de altura e reverb e um painel de 4 linhas (humor, velocidade/tom, efeitos ligados, teclas).

```sh
pytest demo/tests
```
