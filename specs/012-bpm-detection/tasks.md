---
description: "Task list for 012-bpm-detection"
---

# Tasks: Detecção automática de BPM (012-bpm-detection)

**Input**: `specs/012-bpm-detection/` (plan.md, spec.md, research.md, data-model.md, contracts/api.md, quickstart.md)

**Tests**: pedidos pelos SCs (SC-001, SC-002, SC-005–SC-008 por teste; SC-003/SC-004 pelo exemplo); tarefas HRI obrigatórias pelo kit.

**Regras**:
- Única dependência nova: `rustfft` (D-52).
- `src/tempo.rs` é interno (sem `pub mod`).
- O callback de áudio e o `engine.rs` não mudam (AUD-003).
- A estimativa nunca causa erro de abertura (FR-010).

## Phase 1: Setup

- [X] T001 Adicionar `rustfft = "6"` em `[dependencies]` do `Cargo.toml` da raiz, criar `src/tempo.rs` e declarar `mod tempo;` em `src/lib.rs`.
  - Doc do módulo: spec 012, D-52. Só lê amostras já em memória, sem I/O nem dados pessoais.
  - Tags: [HRI:PRIV-001] [HRI:PRIV-003]

## Phase 2: Foundational (estimativa pura, sem player)

- [X] T002 Em `src/tempo.rs`, criar as constantes, o tipo e a função de entrada.
  - Constantes: `MIN_BPM = 60.0`, `MAX_BPM = 200.0`, `PRIOR_CENTER = 120.0`, `PRIOR_SIGMA = 1.0` (oitavas), `CONFIDENCE_THRESHOLD = 0.30`, `MIN_SOUND_S = 10.0`, `WINDOW = 2048`, `HOP = 512`, `SEARCH_MIN_BPM = 30.0`, `SEARCH_MAX_BPM = 400.0`.
  - Tipo: `pub(crate) struct TempoEstimate { pub bpm: Option<f32>, pub confidence: f32 }`.
  - Função: `pub(crate) fn estimate(samples: &[f32], sample_rate: u32, channels: usize) -> TempoEstimate`.
  - Tags: [HRI:SIG-001]
- [X] T003 Em `src/tempo.rs`, implementar `estimate` conforme research R1–R3.
  1. Mono por média dos canais (lido por índice, sem copiar a música inteira).
  2. Hann + FFT de `WINDOW` com passo `HOP` (`rustfft::FftPlanner`, buffers alocados uma vez).
  3. Magnitude `ln(1 + 1000·|X|)`.
  4. Fluxo = soma das diferenças positivas nos bins de 30 Hz a 8 kHz.
  5. Contagem de quadros com som (RMS > −60 dBFS). Menos de `MIN_SOUND_S` com som → `bpm: None`.
  6. Subtrair a média móvel (~0,5 s) e zerar negativos.
  7. Autocorrelação direta nos atrasos de `SEARCH_MIN_BPM`..`SEARCH_MAX_BPM`.
  8. Nota = acf × `exp(-0.5·(log2(bpm/120)/σ)²)`; máximo só entre 60 e 200.
  9. Interpolação parabólica no pico.
  10. Confiança = `acf(lag*)/acf(0)`, limitada a 0..1. `acf(0) = 0` → confiança 0.
  11. Confiança < limiar, BPM fora de 60–200 ou qualquer valor não finito → `bpm: None`, com a confiança obtida (finita; senão 0).
  - Tags: [HRI:SIG-001] [HRI:FAIL-001] [HRI:SAFE-002]
- [X] T004 [P] Testes em `src/tempo.rs` com geradores determinísticos (LCG próprio, sem `rand`):
  - (a) cliques (rajada de ruído de 10 ms com decaimento) de 60 a 200 BPM, passo 10, por 30 s, a 44,1 kHz estéreo e 48 kHz mono → `bpm` a ±2 % do real (SC-001). Entre 80 e 160, sem metade/dobro.
  - (b) os mesmos cliques sobre um acorde contínuo (3 senos) → mesmo critério.
  - (c) silêncio, ruído branco, seno de 440 Hz e ruído com envelope lento (0,2 Hz), 30 s cada → `None` (SC-002).
  - (d) 5 s de cliques → `None`.
  - (e) 15 s a 100 BPM + 15 s a 140 BPM → `None` ou a ±4 % de 100 ou 140 (nunca outro valor).
  - (f) 10 chamadas com o mesmo sinal → resultado idêntico, bit a bit (SC-007).
  - (g) entrada com NaN/inf → `None`, confiança finita.
  - (h) taxa de 22 050 Hz → funciona.
  - Tags: [HRI:FAIL-001] [HRI:SAFE-002]
