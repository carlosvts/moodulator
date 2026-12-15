# Quickstart: validar 008-reverb

```sh
cargo fmt --all --check && cargo clippy --all-targets && cargo test     # SC-001..SC-003, SC-005, pausa/seek/loop/fim
cargo test --release --lib -- --ignored reverb_cpu --nocapture          # SC-007
. .venv/bin/activate
maturin develop --release -m moodulator-py/Cargo.toml
pytest moodulator-py/tests demo/tests
```

## Ouvir (Carlos)

```sh
cargo run --release --example reverb_sweep musics/song.mp3       # varre o reverb, pausa/seek com cauda, fim com cauda
python moodulator-py/examples/reverb_demo.py musics/song.mp3     # mesmo roteiro em Python
python demo/hand_speed.py --music musics/song.mp3 --timing       # mão 1: velocidade/timbre/tom; mão 2 (altura): reverb
python demo/hand_speed.py --music musics/song.mp3 --no-reverb    # sem a segunda mão
```

Esperado:

- Reverb 0: som original; 0,3: ambiente leve; 1,0: salão grande, cauda de ~3 s.
- Varredura contínua, sem estalo nem "zíper" (SC-004); volume percebido sem salto.
- Pausa com reverb alto: a cauda some com a pausa e continua ao retomar; seek: trecho novo limpo.
- Fim da música: a cauda soa até sumir, depois o player termina.
- Demo: subir/descer a segunda mão muda só o reverb; tirar a segunda mão leva o reverb a 0 (SC-008).

## Resultado

Medido no WSL (Ubuntu, WSLg), 2026-12-15.

| Critério | Como | Resultado |
|---|---|---|
| SC-001 reverb 0 = original | `zero_is_bit_exact` (também depois de ir a 1 e voltar), `reverb_zero_matches_original_path` | ok: igual bit a bit |
| SC-002 duração da cauda | `tail_length_follows_knob` (impulso, integral de Schroeder) | ok: r = 1 entre 2 e 4 s; r = 0,3 ≤ 1 s; monotônico |
| SC-003 pico e nível | `level_is_compensated_and_peak_capped`, `reverb_peak_and_level_are_safe` (ruído no topo, teto 0,8) | ok: pico ≤ 0,8; RMS com r = 1 **+0,33 dB** do seco (ruído branco) |
| SC-004 sem estalos | `sweep_has_no_jumps`, `pause_freezes_tail_and_seek_clears_it`, `loop_keeps_tail_without_jump`; escuta | testes ok; escuta do Carlos ok (T031) |
| SC-005 estável | `stable_and_dies_out` (60 s de ruído, depois silêncio) | ok: não cresce; < −90 dBFS em 10 s |
| SC-006 chamada ≤ 1 ms | `reverb_sweep` / `reverb_demo.py` | 0,022 ms (Rust), 0,046 ms (Python) |
| SC-007 CPU | A/B intercalado do `filter_cpu` contra o commit do 007 (5 rodadas, medianas); `reverb_cpu` | reverb 0: 0,3665 s → 0,3665 s (**+0,0 %**, bypass); reverb 1: **1,8 % do tempo real** (+5,3 % sobre reverb 0) |
| SC-008 demo | vídeo sintético sem mão: reverb fica 0, `--no-reverb` ok, quadro→comando p50 11,1 ms / p95 12,9 ms com `num_hands=2` | segunda mão real **pendente (T033, Fedora)** |
| Cauda | pausa congela e continua; seek apaga; loop passa por cima sem salto; fim: `Playing` durante a cauda, depois `Finished` | ok (testes e `reverb_sweep`: terminou ~1 s depois da música) |
| Limites | `absurd_reverb_target_is_limited_by_engine`, `invalid_options_are_errors`, `test_reverb.py` | ok |

Observações:

- Os testes de salto do loop e do seek comparavam primeiro com um seno puro; a cauda do reverb tem agudos próprios (o maior passo aparece no meio do 1º ciclo, longe do recomeço). Passaram a comparar com o próprio reverb fora do evento.
- O vídeo sintético não tem mãos, então o custo de detectar duas mãos (modelo de landmarks rodando duas vezes) só aparece ao vivo (T033).
- O jitter da segunda mão usa o mesmo critério do timbre (±0,02 na entrada → ±0,025 no valor).
- `cargo test`: 75 passed, 3 ignored; `pytest moodulator-py/tests demo/tests`: 84 passed.
