# Research: 005-hand-speed-demo

Versões conferidas em 2026-12-15: **mediapipe 1.4.0** (PyPI, wheel `py3-none-manylinux_2_28_x86_64`), **opencv-python 5.1.0.95**. Python do venv: 3.14.4.

## Detecção de mão: API Tasks `HandLandmarker`

- **Decision**: `mediapipe.tasks.python.vision.HandLandmarker` em `RunningMode.VIDEO` (`detect_for_video(image, timestamp_ms)`), `num_hands=1`, `min_hand_detection_confidence=0.5`, `min_hand_presence_confidence=0.5`, `min_tracking_confidence=0.5`.
- **Rationale**: o mediapipe 1.4 não traz mais a API antiga `mp.solutions.hands` (conferido no wheel: só `tasks/python/vision/hand_landmarker.py`). `VIDEO` é síncrono e usa o timestamp que passamos: com vídeo de arquivo, o resultado é repetível (SC-007) e a latência é medida direto no laço. `num_hands=1` faz o próprio rastreador seguir uma mão de forma estável (FR-004).
- **Alternatives considered**: `LIVE_STREAM` (assíncrono, callback em outra thread; menos bloqueio, mas não determinístico e mais difícil de medir); `num_hands=2` + escolha com histerese (mais código sem ganho para uma pessoa por vez).

## Modelo `.task`

- **Decision**: `demo/get_model.sh` baixa `hand_landmarker.task` (float16, versão fixa, não `latest`) do storage oficial do MediaPipe (`storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/<versão>/hand_landmarker.task`) para `demo/models/` (no `.gitignore`) e confere o SHA-256 fixado no script (Carlos, 2026-12-15).
- **Rationale**: o modelo não vem no pacote; baixar por script mantém o repo leve e a origem verificável. O hash é fixado na primeira obtenção (tarefa de implementação, com o OK do Carlos para o download).
- **Alternatives considered**: versionar o `.task` no git (+7,5 MB binário no histórico).

## Dependências e ambiente

- **Decision**: `demo/requirements.txt` com `mediapipe==1.4.*` apenas; instalar no `.venv` da raiz (Carlos, 2026-12-15).
- **Rationale**: o mediapipe depende de `opencv-contrib-python` (+ numpy, matplotlib, sounddevice, absl-py, flatbuffers); instalar também `opencv-python` conflitaria (mesmo módulo `cv2`). A wheel da lib continua sem nada de visão (FR-014).
- **Alternatives considered**: venv próprio em `demo/` (isola, mas exige reinstalar a wheel a cada mudança na lib).

## Ponto da mão e altura

- **Decision**: altura = 1 − y do **centro da palma** (média dos landmarks 0 WRIST, 5 INDEX_MCP, 9 MIDDLE_MCP, 17 PINKY_MCP; coordenadas normalizadas 0–1, y cresce para baixo). Normalizar com margem: `h = clip((altura − 0,15) / 0,70, 0, 1)`, para que os extremos sejam alcançáveis sem a mão sair do quadro.
- **Rationale**: o centro da palma é mais estável que um dedo (dedos mexem sozinhos) e que o pulso (às vezes sai do quadro por baixo). A distância à câmera não muda a altura (edge case).
- **Confiança exibida**: `handedness[0][0].score` (a API não expõe outro score por mão); o limiar efetivo é o `min_hand_presence_confidence` do MediaPipe.

## Mapeamento altura → velocidade (FR-002)

- **Decision**: `velocidade = 2 ** (2h − 1)` → h=0 → 0,5; h=0,5 → 1,0; h=1 → 2,0. Resultado limitado a [0,5, 2,0] na demo.
- **Rationale**: exponencial é simétrica em percepção (dobrar e reduzir à metade ficam à mesma distância do meio); linear deixaria a metade de baixo "comprimida" (0,5–1,0) e a de cima "esticada" (1,0–2,0).
- **Alternatives considered**: linear por partes (0,5→1,0 e 1,0→2,0); equivalente nos pontos, menos suave no meio.

## Suavização: filtro One Euro (FR-003, SC-002, TIM-001)

- **Decision**: One Euro sobre `h`, com timestamps do quadro; parâmetros iniciais `min_cutoff = 1,0 Hz`, `beta = 0,5`, `d_cutoff = 1,0 Hz`, ajustados na validação (Carlos, 2026-12-15).
- **Rationale**: com a mão parada, o corte baixo remove o tremor (meta ±0,02 na velocidade ≈ ±0,014 em `h` no meio da faixa, onde d(velocidade)/dh = 2·ln 2 ≈ 1,39); com a mão em movimento, o corte sobe com a velocidade e o atraso cai. ~20 linhas, sem dependência.
- **Alternatives considered**: média exponencial (um parâmetro, mas suave = atrasado).

## Mão perdida (FR-005, SC-004)

