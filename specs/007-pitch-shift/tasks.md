---
description: "Task list for 007-pitch-shift"
---

# Tasks: Pitch shift (007-pitch-shift)

**Input**: `specs/007-pitch-shift/` (plan.md, spec.md, research.md, data-model.md, contracts/api.md, quickstart.md)

**Tests**: pedidos pelos SCs (SC-001..SC-004, SC-006, SC-007 por teste); tarefas HRI obrigatórias pelo kit.

**Regras**: sem dependência nova (D-44); nada de alocar, travar ou fazer I/O no callback (FR-013); comportamentos existentes intactos (FR-012).

## Phase 1: Setup

- [X] T001 Criar `src/resample.rs` (doc do módulo: sinc janelado/Kaiser, spec 007, D-44; só processa amostras, sem dados pessoais) e declarar `mod resample;` em `src/lib.rs` [HRI:PRIV-001]

## Phase 2: Foundational (reamostrador e limites)

- [X] T002 Em `src/resample.rs`, constantes `PITCH_MIN = 0.5`, `PITCH_MAX = 2.0`, `ZEROS = 16`, `TABLE_RES = 256`, `KAISER_BETA = 8.6`, `CUTOFF_SCALE = 0.97`, `H = 33` (meia-largura máxima, `ceil(16 / (0,97·0,5))`), `RAMP_SECONDS = 0.2`, `XFADE_SECONDS = 0.010`; `fn cutoff(pitch) = min(1, 1/pitch)·CUTOFF_SCALE`; `fn effective_target(pitch, speed)` = `clamp(pitch, speed/4, speed/0.25)` limitado a `[PITCH_MIN, PITCH_MAX]` (NaN/inf → 1,0) [HRI:SAFE-001] [HRI:FAIL-002]
- [X] T003 Em `src/resample.rs`, `SincTable`: Kaiser via `I0` (série), `ZEROS·TABLE_RES + 1` pontos de `sinc(x)·w(x/ZEROS)`, `fn value(x)` com interpolação linear e 0 fora de `|x| ≥ ZEROS`; alocado uma vez [HRI:AUD-003]
- [X] T004 Em `src/resample.rs`, `Resampler { channels, ring: Vec<f32> (por canal, len potência de 2 ≥ 4·H+64), mask, written: u64, read: f64, pitch: Ramp (por amostra, RAMP_SECONDS·fs passos), direct: bool, xfade: f32, xfade_step, source_done: bool, table }` com `new(fs, channels, pitch)`, `set_target(pitch)` (limita de novo), `current_pitch()`, `reset()` (zera ring/posições, mantém o tom), `is_finished()`; tudo alocado em `new` [HRI:SAFE-003] [HRI:TIM-002]
- [X] T005 Em `src/resample.rs`, `next_frame(&mut self, src: &mut impl FrameSource, out: &mut [f32])`: tick da rampa; avisa `src.set_pitch(tom)`; garante dados até `floor(read) + H + 1` puxando frames de `src` (depois de `src.is_finished()`, escreve zeros e marca `source_done`); calcula caminho direto (`ring[round(read)]`) e/ou sinc (`Σ h·x`, pesos normalizados pela soma, `fc = cutoff(tom)`, `|k − read| ≤ ZEROS/fc`) conforme o estado (Direto, Saindo, Reamostrando, Entrando — `data-model.md`); `read += tom`; `is_finished()` quando `source_done` e `read` passou do último dado real. Sem atraso: a leitura começa no primeiro frame real e o reamostrador puxa até `H` frames adiantados (mudança registrada no research) [HRI:SIG-001] [HRI:AUD-002] [HRI:TIM-001] [HRI:SAFE-002] [HRI:AUD-001]
- [X] T006 Trait `FrameSource` em `src/resample.rs` (`next_sample`, `set_pitch`, `is_finished`) implementado por `Wsola` em `src/stretch.rs`: campo `pitch: f32` (padrão 1,0), `set_pitch`, e em `next_hop` `ana_pos += HOP · clamp(current / pitch, 0,25, 4)` [HRI:SAFE-001] [HRI:SIG-001]
- [X] T007 [P] Testes em `src/resample.rs`: `effective_target` (0,25 com tom 2 → 1,0; 4 com tom 0,5 → 1,0; 1 com tom 2 → 2; NaN → 1); `SincTable.value(0) == 1`, `value(k) ≈ 0` nos inteiros; soma dos pesos normalizada → DC 0,5 entra e sai 0,5 com tom 0,5/1,3/2 [HRI:SAFE-002] [HRI:FAIL-002]

