---
description: "Task list for 009-limiter-compressor"
---

# Tasks: Limitador e compressor (009-limiter-compressor)

**Input**: `specs/009-limiter-compressor/` (plan.md, spec.md, research.md, data-model.md, contracts/api.md, quickstart.md)

**Tests**: pedidos pelos SCs (SC-001..SC-005, SC-007, SC-008 por teste); tarefas HRI obrigatórias pelo kit.

**Regras**: sem dependência nova (D-45/D-46); nada de alocar, travar ou fazer I/O no callback (FR-013); comportamentos existentes intactos (FR-012); limitador sem API (teto fixo 0 dBFS).

## Phase 1: Setup

- [X] T001 Criar `src/limiter.rs` e `src/compressor.rs` (doc do módulo: spec 009, D-46; só processam amostras, sem dados pessoais) e declarar `mod limiter;` e `mod compressor;` em `src/lib.rs` [HRI:PRIV-001]

## Phase 2: Foundational (limitador sempre ligado, segurança)

- [X] T002 Em `src/limiter.rs`, constantes `CEILING = 1.0`, `LOOKAHEAD_SECONDS = 0.002`, `HOLD_SECONDS = 0.010`, `RELEASE_SECONDS = 0.150`; `Limiter { channels, delay (anel L·canais), need ring + deque monotônica (anéis L+1, sem alocação), rel, hold_left, avg_ring + avg_sum: f64, unity, block_min_gain, pub(crate) resets }` com `new(fs, channels)` (aloca tudo; `L = round(0,002·fs)`), `latency()`, `reset()` (zera atraso, anéis, `rel = 1`, `unity = true`) [HRI:SAFE-002] [HRI:TIM-002] [HRI:AUD-004]
- [X] T003 Em `src/limiter.rs`, `process_frame(&mut [f32])`: grava o frame no atraso; `need = min(1, CEILING/pico)` (pico = maior |x| entre canais; não finito → `reset()`, `resets += 1`, frame de saída 0); mínimo deslizante em `L+1`; `rel` desce na hora, sobe após hold de 10 ms com soltura exponencial de 150 ms; média móvel de `rel` em `L+1` (soma f64); com janela sem redução e `rel = 1`, ganho exatamente 1.0 (`unity`); escreve no frame o frame atrasado `L` × ganho (mesmo ganho em todos os canais, FR-003); atualiza `block_min_gain`; `take_block_min_gain()` devolve e reseta [HRI:SIG-003] [HRI:SAFE-002] [HRI:AUD-001] [HRI:AUD-002] [HRI:FAIL-002]
- [X] T004 [P] Testes em `src/limiter.rs`: (a) sinal ≤ 0,99 → saída = entrada atrasada `L` frames, bit a bit, inclusive depois de uma redução e da soltura terminar (SC-001); (b) ruído, tons, batidas secas (impulsos isolados) e quadrada com pico 4,0, 60 s → |saída| ≤ 1,0 sempre (SC-002); (c) seno 1 kHz e 100 Hz com amplitude 2,0 → THD ≤ 1 % depois de 100 ms e nível estável (variação de pico por janela ≤ 0,5 dB) (SC-003); (d) estéreo: redução igual nos dois canais; (e) NaN/inf injetado → saída finita e `resets == 1`; (f) `reset()` → atraso zerado [HRI:SAFE-002] [HRI:AUD-001] [HRI:FAIL-002] [HRI:SIG-003]
- [X] T005 Em `src/engine.rs`, cadeia nova por frame: `resampler → tone → reverb → (compressor, T010) → × volume → limiter.process_frame → × fade → guarda final (não finito → 0, clamp ±1)`; `Limiter` criado em `Engine::new`; `limiter.reset()` junto de `reverb.reset()` no seek aplicado e no `rewind`; `Shared` ganha `limiter_reduction_db: AtomicF32` publicado por buffer (`−20·log10(block_min_gain)`) [HRI:SAFE-002] [HRI:FAIL-003] [HRI:AUD-002]
- [X] T006 Em `src/engine.rs`, fim: depois do dreno do reverb, mais `limiter.latency()` frames com entrada 0 (`end_flush`) antes de `Finished`/`rewind()`; ajustar testes existentes que contam buffers até `Finished` só se a diferença for desse atraso (documentar no teste) [HRI:AUD-002]
- [X] T007 Em `src/reverb.rs`, remover o `clamp(-1, 1)` da soma seco+molhado (research R5); o teste `level_is_compensated_and_peak_capped` passa a checar só o nível (o pico fica com o engine) [HRI:SAFE-002]
- [X] T008 [P] Testes em `src/engine.rs`: (a) `limiter_identity_below_ceiling` — sinal a 0,5, volume 1 → saída = caminho anterior atrasado `L` (comparar com a entrada deslocada) (SC-001); (b) volume 4 + ressonância máxima + reverb 1 com sinal no topo → pico ≤ 1,0 e `limiter_reduction_db > 0` (SC-002); (c) pausa e retomada com volume 2 → sem salto acima do passo do fade (fade depois do limitador), e o som continua de onde parou; (d) seek → limitador zerado, sem salto [HRI:SAFE-002] [HRI:SAFE-003] [HRI:AUD-001] [HRI:AUD-002]

