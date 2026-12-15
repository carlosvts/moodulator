---
description: "Task list for 006-tone-filter"
---

# Tasks: Filtro de timbre (006-tone-filter)

**Input**: `specs/006-tone-filter/` (plan.md, spec.md, research.md, data-model.md, contracts/api.md, quickstart.md)

**Tests**: pedidos pelos SCs (SC-001..SC-003, SC-005, SC-006 por teste); tarefas HRI obrigatórias pelo kit.

**Notas da implementação**: rampas do filtro avançam por bloco de 32 frames (mix/comp interpolados por amostra); `ToneFilter` usa `Vec` por canal alocado em `Engine::new` (sem `MAX_CH`); T012 compara dois engines (A sempre em 0, B vai a -1 e volta) em vez de um "engine sem filtro"; T014 usa como limite o maior passo do próprio tom seco (o filtro não pode criar degraus maiores); T019/T021 no `engine.rs`. Pendente: T034 (demo ao vivo no Fedora). T032: escuta ok (Carlos, 2026-12-15).

**Regras**: sem dependência nova; nada de alocar, travar ou fazer I/O no callback (FR-013); comportamentos existentes intactos (FR-012).

## Phase 1: Setup

- [X] T001 Criar `src/filter.rs` (vazio, com doc do módulo: SVF TPT, spec 006, D-43) e declarar `mod filter;` (privado, `pub(crate)`) em `src/lib.rs`; o módulo só processa amostras, sem sensores nem dados pessoais [HRI:PRIV-001]

## Phase 2: Foundational (filtro, limites, segurança)

- [X] T002 Em `src/filter.rs`, `struct Svf { ic1, ic2, a1, a2, a3, k }` com `set(fc, q, fs)` (`g = tan(π·fc/fs)`, `k = 1/q`, `a1 = 1/(1 + g(g + k))`, `a2 = g·a1`, `a3 = g·a2`; `fc` limitado a `[10, 0,45·fs]`), `process(x) -> (lp, hp)` pelas equações do research, `reset()` e `is_finite()` [HRI:FAIL-002]
- [X] T003 Em `src/filter.rs`, constantes `TONE_MIN = -1.0`, `TONE_MAX = 1.0`, `RESONANCE_MIN = FRAC_1_SQRT_2`, `RESONANCE_MAX = 4.0`, `COEF_BLOCK = 32`, `MAX_CH = 8`, `RAMP_SECONDS = 0.2`, `MIX_ZONE = 0.05`, `Q_ZONE = 0.25`, `LP_MIN_HZ = 200`, `HP_MAX_HZ = 2000`, `OPEN_LP_HZ = 20_000`, `OPEN_HP_HZ = 20` [HRI:SAFE-002]
- [X] T004 Em `src/filter.rs`, `fn peak_gain(q) -> f32` = `q / sqrt(1 − 1/(4q²))` para `q > 0,7072`, senão `1.0`; e `fn targets(tone, q, fs) -> (lp_fc, lp_q, hp_fc, hp_q, mix, comp)` exatamente como em `data-model.md` ("Derivados") [HRI:SAFE-001] [HRI:AUD-001] [HRI:AUD-005]
- [X] T005 Mover `Ramp` de `src/engine.rs` para `src/filter.rs` como `pub(crate)` (ou `pub(crate)` em `engine.rs` e reusar), sem mudar o comportamento da rampa de volume [HRI:TIM-002]
- [X] T006 Em `src/filter.rs`, `ToneFilter { lp: [Svf; MAX_CH], hp: [Svf; MAX_CH], channels, fs, tone: Ramp, resonance: Ramp, mix, comp, counter, resets }` com `new(fs, channels, tone, q)` (tudo pré-alocado), `set_targets(tone, q)` (limita de novo às faixas), `process_frame(&mut [f32])` (a cada `COEF_BLOCK` frames: avança/aplica rampas, recalcula coeficientes, checa `is_finite` e zera o SVF inválido incrementando `resets`; por amostra: `y = x·(1−mix) + HP(LP(x))·comp·mix`; atalho: `tone` atual e alvo == 0 → não toca a amostra), `reset_state()`, `current_tone()`; nenhuma alocação [HRI:SAFE-001] [HRI:SAFE-003] [HRI:FAIL-002] [HRI:AUD-002] [HRI:AUD-003]
- [X] T007 [P] Testes em `src/filter.rs`: SVF com `fc`, `q` fixos — tom em `fc` sai ≈ −3 dB com Q 0,707; estado finito com entrada ±1 por 10 s; `peak_gain(0.707) == 1`, `peak_gain(4) ≈ 4,03` [HRI:FAIL-002]

