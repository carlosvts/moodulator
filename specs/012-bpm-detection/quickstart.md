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

(preencher na implementação)
