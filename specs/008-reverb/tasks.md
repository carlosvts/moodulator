---
description: "Task list for 008-reverb"
---

# Tasks: Reverb (008-reverb)

**Input**: `specs/008-reverb/` (plan.md, spec.md, research.md, data-model.md, contracts/api.md, quickstart.md)

**Tests**: pedidos pelos SCs (SC-001..SC-003, SC-005..SC-007 por teste); tarefas HRI obrigatórias pelo kit.

**Regras**: sem dependência nova (D-45); nada de alocar, travar ou fazer I/O no callback (FR-013); comportamentos existentes intactos (FR-012).

## Phase 1: Setup

- [X] T001 Criar `src/reverb.rs` (doc do módulo: FDN 8 linhas/Householder, spec 008, D-45; só processa amostras, sem dados pessoais) e declarar `mod reverb;` em `src/lib.rs` [HRI:PRIV-001]

## Phase 2: Foundational (reverb e limites)

- [X] T002 Em `src/reverb.rs`, constantes `REVERB_MIN = 0.0`, `REVERB_MAX = 1.0`, `LINES = 8`, `DELAYS_48K` (8 comprimentos de ~25 a ~65 ms, sem divisor comum pequeno), `PREDELAY_SECONDS = 0.010`, `RT60_MIN = 0.3`, `RT60_MAX = 3.5`, `HF_RATIO = 0.5`, `DRY_DROP = 0.35`, `COEF_BLOCK = 32`, `RAMP_SECONDS = 0.2`, `SILENT = 1e-5`; `fn rt60(r) = RT60_MIN · (RT60_MAX/RT60_MIN)^r`; `fn line_gain(d, rt60, fs) = 10^(−3·d/(rt60·fs))`; `fn sanitize(r)` (clamp 0..1; não finito → None) [HRI:SAFE-001]
- [X] T003 Em `src/reverb.rs`, `Reverb { channels, lines: Vec<Vec<f32>>, pos, predelay, amount: Ramp (por bloco), gains[8], damp_coef[8], damp_state[8], dry/wet + passos por amostra, wet_norm, active, tail_peak, countdown, pub(crate) resets }` com `new(fs, channels, amount)` (aloca tudo), `set_target(r)`, `current()`, `reset()` (zera linhas, pré-atraso e estados de abafamento; mantém o valor), `is_active()` [HRI:SAFE-003] [HRI:TIM-002]
- [X] T004 Em `src/reverb.rs`, `update_block()`: tick da rampa; recalcula `gains`, `damp_coef` (passa-baixa de 1 polo com RT60 dos agudos = `HF_RATIO`·RT60), `wet_norm = k / sqrt(média 1/(1−g²))`; alvos de `dry = 1 − DRY_DROP·r` e `wet = r·wet_norm` com passo por amostra até o próximo bloco; checa linhas não finitas → `reset()` e `resets += 1`; desliga (`active = false`, zera linhas) quando atual = alvo = 0 e `tail_peak < SILENT` [HRI:FAIL-002] [HRI:AUD-003] [HRI:SAFE-002]
- [X] T005 Em `src/reverb.rs`, `process_frame(&mut [f32])`: se inativo e alvo 0, retorna sem tocar no frame (bit a bit); senão entrada mono = média dos canais → pré-atraso → FDN (lê 8 linhas, abafa, Householder `y_i − (2/N)·Σy`, escreve `entrada + g_i·…`); saída esquerda/direita com vetores de sinal diferentes (mono: só a primeira); `frame[c] = clamp(dry·x + wet·out_c, −1, 1)`; atualiza `tail_peak` [HRI:SIG-001] [HRI:AUD-001] [HRI:AUD-002] [HRI:SAFE-002]
- [X] T006 [P] Testes em `src/reverb.rs`: `rt60` (0 → 0,3; 1 → 3,5; monotônico); `line_gain < 1`; reverb 0 deixa frames intactos (bit a bit, inclusive depois de ir a 1 e voltar e a cauda sumir) (SC-001); alvo NaN ignorado e 5,0 limitado; estado não finito injetado → zerado e `resets == 1` [HRI:SAFE-001] [HRI:FAIL-002]

## Phase 3: US1 — pôr a música numa sala (P1) 🎯 MVP

