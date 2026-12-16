# Demo: a altura da mão ajusta o parâmetro que o teclado escolhe (D-51)

Uma mão, subindo e descendo. O teclado escolhe **o que** ela muda:

| Tecla | Parâmetro | Mão embaixo | Mão no meio | Mão em cima |
|---|---|---|---|---|
| **v** | velocidade | 0,5× | 1× (original) | 2× |
| **p** | tom (pitch) | −12 semitons | original (zona neutra ±1) | +12 semitons |
| **t** | timbre | abafado | original (zona neutra) | brilhante |
| **r** | reverb | seco (original) | médio | salão grande |

- Começa em **velocidade**. Ao trocar de parâmetro, o anterior **fica onde parou**: dá para somar, por exemplo, 1,5× + tom +5 + reverb.
- **x** volta tudo ao original.
- Sem mão no quadro, só o parâmetro escolhido volta ao original em ~2,5 s (os outros ficam).
- **1/2/3** aplicam um humor (calmo, alegre, agitado) pela máquina de estados (transição de 2 s), e a mão ajusta por cima; **0** volta ao neutro.
- **c** liga/desliga a compressão; **espaço** pausa; **q** ou **Esc** sai.

A janela mostra os quatro parâmetros (o escolhido em verde, com ">"), o humor e uma barra à direita com a altura da mão; o traço na barra marca onde fica o valor original.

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
| `--timing` | ao sair, mostra quanto tempo cada etapa levou (leitura, detecção, envio) |

Em sessões Wayland (ex.: Fedora) a demo usa o Qt pelo XWayland (`QT_QPA_PLATFORM=xcb`, padrão da demo), porque o OpenCV do pip não traz o plugin `wayland`. Se a janela ainda não abrir, faltam bibliotecas do X: `sudo dnf install xcb-util-cursor xcb-util-wm xcb-util-image xcb-util-keysyms xcb-util-renderutil libxkbcommon-x11`.

Teclas na janela: ver a tabela no topo. Fechar a janela ou Ctrl+C também saem.

## Vídeo de teste

Grave uns 20 s de alguém subindo e descendo a mão devagar e depressa, e tirando a mão do quadro. Salve em `demo/videos/` (fica fora do git: tem imagem de pessoa). Com o mesmo vídeo, a demo pede sempre os mesmos valores.

## Como funciona

- `control.py`: a lógica, sem câmera nem som (testada em `demo/tests/`). Altura do centro da palma (com margem de 15 % em cima e embaixo) → filtro One Euro (tira o tremor sem atrasar) → limite de 3 alturas/s (sem saltos) → valor do parâmetro escolhido (`HandParams`). Ao trocar de parâmetro, o eixo começa na altura do valor atual dele e anda suave até a mão.
- `hand_speed.py` (nome do marco 5): lê a câmera, detecta a mão com o MediaPipe (`HandLandmarker`, uma mão), passa os quatro valores como ajustes à máquina de humor (que chama `set_speed`, `set_pitch`, `set_tone`, `set_reverb`) e desenha a janela.
- Histórico: altura → velocidade (marco 5); horizontal → timbre (006, retirado no D-49); pinça → tom (007) e segunda mão → reverb (008), trocados por poses → humores (D-50); ao vivo, nenhum dos dois mostrava bem as mudanças, então voltou a altura, agora com o teclado escolhendo o parâmetro (D-51).

```sh
pytest demo/tests
```
