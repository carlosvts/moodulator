# Quickstart: validar 007-pitch-shift

```sh
cargo fmt --all --check && cargo clippy --all-targets && cargo test     # SC-001..SC-004, conflito, fim/seek
cargo test --release --lib -- --ignored pitch_cpu --nocapture           # SC-007
. .venv/bin/activate
maturin develop --release -m moodulator-py/Cargo.toml
pytest moodulator-py/tests demo/tests
```

## Ouvir (Carlos)

```sh
cargo run --release --example pitch_sweep musics/song.mp3        # varre o tom, combina com velocidade, mostra o conflito
python moodulator-py/examples/pitch_demo.py musics/song.mp3      # mesmo roteiro em Python
python demo/hand_speed.py --music musics/song.mp3 --timing       # altura = velocidade, horizontal = timbre, pinça = tom
python demo/hand_speed.py --music musics/song.mp3 --no-pitch     # sem a pinça
```

Esperado:

- Tom 2,0: uma oitava acima, mesmo andamento; 0,5: uma oitava abaixo; 1,0: som original.
- Varredura de 0,5 a 2,0 contínua, sem estalos (SC-005), sem chiado de aliasing em tom alto.
- Velocidade 0,25 com tom 2,0: andamento 0,25×, status mostra tom efetivo menor, um aviso.
- Demo: abrir/fechar a pinça muda só o tom (SC-008).

## Resultado

Medido no WSL (Ubuntu, WSLg), 2026-12-15.

| Critério | Como | Resultado |
|---|---|---|
| SC-001 tom 1,0 = original | `pitch_one_is_original` (mono/estéreo) e `tone_zero_matches_original_path` | ok: igual bit a bit, **sem atraso** (o plano previa ≤ 1 ms) |
| SC-002 frequência ±1 % | `pitch_changes_frequency_not_tempo` (tom 2 / 0,5 / 1,5 × velocidade 0,5 / 1 / 2) | ok |
| SC-003 posição ±50 ms | `pitch_keeps_position` (tom 2 e 0,5, 10 s) | ok |
| SC-004 alias ≤ −40 dB | `no_aliasing_at_pitch_two` (1 kHz + 15 kHz, tom 2, espelho em 18 kHz) | ok |
| SC-005 sem estalos | `sweeps_and_crossfade_have_no_jumps`, `seek_with_pitch_has_no_jumps`; escuta | testes ok; escuta do Carlos ok |
| SC-006 chamada ≤ 1 ms | `pitch_sweep` / `pitch_demo.py` | 0,023 ms (Rust), 0,169 ms (Python) |
| SC-007 CPU | A/B intercalado do benchmark `filter_cpu` contra o commit do 006 (5 rodadas, medianas); `pitch_cpu` | tom 1,0: 0,3795 s → 0,3797 s (**≈ +0,1 %**, alvo ≤ 5 %); tom 2,0: **5,7–5,9 % do tempo real** (alvo ≤ 10 %) |
| SC-008 demo | vídeo sintético sem mão: tom fica 1,0, `--no-pitch` ok, quadro→comando p50 13,7 ms / p95 17,1 ms | pinça real **pendente (T034, Fedora)** |
| Conflito | `speed_wins_pitch_conflict`, `pitch_sweep`, `test_speed_wins_conflict` | ok: velocidade 0,25 + tom 2 → tom efetivo 1,0, um aviso; volta a 2,0 |
| Limites | `absurd_pitch_target_is_limited_by_engine`, `invalid_options_are_errors`, `test_pitch.py` | ok |

Observações:

- Sem o caminho rápido do tom 1,0, o A/B deu +4,8 %; com ele, ≈ +0,1 %. A medida isolada do `pitch_cpu` (fração do caminho direto) fica em 1–4 %, conforme o ruído da máquina.
- Numa das execuções do `pitch_sweep` apareceu um `buffer underrun` isolado; em 4 execuções seguidas (2 do `pitch_sweep`, 2 do `tone_sweep`) não houve nenhum. Tratado como ruído do WSLg, como nos quickstarts 003/004.
- Achado de passagem: antes do primeiro callback, `status()` mostrava tom 1,0 e timbre 0 mesmo quando o player abria com outro valor. Corrigido: `open_with` já publica os valores iniciais (vale também para o timbre do 006).
- `cargo test`: 60 passed, 2 ignored; `pytest moodulator-py/tests demo/tests`: 73 passed.