## Phase 3: US1 — abafado ou brilhante em tempo real (P1) 🎯 MVP

**Goal**: `set_tone(x)` muda o timbre suavemente; 0 = original.
**Independent test**: `cargo run --release --example tone_sweep` e ouvir; SC-001/SC-002 por teste.

- [X] T008 [US1] Em `src/engine.rs`: `Shared` ganha `tone_target: AtomicF32`, `resonance_target: AtomicF32`, `tone_now: AtomicF32`, `tone_limit` e `resonance_limit: LimitTracker`; `Shared::new` recebe `tone` e `resonance` iniciais; ajustar chamadas (incluindo os testes do engine) [HRI:SIG-001]
- [X] T009 [US1] Em `src/engine.rs`: `Engine` cria `ToneFilter` em `new`; em `process` lê os alvos uma vez por buffer (`set_targets`), aplica `process_frame` às amostras do WSOLA **antes** de `× fade × volume` e do clamp ±1,0; ao aplicar seek com o som mudo e no `rewind` chama `reset_state()`; `publish` grava `tone_now` (FR-008) [HRI:SIG-001] [HRI:AUD-002] [HRI:SAFE-001]
- [X] T010 [US1] Em `src/player.rs`: `set_tone(&self, tone: f32)` com `ignore_if_terminal` e `limited(&tone_limit, "tone", …, TONE_MIN, TONE_MAX)`; reexportar `TONE_MIN/MAX`, `RESONANCE_MIN/MAX` como `pub const` em `moodulator::player`; doc em português (FR-001, FR-007) [HRI:SAFE-002] [HRI:FAIL-001] [HRI:CTRL-001]
- [X] T011 [US1] Em `src/player.rs`: `PlayerOptions` ganha `tone: f32` (padrão `0.0`) e `resonance: f32` (padrão `RESONANCE_MIN`); `validate` rejeita não finitos ou fora da faixa com `MoodError::InvalidOption("tone must be in -1.0..=1.0, got …")` / `resonance …`; repassa a `Shared::new` (FR-011)
- [X] T012 [P] [US1] Teste em `src/engine.rs` (SC-001): mesmo áudio sintético (ruído determinístico + tons) com tone 0 vs. sem filtro (engine antigo = tone 0 desde o início) → diferença máxima ≤ 1e-6 [HRI:SIG-001]
- [X] T013 [P] [US1] Teste em `src/filter.rs` (SC-002): fs 44 100 e 48 000; tone −1: tom 5 kHz ≥ 24 dB abaixo do tone 0, tom 100 Hz a ≤ 3 dB; tone +1: tom 100 Hz ≥ 24 dB abaixo, tom 8 kHz a ≤ 3 dB (RMS depois de 200 ms de assentamento)
- [X] T014 [P] [US1] Teste em `src/filter.rs` (SC-004, AUD-002): tone alternando −1/+1 em pedidos a cada 33 ms por 30 s sobre um tom de 440 Hz → nenhuma diferença entre amostras consecutivas acima de 0,1 (mesmo limite dos testes de rampa existentes; ajustar se lá for outro) e todas as amostras finitas [HRI:AUD-002] [HRI:SAFE-003]
- [X] T015 [P] [US1] Teste em `src/player.rs`: `validate` com `tone` 1,5 / NaN e `resonance` 0,5 / 5 / inf → `InvalidOption`; padrões passam [HRI:SAFE-002]
- [X] T016 [US1] Criar `examples/tone_sweep.rs`: abre a música do argumento, toca, varre tone 0 → −1 → +1 → 0 em ~8 s (pedidos a 30 Hz), depois tone −0,5 com resonance 0,707 → 4 → 0,707, imprime `status()` a cada 0,5 s e o pior tempo de chamada (`timed()`, SC-005); `main` só chama a lib (FR-016) [HRI:TIM-001] [HRI:EVAL-001]

## Phase 4: US2 — ressonância com segurança (P2)

**Goal**: `set_resonance(q)` dá o "wah" sem passar do teto.
**Independent test**: parte de ressonância do `tone_sweep`; SC-003 por teste.