**Goal**: `set_reverb(r)` dá ambiente; 0 = original; pausa congela, seek apaga, loop passa por cima, fim com cauda.
**Independent test**: `reverb_sweep`; SC-001, SC-002, SC-005 por teste.

- [X] T007 [US1] Em `src/engine.rs`: `Shared` ganha `reverb_target: AtomicF32` (0), `reverb_now: AtomicF32` (0), `reverb_limit: LimitTracker`; `Engine` cria `Reverb` em `new`; por buffer `reverb.set_target(reverb_target)`; por frame `reverb.process_frame(frame)` depois de `tone.process_frame` e antes do ganho; `reverb.reset()` junto de `tone.reset_state()` no seek aplicado e no `rewind`; `publish` grava `reverb_now` [HRI:SIG-001] [HRI:SAFE-001] [HRI:AUD-002]
- [X] T008 [US1] Em `src/engine.rs`, fim com dreno: quando `resampler.is_finished()` e `reverb.is_active()`, continuar gerando frames com entrada 0 (estado `Playing`, posição = duração) até o reverb desligar ou passar `1,5·RT60` (contador de frames); só então `Finished` ou `rewind()`; sem reverb ativo, como hoje [HRI:AUD-002] [HRI:SAFE-003]
- [X] T009 [US1] Em `src/player.rs`: `set_reverb(&self, amount: f32)` (`ignore_if_terminal`, `limited(&reverb_limit, "reverb", …, REVERB_MIN, REVERB_MAX)`), `PlayerOptions.reverb` (padrão 0,0) + `validate` (`InvalidOption("reverb must be in 0.0..=1.0, got …")`), `open_with` grava `reverb_target` e `reverb_now`; reexportar `REVERB_MIN/MAX`; doc em português (FR-001, FR-010) [HRI:SAFE-001] [HRI:FAIL-001] [HRI:CTRL-001]
- [X] T010 [P] [US1] Teste em `src/reverb.rs` (SC-002): impulso com r = 1,0 e r = 0,3 a 48 kHz → RT60 medido pela integral de Schroeder (queda de −5 a −35 dB extrapolada) entre 2 e 4 s (r = 1) e ≤ 1 s (r = 0,3); monotônico em r = 0,2/0,5/0,8/1,0
- [X] T011 [P] [US1] Teste em `src/reverb.rs` (SC-005, FR-006): ruído por 60 s com r = 1, depois silêncio → saída finita, sem crescer (RMS por segundo não sobe depois dos primeiros 5 s) e abaixo de −90 dBFS em até 10 s depois do fim do sinal [HRI:AUD-003]
- [X] T012 [P] [US1] Teste em `src/reverb.rs` (SC-004, AUD-002): r varrendo 0↔1 com pedidos a cada 33 ms por 30 s sobre 440 Hz → saída finita e maior passo entre amostras ≤ 2× o maior passo do mesmo sinal com r fixo em 1 [HRI:AUD-002] [HRI:SAFE-003]
- [X] T013 [P] [US1] Testes em `src/engine.rs`: (a) `reverb_zero_matches_original_path` — engines A (nunca reverb) e B (r 0 → 1 → 0, espera a cauda sumir) iguais amostra a amostra depois (SC-001); (b) pausa com r = 1 → retomada continua a cauda (energia logo depois de retomar > 0 com entrada silenciosa); (c) seek com r = 1 → trecho novo sem cauda (com entrada DC 0 depois do seek, saída ≈ 0) e sem saltos acima do fade; (d) loop com r = 1 → sem salto no recomeço [HRI:SIG-001] [HRI:AUD-002]
- [X] T014 [P] [US1] Teste em `src/engine.rs`: fim com r = 1 → estado `Playing` durante a cauda, depois `Finished` em ≤ 1,5·RT60 + 1 buffer, a cauda decai sem corte (últimas amostras < −60 dB do pico); `rewind_on_end` → `Paused` em 0 s depois da cauda; sem reverb → `Finished` como antes [HRI:AUD-002]
- [X] T015 [P] [US1] Teste em `src/player.rs`: `validate` com `reverb` 1,5 / −0,1 / NaN → `InvalidOption` [HRI:SAFE-001]
- [X] T016 [US1] Criar `examples/reverb_sweep.rs`: seco 3 s; 0 → 1 a 30 Hz; 1 → 0; r = 1 com pausa de 2 s e retomada; seek com r = 1; 100× `set_reverb(5.0)` e NaN; último trecho com `seek(duração − 3)` e r = 1 para ouvir a cauda do fim e o `Finished`; status 2×/s e pior chamada (SC-006); `main` só chama a lib (FR-016) [HRI:TIM-001] [HRI:EVAL-001]

