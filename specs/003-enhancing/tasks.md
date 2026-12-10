# Tasks: Robustez do player (003-enhancing)

**Input**: [plan.md](plan.md), [spec.md](spec.md), [data-model.md](data-model.md), [contracts/rust-api.md](contracts/rust-api.md)

## Phase 1: Setup

- [ ] T001 Criar `src/log.rs` com as macros internas `warn!` → `MOODULATOR[WARN]: {msg}` e `error!` → `MOODULATOR[ERR]: {msg}` (via `eprintln!` + `format_args!`, sem emoji); declarar `#[macro_use] mod log;` como **primeiro** módulo em `src/lib.rs`

## Phase 2: Foundational

- [ ] T002 [HRI:FAIL-001] [HRI:CTRL-002] `PlaybackState::DeviceLost` (`to_u8` = 4, `from_u8`), incluído em `is_terminal()`; doc-comment "O dispositivo de áudio parou ou sumiu. Terminal." em `src/player.rs`
- [ ] T003 [HRI:SIG-001] `Shared`: campos `heartbeat: AtomicU64`, `device_lost: AtomicBool`, `rewind_on_end: bool` (novo parâmetro de `Shared::new`); ajustar chamadas em `src/engine.rs` (testes) e `src/player.rs`
- [ ] T004 [HRI:SAFE-001] [HRI:AUD-001] Confirmar que limites/teto/clamp do 002 seguem intactos (nenhuma mudança em `set_*` nem no ganho do `Engine`) em `src/engine.rs`

## Phase 3: US1 — dispositivo perdido (P1)

- [ ] T005 [US1] [HRI:SIG-001] [HRI:TIM-001] [HRI:FAIL-002] `Watchdog { last, last_change, started }` com `check(count, now) -> bool`: perdido se parado `> STALL_LIMIT` (500 ms) depois do 1º callback ou `> STARTUP_GRACE` (2 s) antes; constantes no topo de `src/engine.rs`
- [ ] T006 [US1] Testes do `Watchdog` com `Instant` simulado: contador andando nunca dispara; parado 499 ms não, 501 ms sim; antes do 1º callback só após 2 s, em `src/engine.rs`
- [ ] T007 [US1] [HRI:SIG-001] Callback de dados: `heartbeat.fetch_add(1, Relaxed)`; callback de erro: `DeviceNotAvailable`/`HostUnavailable` → `device_lost = true`; todo erro continua contado e passa a usar `error!`, em `src/player.rs`
- [ ] T008 [US1] [HRI:FAIL-001] [HRI:FAIL-003] [HRI:AUD-003] `audio_thread`: `Watchdog::check` a cada `POLL`; perdido (watchdog ou `device_lost`) → `drop(stream)` → `state = DeviceLost` → `error!` único com o motivo → `mark_done`, em `src/player.rs`
- [ ] T009 [US1] [HRI:CTRL-001] Correção D-34: `STOP_GRACE` expirado → depois do `drop(stream)`, estado `Stopped` se ainda não for terminal, em `src/player.rs`

## Phase 4: US2 — esperar com limite (P1)

- [ ] T010 [US2] [HRI:TIM-003] [HRI:CTRL-001] `pub fn wait_timeout(&self, timeout: Duration) -> bool` com `Condvar::wait_timeout_while(done, timeout, |d| !*d)`, devolve `*done`; doc: "true = terminou (Stopped/Finished/DeviceLost)", em `src/player.rs`
- [ ] T011 [US2] Teste: `wait_timeout` num `Shared` sem `done` retorna `false` em ~timeout; após `mark_done` retorna `true` na hora; `Duration::ZERO` só consulta, em `src/player.rs`

## Phase 5: US3 — `rewind_on_end` (P2)

