---
description: "Task list for 005-hand-speed-demo"
---

# Tasks: Demo — altura da mão controla a velocidade (005-hand-speed-demo)

**Input**: `specs/005-hand-speed-demo/` (plan.md, spec.md, research.md, data-model.md, contracts/demo-cli.md, quickstart.md)

**Tests**: pedidos no plano (D-41: lógica pura testada com pytest); tarefas HRI obrigatórias pelo kit.

**Regra**: `src/` e `moodulator-py/` não mudam (FR-013). Tudo novo fica em `demo/`.

## Phase 1: Setup

- [X] T001 Criar `demo/` com `demo/requirements.txt` contendo só `mediapipe==1.4.*` (não listar `opencv-python`: o mediapipe traz `opencv-contrib-python`, e os dois conflitam no módulo `cv2`) (FR-014)
- [X] T002 [P] Acrescentar `demo/models/` e `demo/videos/` ao `.gitignore` (PRIV-001: vídeos com pessoas e o modelo baixado ficam fora do git) [HRI:PRIV-001]
- [X] T003 [P] Criar `demo/get_model.sh`: baixa `hand_landmarker.task` (float16, versão fixa, não `latest`) de `storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/<versão>/hand_landmarker.task` para `demo/models/`, confere SHA-256 fixado no script e falha com mensagem se não bater; não baixa de novo se já existe e o hash confere
- [X] T004 Instalar `demo/requirements.txt` no `.venv` da raiz e rodar `demo/get_model.sh` (download com OK do Carlos); fixar no script o SHA-256 obtido; conferir `python -c "import mediapipe, cv2, moodulator"`

## Phase 2: Foundational (lógica pura, limites e caminho de parada)

- [X] T005 Criar `demo/control.py` com `SPEED_MIN, SPEED_MAX = 0.5, 2.0` e `height_to_speed(h)` = `2 ** (2h − 1)` limitado a `[SPEED_MIN, SPEED_MAX]`; `h` fora de 0..1 é limitado antes; `NaN` → 1,0 [HRI:SAFE-001] [HRI:FAIL-002] [HRI:AUD-005]
- [X] T006 Em `demo/control.py`, `palm_height(landmarks)`: média de y dos landmarks 0, 5, 9, 17; `altura = 1 − y`; `h = clip((altura − 0,15) / 0,70, 0, 1)` [HRI:SIG-001]
- [X] T007 Em `demo/control.py`, `OneEuroFilter(min_cutoff=1.0, beta=0.5, d_cutoff=1.0)` com `__call__(t, x)` e `reset(x, t)`; `dt ≤ 0` devolve o último valor [HRI:TIM-002] [HRI:AUD-002]
- [X] T008 Em `demo/control.py`, `HandSpeedController` com `HOLD_S = 0.5`, `RETURN_S = 2.0`, `update(t, h | None) -> float`, propriedades `height` e `hand_visible`; transições do `data-model.md` (Seguindo → Segurando → Voltando → Neutro; mão volta → `reset` do filtro no `h` atual, sem salto); sem relógio interno (determinístico) [HRI:FAIL-001] [HRI:SAFE-002]
- [X] T009 Criar `demo/hand_speed.py` com o esqueleto: `argparse` conforme `contracts/demo-cli.md` (`--music` obrigatório; `--camera N` padrão 0 exclusivo com `--video`; `--loop-video`; `--timing`); abre a música com `PlayerOptions(max_volume=0.8, looping=True)`; checa modelo, câmera/vídeo e música antes de tocar e sai com código ≠ 0 e mensagem `[demo] ...` se algum falhar; laço com `try/finally` que sempre faz `player.stop()`, `cap.release()`, `landmarker.close()`, `cv2.destroyAllWindows()` [HRI:CTRL-001] [HRI:AUD-001] [HRI:AUD-006] [HRI:FAIL-003]
- [X] T010 Em `demo/hand_speed.py`, instrumentação `--timing`: `perf_counter` por quadro para `read`, `detect`, `send` e `total` (fim do `read` → fim do `set_speed`); guarda também a velocidade pedida por quadro; ao sair imprime p50/p95/máx de cada etapa, o total estimado até o som (+33 ms câmera estimado + ~68 ms core, D-27) e um resumo das velocidades (para SC-007); só números, nenhuma imagem [HRI:TIM-001] [HRI:PRIV-003] [HRI:EVAL-002]

## Phase 3: US1 — levantar a mão acelera a música (P1) 🎯 MVP

**Goal**: mão sobe → acelera até 2,0; desce → 0,5; meio → 1,0; sem tremor.
**Independent test**: ao vivo ou com vídeo, mover a mão e ouvir a velocidade acompanhar (quickstart, SC-001/SC-002).

