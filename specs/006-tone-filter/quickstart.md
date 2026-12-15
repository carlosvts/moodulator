# Quickstart: validar 006-tone-filter

```sh
cargo fmt --all --check && cargo clippy --all-targets && cargo test     # inclui SC-001..SC-003, estabilidade, rampa
cargo test --release -- --ignored filter_cpu                            # SC-006: aumento ≤ 10 %
. .venv/bin/activate
maturin develop --release -m moodulator-py/Cargo.toml
pytest moodulator-py/tests demo/tests
```

## Ouvir (Carlos)

```sh
cargo run --release --example tone_sweep musics/song.mp3                 # varre -1 → +1, depois ressonância
python moodulator-py/examples/tone_demo.py musics/song.mp3               # mesmo roteiro em Python
python demo/hand_speed.py --music musics/song.mp3 --timing               # mão: altura = velocidade, horizontal = timbre
python demo/hand_speed.py --music musics/song.mp3 --no-tone              # só velocidade (como no 005)
```

Esperado:

- Timbre 0 = som original; −1 abafado; +1 fino; transição contínua, sem estalos (SC-004), inclusive a 30 pedidos/s.
- Ressonância alta: "wah" evidente perto do corte, sem passar do volume (SC-003 por teste; escuta confirma).
- Demo: mão na horizontal muda só o timbre; na vertical só a velocidade; sem mão os dois voltam ao normal (SC-007).

## Resultado (2026-12-15, WSL)

| Critério | Como | Resultado |
|---|---|---|
| SC-001 tone 0 = original | `filter::tone_zero_is_bit_exact`, `engine::tone_zero_matches_original_path` | ok: bit a bit igual (também depois de ir a -1 e voltar) |
| SC-002 extremos | `filter::extremes_attenuate_and_pass` (44,1 e 48 kHz) | ok: ≥ 24 dB de corte, banda passante a ≤ 3 dB |
| SC-003 teto | `filter::output_never_above_input_peak` (31 tons × 7 tones × 4 Qs) | ok: pico ≤ entrada |
| SC-004 sem estalos | `filter::fast_sweeps_have_no_jumps` (30 s, ±1 a cada 33 ms, Q 4), `engine::seek_with_tone_has_no_jumps` | ok por teste e na escuta do Carlos (2026-12-15) |
| SC-005 chamada ≤ 1 ms | `tone_sweep` / `tone_demo.py` | ok: pior 0,043 ms (Rust), 0,048 ms (Python) |
| SC-006 CPU ≤ +10 % | `cargo test --release --lib -- --ignored filter_cpu --nocapture` | ok: +1,0 % (0,3755 s → 0,3793 s, 2 000 buffers estéreo de 512) |
| SC-007 demo | vídeo sintético: pipeline ok, frame→comando p95 16,8 ms; `--no-tone` mantém 0 | **ao vivo no Fedora pendente (T034)** |

- Avisos: 100× `set_tone(5.0)` e `set_resonance(NaN)` → um `MOODULATOR[WARN]` de cada; clamps contados (100/100).
- Os `MOODULATOR[ERR] ... snd_pcm_avail_delay` no início são do WSLg (já vistos no 003/004), não do filtro.
- `cargo fmt --check` ok; `cargo clippy --all-targets` e `-p moodulator-py` sem avisos; `cargo test` 45 ok (+1 ignorado: CPU); `pytest moodulator-py/tests demo/tests` 62 ok.