- [X] T017 [US2] Em `src/player.rs`: `set_resonance(&self, q: f32)` com `ignore_if_terminal` e `limited(&resonance_limit, "resonance", …, RESONANCE_MIN, RESONANCE_MAX)` [HRI:SAFE-002] [HRI:FAIL-001]
- [X] T018 [P] [US2] Teste em `src/filter.rs` (SC-003): tons de 20 Hz a 20 kHz (1/3 de oitava) × tone {−1, −0,5, −0,1, 0, 0,1, 0,5, 1} × Q {0,707, 1, 2, 4}, amplitude 1,0, fs 48 000 → pico de saída (após assentar) ≤ 1,0 × (1 + 1e-3) [HRI:SAFE-001] [HRI:AUD-001]
- [X] T019 [P] [US2] Teste em `src/engine.rs`: tone/resonance alvo fora da faixa gravado direto em `Shared` (sem passar pelo `Player`) → o engine limita (saída finita, pico ≤ teto de volume) [HRI:SAFE-002] [HRI:AUD-001]

## Phase 5: US3 — timbre no status (P2)

**Goal**: `Status` mostra tone pedido/atual, ressonância e clamps.
**Independent test**: pedir −0,8 e ler o status durante/depois da rampa.

- [X] T020 [US3] Em `src/player.rs`: `Status` ganha `tone_target`, `tone`, `resonance`, `tone_clamps`, `resonance_clamps`; `status()` lê dos atomics (FR-009) [HRI:CTRL-002]
- [X] T021 [P] [US3] Teste em `src/engine.rs`: tone alvo −0,8 → `tone_now` a caminho em ~100 ms e igual a −0,8 depois de 200 ms; `LimitTracker` de tone conta clamps e avisa uma vez (padrão dos testes de speed/volume) [HRI:CTRL-002] [HRI:TIM-002]

## Phase 6: Binding Python (US1–US3)

- [X] T022 [US1] Em `moodulator-py/src/lib.rs`: `Player.set_tone`, `Player.set_resonance`; `PlayerOptions(tone=…, resonance=…)` com padrões vindos do core; `Status` com os 5 campos novos no getter e no `__repr__` (FR-010, D-36)
- [X] T023 [P] [US1] Em `moodulator-py/moodulator.pyi`: assinaturas e docstrings novas; `moodulator-py/tests/test_api.py` passa a esperar os nomes novos
- [X] T024 [P] [US1] `moodulator-py/tests/test_tone.py`: `set_tone`/`set_resonance` com fixture `player`; extremos e NaN ficam na faixa e contam clamps; `PlayerOptions(tone=2.0)` → `InvalidOptionError`; status tem os campos e tipos certos [HRI:SAFE-002] [HRI:CTRL-002]
- [X] T025 [US1] Criar `moodulator-py/examples/tone_demo.py`: mesmo roteiro do `tone_sweep.rs`, com `timed()` [HRI:EVAL-001]

## Phase 7: US4 — mão na horizontal muda o timbre (P2)

**Goal**: eixo x → timbre na demo; `--no-tone` desliga.
**Independent test**: demo ao vivo/vídeo: mover só na horizontal muda só o timbre (SC-007).

- [X] T026 [US4] Em `demo/control.py`: extrair a lógica de suavização/limite/segurar/voltar do `HandSpeedController` para uma classe `SmoothedAxis(neutral, max_rate, hold_s, return_s)` com `update(t, v | None) -> float`; `HandSpeedController` passa a usá-la sem mudar o comportamento (os 21 testes do 005 continuam passando) [HRI:SAFE-003] [HRI:TIM-003]
- [X] T027 [US4] Em `demo/control.py`: `palm_x(landmarks, mirrored: bool)` (média de x dos landmarks 0, 5, 9, 17; `1 − x` se espelhado), `x_to_tone(x)` = `2·clip((x − 0,15)/0,70, 0, 1) − 1` (NaN → 0), `HandToneController` usando `SmoothedAxis(neutral=0,5, …)` sobre `x` [HRI:SIG-002] [HRI:SAFE-002] [HRI:AUD-005]
- [X] T028 [US4] Em `demo/hand_speed.py`: flag `--no-tone` (contrato); a cada quadro calcula x espelhado (câmera; vídeo sem espelhar, como o HUD), `player.set_tone(tone)` (ou 0 com `--no-tone`) no mesmo laço e dentro da medição `send`; `player.set_resonance(1.0)` ao abrir; sem mão → os dois controladores voltam juntos; `DeviceLost` também para `set_tone` [HRI:SIG-002] [HRI:AUD-004] [HRI:AUD-006] [HRI:FAIL-003] [HRI:TIM-003]
- [X] T029 [US4] Em `demo/hand_speed.py`: HUD mostra `tone` atual (barra horizontal −1..+1) ao lado da velocidade; `--timing` imprime também o resumo do tone [HRI:CTRL-002] [HRI:PRIV-002]
- [X] T030 [P] [US4] `demo/tests/test_control.py`: `x_to_tone` (0,15 → −1, 0,5 → 0, 0,85 → +1, monotônica, NaN → 0, fora → limitado); `palm_x` espelhado; tone com jitter ±0,02 a 30 Hz varia ≤ ±0,05; sem mão → segura 0,5 s e chega a 0 em 2 s; mão reaparece sem salto [HRI:SIG-002] [HRI:TIM-003] [HRI:FAIL-003] [HRI:SAFE-003]