- [X] T011 [P] [US1] `demo/tests/test_control.py`: `height_to_speed(0) == 0.5`, `(0.5) == 1.0`, `(1) == 2.0`, monotônica; `h = -1, 2, NaN` sempre em [0,5, 2,0] [HRI:SAFE-001]
- [X] T012 [P] [US1] `demo/tests/test_control.py`: `palm_height` com landmarks sintéticos (palma no topo → 1, embaixo → 0, meio → 0,5; mesma altura com palma "grande" e "pequena" → mesmo `h`) [HRI:SIG-001]
- [X] T013 [P] [US1] `demo/tests/test_control.py`: One Euro com `h = 0,5 + ruído ±0,02` a 30 Hz por 5 s → velocidade varia ≤ ±0,02 (SC-002); degrau 0,2 → 0,8 chega a 90 % em ≤ 300 ms; um salto 0 → 1 num quadro não leva a velocidade de 0,5 a 2,0 num quadro [HRI:TIM-002] [HRI:SAFE-002]
- [X] T014 [US1] Em `demo/hand_speed.py`: `HandLandmarker` em `RunningMode.VIDEO` com `num_hands=1` e confianças 0,5 (research); a cada quadro converte BGR→RGB, `detect_for_video(mp.Image(SRGB, rgb), int(t*1000))`, `palm_height` da primeira mão, `controller.update(t, h)`, `player.set_speed(speed)`; `t` = relógio monotônico (câmera) [HRI:SIG-001] [HRI:AUD-004]

## Phase 4: US2 — sem mão, a música volta ao normal (P1)

**Goal**: sem mão, segura 0,5 s e volta a 1,0 em 2 s; 1–2 quadros sem mão não mexem.
**Independent test**: acelerar com a mão e tirar a mão do quadro (SC-004).

- [X] T015 [P] [US2] `demo/tests/test_control.py`: depois de `h = 1`, `None` por 0,4 s → velocidade igual; em 0,5–1,0 s já caindo; em 2,5 s == 1,0 (SC-004); 2 quadros `None` no meio de leituras não mudam a velocidade > 0,02; mão volta durante "Voltando" → sem salto (> 0,05 num quadro) [HRI:FAIL-001]
- [X] T016 [US2] Em `demo/hand_speed.py`: `read()` falhou com câmera → aviso `[demo] camera stopped` (uma vez) e `controller.update(t, None)`; continua tentando ler; `status().state == DeviceLost` → para de chamar `set_speed`, mostra aviso [HRI:FAIL-003] [HRI:AUD-003]

## Phase 5: US3 — ver o que a demo percebe e poder parar (P2)

**Goal**: janela com câmera ativa, mão, confiança, altura e velocidade; espaço pausa; `q`/Esc/fechar/Ctrl+C sai.
**Independent test**: rodar a demo e conferir HUD e teclas (SC-005).

- [X] T017 [US3] Em `demo/hand_speed.py`, HUD com `cv2.putText`/`circle` sobre a imagem espelhada (só na exibição): "CAMERA ON" em destaque enquanto captura; marcador no centro da palma; confiança (`handedness[0][0].score`); `h`; velocidade pedida e efetiva (`status().speed`); estado da lib; "NO HAND" / "CAMERA STOPPED" / "DEVICE LOST" quando aplicável; nenhum rótulo sobre a pessoa [HRI:CTRL-002] [HRI:PRIV-002] [HRI:SAFE-003] [HRI:FAIL-003]
- [X] T018 [US3] Em `demo/hand_speed.py`, teclas via `cv2.waitKey(1)`: espaço → `pause()`/`play()`; `q`/Esc → sai; `getWindowProperty(..., WND_PROP_VISIBLE) < 1` → sai; `KeyboardInterrupt` → sai pelo `finally` [HRI:CTRL-001] [HRI:SIG-002] [HRI:TIM-003]

## Phase 6: US4 — rodar com arquivo de vídeo (P2)

**Goal**: `--video` no lugar da câmera, repetível.
**Independent test**: duas execuções do mesmo vídeo → mesmas velocidades ±0,02 (SC-007).

- [X] T019 [US4] Em `demo/hand_speed.py`, com `--video`: `t` = `CAP_PROP_POS_MSEC / 1000` (determinístico); fim do arquivo → sai limpo, ou recomeça com `--loop-video` (o tempo continua crescendo com um deslocamento, então o mesmo `HandLandmarker` e o controle seguem sem reiniciar). Implementado com `t = quadro / fps` em vez de `CAP_PROP_POS_MSEC` (research)
- [X] T020 [P] [US4] `demo/tests/test_control.py`: mesma sequência `(t, h | None)` em dois `HandSpeedController` novos → saídas idênticas (determinismo da lógica, base do SC-007) [HRI:EVAL-003]

## Phase 7: US5 — medir a latência mão → som (P3)