- [X] T005 [P] Teste `#[ignore]` `tempo_perf_4min` em `src/tempo.rs`: 4 min de cliques a 120 BPM, estéreo a 44,1 kHz. Mede `estimate` com `Instant`, imprime o tempo e falha acima de 0,5 s (rodar com `--release -- --ignored`).
  - Tags: [HRI:TIM-001]

**Checkpoint**: `cargo test tempo` verde; a estimativa existe e é testada sem dispositivo.

## Phase 3: US1 — mudar o BPM sem saber o original (P1) 🎯 MVP

**Goal**: abrir sem `bpm` → `Detected` + `set_bpm` funciona.
**Independent test**: testes de `resolve_bpm` + `test_bpm.py` (cliques → Detected).

- [X] T006 [US1] Em `src/player.rs`, criar `pub enum BpmSource { Given, Detected, Unknown }`, com `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` e doc em português conforme `contracts/api.md`.
  - Em `Status`: `pub bpm_source: BpmSource` e `pub bpm_confidence: Option<f32>`.
  - Atualizar a doc de `Status.bpm`: "informado ou detectado".
  - Tags: [HRI:CTRL-002]
- [X] T007 [US1] Em `src/player.rs`, criar a função pura `fn resolve_bpm(given: Option<f32>, estimate: impl FnOnce() -> tempo::TempoEstimate) -> (Option<f32>, BpmSource, Option<f32>)`:
  - `given` → `(Some(g), Given, None)`, sem chamar `estimate`;
  - senão `Detected`/`Unknown` com `Some(confidence)`.
  - Em `open_with`, chamar com `|| tempo::estimate(&audio.samples, rate, channels)` logo depois de `load_music` e antes do stream.
  - Guardar `bpm_source` e `bpm_confidence` em `Shared` ao lado de `bpm`, e preencher o `Status`. `set_bpm` continua usando `shared.bpm`.
  - Tags: [HRI:SIG-001] [HRI:SIG-002] [HRI:TIM-002] [HRI:PRIV-003] [HRI:FAIL-002]
- [X] T008 [P] [US1] Testes em `src/player.rs`:
  - `resolve_bpm` com estimativa `Some(128.0)`/0,8 → `(Some(128), Detected, Some(0.8))`;
  - o `Status` traz `bpm = original × velocidade` com `Detected`.
  - Usar o padrão dos testes existentes, sem dispositivo.
  - Tags: [HRI:SIG-001]

## Phase 4: US2 — nunca inventar um BPM (P1)

**Goal**: sem confiança → `Unknown`, um aviso, erro claro.
**Independent test**: teste do aviso e da mensagem; `test_bpm.py` com silêncio.

- [X] T009 [US2] Em `src/player.rs` (`open_with`), com `Unknown` emitir uma vez: `warn!("BPM not detected (confidence {c:.2} < {CONFIDENCE_THRESHOLD:.2}); pass `bpm` in PlayerOptions to use set_bpm")`.
  - Em `src/error.rs`, novo Display de `BpmUnknown`: "original BPM unknown (not given and not detected with confidence): pass `bpm` in PlayerOptions to use set_bpm".
  - Atualizar a doc do enum de erro.
  - Tags: [HRI:FAIL-003] [HRI:FAIL-001]
- [X] T010 [P] [US2] Testes:
  - `resolve_bpm` com estimativa `None`/0,1 → `(None, Unknown, Some(0.1))`;
  - Display de `BpmUnknown` contém "not detected with confidence";
  - ajustar o teste existente de mensagem, se houver.
  - Tags: [HRI:FAIL-001] [HRI:FAIL-003]

## Phase 5: US3 — o BPM informado sempre vence (P2)

**Goal**: `Given` sem análise e sem custo.
**Independent test**: `resolve_bpm` com `given` não chama a estimativa.

