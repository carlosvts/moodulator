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

### T019 (2026-12-15, WSL2 + WSLg/PulseAudio via `libasound2-plugins`, release)

- SC-003: `wait_timeout(1 s)` tocando → `false` em 1000 ms; após `stop` → `true` em 36 ms. **Ok.**
- SC-004: com `rewind_on_end`, ao fim → `Paused` em 0.0 s; `play()` recomeça de 0. **Ok no estado**; "sem estalo" depende de escuta (pendente, Carlos).
- SC-005: todas as linhas da lib no stderr com `MOODULATOR[WARN]: ` / `MOODULATOR[ERR]: `; avisos únicos (100× `set_volume(2.0)` → 1 aviso; `seek(99999)` → 1; comando após `stop` → 1). **Ok.**
- Escuta (Carlos, 2026-12-15): `control_demo` e `speed_sweep` sem picotes nem estouros.
- SC-006: `speed_sweep` 3×, pior chamada 62,7 µs / 7,4 µs / 71,8 µs (≤ 1 ms). **Ok.**
- Observações (não corrigidas, só registro):
  - No WSLg o stream gera 1–7 erros `snd_pcm_avail_delay ... I/O error (5)` logo ao abrir; não disparou `DeviceLost` (sem falso positivo) e a música tocou normal. Latência reportada 65–90 ms no `speed_sweep`, mas 400–800 ms no `control_demo` (cresce após pause/seek): efeito do Pulse do WSLg; não vale como medida de latência (D-15 continua valendo para Linux nativo).
  - Com stdout e stderr no mesmo destino (`2>&1`), uma linha do exemplo apareceu no meio de `MOODULATOR[ERR]: audio stream: ...`: o `eprintln!` com `format_args!` faz várias escritas. No stderr isolado o prefixo está sempre no início da linha (SC-005 ok).

### Manual (pendente, Carlos)

- T017: desligar o fone Bluetooth 10× → tempo de detecção.
- T018: 1 h no alto-falante → 0 `DeviceLost`.
- T019: só falta ouvir o rewind (sem estalo) — o resto está acima.