- [ ] T012 [US3] [HRI:SAFE-002] `PlayerOptions::rewind_on_end: bool` (padrão `false`, doc "Ao chegar no fim sem loop: volta para Paused em 0 s em vez de Finished"), repassado ao `Shared`, em `src/player.rs`
- [ ] T013 [US3] [HRI:TIM-002] [HRI:AUD-002] `Engine::process`: em `wsola.is_finished()` com `rewind_on_end` → `wsola.seek(0)`, `fade = 0`, `requested.compare_exchange(Play, Pause)`, estado `Paused`; sem a opção → `Finished` (D-26), em `src/engine.rs`
- [ ] T014 [US3] Testes do `Engine`: com a opção, fim → `Paused`, posição 0, buffers seguintes só zeros até novo `play` (SAFE-002); `play` recomeça sem salto; sem a opção → `Finished`; loop ligado tem prioridade; `stop` concorrente não é sobrescrito, em `src/engine.rs`

## Phase 6: US4 — mensagens (P3)

- [ ] T015 [US4] [HRI:FAIL-003] Trocar os `eprintln!` da lib por `warn!`/`error!`: `src/player.rs` (comando após terminal, limite, inválido, erro de stream) e `src/decoder.rs` (EOF inesperado); `grep eprintln src/` só pode achar `src/log.rs`

## Phase 7: Exemplo

- [ ] T016 [US1] [US2] [US3] [US4] `examples/control_demo.rs`: imprimir `DeviceLost`; demonstrar `wait_timeout(1 s)` tocando (`false`) e após `stop` (`true`) com o tempo medido; segundo player com `rewind_on_end` pulando para 2 s antes do fim e mostrando `Paused` em 0 s

## Phase 8: HRI Verification

- [ ] T017 [HRI:TIM-001] [HRI:FAIL-001] [HRI:EVAL-001] [HRI:EVAL-002] [HRI:EVAL-003] **Manual (Carlos)**: desligar o fone Bluetooth no meio do `control_demo` 10×; anotar tempo de detecção (≤ 1 s, SC-001) e se o sistema só trocou a rota, em `specs/003-enhancing/quickstart.md`
- [ ] T018 [HRI:FAIL-002] **Manual (Carlos)**: 1 h com alto-falante, pausando/retomando: 0 `DeviceLost` (SC-002), em `specs/003-enhancing/quickstart.md`
- [ ] T019 [HRI:TIM-003] [HRI:CTRL-001] [HRI:CTRL-002] [HRI:SIG-002] Rodar `control_demo`: `wait_timeout` ±50 ms (SC-003), rewind ok (SC-004), 100% das linhas da lib com prefixo (SC-005); `speed_sweep` pior chamada ≤ 1 ms (SC-006); registrar em `specs/003-enhancing/quickstart.md`
- [ ] T020 [HRI:PRIV-001] [HRI:PRIV-002] [HRI:PRIV-003] [HRI:SAFE-003] [HRI:AUD-004] [HRI:AUD-005] [HRI:AUD-006] Confirmar n/a / inalterado (sem dados de pessoas, sem inferência, mensagens só no stderr local) em `specs/003-enhancing/quickstart.md`
- [ ] T021 [HRI:SAFE-001] [HRI:SAFE-002] [HRI:AUD-001] [HRI:AUD-002] [HRI:AUD-003] Testes do 002 (teto, rampas, fades) + T014 passando em `cargo test`

## Phase 9: Polish

- [ ] T022 `cargo fmt`, `cargo clippy --all-targets`, `cargo test`; atualizar `specs/002-control-api/contracts/rust-api.md` (link para o 003), `docs/arquitetura.md` (log.rs, watchdog) e `docs/marcos.md` (003 concluído antes do marco 4)

## Dependencies

T001 → T002/T003/T004 → US1 (T005–T009) e US2 (T010–T011) em paralelo → US3 (T012–T014) → US4 (T015) → T016 → T017–T021 → T022.

US1 e US2 tocam `src/player.rs` nos mesmos pontos (`audio_thread`/`wait`): fazer em sequência se for um agente só.

## Parallel Opportunities

- T005–T006 (`engine.rs`, Watchdog) [P] com T010–T011 (`player.rs`, wait_timeout).
- T017/T018 (manuais) podem rodar enquanto T022 é feito.

## Implementation Strategy

MVP = Phase 1–3 (US1: dispositivo perdido), que é o problema obrigatório da review. US2 em seguida (mesma motivação). US3 e US4 são incrementos pequenos e independentes.