## Phase 3: US1 — aumentar o volume sem distorcer (P1) 🎯 MVP

**Goal**: volume > 1 sem chiado de recorte; pico ≤ 0 dBFS; status mostra a redução.
**Independent test**: `dynamics_sweep` com volume 2; SC-002 e SC-003 por teste.

- [X] T009 [US1] Em `src/player.rs`: `Status.limiter_reduction_db` lido do atomic; doc em português (limitador sempre ligado, 2 ms de atraso, `Finished` 2 ms mais tarde) [HRI:CTRL-002] [HRI:CTRL-001]

## Phase 4: US2 — som mais denso com um botão (P1)

**Goal**: `set_compression(c)` aproxima partes baixas e altas; 0 = original; nível sem salto.
**Independent test**: SC-004, SC-005 por teste; escuta.

- [X] T010 [US2] Em `src/compressor.rs`: `COMPRESSION_MIN = 0.0`, `COMPRESSION_MAX = 1.0`, `COEF_BLOCK = 32`, `RAMP_SECONDS = 0.2`, `ATTACK_SECONDS = 0.010`, `RELEASE_SECONDS = 0.150`, `KNEE_DB = 6.0`, `MAKEUP_K` (calibrado em T013); `fn curve(c) -> (T = −6 − 24c, R = 1 + 3c, M = K·(−T)(1 − 1/R))`; `fn sanitize(c)` (clamp 0..1; não finito → None); `Compressor { amount: Ramp, threshold/ratio/makeup, env, active, block_max_reduction_db, pub(crate) resets }` com `new(fs, channels, amount)`, `set_target`, `current`, `reset()` (env = 0) [HRI:SAFE-001] [HRI:TIM-002]
- [X] T011 [US2] Em `src/compressor.rs`, `process_frame`: inativo e alvo 0 → retorna sem tocar (bit a bit); senão envoltória de pico ligada (ataque 10 ms/soltura 150 ms), curva em dB com joelho de 6 dB, ganho = redução + compensação, mesmo ganho em todos os canais; por bloco: tick da rampa, recalcula curva, checa não finito → `reset()`, `resets += 1`; desliga quando atual = alvo = 0 [HRI:SIG-001] [HRI:FAIL-002] [HRI:AUD-003]
- [X] T012 [US2] Em `src/engine.rs`: `Shared` ganha `compression_target` (0), `compression_now` (0), `compression_reduction_db`, `compression_limit: LimitTracker`; `Compressor` criado em `new`, alvo por buffer, `process_frame` depois do reverb e antes do volume; `reset()` no seek/rewind; `publish` grava `compression_now` e a redução [HRI:SIG-001] [HRI:SAFE-001] [HRI:AUD-002]
- [X] T013 [US2] Calibrar `MAKEUP_K` em `src/compressor.rs` (ruído com dinâmica e, num teste `#[ignore]`, a música de `musics/` se existir) para RMS(c = 1) − RMS(c = 0) dentro de ±3 dB; documentar o valor no código (SC-005) [HRI:AUD-006] [HRI:SAFE-003]
- [X] T014 [US2] Em `src/player.rs`: `set_compression(&self, amount: f32)` (`ignore_if_terminal`, `limited(&compression_limit, "compression", …)`), `PlayerOptions.compression` (padrão 0,0) + `validate` (`InvalidOption("compression must be in 0.0..=1.0, got …")`), `open_with` grava alvo e efetivo; reexportar `COMPRESSION_MIN/MAX` (FR-004, FR-010) [HRI:SAFE-001] [HRI:FAIL-001] [HRI:CTRL-001]
- [X] T015 [P] [US2] Testes em `src/compressor.rs`: (a) c = 0 bit a bit, inclusive depois de 1 → 0 (SC-001/FR-005); (b) trechos alternados −30/−6 dBFS → diferença ≤ 12 dB em c = 1 e monotônica em c = 0,25/0,5/0,75/1 (SC-004); (c) estéreo ligado; (d) silêncio e ruído baixo (−60 dBFS) por 10 s com c = 1 → nível estável, sem "respirar"; (e) NaN injetado → `resets == 1`; (f) varredura 0↔1 a cada 33 ms por 30 s → maior passo ≤ 2× o do sinal com c fixo (SC-006) [HRI:SAFE-003] [HRI:AUD-002] [HRI:AUD-003] [HRI:FAIL-002]
- [X] T016 [P] [US2] Testes em `src/engine.rs`: (a) `compression_zero_matches_original_path` (A nunca, B 0 → 1 → 0) iguais depois; (b) alvo absurdo direto em `Shared` (50 / NaN) → limitado/ignorado; (c) compressão 1 + volume no teto → pico ≤ 1,0 [HRI:SAFE-001] [HRI:SAFE-002]
- [X] T017 [P] [US2] Teste em `src/player.rs`: `validate` com `compression` 1,5 / −0,1 / NaN → `InvalidOption` [HRI:SAFE-001]
- [X] T018 [US2] Criar `examples/dynamics_sweep.rs`: aviso para baixar o volume do sistema; volume 1 por 3 s; volume 2 por 6 s (limitador); compressão 0 → 1 a 30 Hz e 1 → 0; pausa/seek com compressão 1; 100× `set_compression(5.0)` e NaN; status 2×/s com reduções; pior chamada (SC-007); `main` só chama a lib (FR-015) [HRI:TIM-001] [HRI:EVAL-001] [HRI:AUD-006]

