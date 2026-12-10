# Research: 003-enhancing

## Como saber que o dispositivo morreu

- **Decision**: duas vias (D-29). (a) Watchdog: o callback incrementa `heartbeat`; a thread de áudio compara a cada 10 ms. (b) Callback de erro do cpal com `ErrorKind::DeviceNotAvailable` ou `HostUnavailable`.
- **Rationale**: no cpal 0.18 (`src/error.rs`), `DeviceNotAvailable` existe e o backend ALSA encerra a thread do stream depois de reportá-lo (`host/alsa/mod.rs`, ~linha 956). Mas o PipeWire pode simplesmente parar de chamar o callback ou trocar a rota sem erro; o watchdog cobre esses casos.
- **Alternatives considered**: só erro (não cobre travas silenciosas); só timeout no `wait` (não corrige o estado); reconexão automática (adiada, D-33).

## Limiares

- **Decision**: `STALL_LIMIT = 500 ms` depois do primeiro callback; `STARTUP_GRACE = 2 s` antes dele.
- **Rationale**: com buffer de 512 frames a 44,1 kHz o callback vem a cada ~11,6 ms; mesmo um fone Bluetooth com buffer de ~100 ms fica 5× abaixo de 500 ms. Bluetooth pode demorar a "acordar" ao abrir o stream, daí a tolerância maior no início. 500 ms + 10 ms de verificação ≤ 1 s (TIM-001).
- **Alternatives considered**: 200 ms (risco de falso positivo com buffers grandes); limiar proporcional ao buffer medido (mais preciso, mais código; dá para fazer depois se aparecer falso positivo).

## Ordem ao perder o dispositivo

- **Decision**: `drop(stream)` → `state = DeviceLost` → mensagem → `mark_done`.
- **Rationale**: o `Engine` publica o estado a cada callback; se o estado fosse escrito antes do `drop`, um callback atrasado poderia escrever `Playing` por cima. Depois do `drop`, nenhum callback roda.
- **Risco**: o `drop` de um stream com dispositivo travado pode demorar (depende do backend). Medido no quickstart.

## `DeviceChanged`

- **Decision**: não é perda; continua contando em `stream_errors` e imprimindo `MOODULATOR[ERR]`.
- **Rationale**: pela documentação do cpal, o stream continua ativo depois de ser redirecionado.

## Rewind sem tocar sozinho

- **Decision**: o `Engine` troca o pedido `Play → Pause` com `compare_exchange`.
- **Rationale**: o `Engine` relê `requested` a cada buffer; sem a troca, o próximo buffer voltaria a tocar. O CAS não sobrescreve um `stop()` que chegou ao mesmo tempo.
- **Alternatives considered**: estado local "rebobinado" no `Engine` que ignora `Play` até um novo pedido (precisaria de um contador de pedidos; mais estado).

## `wait_timeout`

- **Decision**: `Condvar::wait_timeout_while`, devolvendo `*done`.
- **Rationale**: std, já trata acordar espúrio; mesmo nome e semântica do `Condvar::wait_timeout` da std.

## Mensagens

- **Decision**: macros internas `warn!`/`error!` em `src/log.rs` com `format_args!`; sem crate de log (D-32, sem dependência nova).
- **Rationale**: chamada igual a `eprintln!`, um lugar só para o prefixo. Macro (e não função) para aceitar formatação como o `eprintln!`.
- **Alternatives considered**: função `fn warn(msg: &str)` (obriga `format!` em todo lugar, aloca); crate `log` (dependência).