## Phase 3: US1 — tom sem mudar a velocidade (P1) 🎯 MVP

**Goal**: `set_pitch(r)` muda o tom; andamento igual; 1,0 = original.
**Independent test**: `pitch_sweep`; SC-001..SC-004 por teste.

- [X] T008 [US1] Em `src/engine.rs`: `Shared` ganha `pitch_target: AtomicF32` (1,0), `pitch_now: AtomicF32` (1,0), `pitch_limit` e `pitch_conflict: LimitTracker`; `Engine` cria `Resampler` em `new`; por buffer `resampler.set_target(effective_target(pitch_target, speed.get()))`; por frame `resampler.next_frame(&mut self.wsola, frame)` no lugar de `wsola.next_sample()`; fim = `resampler.is_finished()`; seek aplicado (som mudo) e `rewind` chamam `resampler.reset()`; `publish` grava `pitch_now` [HRI:SIG-001] [HRI:SAFE-001] [HRI:AUD-002]
- [X] T009 [US1] Em `src/player.rs`: `set_pitch(&self, ratio: f32)` (`ignore_if_terminal`, `limited(&pitch_limit, "pitch", …, PITCH_MIN, PITCH_MAX)`), `PlayerOptions.pitch` (padrão 1,0) + `validate` (`InvalidOption("pitch must be in 0.5..=2.0, got …")`), `shared.pitch_target.store` no `open_with`; reexportar `PITCH_MIN/MAX`; doc em português (FR-001, FR-010) [HRI:SAFE-001] [HRI:FAIL-001] [HRI:CTRL-001]
- [X] T010 [P] [US1] Teste em `src/resample.rs` (SC-001): fonte sintética (ruído + tons) com tom 1,0 → saída igual à entrada atrasada `H` frames (≤ 1e-6), mono e estéreo
- [X] T011 [P] [US1] Teste em `src/engine.rs` (SC-002): tom de 440 Hz, tom 2,0/0,5/1,5 × velocidade 0,5/1,0/2,0 → frequência medida (cruzamentos de zero em 1 s depois da rampa) a ±1 % de 880/220/660 Hz
- [X] T012 [P] [US1] Teste em `src/engine.rs` (SC-003): tom 2,0 e 0,5 com velocidade 1,0 → posição após 10 s a ±50 ms de 10 s [HRI:SIG-001]
- [X] T013 [P] [US1] Teste em `src/resample.rs` (SC-004): tom 2,0, fs 48 000, entrada = 1 kHz + 15 kHz → componente espelhada (48 000 − 30 000 = 18 kHz e vizinhas, DFT direta) ≤ −40 dB em relação ao 1 kHz→2 kHz de saída [HRI:AUD-003]
- [X] T014 [P] [US1] Teste em `src/resample.rs` (SC-005, AUD-002): tom varrendo 0,5↔2,0 em pedidos a cada 33 ms por 30 s sobre 440 Hz → todas as amostras finitas e maior passo entre amostras ≤ 2× o maior passo do mesmo tom a 880 Hz (pior caso natural) [HRI:AUD-002] [HRI:SAFE-003]
- [X] T015 [P] [US1] Testes em `src/engine.rs`: fim com tom 2,0 e 0,5 → `Finished` sem cortar o final (nº de amostras não nulas ≈ duração/velocidade ± 1 hop); `rewind_on_end` e loop como antes; seek com tom ≠ 1 sem saltos acima do fade [HRI:AUD-002]
- [X] T016 [P] [US1] Teste em `src/player.rs`: `validate` com `pitch` 3,0 / 0,1 / NaN → `InvalidOption` [HRI:SAFE-001]
- [X] T017 [US1] Criar `examples/pitch_sweep.rs`: tom 1 → 2 → 0,5 → 1 a 30 Hz; tom 1,5 com velocidade 0,5 → 2,0; velocidade 0,25 + tom 2,0 (conflito: mostra efetivo); 100× `set_pitch(9.0)`; status 2×/s e pior chamada (SC-006); `main` só chama a lib (FR-016) [HRI:TIM-001] [HRI:EVAL-001]

