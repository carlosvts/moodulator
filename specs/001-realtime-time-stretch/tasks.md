# Tasks: Velocidade em tempo real sem mudar o tom

**Input**: [plan.md](plan.md), [spec.md](spec.md), [data-model.md](data-model.md), [contracts/rust-api.md](contracts/rust-api.md)

## Phase 1: Setup

- [x] T001 Criar `src/stretch.rs` e declarar `pub mod stretch;` em `src/lib.rs`

## Phase 2: Foundational

- [x] T002 [HRI:SAFE-001] [HRI:SIG-001] Implementar `Speed` (new/set/get, MIN/MAX, clamp, ignora inválidos) em `src/stretch.rs`
- [x] T003 [HRI:SAFE-001] [HRI:SIG-001] Testes de `Speed`: extremos, NaN, ±inf, 0, negativos em `src/stretch.rs`
- [x] T004 [HRI:TIM-002] [HRI:AUD-002] Implementar estado de rampa (~200 ms, linear por hop) no `Wsola` em `src/stretch.rs`

## Phase 3: User Story 1 — velocidade fixa sem mudar o tom (P1)

- [x] T005 [US1] Implementar `Wsola::new` (buffers pré-alocados, janela Hann) e `Wsola::next_sample`/`next_hop` (busca por correlação + overlap-add) em `src/stretch.rs`
- [x] T006 [US1] [HRI:AUD-001] Clamp final de amplitude em [−1, 1] na saída do `Wsola` em `src/stretch.rs`
- [x] T007 [US1] [HRI:AUD-003] Fim de arquivo: drenar overlap, depois zeros e `finished = true` em `src/stretch.rs`
- [x] T008 [US1] Testes: 1,0× reconstrói a entrada (FR-003); duração ±2% em 0,25/0,5/1,5/2/4× (SC-001); tom de senoide ±1% (SC-002); pico ≤ +1 dB (AUD-001) em `src/stretch.rs`
- [x] T009 [US1] `play_with_speed` / `play_file_with_speed` em `src/player.rs`; `play()` delega com `Speed::new(1.0)`
- [x] T010 [P] [US1] Exemplo `examples/play_speed.rs <arquivo> [velocidade]`

## Phase 4: User Story 2 — mudar a velocidade durante a reprodução (P2)

- [x] T011 [US2] [HRI:TIM-001] Callback lê o alvo 1×/hop (Relaxed); conferir que nada aloca/bloqueia no callback em `src/player.rs` e `src/stretch.rs`
- [x] T012 [US2] [HRI:TIM-002] Teste: após `set`, velocidade efetiva chega ao alvo em ~200 ms e nunca salta; mudança no meio da rampa parte do valor atual em `src/stretch.rs`
- [x] T013 [P] [US2] Exemplo `examples/speed_sweep.rs`: alterna 1,0→1,5→0,75→1,0 a cada 2 s, depois 30 s de mudanças a 30 Hz
- [x] T014 [US2] [HRI:FAIL-001] [HRI:FAIL-002] [HRI:FAIL-003] Conferir: sem `set` mantém velocidade; erro de stream continua indo para stderr em `src/player.rs`

## Phase 5: HRI Verification

- [ ] T015 [HRI:TIM-001] Medir/estimar latência no `speed_sweep` (tamanho do buffer do cpal + hop) e registrar em `quickstart.md`
- [x] T016 [HRI:EVAL-001] [HRI:EVAL-002] [HRI:EVAL-003] [HRI:CTRL-001] [HRI:CTRL-002] Teste de escuta (Carlos) seguindo `quickstart.md` — **manual**
- [x] T017 [HRI:PRIV-001] [HRI:PRIV-002] [HRI:PRIV-003] [HRI:SAFE-002] [HRI:AUD-004] [HRI:AUD-005] [HRI:AUD-006] Confirmar que continuam n/a (nenhum dado de pessoa, nenhum mapeamento de estado)

## Phase 6: Polish

- [x] T018 `cargo fmt`, `cargo clippy`, `cargo test`; atualizar `docs/marcos.md` e `docs/arquitetura.md`

## Dependencies

T001 → T002/T004 → T005 → T006–T009 → T010–T014 → T015–T018. T010 e T013 são independentes entre si.
