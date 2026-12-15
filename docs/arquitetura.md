# Arquitetura

Descreve o que já foi decidido; o que está em aberto aparece marcado.

## Estrutura do pacote

```
moodulator/
├── Cargo.toml
├── src/
│   ├── lib.rs        # pub mod player; pub mod error; o resto é interno (D-24)
│   ├── log.rs        # interno: macros warn!/error! -> "MOODULATOR[WARN]: ..." no stderr (D-32)
│   ├── error.rs      # MoodError (público)
│   ├── player.rs     # Player, PlayerOptions, Status (público); thread de áudio + cpal
│   ├── engine.rs     # interno: Shared (atomics) + Engine (lógica do callback, testável)
│   ├── stretch.rs    # interno: WSOLA (time-stretch, seek, loop) + Speed
│   └── decoder.rs    # interno: symphonia, arquivo -> samples
├── examples/         # demos; o main só chama a lib
└── docs/
```

Sem `src/main.rs`. Novos módulos (ex.: controle/time-stretch) seguem o mesmo padrão: arquivo próprio + `pub mod` no `lib.rs`.

## Fluxo de áudio (marco 1, concluído)

arquivo → **decoder** (symphonia) → samples → **player** (cpal) → saída

## Fluxo com time-stretch (marco 2)

arquivo → **decoder** → samples → **Wsola** (dentro do callback, D-14) → saída

A velocidade chega por `stretch::Speed` (f32 em `AtomicU32`, D-11/D-13): outra thread chama `set`, o WSOLA lê 1×/hop (1024 frames) e aplica uma rampa de ~200 ms.

## Crates escolhidos

| Crate | Papel | Motivo |
|---|---|---|
| cpal | saída de áudio | controle direto sobre os samples |
| symphonia | decodificação | idem; evita rodio |
| pyo3 + maturin | bindings Python (marco 4) | `import moodulator` |

## API (marco 3)

- Estilo de caminho: `moodulator::player::Player`, `moodulator::error::MoodError`.
- `Player` não bloqueante com thread de áudio própria; métodos de controle e `status()` (D-17, D-22). Contrato: `specs/002-control-api/contracts/rust-api.md`.
- O core só modula áudio; a lógica de "mood" (visão + máquina de estados) fica no Python (D-16).

```text
quem chama (loop Python)  --atomics-->  Shared  <--atomics--  Engine (callback cpal)
Player::wait()/wait_timeout()  <--Condvar--  thread de áudio (dona do stream)
callback --heartbeat (atomic)--> thread de áudio: Watchdog (500 ms; 2 s no início)
```

- Dispositivo perdido (003, D-29): heartbeat parado ou erro `DeviceNotAvailable`/`HostUnavailable` → a thread de áudio solta o stream, marca `DeviceLost` (terminal) e libera `wait()`. Contrato das mudanças: `specs/003-enhancing/contracts/rust-api.md`.
- Do lado Python, a API deve ser simples o bastante para ser chamada de um loop OpenCV (ex.: setar BPM a cada frame).

## Restrições de tempo real

- Evitar alocação, locks bloqueantes e I/O dentro do callback de áudio.
- Mudanças de parâmetro chegam ao stream por atomics (D-11). Comandos mais ricos: marco 3.
