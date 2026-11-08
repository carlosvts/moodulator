# Arquitetura

Descreve o que já foi decidido; o que está em aberto aparece marcado.

## Estrutura do pacote

```
moodulate/
├── Cargo.toml
├── src/
│   ├── lib.rs        # declara os módulos (pub mod ...)
│   ├── decoder.rs    # symphonia: arquivo -> samples
│   ├── stretch.rs    # Speed (handle de velocidade) + WSOLA (time-stretch)
│   └── player.rs     # cpal: samples -> saída de áudio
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
| pyo3 + maturin | bindings Python (marco 4) | `import moodulate` |

## API

- Estilo de caminho: `moodulate::modulo::funcao`.
- A API de controle deve ser pequena e limpa (marco 3). Inclinação: struct/enum de controle. **Em aberto.**
- Do lado Python, a API deve ser simples o bastante para ser chamada de um loop OpenCV (ex.: setar BPM a cada frame).

## Restrições de tempo real

- Evitar alocação, locks bloqueantes e I/O dentro do callback de áudio.
- Mudanças de parâmetro chegam ao stream por atomics (D-11). Comandos mais ricos: marco 3.