## Phase 4: US2 — volume seguro com qualquer reverb (P1)

**Goal**: pico ≤ teto; nível sem salto.
**Independent test**: SC-003 por teste.

- [X] T017 [US2] Calibrar a constante `k` de `wet_norm` em `src/reverb.rs` (ruído rosa/branco, r = 1) para o RMS ficar entre +0 e +3 dB do seco, e documentar o valor no código (FR-005) [HRI:SAFE-002] [HRI:AUD-001]
- [X] T018 [P] [US2] Teste em `src/engine.rs` (SC-003): sinal no topo (onda quadrada/ruído com pico 1,0) por 10 s, volume = teto 0,8, r = 1 → pico ≤ 0,8; RMS(r = 1) − RMS(r = 0) ≤ +3 dB [HRI:SAFE-002] [HRI:AUD-001]
- [X] T019 [P] [US2] Teste em `src/engine.rs`: alvo absurdo direto em `Shared` (`reverb_target` 50 / NaN) → engine limita a 1 / ignora; saída finita e pico ≤ teto [HRI:SAFE-001] [HRI:SAFE-002]

## Phase 5: US3 — reverb no status e nas opções (P2)

- [X] T020 [US3] Em `src/player.rs`: `Status` ganha `reverb_target`, `reverb`, `reverb_clamps`; `status()` lê dos atomics (FR-010) [HRI:CTRL-002]
- [X] T021 [P] [US3] Teste em `src/engine.rs`: alvo 0,8 → `reverb_now` a caminho em ~100 ms, igual a 0,8 após 200 ms + 1 bloco [HRI:TIM-002] [HRI:CTRL-002]

## Phase 6: Binding Python (US1–US3)

- [X] T022 [US1] Em `moodulator-py/src/lib.rs`: `Player.set_reverb`, `PlayerOptions(reverb=…)` (padrão do core), `Status` com 3 campos novos e `__repr__` (FR-011)
- [X] T023 [P] [US1] `moodulator-py/moodulator.pyi` e `moodulator-py/tests/test_api.py`/`test_player.py` com os nomes e tipos novos
- [X] T024 [P] [US1] `moodulator-py/tests/test_reverb.py`: rampa e status; clamps; NaN; `PlayerOptions(reverb=1.5)` → `InvalidOptionError`; reverb inicial já no status antes de tocar; `TypeError` com string [HRI:SAFE-001] [HRI:CTRL-002]
- [X] T025 [US1] Criar `moodulator-py/examples/reverb_demo.py` (mesmo roteiro do `reverb_sweep.rs`) [HRI:EVAL-001]

## Phase 7: US4 — segunda mão muda o reverb (P2)

- [X] T026 [US4] Em `demo/control.py`: `HandRoles` (pura: `update(centers) -> (principal, segunda)` com índices ou None; associa pela distância à última posição de cada papel; nova mão vira principal se não houver; segunda só com principal; sem promoção; papel some quando sua mão não aparece); `height_to_reverb(h)` (clip 0..1, NaN → 0); `HandReverbController` com `SmoothedAxis(neutral=0)` [HRI:SIG-002] [HRI:SAFE-001] [HRI:AUD-005]
- [X] T027 [US4] Em `demo/hand_speed.py`: `num_hands=2`; `HandRoles` escolhe a principal (velocidade/timbre/tom, como hoje) e a segunda; `palm_height(segunda)` → `HandReverbController` → `player.set_reverb` (no laço, na medição `send`, no caminho sem quadros e respeitando `DeviceLost`); `--no-reverb`; `--timing` com resumo do reverb [HRI:SIG-002] [HRI:AUD-004] [HRI:AUD-006] [HRI:FAIL-003] [HRI:TIM-003]
- [X] T028 [US4] Em `demo/hand_speed.py`: HUD com círculo "1" (verde) na principal e "2" (azul) na segunda, barra de reverb à esquerda e linha `reverb 0.42 (now 0.40)` ou "reverb off" [HRI:CTRL-002] [HRI:PRIV-002]
- [X] T029 [P] [US4] `demo/tests/test_control.py`: `HandRoles` (uma mão → principal; segunda aparece → segunda; mãos cruzando em passos pequenos não trocam papéis; principal some e a segunda fica → não promove; mão nova com os dois papéis ocupados → ignorada); `height_to_reverb`; sem segunda mão o reverb volta a 0 em 2,5 s; jitter de ±0,02 na segunda mão parada fica a ±0,025 do valor (mesmo critério do timbre) [HRI:SIG-002] [HRI:TIM-003] [HRI:FAIL-003] [HRI:SAFE-003]

