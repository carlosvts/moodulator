# Implementation Plan: Demo — altura da mão controla a velocidade (005-hand-speed-demo)

**Branch**: `005-hand-speed-demo` | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/005-hand-speed-demo/spec.md`

## Summary

Uma demo em Python, em `demo/`, que lê quadros da webcam (ou de um vídeo), detecta uma mão com o MediaPipe `HandLandmarker` (modo VIDEO), calcula a altura do centro da palma, suaviza com um filtro One Euro e manda `set_speed(2 ** (2h − 1))` (0,5–2,0) ao `moodulator` a cada quadro. Sem mão, segura 0,5 s e volta a 1,0 em 2 s. Uma janela OpenCV mostra a câmera, "câmera ativa", a mão, a confiança e a velocidade; espaço pausa, `q` sai. A lógica de controle (`demo/control.py`) é pura e testada com pytest; `demo/hand_speed.py` só junta câmera, detecção, janela e lib. O core e o binding não mudam (FR-013).

## Technical Context

**Language/Version**: Python ≥ 3.10 (venv do marco 4: 3.14.4)

**Primary Dependencies**: `moodulator` (marco 4, via `maturin develop`); `mediapipe==1.4.*` (traz `opencv-contrib-python`, numpy). Só em `demo/requirements.txt`, fora da wheel da lib (FR-014). Modelo `hand_landmarker.task` baixado por `demo/get_model.sh` (SHA-256 conferido).

**Storage**: nenhum (imagens só em memória, FR-015); `demo/models/` e `demo/videos/` locais e no `.gitignore`.

**Testing**: `pytest demo/tests` (lógica pura, sem câmera/áudio); validação manual ao vivo e com vídeo pelo quickstart.

**Target Platform**: Linux x86_64 (WSL2 + WSLg com usbipd; Linux nativo)

**Project Type**: aplicação de demonstração (script Python) sobre a lib

**Performance Goals**: quadro → `set_speed` ≤ 100 ms típico (SC-003); ~30 quadros/s

**Constraints**: nada gravado/enviado (PRIV); velocidade sempre em [0,5, 2,0]; sair sempre libera câmera e áudio

**Scale/Scope**: ~250 linhas (`hand_speed.py` ~150, `control.py` ~100), ~10 testes, 1 script de download

## Constitution Check

- **I. Wellbeing & Safety** — pass: velocidade limitada na demo (0,5–2,0) e de novo no core; volume fixo com teto 0,8, a visão não mexe (SAFE-001, AUD-001).
- **II. Privacy & Consent** — pass: imagens só em memória, nada gravado/enviado; câmera só liga ao iniciar; indicador "câmera ativa" na janela; aviso a quem está perto antes da demo (PRIV-001..003).
- **III. Inferred State Uncertain** — pass: o único "estado" é a posição da mão com a confiança do detector; nada de emoção; confiança visível; sem mão → neutro.
- **IV. Explicit Signal Contracts** — pass: SIG-001 com faixa, limiar, suavização e comportamento sem sinal definidos (`contracts/demo-cli.md`, `data-model.md`).
- **V. Timing Is a Requirement** — pass: orçamento abaixo soma ≤ 85 ms ≤ 100 ms; medição embutida (`--timing`).
- **VI. Graceful, Legible Failure** — pass: sem mão / câmera parada → volta ao neutro e avisa; câmera não abre → mensagem e saída; `DeviceLost` mostrado.
- **VII. Transparency & Control** — pass: HUD com o que a demo percebe e faz; espaço/`q`/Esc/janela/Ctrl+C em ≤ 0,5 s.
- **VIII. Evaluate With People** — pass: validação do Carlos ao vivo e com vídeo (EVAL-001..003); colegas na primeira versão (D-39).

Re-check pós-design: sem mudanças.

## Project Structure

### Documentation (this feature)

```text
specs/005-hand-speed-demo/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/demo-cli.md
└── tasks.md            # /speckit-tasks
```

### Source Code (repository root)

```text
demo/                      # NOVO (D-40)
├── README.md              # como rodar: deps, modelo, usbipd, câmera/vídeo, teclas (FR-016)
├── requirements.txt       # mediapipe==1.4.*
├── get_model.sh           # baixa hand_landmarker.task (versão fixa) + confere SHA-256
├── control.py             # lógica pura: palm_height, height_to_speed, OneEuroFilter, HandSpeedController
├── hand_speed.py          # laço: câmera/vídeo → HandLandmarker → controller → moodulator; janela; teclas; --timing
├── tests/test_control.py  # pytest da lógica
├── models/                # (gitignored) hand_landmarker.task
└── videos/                # (gitignored) vídeos de teste do Carlos
.gitignore                 # + demo/models/, demo/videos/
```

**Structure Decision**: `demo/` na raiz (D-40), lógica separada e testada (Carlos, 2026-12-15). Nada em `src/` nem em `moodulator-py/` muda.

## Complexity Tracking

Sem violações.

## Design

### Laço principal (`hand_speed.py`)

```text
abrir música (Player.open_with, looping=True, max_volume=0.8) → abrir câmera/vídeo → criar HandLandmarker(VIDEO)
player.play()
loop:
  ok, frame = cap.read()                       # read
  (fim do vídeo → sai ou recomeça; câmera falhou → aviso + controller.update(t, None))
  t = monotônico (câmera) | CAP_PROP_POS_MSEC (vídeo)
  result = landmarker.detect_for_video(mp.Image(SRGB, rgb), int(t*1000))   # detect
  h = palm_height(result.hand_landmarks[0]) se houver mão, senão None
  speed = controller.update(t, h)              # send: filtro + mapeamento
  se status != DeviceLost: player.set_speed(speed)
  desenhar HUD (câmera ativa, mão, confiança, h, velocidade, estado da lib); imshow; waitKey(1)
  tecla espaço → pause/play; q/Esc/janela fechada → sai