## Phase 4: US2 — velocidade e tom juntos, conflito (P1)

**Goal**: velocidade vence; tom efetivo limitado e informado.
**Independent test**: velocidade 0,25 + tom 2,0 no `pitch_sweep`.

- [X] T018 [US2] Em `src/player.rs`: `fn check_pitch_conflict(&self)` (lê `pitch_target` e `speed.get()`, compara com `effective_target`; `pitch_conflict.record(conflito)` e avisa uma vez: "pitch X not possible at speed Y; using Z (speed wins)"); chamado no fim de `set_pitch` e de `set_speed` (logo, de `set_bpm`) (FR-004) [HRI:FAIL-002] [HRI:CTRL-002]
- [X] T019 [P] [US2] Teste em `src/engine.rs`: velocidade 1 → 0,25 com tom 2,0 → `speed_now` chega a 0,25, `pitch_now` chega a 1,0 sem salto (passo por amostra ≤ rampa), e volta a 2,0 quando a velocidade volta a 1,0 [HRI:FAIL-002] [HRI:SAFE-003]
- [X] T020 [P] [US2] Teste em `src/engine.rs`: alvo absurdo direto em `Shared` (`pitch_target` 50 / NaN) → engine limita; saída finita; pico ≤ pico de entrada × volume [HRI:SAFE-001] [HRI:SAFE-002] [HRI:AUD-001]

## Phase 5: US3 — tom no status (P2)

- [X] T021 [US3] Em `src/player.rs`: `Status` ganha `pitch_target`, `pitch`, `pitch_clamps`; `status()` lê dos atomics (FR-009) [HRI:CTRL-002]
- [X] T022 [P] [US3] Teste em `src/engine.rs`: alvo 1,5 → `pitch_now` a caminho em ~100 ms, igual a 1,5 após 200 ms [HRI:TIM-002] [HRI:CTRL-002]

## Phase 6: Binding Python (US1–US3)

- [X] T023 [US1] Em `moodulator-py/src/lib.rs`: `Player.set_pitch`, `PlayerOptions(pitch=…)` (padrão do core), `Status` com 3 campos novos e `__repr__` (FR-011)
- [X] T024 [P] [US1] `moodulator-py/moodulator.pyi` e `moodulator-py/tests/test_api.py`/`test_player.py` com os nomes e tipos novos
- [X] T025 [P] [US1] `moodulator-py/tests/test_pitch.py`: rampa e status; clamps; NaN; `PlayerOptions(pitch=3.0)` → `InvalidOptionError`; conflito (velocidade 0,25 + tom 2,0 → `pitch < pitch_target`) [HRI:SAFE-001] [HRI:FAIL-002] [HRI:CTRL-002]
- [X] T026 [US1] Criar `moodulator-py/examples/pitch_demo.py` (mesmo roteiro do `pitch_sweep.rs`) [HRI:EVAL-001]

## Phase 7: US4 — pinça muda o tom (P2)

- [X] T027 [US4] Em `demo/control.py`: `pinch_openness(landmarks)` = `|p4 − p8| / |p0 − p9|` (0 se a palma tiver tamanho ~0); `openness_to_axis(o)` = `clip((o − 0,15)/0,90)`; `axis_to_pitch(v)` = `st = 24v − 12`, `|st| < 1 → 0`, `2 ** (st/12)`, NaN → 1,0; `HandPitchController` com `SmoothedAxis(neutral=0,5)` [HRI:SIG-002] [HRI:SAFE-001] [HRI:AUD-005]
- [X] T028 [US4] Em `demo/hand_speed.py`: `--no-pitch`; a cada quadro `pinch_openness` da mão → `HandPitchController` → `player.set_pitch` (no laço e na medição `send`; também no caminho sem quadros e sem mão); `DeviceLost` para também `set_pitch`; `--timing` com resumo do tom [HRI:SIG-002] [HRI:AUD-004] [HRI:AUD-006] [HRI:FAIL-003] [HRI:TIM-003]
- [X] T029 [US4] Em `demo/hand_speed.py`: HUD mostra `pitch x1.26 (+4 st)` (ou "pitch off") e o efetivo do status; linha das teclas inalterada [HRI:CTRL-002] [HRI:PRIV-002]
- [X] T030 [P] [US4] `demo/tests/test_control.py`: `pinch_openness` igual para mão "grande" e "pequena" com a mesma proporção; `axis_to_pitch` (0 → 0,5, 0,5 → 1, 1 → 2, zona morta, monotônico, NaN → 1); jitter na pinça parada não move o tom (fica 1,0 por causa da zona morta, ou varia ≤ 1 semitom); sem mão volta a 1,0 em 2,5 s [HRI:SIG-002] [HRI:TIM-003] [HRI:FAIL-003] [HRI:SAFE-003]

