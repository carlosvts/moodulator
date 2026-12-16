# Quickstart: validar a detecção automática de BPM (012)

## 1. Automático (WSL ou CI)

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cargo test --release -- --ignored tempo   # desempenho: 4 min sintéticos ≤ 0,5 s
maturin develop --release -m moodulator-py/Cargo.toml && pytest moodulator-py/tests demo/tests
```

Esperado:
- cliques de 60–200 BPM a ±2 % (SC-001);
- silêncio, ruído e seno → `Unknown` (SC-002);
- mesma estimativa em 10 aberturas (SC-007);
- testes antigos verdes (SC-008).

## 2. Músicas reais (Carlos, Fedora, SC-003/SC-004)

Para cada uma das ≥ 5 músicas com BPM de referência:

```sh
cargo run --release --example bpm -- caminho/musica.mp3
```

O exemplo imprime:
- BPM estimado, origem e confiança;
- tempo de abertura sem BPM e com BPM (mediana de 5).

Preencha a tabela:

| Música | BPM referência | Estimado | Confiança | Acerto (±4 % ou ½/2×) | Abertura +ms |
|---|---|---|---|---|---|
| | | | | | |

Passa se:
- ≥ 4 de 5 acertam;
- no máximo 1 vem "Detected" com valor errado;
- abertura +≤ 1000 ms.

## 3. Escuta (EVAL-003)

1. Numa música detectada, peça o BPM da referência:

   ```python
   p = moodulator.Player.open("m.mp3"); p.play(); p.set_bpm(REF)
   ```

2. Esperado: a velocidade quase não muda (≤ ~4 %).

## 4. Sem pulso (FAIL-003)

1. Abra um áudio de fala ou ambiente.
2. Esperado: um aviso `MOODULATOR[WARN]: BPM not detected ...`, `status().bpm_source == Unknown`, e `set_bpm` dá `BpmUnknownError`.

## Resultado

**2026-12-16 (WSL, Claude)**:

- **Seção 1**:
  - `cargo fmt --check` ok; `clippy -D warnings` ok nos dois crates.
  - `cargo test`: 108 passed, 7 ignored. Inclui os testes de `tempo`: cliques 60–200 BPM a 44,1 e 48 kHz, cliques sobre acorde, sem pulso, curto, mudança de andamento, determinismo, entrada inválida e 22,05 kHz.
  - `pytest`: 118 passed (inclui `test_bpm.py` e `test_errors.py` com silêncio).
  - `ci/smoke.py` ok.
- **Desempenho (T019)**:
  - `tempo_perf_4min`: ~0,40 s.
  - `examples/bpm.rs musics/i-wish-you-love.mp3`: 108,1 BPM, `Detected`, confiança 0,44; a abertura sobe +150–280 ms (2,6 min, 48 kHz).
  - BPM de referência dessa gravação: a conferir pelo Carlos.
- **Calibração (T020)**: o limiar 0,30 foi mantido. As confianças estão no research R3.
- **Mudanças na implementação** (registradas no research R1/R3):
  - janela de ~93 ms em vez de 46 ms;
  - piso de 5 por quadro no fluxo (acorde parado dava BPM falso);
  - "10 s com som" passou a ser contado do primeiro ao último trecho com som.
- **Privacidade (T017)**: `src/tempo.rs` não usa arquivo, rede nem `eprintln!`; o envelope é local e descartado.
- **Engine (T018)**: `engine.rs`, `limiter.rs` e `compressor.rs` sem mudança.
- **Pendente (T021, Carlos)**: ≥ 5 músicas com BPM de referência (seção 2) e escuta (seção 3).
