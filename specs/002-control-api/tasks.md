# Tasks: API de controle do player

**Input**: [plan.md](plan.md), [spec.md](spec.md), [data-model.md](data-model.md), [contracts/rust-api.md](contracts/rust-api.md)

## Phase 1: Setup

- [x] T001 Criar `src/error.rs` (`MoodError`, `Display`, `Error`); `lib.rs`: `pub mod player; pub mod error;` e `decoder`/`stretch`/`engine` internos
- [x] T002 [HRI:FAIL-004] `decoder::load_music` → `Result<RawAudio, MoodError>` sem `expect`/`panic` em `src/decoder.rs`

## Phase 2: Foundational

- [x] T003 [HRI:SAFE-001] [HRI:SIG-001] `Speed` vira `pub(crate)` em `src/stretch.rs`; validação/limite/aviso feitos antes, em `Player::set_speed` via `engine::check` (o `Speed::set` mantém o clamp como segunda barreira)
- [x] T004 `Wsola`: `seek(frame)`, loop circular, `position_frames()` em `src/stretch.rs`
- [x] T005 [HRI:SAFE-002] [HRI:SIG-002] [HRI:SIG-003] [HRI:TIM-002] [HRI:AUD-001] [HRI:AUD-002] [HRI:AUD-003] `Shared` + `Engine::process` (estados, fades 10 ms, rampa de volume 200 ms, teto, clamp, telemetria) em `src/engine.rs`
- [x] T006 [HRI:SAFE-002] [HRI:FAIL-002] Limites + aviso único por entrada no limite + contadores (velocidade, volume, seek, comando após terminal) em `src/engine.rs`

## Phase 3: US1/US2 — tocar sem travar, pausar/retomar/parar (P1)

- [x] T007 [US1] [US2] [HRI:CTRL-001] [HRI:FAIL-003] `Player::open/open_with`, `play/pause/stop/wait`, `Drop`, thread de áudio dona do stream em `src/player.rs`
- [x] T008 [US1] [HRI:TIM-003] `set_speed` e exemplos migrados `play_file.rs`, `play_speed.rs`, `speed_sweep.rs` (loop 30 Hz no main, mede pior tempo de chamada)
- [x] T009 [US2] Testes do `Engine`: pause congela posição, resume continua, stop é terminal, fades sem salto em `src/engine.rs`

## Phase 4: US3/US4 — volume com teto, telemetria (P2)

- [x] T010 [US3] [US4] [HRI:CTRL-002] [HRI:TIM-001] `set_volume`, `status()` com latência/buffer medidos em `src/player.rs`
- [x] T011 [US3] Testes: volume nunca passa do teto; 100 pedidos acima → 1 aviso (latch) e contador = 100 em `src/engine.rs`

## Phase 5: US5/US6 — loop/seek, BPM (P3)

- [x] T012 [US5] [US6] `set_looping`, `seek`, `set_bpm` (`Err(BpmUnknown)`) em `src/player.rs`
- [x] T013 [US5] Testes: seek ±50 ms, seek fora da duração limita, loop dá a volta sem terminar em `src/engine.rs` / `src/stretch.rs`
- [x] T014 [P] [US2] [US3] [US4] [US5] Exemplo `examples/control_demo.rs`

## Phase 6: HRI Verification

- [x] T015 [HRI:TIM-001] [HRI:TIM-003] Rodar `speed_sweep`/`control_demo`, registrar latência medida e pior tempo de chamada em `quickstart.md` (fecha D-15) — latência medida; pior tempo de chamada do `speed_sweep` **não medido** (pendente)
- [ ] T016 [HRI:EVAL-001] [HRI:EVAL-002] [HRI:EVAL-003] Teste com 1–2 colegas — **manual**; adiado para o marco 4 (público real usa Python, D-27)
- [x] T017 [HRI:PRIV-001] [HRI:PRIV-002] [HRI:PRIV-003] [HRI:SAFE-003] [HRI:AUD-004] [HRI:AUD-005] [HRI:AUD-006] [HRI:FAIL-001] Confirmar n/a / comportamento padrão

## Phase 7: Polish

- [x] T018 `cargo fmt`, `cargo clippy --all-targets`, `cargo test`; atualizar `docs/arquitetura.md` e `docs/marcos.md`

## Dependencies

T001 → T002 → T003/T004 → T005/T006 → T007 → T008–T014 → T015–T018.