finally: player.stop(); cap.release(); landmarker.close(); destroyAllWindows(); resumo --timing
```

### `control.py`

Ver `contracts/demo-cli.md`. One Euro com `min_cutoff=1,0`, `beta=0,5`, `d_cutoff=1,0` (ajustáveis por constante). `HandSpeedController.update(t, h)`: com `h` → filtra; sem `h` → segura 0,5 s, depois interpola linearmente para 0,5 em 2 s; ao voltar, `reset` do filtro no `h` atual.

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-001, SIG-002)*

| Stage | Input (type, units, rate) | Output (type, units, rate) | Component | Spec IDs |
|-------|---------------------------|----------------------------|-----------|----------|
| Capture | webcam 640×480 BGR, ~30 Hz (ou vídeo) | quadro + `t` (s) | `cv2.VideoCapture` | SIG-001 |
| Inference | quadro RGB | 21 landmarks normalizados + score de handedness, ~30 Hz | MediaPipe `HandLandmarker` (VIDEO) | SIG-001 |
| Feature | landmarks | `h` 0..1 (centro da palma, margem 0,15) ou `None` | `control.palm_height` | SIG-001 |
| Smoothing | `h`, `t` | `h` suavizado | `OneEuroFilter` / `HandSpeedController` | SIG-001, TIM-002 |
| Mapping | `h` suavizado | velocidade 0,5–2,0 | `height_to_speed` | SIG-001 |
| Output | velocidade | `player.set_speed` (core limita de novo e faz rampa ~200 ms) | moodulator | SIG-001 |
| Keys | teclas na janela | pause/play/sair | `hand_speed.py` | SIG-002 |

**Missing / out-of-range handling**: sem mão ou confiança < 0,5 → `None` → segurar 0,5 s → voltar a 1,0 em 2 s; câmera falhou → mesmo caminho + aviso; `h` sempre limitado a 0..1; velocidade limitada a [0,5, 2,0].

### Timing Budget *(TIM-001..003)*

| Stage | Budget | Measured how (metric, percentile) | Spec IDs |
|-------|--------|-----------------------------------|----------|
| Atraso interno da câmera (exposição + driver) | ~33 ms (estimado, 1 quadro) | não mensurável sem hardware; documentado | TIM-001 |
| `detect` (MediaPipe, CPU, 640×480) | ≤ 50 ms | `perf_counter` por quadro, p50/p95 | TIM-001 |
| `send` (filtro + mapeamento + `set_speed`) | ≤ 2 ms | idem | TIM-001 |
| **Quadro → comando (medido: fim do `read` → fim do `set_speed`)** | **≤ 52 ms p50** (+33 estimado = **≤ 85 ms ≤ 100 ms**) | `--timing` | TIM-001, SC-003 |
| Comando → som | ~68 ms (core, D-27) | inalterado | TIM-001 |
| Pause/sair | ≤ 1 quadro + fade 10 ms ≪ 0,5 s | cronômetro manual / log | TIM-003, SC-005 |

**Pacing/smoothing** *(TIM-002)*: One Euro (suave parado, pouco atraso em movimento) + rampa do core ~200 ms; volta ao neutro em 2 s lineares.

### Failure Handling *(FAIL-001..003)*

| Failure | Detection | Fallback behavior | Recovery | Surfaced to person how | Spec IDs |
|---------|-----------|-------------------|----------|------------------------|----------|
| Sem mão / confiança baixa | sem landmarks | segura 0,5 s, volta a 1,0 em 2 s | mão volta → segue sem salto | HUD "sem mão" | FAIL-001, FAIL-003 |
| Mão errada / objeto | — (indistinguível) | efeito limitado a 0,5–2,0, suave | reversível | HUD mostra o que está sendo seguido | FAIL-002 |
| Câmera não abre | `cap.isOpened()` falso | não toca música | — | mensagem `[demo]` + saída ≠ 0 | FAIL-003 |
| Câmera trava/some | `read()` falha | como sem mão | volta se `read` voltar | HUD "câmera parada" | FAIL-001, FAIL-003 |
| Dispositivo de áudio perdido | `status().state == DeviceLost` | para de mandar comandos | sair e rodar de novo | HUD + `MOODULATOR[ERR]` | FAIL-003, AUD-003 |
| Modelo ausente | arquivo não existe | não inicia | rodar `get_model.sh` | mensagem `[demo]` | FAIL-003 |

### Safety Enforcement *(SAFE-001..003)*

- **Where limits are enforced**: em duas camadas independentes da detecção: `height_to_speed` limita a [0,5, 2,0]; o core limita de novo a [0,25, 4,0] e aplica a rampa. Volume: `max_volume=0.8` na abertura; a demo não chama `set_volume`.
- **Limit values**: velocidade 0,5–2,0 (D-40); volume ≤ 0,8 do nível do arquivo.
- **How verified**: testes com `h` fora de 0..1, `NaN`, saltos 0→1 em um quadro: velocidade sempre na faixa e variação por quadro limitada pelo filtro. SAFE-003: o HUD só mostra posição e confiança, nenhum rótulo sobre a pessoa.

### Data Handling *(PRIV-001..003)*

- **Data flow**: quadro (memória) → landmarks (memória) → `h` → velocidade; nenhum quadro sai do processo; o MediaPipe roda local (modelo em disco, sem rede).
- **Storage & retention**: nada persistido; `--timing` guarda só números em memória e imprime no fim.
- **Consent & indicators**: câmera só abre ao iniciar a demo; "CAMERA ON" em destaque no HUD enquanto captura; aviso verbal a quem está por perto (README).

### Control & Transparency *(CTRL-001..002)*

- **Pause/stop path**: `waitKey(1)` a cada quadro → espaço = `pause()`/`play()`; `q`/Esc/janela fechada/Ctrl+C → `finally` com `stop()` + `release()`; pior caso ~1 quadro (≤ 50 ms) + fade 10 ms.
- **State exposure**: HUD com câmera ativa, marcador do centro da palma, confiança, `h`, velocidade pedida e efetiva (`status().speed`), estado da lib.

### Evaluation Plan *(EVAL-001..003)*

- **Protocol**: Carlos, ao vivo (webcam via usbipd ou Linux nativo) e com vídeo gravado; roteiro do quickstart; 10 min contínuos (SC-006).
- **Instruments**: observação + `--timing` + HUD; SC-007 com duas execuções do mesmo vídeo.
- **Instrumentation needed in the system**: `--timing` (só tempos e velocidades, sem imagem).

### Audio Pipeline *(hri-audio)*

- **Format & device**: inalterado (core).
- **Output latency**: ~68 ms com alto-falante (D-27), entra no total do Timing Budget.
- **Real-time constraints**: a demo roda no laço Python; nada toca o callback de áudio; `set_speed` só escreve atomics.
- **Level limiting** *(AUD-001)*: `max_volume=0.8` fixo; teto do core.
- **Smoothing** *(AUD-002)*: One Euro + rampa do core; sem mudança de volume pela visão.
- **Underrun handling** *(AUD-003)*: core; `DeviceLost` mostrado e comandos param.
- **Sync** *(AUD-004)*: andamento acompanha a mão com ≤ 85 ms até o comando + ~68 ms até o som (~150 ms).
- **Mapping** *(AUD-005)*: `velocidade = 2 ** (2h − 1)` (mão alta = mais rápido); expressa o gesto, não induz estado; validado pela percepção do Carlos.
- **Acoustic context** *(AUD-006)*: volume moderado; a música só reflete a mão (gesto intencional), nada sobre a pessoa.