## Phase 5: US3 — compressão e proteção no status (P2)

- [X] T019 [US3] Em `src/player.rs`: `Status` ganha `compression_target`, `compression`, `compression_clamps`, `compression_reduction_db`; `status()` lê dos atomics (FR-010) [HRI:CTRL-002]
- [X] T020 [P] [US3] Teste em `src/engine.rs`: alvo 0,8 → `compression_now` a caminho em ~100 ms e 0,8 após 200 ms + 1 bloco; trecho baixo → reduções 0; trecho alto com volume 3 → `limiter_reduction_db > 0` [HRI:TIM-002] [HRI:CTRL-002]

## Phase 6: Binding Python (US1–US3)

- [X] T021 [US2] Em `moodulator-py/src/lib.rs`: `Player.set_compression`, `PlayerOptions(compression=…)`, `Status` com 5 campos novos e `__repr__` (FR-011)
- [X] T022 [P] [US2] `moodulator-py/moodulator.pyi` e `moodulator-py/tests/test_api.py`/`test_player.py` com os nomes e tipos novos
- [X] T023 [P] [US2] `moodulator-py/tests/test_compression.py`: rampa e status; clamps; NaN; `PlayerOptions(compression=1.5)` → `InvalidOptionError`; valor inicial no status antes de tocar; `TypeError` com string; reduções ≥ 0 [HRI:SAFE-001] [HRI:CTRL-002]
- [X] T024 [US2] Criar `moodulator-py/examples/dynamics_demo.py` (mesmo roteiro do `dynamics_sweep.rs`) [HRI:EVAL-001]

## Phase 7: US4 — tecla na demo (P3)

