# Quickstart: validar 001-realtime-time-stretch

Pré-requisito: uma música em `musics/` (ex.: `musics/teste.mp3`).

```sh
cargo fmt --check && cargo clippy && cargo test       # Speed, rampa, duração, tom, pico

cargo run --release --example play_file   musics/teste.mp3        # FR-006: igual ao marco 1
cargo run --release --example play_speed  musics/teste.mp3 1.5    # US1: mais rápido, mesmo tom
cargo run --release --example play_speed  musics/teste.mp3 0.75   # US1: mais lento, mesmo tom
cargo run --release --example speed_sweep musics/teste.mp3        # US2: alterna a cada 2 s, depois 30 Hz
```

Esperado:

- `play_speed 1.5`: duração ≈ original ÷ 1,5; voz no mesmo tom (SC-001, SC-002).
- `speed_sweep`: mudanças deslizam (~200 ms), sem estalos/cortes; fase de 30 Hz sem falhas (SC-003, SC-004, TIM-001/002).
- Checklist de escuta: EVAL-001..003 na spec.

## Resultado (2026-11-07)

- Teste de escuta (Carlos): `play_speed 1.5` e `speed_sweep` sem estalos nem cortes.
- Latência TIM-001: **estimada**, não medida (D-15): ≤ 23 ms (espera do hop) + ≤ 23 ms (hop tocando) + ≤ 30 ms (buffer do dispositivo, assumido) ≈ **76 ms ≤ 100 ms**.
