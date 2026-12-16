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
│   ├── filter.rs     # interno: filtro de timbre (SVF TPT, 006/D-43)
│   ├── resample.rs   # interno: pitch shift (sinc/Kaiser, 007/D-44): WSOLA (v ÷ tom) → reamostrador (× tom)
│   ├── reverb.rs     # interno: reverb FDN 8 linhas (008/D-45)
│   ├── compressor.rs # interno: compressor de um botão (009/D-46), antes do volume
│   ├── limiter.rs    # interno: limitador de pico sempre ligado, lookahead 2 ms, teto min(1, max_volume) (009/D-46)
│   │                 # Cadeia: WSOLA → reamostrador → filtro → reverb → compressor → volume → limitador → fade → guarda
│   └── decoder.rs    # interno: symphonia, arquivo -> samples
├── examples/         # demos; o main só chama a lib
├── moodulator-py/    # binding Python (marco 4, D-35): crate próprio no mesmo workspace
│   ├── src/lib.rs    # PyO3: módulo nativo moodulator._core (Player, PlayerOptions, Status, PlaybackState, exceções, faixas)
│   ├── python/moodulator/  # pacote misto (010/D-47)
│   │   ├── __init__.py     # reexporta _core: `import moodulator` igual
│   │   ├── _core.pyi, py.typed
│   │   └── mood.py         # máquina de estados de humor em Python puro (010, D-16)
│   ├── examples/ e tests/ (pytest)
│   └── pyproject.toml  # maturin; module-name "moodulator._core", python-source "python"
├── demo/             # demo do marco 5 (D-40, D-41): mão -> velocidade; deps próprias, fora da lib
│   ├── control.py    # lógica pura (eixos das mãos, One Euro, papéis das mãos, teclas de compressão e humor), testada em tests/
│   ├── hand_speed.py # câmera/vídeo -> MediaPipe -> control -> MoodMachine (gestos = ajustes) -> Player; janela e teclas
│   └── get_model.sh  # baixa o modelo de mão (models/, fora do git)
└── docs/
```

O `Cargo.toml` da raiz é o core e também o workspace (`default-members = ["."]`): `cargo test` na raiz não precisa de Python.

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

## Detecção de BPM (012, D-52)

- `src/tempo.rs` (interno): roda em `Player::open_with`, depois de decodificar e antes de abrir o stream, só quando `bpm` não foi informado. Nada roda no callback.
- Método: mono → fluxo espectral (janela ~93 ms, passo 512, `rustfft`) → piso por quadro e tendência removida → autocorrelação → peso suave por 120 BPM → interpolação. Confiança = autocorrelação no período ÷ no zero; abaixo de 0,30 → `BpmSource::Unknown` + aviso.
- `Status.bpm_source` / `bpm_confidence`; `set_bpm` usa o BPM informado ou detectado. Custo medido: ~0,4 s para 4 min (WSL, release).

## Binding Python (marco 4)

- `moodulator-py` embrulha o `Player` do core 1:1 (D-36); não reimplementa regras. Contrato: `specs/004-python-binding/contracts/python-api.md`.
- Erros: `MoodError` → `MoodulatorError` + 5 categorias (D-37, D-39).
- `wait(timeout)` solta o interpretador e espera em fatias de 100 ms; entre elas checa Ctrl+C. `open` também solta o interpretador enquanto decodifica.
- Build: `maturin develop` (dev); wheel abi3 ≥ 3.10 com a `libasound` do sistema (D-38, D-39); desde o 011 as wheels de Release saem do CI (`manylinux_2_28`, x86_64 e aarch64).

## Demo com visão (marco 5)

- Camada de cima (D-16): a demo só usa a API Python pública; nada muda no core nem no binding.
- Desde o D-51: por quadro, `cap.read()` → `HandLandmarker.detect_for_video` (modo VIDEO, 1 mão) → altura da palma → `HandParams` (One Euro + limite de 3 alturas/s; só o parâmetro escolhido no teclado segue a mão, os outros ficam) → `MoodMachine.adjust` (humor das teclas 1/2/3 como base) → `update()` → `set_*`. Sem mão: o escolhido volta ao original em ~2,5 s.
- Medido no WSL (vídeo sem mão): detecção ~11 ms p50, envio ~0,1 ms.
- Histórico: altura → velocidade (marco 5); + horizontal → timbre, pinça → tom, segunda mão → reverb (006–008); poses → humores (D-50).

## CI e lançamento (011)

- `.github/workflows/ci.yml`: a cada push no `main` e a cada PR (branches rodam pelo PR; sem PR, `gh workflow run CI --ref <branch>`), jobs `rust` (fmt, clippy `-D warnings` nos dois crates, `cargo test`) e `python` (Python 3.10, `maturin develop`, `pytest -rs`). Sem placa de som nem `musics/` no runner: os testes que precisam disso pulam com motivo.
- `.github/workflows/release.yml`: tag `vX.Y.Z` → `version` (tag = `[workspace.package] version`) → `ci` → `build` (wheels `manylinux_2_28` x86_64 e aarch64, runner ARM nativo) → `verify` (`ci/verify-wheel.sh` + `ci/smoke.py` em Python 3.10 e 3.13 limpos; sem ALSA → dica) → `release` (`gh release create --generate-notes`, nunca sobrescreve). Tudo ou nada.
- A wheel **não** leva a `libasound`: usa a do sistema, que acha os plugins do PipeWire/PulseAudio (research 011 R1). O `__init__.py` troca o erro de import por uma dica de instalação.
- Versão única em `[workspace.package]` do `Cargo.toml` da raiz; os dois crates e a wheel herdam. Passo a passo: `docs/lancamento.md`.

## Restrições de tempo real

- Evitar alocação, locks bloqueantes e I/O dentro do callback de áudio.
- Mudanças de parâmetro chegam ao stream por atomics (D-11). Comandos mais ricos: marco 3.