## Phase 8: Verificação HRI

- [X] T031 Teste `#[ignore]` `filter_cpu` em `src/engine.rs`: 2 000 buffers de 512 frames estéreo com tone 0 vs. tone −0,7/Q 2, `--release`, mediana de 5 rodadas → aumento ≤ 10 % (SC-006); rodar `cargo test --release -- --ignored filter_cpu` e anotar o número no quickstart [HRI:AUD-003]
- [X] T032 Rodar `examples/tone_sweep.rs` e `tone_demo.py` no WSL: pior chamada ≤ 1 ms (SC-005), prefixos `MOODULATOR[WARN]` nos clamps; escuta do Carlos (SC-004, sem estalos) [HRI:TIM-001] [HRI:EVAL-001] [HRI:EVAL-002]
- [X] T033 Demo com vídeo sintético (`--video`, como no 005): `--timing` frame→comando p95 ≤ 100 ms com tone ligado; `--no-tone` mantém tone 0 (status) [HRI:AUD-004] [HRI:PRIV-002]
- [ ] T034 Demo ao vivo no Fedora (Carlos): SC-007 (10 movimentos horizontais, timbre muda sem mudar velocidade; mão parada sem tremor; sem mão volta tudo) [HRI:SIG-002] [HRI:AUD-005] [HRI:AUD-006] [HRI:EVAL-002] [HRI:EVAL-003]
- [X] T035 Conferir PRIV-001 (lib sem dados pessoais: nenhuma chamada nova lê sensor/arquivo além da música) e que a demo continua sem gravar nada (PRIV-002) [HRI:PRIV-001] [HRI:PRIV-002]
- [X] T036 Conferir CTRL-001: `set_tone(0)` volta ao original em ≤ 200 ms (status) e `stop` continua em ≤ fade de 10 ms com filtro ativo; pausa/retomada e seek com tone −1 sem estalo (escuta) [HRI:CTRL-001] [HRI:AUD-002] [HRI:FAIL-001]
- [X] T037 Fechar EVAL-003: tabela SC-001..SC-007 atendidos/pendentes no `quickstart.md` ("Resultado") [HRI:EVAL-003]

## Phase 9: Polish

- [X] T038 `cargo fmt --all --check`, `cargo clippy --all-targets` (e `-p moodulator-py`), `cargo test`, `maturin develop --release -m moodulator-py/Cargo.toml`, `pytest moodulator-py/tests demo/tests`; reportar resultados reais
- [X] T039 [P] Docs: `README.md` (feature "tone filter" e snippet Python/Rust), `demo/README.md` (eixo horizontal, `--no-tone`), `moodulator-py/README.md`, `docs/arquitetura.md` (`filter.rs` na cadeia), `docs/marcos.md` (linha pós-marco 6 / 006)
- [X] T040 Marcar tarefas `[X]` neste arquivo e registrar fricções do kit em `docs/feedback-speckit.md`, se houver

## Dependencies

- Setup → Foundational (T002–T007) → US1 (T008–T016) → US2 (T017–T019) e US3 (T020–T021) em paralelo → Binding (T022–T025) → US4 (T026–T030) → Verificação (T031–T037) → Polish.
- US4 só depende do binding (`set_tone` no Python); T026–T027 e T030 podem começar antes (lógica pura).

## Parallel examples

- Foundational: T007 junto com T005.
- US1: T012, T013, T014, T015 (arquivos/testes independentes) depois de T008–T011.
- Binding: T023 e T024 juntos depois de T022.
- US4: T030 junto com T028–T029.

## Implementation strategy

MVP = Phases 1–3 (filtro + `set_tone` em Rust + `tone_sweep`), com escuta do Carlos antes de seguir. Depois ressonância/status, binding, demo, verificação.