- **Decision**: sem leitura válida → segura `h` por 0,5 s; depois leva `h` linearmente até 0,5 em 2 s (velocidade volta a 1,0 em ≤ 2,5 s). Quando a mão volta, o filtro recomeça a partir do `h` atual (sem salto).
- **Rationale**: 1–2 quadros sem mão não mexem no som (US2.2); começa a voltar em 0,5 s ≤ 1 s e termina em 2,5 s ≤ 3 s (SC-004).

## Câmera, vídeo e janela

- **Decision**: `cv2.VideoCapture(índice, cv2.CAP_V4L2)` a 640×480 ou `cv2.VideoCapture(arquivo)`; janela `cv2.imshow` (WSLg mostra janelas Linux); imagem espelhada só na exibição. Teclas: espaço = pausar/retomar; `q`/Esc = sair; fechar a janela (`getWindowProperty(..., WND_PROP_VISIBLE) < 1`) = sair. Timestamps: câmera → relógio monotônico; vídeo → `CAP_PROP_POS_MSEC` (determinístico, SC-007). Fim do vídeo: sai (ou recomeça com `--loop-video`).
- **Rationale**: tudo já vem no `opencv-contrib-python` trazido pelo mediapipe.

## Webcam no WSL (usbipd)

- **Decision**: no Windows, `winget install usbipd`; `usbipd list` → `usbipd bind --busid <id>` (admin, uma vez) → `usbipd attach --wsl --busid <id>` (a cada sessão). No WSL, conferir `/dev/video0`.
- **Risco**: o kernel padrão do WSL pode não trazer o driver UVC (webcams USB); webcams embutidas de notebook às vezes não são USB. Se `/dev/video0` não aparecer, a demo roda com vídeo no WSL e ao vivo no dia de testes em Linux nativo. Conferido na implementação.

## Vídeo de teste (US4, SC-007)

- **Decision**: o Carlos grava um vídeo curto (mão subindo/descendo, ~20 s) com qualquer gravador e salva em `demo/videos/` (no `.gitignore`, imagem de pessoa não vai para o repo). A demo **não** grava nada (FR-015).

## Medição (US5, FR-012)

- **Decision**: com `--timing`, por quadro: `read` (captura), `detect` (MediaPipe), `send` (filtro + mapeamento + `set_speed`), e `total` = do fim do `read` ao fim do `set_speed`; ao sair, p50/p95/máx de cada. O atraso interno da câmera (exposição + driver) não é mensurável sem hardware extra: fica estimado (1 quadro, ~33 ms) no resumo, somado à latência do core (~68 ms, D-27) para o total até o som.

## Ajustes na implementação (2026-12-15)

- **Limite de variação da altura (SAFE-002)**: os testes mostraram que o One Euro quase não suaviza movimentos rápidos (mão que volta longe de onde estava: velocidade 1,57 → 1,0 num quadro). `HandSpeedController.MAX_RATE = 3,0` alturas/s, aplicado depois do filtro e independente dele: o quadro inteiro em ~0,33 s; a 30 Hz, no máximo ~15 % de velocidade por quadro. A rampa do core (~200 ms) suaviza por cima.
- **Biblioteca de sistema**: o `libmediapipe.so` carrega `libGLESv2.so.2` → `sudo apt install libgles2` (não vem no Ubuntu do WSL). A demo detecta e mostra o comando.
- **Tempo do vídeo**: `t = quadro / fps` (fps do arquivo, padrão 30) em vez de `CAP_PROP_POS_MSEC` (mais simples e igualmente determinístico). `--loop-video` soma um deslocamento para o tempo continuar crescendo (o MediaPipe exige timestamps crescentes).
- **Vídeo em ritmo real**: a demo espera até o instante do quadro, para o vídeo soar como ao vivo; essa espera fica fora do `total` medido.
- **Logs do MediaPipe**: linhas `INFO:`/`W0000` do LiteRT/glog no início são do MediaPipe, não da demo (inofensivas).
- **`PlaybackState` no Python não tem `.name`** (enum PyO3): a demo usa o `repr`.
- **Webcam no WSL via usbipd (T029, testado 2026-12-15)**: usbipd 5.3.0 instalou, a webcam USB (`32e6:9221`) foi passada ao WSL e o `uvcvideo` carregou (`/dev/video0`; usuário precisa estar no grupo `video`). Mas os quadros chegam corrompidos: YUYV vira tela verde; MJPG chega cortado (`Corrupt JPEG data: premature end of data segment`); a câmera ignora 320×240/15 fps. Causa: o USB/IP do WSL (USB sobre a rede virtual) perde pacotes do fluxo isócrono da webcam. Conclusão: no WSL, só vídeo gravado; ao vivo, Linux nativo (câmera direta, sem USB/IP). Também testado com `networkingMode=mirrored` no `.wslconfig` (usbipd via 127.0.0.1): continua corrompido. Ponte Windows → WSL descartada por ora (componente novo).
- **Wayland (Fedora)**: o `opencv-contrib-python` traz o Qt só com o plugin `xcb`; numa sessão Wayland a janela não abre ("could not find the Qt platform plugin wayland"). A demo define `QT_QPA_PLATFORM=xcb` por padrão (`setdefault`, antes de importar o `cv2`), usando o XWayland.