- [X] T011 [P] [US3] Teste em `src/player.rs`: `resolve_bpm(Some(90.0), || panic!("não deve estimar"))` → `(Some(90), Given, None)`.
  - Validação existente de `bpm <= 0` intacta.
  - Tags: [HRI:CTRL-001]

## Phase 6: US4 — o mesmo em Python (P2)

**Goal**: `BpmSource`, `bpm_source` e `bpm_confidence` com os mesmos nomes.
**Independent test**: `pytest moodulator-py/tests/test_bpm.py`.

- [X] T012 [US4] Em `moodulator-py/src/lib.rs`, criar o pyclass `BpmSource` (`eq`, `frozen`, `module = "moodulator"`), com `From<core::BpmSource>` e `__repr__` "BpmSource.Given" etc., como `PlaybackState`.
  - `Status` ganha `bpm_source` e `bpm_confidence`, e o `__repr__` os inclui.
  - `m.add_class::<BpmSource>()`.
  - Atualizar a doc de `BpmUnknownError`: "sem bpm nas opções e sem detecção confiável".
  - Tags: [HRI:CTRL-002]
- [X] T013 [P] [US4] Em `moodulator-py/python/moodulator/_core.pyi`, criar a classe `BpmSource`, os campos novos em `Status` e as docs de `set_bpm`/`BpmUnknownError`.
  - Em `moodulator-py/python/moodulator/__init__.py`, reexportar `BpmSource` e incluí-lo no `__all__`.
  - Em `moodulator-py/tests/test_api.py`, incluir `BpmSource` nos nomes esperados.
  - Em `ci/smoke.py`, checar `moodulator.BpmSource.Detected`.
- [X] T014 [P] [US4] Criar `moodulator-py/tests/test_bpm.py`, que gera WAVs no `tmp_path` com o módulo `wave` (16 bits) e pula com `DeviceError`, como o `conftest`:
  - (a) 20 s de cliques a 120 BPM → `bpm_source == Detected`, `bpm` a ±2 % de 120, `0.30 ≤ bpm_confidence ≤ 1`;
  - (b) `set_bpm(60)` → `speed_target` ≈ 0,5; a chamada leva ≤ 1 ms;
  - (c) 15 s de silêncio → `Unknown`, `bpm is None`, `set_bpm` levanta `BpmUnknownError` com "not detected";
  - (d) `PlayerOptions(bpm=100.0)` → `Given`, `bpm_confidence is None`;
  - (e) `repr(BpmSource.Detected)`.
  - Tags: [HRI:SIG-002] [HRI:TIM-002] [HRI:FAIL-001] [HRI:CTRL-001] [HRI:CTRL-002]

## Phase 7: Exemplo e verificação HRI

- [X] T015 Criar `examples/bpm.rs <arquivo>`:
  - abre 5× sem `bpm` e 5× com `bpm = 120` (`open_with`) e mede cada abertura com `Instant`;
  - imprime BPM, origem e confiança, além das medianas e da diferença em ms;
  - não toca nada (abre e solta) e só chama a lib.
  - Tags: [HRI:TIM-001] [HRI:EVAL-002]
- [X] T016 [P] Em `moodulator-py/tests/test_bpm.py`, com BPM detectado, `set_bpm(1000)` e `set_bpm(1)` → `speed_target` limitado a `SPEED_MAX` (4,0) e `SPEED_MIN` (0,25), com aviso (como `set_speed`). A velocidade efetiva anda pela rampa (não salta no mesmo instante).
  - Tags: [HRI:SAFE-001] [HRI:FAIL-002] [HRI:AUD-002]
- [X] T017 [P] Revisão de privacidade: `src/tempo.rs` não usa `std::fs`, rede nem `eprintln!`; o envelope é local à função e descartado.
  - Registrar no quickstart (Resultado).
  - Tags: [HRI:PRIV-001] [HRI:PRIV-002] [HRI:PRIV-003]
- [X] T018 [P] Conferir que `git diff` não toca `src/engine.rs`, `src/limiter.rs` nem `src/compressor.rs` (callback e nível intactos), e que os testes de engine e limitador continuam verdes.
  - Tags: [HRI:AUD-001] [HRI:AUD-003] [HRI:AUD-006] [HRI:AUD-004]
- [X] T019 Rodar `cargo test --release -- --ignored tempo_perf_4min` e `cargo run --release --example bpm -- musics/i-wish-you-love.mp3` no WSL.
  - Registrar os tempos e a estimativa no quickstart (Resultado).
  - Tags: [HRI:TIM-001]