## Phase 8: Verificação HRI

- [X] T031 Teste `#[ignore]` `pitch_cpu` em `src/engine.rs` (`--release`): (a) tom 1,0 vs. caminho do 006 medido antes da mudança — registrar o número de referência do 006 (0,3755 s para 2 000 buffers estéreo de 512 a 48 kHz) e exigir ≤ +5 %; (b) tom 2,0: tempo / duração do áudio ≤ 10 % (SC-007) [HRI:AUD-003]
- [X] T032 (sweeps no WSL; escuta do Carlos ok, 2026-12-15) Rodar `pitch_sweep` e `pitch_demo.py` no WSL: pior chamada ≤ 1 ms (SC-006), avisos únicos de faixa e de conflito; escuta do Carlos (SC-005: oitavas certas, andamento igual, sem chiado/estalo) [HRI:TIM-001] [HRI:EVAL-001] [HRI:EVAL-002] [HRI:AUD-001]
- [X] T033 Demo com vídeo sintético: `--timing` p95 ≤ 100 ms com os três eixos; `--no-pitch` mantém 1,0 [HRI:AUD-004] [HRI:PRIV-002]
- [ ] T034 Demo ao vivo no Fedora (Carlos): SC-008 (10 aberturas/fechamentos de pinça mudam só o tom; pinça parada sem tremor; sem mão volta tudo); calibrar `0,15`/`1,05` se preciso e registrar [HRI:SIG-002] [HRI:AUD-005] [HRI:AUD-006] [HRI:EVAL-002] [HRI:EVAL-003]
- [X] T035 Conferir PRIV-001 (nenhuma leitura nova de sensor/arquivo na lib) e que a demo não grava nada (PRIV-002) [HRI:PRIV-001] [HRI:PRIV-002]
- [X] T036 Conferir CTRL-001: `set_pitch(1.0)` volta ao original em ≤ 200 ms + crossfade (status); `stop`/pausa com tom ≠ 1 sem estalo [HRI:CTRL-001] [HRI:FAIL-001] [HRI:AUD-002]
- [X] T037 Fechar EVAL-003: tabela SC-001..SC-008 em `quickstart.md` ("Resultado") [HRI:EVAL-003]

## Phase 9: Polish

- [X] T038 `cargo fmt --all --check`, `cargo clippy --all-targets` (e `-p moodulator-py`), `cargo test`, `maturin develop --release`, `pytest moodulator-py/tests demo/tests`; reportar resultados reais
- [X] T039 [P] Docs: `README.md` (feature "pitch shift", snippet), `demo/README.md` (pinça, `--no-pitch`), `moodulator-py/README.md`, `docs/arquitetura.md` (`resample.rs` na cadeia), `docs/marcos.md` (linha 007)
- [X] T040 Marcar tarefas `[X]` e registrar fricções do kit em `docs/feedback-speckit.md`, se houver

## Dependencies

- Setup → Foundational (T002–T007) → US1 (T008–T017) → US2 (T018–T020) e US3 (T021–T022) → Binding (T023–T026) → US4 (T027–T030) → Verificação → Polish.
- T027 e T030 (lógica pura da demo) podem começar a qualquer momento.

## Parallel examples

- Foundational: T007 com T006.
- US1: T010–T016 depois de T008–T009.
- Binding: T024 e T025 juntos.

## Implementation strategy

MVP = Phases 1–3 (reamostrador + `set_pitch` + `pitch_sweep`), depois conflito/status, binding, demo, verificação.
