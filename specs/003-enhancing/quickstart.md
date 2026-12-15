# Quickstart: validar 003-enhancing

```sh
cargo fmt --check && cargo clippy --all-targets && cargo test   # Watchdog, rewind, wait_timeout (sem dispositivo)

M=musics/i-wish-you-love.mp3
cargo run --release --example control_demo $M        # US2–US4: wait_timeout, rewind_on_end, mensagens
```

Esperado:

- `control_demo`: `wait_timeout(1 s)` tocando → `false` em 1 s ±50 ms; depois de `stop` → `true` na hora (SC-003). Com `rewind_on_end`, ao fim: `Paused` em 0 s; `play()` recomeça sem estalo (SC-004). Toda linha da lib começa com `MOODULATOR[WARN]: ` ou `MOODULATOR[ERR]: ` (SC-005).

## Dispositivo perdido (manual, US1)

1. Conectar o fone Bluetooth e rodar o `control_demo` (ou `play_file`).
2. No meio da música, desligar o fone.
3. Esperado: em ≤ 1 s, `MOODULATOR[ERR]: audio device lost …`, estado `DeviceLost`, o programa termina sozinho (SC-001). Repetir 10×; anotar o tempo de detecção.
4. Se o sistema só trocar a saída para o alto-falante e a música continuar: também é resultado válido (rota trocada não é perda); anotar.

## Falso positivo (manual, SC-002)

- Tocar 1 h com alto-falante, pausando e retomando de vez em quando: `DeviceLost` nunca aparece.

## Resultado

### Automático (2026-12-10)

- `cargo fmt --check`, `cargo clippy --all-targets`: limpos. `cargo test`: 32 passaram (novos: 3 do Watchdog — inclusive 1 h simulada sem disparo e 499/501 ms; `wait_timeout`; 4 de `rewind_on_end`).
- `grep eprintln src/`: só em `src/log.rs` (SC-005 na lib). Os exemplos mantêm `[INFO]` próprio (fora do escopo, spec Assumptions).
- n/a confirmados (T020): PRIV-001..003 (nenhum dado de pessoa; mensagens só no stderr local), SAFE-003, AUD-004..006 (inalterados, D-16).
- Observação: no fim do arquivo, se o áudio não termina em silêncio (ex.: teste com sinal constante), o WSOLA corta seco — comportamento anterior ao 003; músicas reais terminam em silêncio. Registrado, não corrigido (fora do escopo).

### Manual (pendente, Carlos)

- T017: desligar o fone Bluetooth 10× → tempo de detecção.
- T018: 1 h no alto-falante → 0 `DeviceLost`.
- T019: `control_demo` → `wait_timeout` ±50 ms, rewind sem estalo, prefixos; `speed_sweep` ≤ 1 ms.