- [X] T025 [US4] Em `demo/hand_speed.py`: tecla `c` alterna a compressão 0 ↔ 0,7 (`player.set_compression`, respeitando `DeviceLost`); linha no HUD `compression 0.70 (now 0.70) GR 3.1 dB  limiter 0.0 dB`; ajuda da linha de teclas atualizada; nenhum gesto muda (FR-014) [HRI:SIG-002] [HRI:CTRL-001] [HRI:CTRL-002] [HRI:AUD-005] [HRI:TIM-003]
- [X] T026 [P] [US4] `demo/tests/test_control.py` (ou teste novo): função pura `toggle_compression(current) -> 0.7 | 0.0` se extraída para `demo/control.py` [HRI:SIG-002]

## Phase 8: Verificação HRI

- [X] T027 Teste `#[ignore]` `dynamics_cpu` em `src/engine.rs` (`--release`): compressão 1 + volume 3 → callback ≤ 10 % do tempo real; A/B intercalado do `filter_cpu` contra `e4d81ec` (worktree temporário) para compressão 0 sem picos ≤ +5 % (SC-008) [HRI:AUD-003]
- [X] T028 Rodar `dynamics_sweep` e `dynamics_demo.py` no WSL: pior chamada ≤ 1 ms (SC-007), avisos únicos, reduções no status; escuta do Carlos (SC-006: sem estalo, sem bombeamento, sem chiado de recorte com volume 2) [HRI:TIM-001] [HRI:EVAL-001] [HRI:EVAL-002] [HRI:AUD-001] [HRI:AUD-002] [HRI:AUD-006]
- [X] T029 Demo com vídeo sintético: `--timing` p95 inalterado (≤ 100 ms); HUD com a linha nova [HRI:AUD-004] [HRI:TIM-003] [HRI:PRIV-002]
- [ ] T030 Demo ao vivo no Fedora (Carlos): SC-009 (10 apertos da tecla alternam e o HUD mostra valor e redução, sem mexer nos gestos) [HRI:SIG-002] [HRI:AUD-005] [HRI:EVAL-002] [HRI:EVAL-003]
- [X] T031 Conferir PRIV-001 (limitador/compressor só olham o próprio áudio; nenhuma leitura nova) e PRIV-002 (demo inalterada) [HRI:PRIV-001] [HRI:PRIV-002]
- [X] T032 Conferir CTRL-001: `set_compression(0)` volta ao original (status); `stop` com volume 2 e compressão 1 corta com o fade, sem estalo; FAIL-003: guarda final com NaN injetado na saída do limitador (teste) [HRI:CTRL-001] [HRI:FAIL-001] [HRI:FAIL-003] [HRI:AUD-002]
- [X] T033 Fechar EVAL-003: tabela SC-001..SC-009 em `quickstart.md` ("Resultado") [HRI:EVAL-003]

## Phase 9: Polish

- [X] T034 `cargo fmt --all --check`, `cargo clippy --all-targets` (e `-p moodulator-py`), `cargo test`, `maturin develop --release`, `pytest moodulator-py/tests demo/tests`; reportar resultados reais
- [X] T035 [P] Docs: `README.md` (limitador sempre ligado + compressão, snippet, exemplo, tecla), `demo/README.md` (tecla `c`), `moodulator-py/README.md`, `docs/arquitetura.md` (`limiter.rs`, `compressor.rs`, cadeia nova), `docs/marcos.md` (linha 009), `docs/escopo_mvp.md` (limitador feito; próxima: máquina de estados)
- [X] T036 Marcar tarefas `[X]` e registrar fricções do kit em `docs/feedback-speckit.md`, se houver

## Dependencies

- Setup → Foundational (T002–T008: limitador + cadeia) → US1 (T009) → US2 (T010–T018) → US3 (T019–T020) → Binding (T021–T024) → US4 (T025–T026) → Verificação → Polish.
- T007 (clamp do reverb) depende de T005 (limitador na cadeia), para nunca ficar sem proteção.

## Parallel examples

- Foundational: T004 depois de T003; T008 depois de T005–T007.
- US2: T015–T017 depois de T010–T014.
- Binding: T022 e T023 juntos.

## Implementation strategy

MVP = Phases 1–3 (limitador sempre ligado na cadeia + status de redução), depois compressão, status, binding, tecla na demo, verificação.
