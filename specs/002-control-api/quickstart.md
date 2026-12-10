# Quickstart: validar 002-control-api

```sh
cargo fmt --check && cargo clippy --all-targets && cargo test   # Engine: estados, fades, limites, seek, loop

M=musics/i-wish-you-love.mp3
cargo run --release --example play_file    $M        # open + play + wait
cargo run --release --example play_speed   $M 1.5
cargo run --release --example speed_sweep  $M        # US1: loop 30 Hz no main, sem threads; imprime pior tempo de chamada
cargo run --release --example control_demo $M        # US2–US6: pause/resume, volume no teto, seek, loop, status 2×/s
```

Esperado:

- `speed_sweep`: nenhuma chamada > 1 ms (SC-001, TIM-003); áudio sem falhas.
- `control_demo`: pause/resume sem estalo e no mesmo ponto (SC-002); seek para 30 s (SC-003); 100 pedidos acima do teto → 1 aviso, volume ≤ teto (SC-004); loop volta ao início sem estalo; `latency_ms` e `buffer_frames` impressos (fecha D-15).
- Abrir arquivo inexistente → erro legível, sem panic (SC-005).

## Resultado (2026-11-07, `control_demo`)

- Pause/resume na mesma posição; seek 30 s ok; 100× volume acima do teto → 1 aviso, contador 100; seek 99999 limitado; loop 155,1 s → 0,5 s; `set_bpm` sem BPM → `Err(BpmUnknown)`; comando após stop → 1 aviso.
- **Latência medida** (fecha D-15): buffer 512 frames (~11,6 ms), dispositivo **17–22 ms**, 0 erros de stream. Pior caso (velocidade): ≤ 46 ms (WSOLA) + 22 ms ≈ **68 ms ≤ 100 ms**.
- Pendente: pior tempo de chamada (`speed_sweep`, SC-001/TIM-003) e confirmação auditiva de ausência de estalos em pause/seek/loop.

## Resultado (2026-12-10, `control_demo` + `speed_sweep`)

- `control_demo` (sem BPM e com BPM 120): tudo como esperado; `set_bpm(140)` com BPM 120 → velocidade 1,17. **Sem estalos audíveis** em pause/resume, seek e loop (confirmado por escuta).
- `speed_sweep`: **pior tempo de chamada 111,5 µs** (≤ 1 ms, fecha SC-001/TIM-003); 0 erros de stream.
- Latência por saída: alto-falante interno **17–21 ms**; fone **Bluetooth ~200–205 ms** (latência do próprio dispositivo/codec, informada pelo servidor de áudio, não da lib). Pior caso com Bluetooth ≈ 46 + 205 ≈ 250 ms > 100 ms: TIM-001 só vale com saída de baixa latência (cabo/alto-falante).