## Phase 8: Verificação HRI

- [X] T030 Teste `#[ignore]` `reverb_cpu` em `src/engine.rs` (`--release`): r = 1 → tempo / duração do áudio ≤ 10 %; e A/B intercalado do `filter_cpu` contra o commit do 007 (worktree temporário) para r = 0 ≤ +5 % (SC-007) [HRI:AUD-003]
- [X] T031 Rodar `reverb_sweep` e `reverb_demo.py` no WSL: pior chamada ≤ 1 ms (SC-006), avisos únicos, `Finished` depois da cauda; escuta do Carlos (SC-004: sem estalo/zíper, cauda natural, nível sem salto) [HRI:TIM-001] [HRI:EVAL-001] [HRI:EVAL-002] [HRI:AUD-001]
- [X] T032 Demo com vídeo sintético: `--timing` p95 ≤ 100 ms com `num_hands=2`; `--no-reverb` mantém 0 [HRI:AUD-004] [HRI:TIM-003] [HRI:PRIV-002]
- [ ] T033 Demo ao vivo no Fedora (Carlos): SC-008 (10 subidas/descidas da segunda mão mudam só o reverb; segunda mão parada sem tremor; tirar a segunda mão leva o reverb a 0 sem mexer no resto; mãos cruzando sem troca) [HRI:SIG-002] [HRI:AUD-005] [HRI:AUD-006] [HRI:EVAL-002] [HRI:EVAL-003]
- [X] T034 Conferir PRIV-001 (nenhuma leitura nova de sensor/arquivo na lib) e que a demo não grava nada com duas mãos (PRIV-002) [HRI:PRIV-001] [HRI:PRIV-002]
- [X] T035 Conferir CTRL-001: `set_reverb(0)` → cauda some naturalmente e o som volta ao original (status); `stop` com r = 1 corta tudo com o fade de parada, sem estalo [HRI:CTRL-001] [HRI:FAIL-001] [HRI:AUD-002]
- [X] T036 Fechar EVAL-003: tabela SC-001..SC-008 em `quickstart.md` ("Resultado") [HRI:EVAL-003]

## Phase 9: Polish

- [X] T037 `cargo fmt --all --check`, `cargo clippy --all-targets` (e `-p moodulator-py`), `cargo test`, `maturin develop --release`, `pytest moodulator-py/tests demo/tests`; reportar resultados reais
- [X] T038 [P] Docs: `README.md` (feature "reverb", snippet, exemplo, demo), `demo/README.md` (segunda mão, `--no-reverb`), `moodulator-py/README.md`, `docs/arquitetura.md` (`reverb.rs` na cadeia), `docs/marcos.md` (linha 008), `docs/escopo_mvp.md` (reverb feito)
- [X] T039 Marcar tarefas `[X]` e registrar fricções do kit em `docs/feedback-speckit.md`, se houver

## Dependencies

- Setup → Foundational (T002–T006) → US1 (T007–T016) → US2 (T017–T019) e US3 (T020–T021) → Binding (T022–T025) → US4 (T026–T029) → Verificação → Polish.
- T026 e T029 (lógica pura da demo) podem começar a qualquer momento.

## Parallel examples

- Foundational: T006 depois de T005.
- US1: T010–T015 depois de T007–T009.
- Binding: T023 e T024 juntos.

## Implementation strategy

MVP = Phases 1–3 (reverb + `set_reverb` + `reverb_sweep`), depois nível seguro/status, binding, demo, verificação.