- [X] T020 Calibrar `CONFIDENCE_THRESHOLD` com os sinais de T004 e com `musics/`: anotar as confianças dos sintéticos com e sem pulso e da música local.
  - Se o valor mudar, atualizar o código, o `contracts/api.md`, o `research.md` (R3, valor final) e os testes.
  - Tags: [HRI:SAFE-002] [HRI:EVAL-001]
- [ ] T021 Carlos, no Fedora, rodar o exemplo em ≥ 5 músicas com BPM de referência e preencher a tabela do quickstart (SC-003, SC-004).
  - Depois, escuta: `set_bpm(REF)` numa música detectada (EVAL-003, AUD-005).
  - Tags: [HRI:EVAL-001] [HRI:EVAL-002] [HRI:EVAL-003] [HRI:AUD-005]

## Phase 8: Polish

- [X] T022 [P] Documentar a detecção (como funciona, confiança, metade/dobro, como corrigir com `bpm`, campos do `Status`) (FR-012):
  - `README.md` (feature e exemplo);
  - `moodulator-py/README.md`;
  - `docs/arquitetura.md`, com seção sobre o módulo `tempo` e onde roda.
- [X] T023 [P] Atualizar o estado:
  - `docs/marcos.md`: linha 012;
  - `docs/escopo_mvp.md`: detecção de BPM como **feita**, com spec e D-52.
- [X] T024 Rodar `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (core) e `cargo clippy -p moodulator-py --all-targets -- -D warnings`, depois `cargo test`, `maturin develop --release` e `pytest moodulator-py/tests demo/tests`.
  - Preencher o "Resultado" do quickstart e marcar as tarefas.
- [X] T025 [P] Registrar em `docs/feedback-speckit.md` qualquer atrito do kit nesta feature (ex.: subseções HRI sem pessoa sensoriada).

## Dependencies & Execution Order

- **Ordem das fases**:
  - Setup (T001) → Foundational (T002–T005) → US1 (T006–T008).
  - US2 (T009–T010) e US3 (T011) dependem de T007.
  - US4 (T012–T014) depende de T006/T007.
  - Phase 7 depende de US1–US4.
  - Polish no fim.
- **Mesmo arquivo, em sequência**: `src/tempo.rs` (T002→T003→T004/T005) e `src/player.rs` (T006→T007→T008/T009/T011).
- **Paralelas**:
  - T004 ∥ T005 (mesmo arquivo, mas blocos de teste distintos; se preferir, em sequência);
  - T013 ∥ T014 depois de T012;
  - T016–T018 entre si;
  - T022 ∥ T023 ∥ T025.

## Parallel Example: US4

```text
T012 (binding) → em paralelo: T013 (.pyi, __init__, test_api, smoke) e T014 (test_bpm.py)
```

## Implementation Strategy

1. **MVP** = Phases 1–3: estimativa testada + `Detected` no `Status` + `set_bpm` funcionando.
2. Depois US2 (nunca inventar), US3 (informado vence) e US4 (Python).
3. Exemplo e verificação HRI; calibração do limiar (T020).
4. Docs e checagens finais (T024), commit; push só com o OK do Carlos.
5. T021 fica com o Carlos (músicas reais e escuta).

## Cobertura HRI

| ID | Implementação | Verificação |
|---|---|---|
| SIG-001 | T002, T003, T007 | T004, T008 |
| SIG-002 | T007 | T014 |
| TIM-001 | T005, T015 | T019, T021 |
| TIM-002 | T007 | T014 |
| FAIL-001 | T003, T009 | T004, T010, T014 |
| FAIL-002 | T007 | T016 |
| FAIL-003 | T009 | T010 |
| PRIV-001/002/003 | T001, T007 | T017 |
| CTRL-001 | T007 (`resolve_bpm`) | T011, T014 |
| CTRL-002 | T006, T012 | T014 |
| SAFE-001 | limite de velocidade existente | T016 |
| SAFE-002 | T003 | T004, T020 |
| EVAL-001/002/003 | T015, T020 | T021 |
| AUD-001/003/004/006 | sem mudança (engine intacto) | T018 |
| AUD-002 | rampa existente | T016 |
| AUD-005 | não mapeia estado | T021 |
