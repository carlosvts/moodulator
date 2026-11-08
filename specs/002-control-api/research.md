# Research: 002-control-api

## Dono do stream

- **Decision**: thread de áudio própria (D-22).
- **Rationale**: `cpal::Stream` não é `Send` em todas as plataformas; mantê-lo numa thread dedicada deixa o `Player` `Send + Sync`, o que o PyO3 exige para um `#[pyclass]` sem `unsendable`.
- **Alternatives considered**: `Player` guardar o `Stream` (fica `!Send`).

## Comandos

- **Decision**: atomics (D-23). Seek: `AtomicU64` com os bits de um `f64`; NaN = "sem pedido"; o callback faz `swap(NaN)`.
- **Rationale**: semântica "último pedido vence" é a desejada para controle a 30 Hz; sem dependência.
- **Alternatives considered**: fila SPSC `rtrb` (ordem exata, mas dependência e um produtor só).

## Latência medida (fecha D-15)

- **Decision**: em cada callback, `info.timestamp().playback.duration_since(&callback)` → `latency_ms`; `data.len() / canais` → `buffer_frames`.
- **Rationale**: é o que o cpal oferece; mede o atraso do dispositivo. Somado ao hop do WSOLA (cálculo) dá o ponta a ponta.
- **Limitação**: alguns backends podem não informar (`None`).

## Loop sem estalo

- **Decision**: `Wsola` lê a entrada como buffer circular quando `looping`; a busca por correlação já alinha o fim com o começo.
- **Alternatives considered**: crossfade explícito entre fim e começo (mais código, ganho pequeno).

## Fades

- **Decision**: envelope linear de 10 ms aplicado no ganho para play/pause/stop/seek.
- **Rationale**: suficiente para eliminar o clique (descontinuidade) e bem dentro de TIM-001.

## Avisos

- **Decision**: `eprintln!` na thread de quem chama, com latch por parâmetro (D-18). Sem crate de log.
- **Alternatives considered**: crate `log` (dependência; pode vir depois se o grupo pedir).

## Pressupostos confirmados (2026-11-07, D-26)

- Opções inválidas na criação (teto fora de [0, 4], BPM ≤ 0/NaN) → `Err(InvalidOption)`, não limite, por ser configuração e não controle em tempo real.
- `Finished` é terminal como `Stopped` (`play()` depois do fim: ignorado + aviso).
- Estado inicial após `open`: `Paused` em 0 s.