**Goal**: resumo por etapa e total estimado (fecha D-15).
**Independent test**: `--timing` ao vivo; p50 `total` ≤ 100 ms (SC-003).

- [ ] T021 [US5] Rodar `--timing` com vídeo no WSL (e ao vivo se a webcam estiver disponível) e registrar p50/p95/máx de `read`, `detect`, `send`, `total` e o total estimado até o som em `quickstart.md` "Resultado"; atualizar `docs/decisoes.md` D-15 só depois do OK do Carlos [HRI:TIM-001] [HRI:AUD-004]

## Phase 8: HRI Verification

- [X] T022 `pytest demo/tests` todo verde (cobre SAFE-001/002, FAIL-001, TIM-002, SIG-001, EVAL-003)
- [X] T023 Verificar PRIV-001/003: `grep` em `demo/` por `imwrite`, `VideoWriter`, `socket`, `requests`, `urllib` (fora do `get_model.sh`) → nada; rodar a demo e conferir que nenhum arquivo novo aparece fora de `demo/models/` [HRI:PRIV-001] [HRI:PRIV-003]
- [ ] T024 Verificar com vídeo: HUD mostra "CAMERA ON", marcador, confiança, `h` e velocidade; espaço/`q`/Esc/fechar janela/Ctrl+C respondem ≤ 0,5 s e a câmera é liberada (SC-005); câmera inexistente (`--camera 9`) e vídeo/modelo ausente → mensagem e saída ≠ 0 sem tocar [HRI:CTRL-001] [HRI:CTRL-002] [HRI:PRIV-002] [HRI:FAIL-003] [HRI:SAFE-003] [HRI:SIG-002] [HRI:TIM-003]
- [ ] T025 SC-007: duas execuções com o mesmo vídeo e `--timing` → resumo de velocidades igual ±0,02 [HRI:EVAL-003]
- [ ] T026 Manual (Carlos), ao vivo: mão sobe/desce 10× e a música acompanha (SC-001); mão parada sem tremor audível (SC-002); tirar a mão volta ao normal em ≤ 3 s (SC-004); volume não muda com a mão [HRI:AUD-001] [HRI:AUD-002] [HRI:AUD-005] [HRI:AUD-006] [HRI:FAIL-002] [HRI:EVAL-001]
- [ ] T027 Manual (Carlos): 10 min ao vivo sem travar, sem estalos, sem erro (SC-006) [HRI:EVAL-002] [HRI:AUD-003]

## Phase 9: Polish

- [X] T028 [P] `demo/README.md` (FR-016): instalar requirements e modelo; usbipd (`winget install usbipd`, `usbipd list`, `bind`, `attach --wsl`) e conferir `/dev/video0`; rodar com câmera ou vídeo; teclas; aviso de privacidade (avisar quem estiver no quadro; nada é gravado); onde gravar o vídeo de teste (`demo/videos/`); roteiro de validação do Carlos (quickstart) [HRI:EVAL-001] [HRI:PRIV-002]
- [X] T029 [P] Configurar a webcam no WSL com o Carlos via usbipd; se `/dev/video0` não aparecer (driver UVC), registrar em `research.md` e deixar o ao vivo para o dia de Linux nativo — **feito: usbipd instalado e webcam passada, mas quadros corrompidos (NAT e mirrored); ao vivo → Linux nativo (research)**
- [X] T030 `cargo test` na raiz e `pytest moodulator-py/tests` continuam verdes (lib intocada); `python -m py_compile demo/*.py`
- [X] T031 Atualizar `docs/arquitetura.md` (pasta `demo/`), `docs/marcos.md` (marco 5), `quickstart.md` "Resultado" e marcar este `tasks.md`

## Dependencies & Execution Order

- Setup (T001–T004) → Foundational (T005–T010) → US1 → US2 → US3/US4 (paralelas entre si) → US5 → HRI Verification → Polish.
- T014 depende de T005–T009; T016 depende de T014; T017–T019 dependem de T014; T021 depende de T010 e T019.
- Testes de `control.py` (T011–T013, T015, T020) só dependem de T005–T008.
- T026/T027 dependem da webcam (T029) ou ficam para o dia de Linux nativo.

## Parallel Opportunities

- T002 e T003 juntos; T011, T012, T013, T015, T020 (mesmo arquivo de teste, mas casos independentes: escrever em sequência, rodar juntos).
- T028 e T029 em paralelo com a Phase 8.

## Implementation Strategy

1. **MVP**: Setup + Foundational + US1 (mão → velocidade com vídeo) — já demonstra o marco.
2. US2 (mão perdida) logo depois: é o que torna a demo segura de usar ao vivo.
3. US3 e US4 (HUD/teclas e vídeo repetível), US5 (medição).
4. Validação: pytest + vídeo no WSL; ao vivo conforme a webcam (usbipd ou Linux nativo).
