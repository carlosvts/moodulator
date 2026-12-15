# Quickstart: validar 009-limiter-compressor

```sh
cargo fmt --all --check && cargo clippy --all-targets && cargo test        # SC-001..SC-005, transporte
cargo test --release --lib -- --ignored dynamics_cpu --nocapture           # SC-008
. .venv/bin/activate
maturin develop --release -m moodulator-py/Cargo.toml
pytest moodulator-py/tests demo/tests
```

## Ouvir (Carlos)

> O exemplo toca com volume 2 (o limitador segura no máximo digital): baixe o volume do sistema antes.

```sh
cargo run --release --example dynamics_sweep musics/song.mp3        # volume 2 com limitador, varre a compressão, pausa/seek
python moodulator-py/examples/dynamics_demo.py musics/song.mp3      # mesmo roteiro em Python
python demo/hand_speed.py --music musics/song.mp3 --timing          # tecla c alterna a compressão
```

Esperado:

- Volume 2: mais alto, sem chiado de recorte nem "bombeamento"; status com `limiter_reduction_db` > 0 nos trechos altos.
- Volume ≤ 1 e compressão 0: som igual ao de antes.
- Compressão 0 → 1: partes baixas e altas mais próximas, sem salto de volume; volta ao original sem estalo (SC-006).
- Pausa/seek/fim sem estalos.
- Demo: tecla `c` alterna 0 ↔ 0,7 e o HUD mostra a redução (SC-009).

## Resultado

Medido no WSL (Ubuntu, WSLg), 2026-12-15.

| Critério | Como | Resultado |
|---|---|---|
| SC-001 identidade | `below_ceiling_is_delayed_identity` (limitador: entrada atrasada 2 ms, bit a bit, também depois de reduzir e soltar), `limiter_idle_below_ceiling`, `zero_is_bit_exact` e `compression_zero_matches_original_path` | ok |
| SC-002 pico | `never_above_ceiling` (60 s de ruído, tons, batidas e quadrada com pico 4), `limiter_holds_everything_at_the_ceiling` (volume 4 e 0,8, ressonância máx., reverb 1), `invalid_samples_never_reach_the_device` | ok: pico ≤ `min(1, max_volume)` |
| SC-003 limpeza | `tone_above_ceiling_is_clean_and_steady` (seno 6 dB acima, 1 kHz e 100 Hz) | ok: THD ≤ 1 % (corte duro: > 15 %); nível estável ≤ 0,5 dB |
| SC-004 dinâmica | `narrows_the_gap_between_quiet_and_loud` (trechos −30/−6 dBFS) | 24 dB → 21,8 / 17,3 / 12,2 / **7,0 dB** (c = 0,25 / 0,5 / 0,75 / 1), monotônico |
| SC-005 nível | `level_stays_close_when_turned_on` (ruído com dinâmica), `compression_on_music` (música, `#[ignore]`) | ruído +2,0 dB; música +1,6 / +0,2 / −1,6 dB (c = 0,3 / 0,7 / 1) com `MAKEUP_K` = 0,65 |
| SC-006 sem estalos | `sweep_has_no_jumps`, `limiter_pause_and_seek_have_no_jumps`; escuta | testes ok; escuta do Carlos ok (T028) |
| SC-007 chamada | `dynamics_sweep` / `dynamics_demo.py` | 0,021 ms (Rust), 0,047 ms (Python) |
| SC-008 CPU | A/B intercalado do `filter_cpu` contra `e4d81ec` (5 rodadas, medianas); `dynamics_cpu` | compressão 0: 0,3634 → 0,3742 s (**+3,0 %**); compressão 1 + limitador agindo: **2,0 % do tempo real** |
| SC-009 demo | vídeo sintético: p50 10,6 ms / p95 12,9 ms; HUD com a linha nova | tecla ao vivo **pendente (T030, Fedora)** |

Observações:

- Na implementação, o teto do limitador virou `min(1, max_volume)` (Carlos): sem o clamp do reverb, o teto fixo em 0 dBFS deixava a saída passar do `max_volume` (quebrava o SC-003 do 008).
- A soltura do limitador guarda o estado em f64: em f32, perto de 1, o passo da soltura some no arredondamento e o ganho nunca voltava a 1 (a identidade não voltava).
- O fim da música agora esvazia o atraso do limitador (2 ms) depois da cauda do reverb; um teste do 008 que media a cauda logo depois do fim do seno teve a janela movida para depois do seno (o WSOLA termina o seno ~1,14 s, não 1,0 s).
- `cargo test`: 96 passed, 5 ignored; `pytest moodulator-py/tests demo/tests`: 91 passed.
