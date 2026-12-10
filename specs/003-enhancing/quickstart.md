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

- (preencher após a validação)
