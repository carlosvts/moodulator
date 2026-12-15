# Quickstart: validar 005-hand-speed-demo

Pré-requisitos: ambiente do marco 4 (`.venv` com `moodulator` via `maturin develop`), áudio funcionando (no WSL: WSLg + `~/.asoundrc` com pulse).

```sh
sudo apt install libgles2                      # o MediaPipe precisa (WSL/Ubuntu)
. .venv/bin/activate
pip install -r demo/requirements.txt          # mediapipe (traz opencv-contrib)
bash demo/get_model.sh                        # baixa e confere demo/models/hand_landmarker.task

pytest demo/tests                             # lógica: mapeamento, One Euro, mão perdida, determinismo
```

## Webcam no WSL (uma vez por sessão do Windows)

No PowerShell do Windows (admin só no `bind`, uma vez):

```powershell
winget install usbipd
usbipd list                       # achar o BUSID da webcam
usbipd bind --busid <BUSID>
usbipd attach --wsl --busid <BUSID>
```

No WSL: `ls /dev/video*` deve mostrar `/dev/video0`. Se não aparecer, usar `--video` (research, "Webcam no WSL").

## Rodar

```sh
python demo/hand_speed.py --music musics/i-wish-you-love.mp3 --timing                     # câmera 0
python demo/hand_speed.py --music musics/i-wish-you-love.mp3 --video demo/videos/mao.mp4 --timing
```

Esperado (spec):

- Mão sobe → música acelera até 2,0; desce → até 0,5; meio → 1,0 (SC-001). Mão parada: velocidade varia ≤ ±0,02 (SC-002, ver no HUD).
- Tirar a mão: velocidade parada 0,5 s, volta a 1,0 em ≤ 3 s (SC-004).
- Espaço pausa/retoma; `q`/Esc/fechar janela sai em ≤ 0,5 s; a câmera é liberada (SC-005).
- `--timing`: `total` (quadro → comando) p50 ≤ 100 ms (SC-003); resumo com o total estimado até o som.
- Mesmo vídeo duas vezes → mesmas velocidades ±0,02 (SC-007; a demo imprime um resumo das velocidades com `--timing`).
- 10 min ao vivo sem travar nem estalar (SC-006).

## Resultado

### Automático / WSL (2026-12-15)

- `pytest demo/tests`: 21 passed (mapeamento, palma, tremor parado ≤ ±0,02, degrau 90 % ≤ 300 ms, sem salto por quadro, mão perdida segura 0,5 s e volta a 1,0 até 2,5 s, determinismo). `cargo test` 32/32 e `pytest moodulator-py/tests` 30/30 (lib intocada).
- Erros de início (câmera 9, vídeo/música/modelo inexistente, `--camera` + `--video`, `libgles2` ausente): mensagem `[demo]` e saída 2, sem tocar música.
- Vídeo sintético sem mão (640×480, 30 fps, 8 s), `--timing`, CPU do WSL:

  | etapa | p50 | p95 | máx |
  |---|---|---|---|
  | read | 0,9 ms | 1,6 ms | 37 ms |
  | detect (MediaPipe) | 14–16 ms | 18–21 ms | 35–55 ms |
  | send | 0,0 ms | 0,1 ms | 0,3 ms |
  | **quadro → comando** | **14–16 ms** | 18–21 ms | 35–55 ms |

  Com ~33 ms estimados da câmera: ~49 ms ≤ 100 ms (SC-003). Mão → som estimado: ~115–117 ms (+68 ms do core, D-27).
- Sem mão: velocidade 1,00 o tempo todo; `--loop-video` passou do fim (311 quadros de um vídeo de 240); Ctrl+C saiu em ~0,4 s, processo terminado; nenhum arquivo criado (PRIV).

### Ao vivo, Linux nativo (Carlos, Fedora, 2026-12-15)

- Webcam direta (sem usbipd): a demo funcionou ao vivo. A janela só abriu com `QT_QPA_PLATFORM=xcb` (sessão Wayland; o OpenCV do pip não traz o plugin `wayland`) → virou padrão da demo.
- Duas execuções com `--timing` (926 e 1211 quadros, ~30 e ~40 s; a primeira saiu com Ctrl+C, a segunda pela janela):

  | etapa | p50 | p95 | máx |
  |---|---|---|---|
  | read | 8–23 ms | 18–28 ms | 571–574 ms (abertura da câmera, 1º quadro) |
  | detect (MediaPipe) | 22–33 ms | 35–44 ms | 59–69 ms |
  | send | 0,1 ms | 0,1 ms | 0,3 ms |
  | **quadro → comando** | **22–33 ms** | 35–45 ms | 59–69 ms |

  Com ~33 ms estimados da câmera: **55–66 ms ≤ 100 ms (SC-003, TIM-001)**. Mão → som estimado: **123–134 ms** (+68 ms do core, D-27).
- Velocidades pedidas (a cada 1 s) cobriram a faixa toda: 0,50 com a mão embaixo, 2,00 em cima, valores intermediários no meio; sem mão, voltou a 1,00 (ex.: fim da 1ª execução `0.63 0.66 0.94 0.96 0.99 1.00 1.00`). SC-001 e SC-004 consistentes no registro.
- Escuta e uso (Carlos): música acompanha a mão, **sem tremor com a mão parada e sem estalos** (SC-001, SC-002, T026); espaço pausa/retoma, `q`/Esc saem na hora; HUD com CAMERA ON, marcador e velocidade (SC-005, T024).

### Pendente (Carlos)

- Vídeo real com a mão em `demo/videos/` → detecção, SC-001/SC-002/SC-004 no vídeo e SC-007 (duas execuções iguais).
- T025: SC-007 com um vídeo gravado (duas execuções iguais ±0,02).
- T027: 10 min contínuos ao vivo (SC-006).
- No WSL a webcam via usbipd chega corrompida (research): lá, só `--video`.
