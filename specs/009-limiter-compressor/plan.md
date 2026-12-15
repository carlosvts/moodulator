# Implementation Plan: Limitador e compressor

**Branch**: `009-limiter-compressor` (sem branch git; trabalho na `main`) | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/009-limiter-compressor/spec.md`

## Summary

Limitador de pico sempre ligado, com **lookahead de 2 ms** (Carlos), depois do volume, teto fixo em 0 dBFS (D-46). Ele substitui o clipping duro e é a identidade (atrasada 2 ms) quando nada passa do topo. Compressor feed-forward com um botão `c` 0..1, **antes do volume** (Carlos): limiar, razão e compensação andam juntos. O fade de pausa/seek/stop vai para depois do limitador, e o clamp do reverb sai (Carlos). API `set_compression` + campos de redução no `Status`, em Rust e Python. Na demo, a tecla `c` alterna 0 ↔ 0,7. Decisões em [research.md](research.md).

## Technical Context

**Language/Version**: Rust 2024; Python ≥ 3.10

**Primary Dependencies**: as existentes. **Nenhuma dependência nova**.

**Storage**: N/A

**Testing**: `cargo test`. Os testes medem:
- pico máximo com sinais no topo e volume 4;
- THD de tons a 1 kHz e a 100 Hz;
- estabilidade de nível;
- diferença de nível entre trechos (SC-004);
- RMS liga/desliga (SC-005);
- identidade atrasada (SC-001).

Além disso, um teste `#[ignore]` de CPU e o `pytest`.

**Target Platform**: Linux (D-33)

**Project Type**: biblioteca (+ binding + demo)

**Performance Goals**:
- chamada ≤ 1 ms;
- compressão 0 sem picos ≤ +5 % de CPU em relação ao 008;
- compressão 1 com limitador agindo ≤ 10 % do tempo real.

**Constraints**:
- callback sem alocação, trava ou I/O;
- atraso acrescentado = 2 ms fixos.

**Scale/Scope**:
- 2 módulos internos novos (`limiter`, `compressor`);
- mudança na cadeia do `engine` (fade depois do limitador, flush no fim);
- clamp removido do `reverb`;
- ~7 itens públicos novos;
- 2 exemplos;
- tecla na demo.

## Constitution Check

- **I. Wellbeing & Safety** — pass: pico ≤ 0 dBFS com qualquer combinação (SAFE-002, AUD-001); compressão limitada (SAFE-001); rampa e ganho suave (SAFE-003); exemplo avisa antes de tocar com volume 2; demo no volume 0,8 (AUD-006).
- **II. Privacy & Consent** — pass: lib só olha o próprio áudio (PRIV-001); demo inalterada (PRIV-002).
- **III. Inferred State Uncertain** — pass: nenhuma inferência; tecla é comando explícito (SIG-002, AUD-005).
- **IV. Explicit Signal Contracts** — pass: faixa, NaN e status de redução em `contracts/api.md`.
- **V. Timing Is a Requirement** — pass: +2 ms fixos documentados; orçamento abaixo.
- **VI. Graceful, Legible Failure** — pass: inválidos limitados/ignorados com aviso; estado não finito zerado; guarda final NaN → 0 (FAIL-001..003).
- **VII. Transparency & Control** — pass: `Status` com redução do compressor e do limitador; HUD; compressão desliga com 0 ou tecla (CTRL-001/002).
- **VIII. Evaluate With People** — pass: testes + escuta do Carlos (EVAL-001..003).

Re-check pós-design: o limitador não pode ser desligado (por segurança); por isso a identidade abaixo do teto (SC-001) é obrigatória e testada. Nenhuma violação.

## Project Structure

### Documentation (this feature)

```text
specs/009-limiter-compressor/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/api.md
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── limiter.rs           # NOVO (interno): lookahead 2 ms, mínimo deslizante, soltura com hold, média móvel, identidade exata
├── compressor.rs        # NOVO (interno): envoltória de pico, curva com joelho, compensação, rampa, bypass, reset
├── reverb.rs            # sai o clamp ±1 da soma; teste do pico migra para o engine
├── engine.rs            # Shared: compression_*, reduções; cadeia nova (compressor → volume → limitador → fade → guarda); reset; flush no fim
├── player.rs            # set_compression, PlayerOptions.compression, Status.compression_* / *_reduction_db, COMPRESSION_MIN/MAX
└── lib.rs               # mod limiter; mod compressor
examples/dynamics_sweep.rs   # NOVO
moodulator-py/{src/lib.rs, moodulator.pyi, tests/test_compression.py, examples/dynamics_demo.py}
demo/{hand_speed.py (tecla c, HUD)}
```

**Structure Decision**: dois módulos internos novos, como `filter`, `resample` e `reverb`. A API pública fica só no `Player`.

## Complexity Tracking

Sem violações.

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-xxx)*

| Stage | Input | Output | Component | Spec IDs |
|-------|-------|--------|-----------|----------|
| Pedido | `set_compression(f32)` | alvo limitado (atomic) | `player.rs` | SIG-001 |
| Demo: tecla | tecla `c` | `set_compression(0 ou 0,7)` | `demo/hand_speed.py` | SIG-002 |
| Compressão | frame depois do reverb | frame com ganho dinâmico + compensação | `compressor::Compressor` | SIG-001 |
| Volume | frame | frame × volume (rampa) | `engine.rs` | — |
| Nível do próprio áudio | pico por frame (todos os canais) | ganho ≤ need, atraso 2 ms | `limiter::Limiter` | SIG-003 |
| Fade + guarda | frame limitado | × fade; NaN → 0; clamp ±1 | `engine.rs` | SIG-003, FAIL-003 |

**Missing / out-of-range handling**: o `Player` limita ou ignora (FR-007); o engine limita de novo; o limitador trata qualquer valor de entrada (não finito → reset + guarda).

### Timing Budget *(TIM-xxx)*

| Stage | Budget | Measured how | Spec IDs |
|-------|--------|--------------|----------|
| Chamada `set_compression` | ≤ 1 ms | pior caso no exemplo (`timed()`) | TIM-001 |
| Até o callback ler | ≤ 1 buffer | coberto pelos ~68 ms do core (D-27) | TIM-001 |
| Atraso do limitador | 2 ms fixos (≤ 5 ms da spec) | teste de identidade atrasada | TIM-001, AUD-004 |
| Rampa da compressão | 200 ms | teste de rampa | TIM-002 |
| Ataque do limitador | 2 ms antes do pico; soltura com hold de 10 ms + 150 ms | testes de pico/THD/estabilidade | TIM-002 |
| Demo: tecla → som | rampa de 200 ms; quadro → comando inalterado (≤ 100 ms) | `--timing` | TIM-003 |

Soma do caminho até o som: core ~68 ms + 2 ms ≈ 70 ms. Nada no orçamento da demo muda.

### Failure Handling *(FAIL-xxx)*

| Failure | Detection | Fallback | Recovery | Surfaced | Spec IDs |
|---------|-----------|----------|----------|----------|----------|
| Valor fora da faixa / NaN | `check()` no `Player` | limita / ignora | próximo pedido válido | aviso + `compression_clamps` | FAIL-001 |
| Estado não finito no compressor/limitador | checagem por bloco | zera o estado (bypass no bloco) | segue processando | contador interno `resets` (testes) | FAIL-002 |
| Amostra não finita ou > 1 na saída | guarda final | NaN → 0; clamp ±1 | por amostra | — (só por segurança) | FAIL-003 |

### Safety Enforcement *(SAFE-xxx)*

- **Where limits are enforced**: no engine, independente do `Player` e da demo:
  - clamp de `c` a 0..1;
  - limitador sempre ligado depois do volume, garantindo saída ≤ 1;
  - guarda final;
  - teto de volume (`max_volume`) inalterado.
- **Limit values**:
  - `c` 0..1;
  - teto `min(1, max_volume)` (0 dBFS no máximo; ajuste da implementação, D-46);
  - volume ≤ `max_volume` ≤ 4;
  - compensação máxima `M(1) = k·30·0,75` dB, que o limitador segura.
- **How verified**:
  - alvo absurdo gravado direto em `Shared` (SAFE-001);
  - 60 s de ruído, tons e batidas no topo com volume 4, ressonância máxima, reverb 1 e compressão 1 (SAFE-002, SC-002);
  - saltos entre amostras na varredura e em pausa/seek (SAFE-003).

### Data Handling *(PRIV-xxx)*

- **Data flow**: a lib só recebe amostras e números (PRIV-001). A demo continua como no 005..008 (PRIV-002).
- **Storage & retention**: nada é persistido.
- **Consent & indicators**: o indicador de câmera do 005 continua.

### Control & Transparency *(CTRL-xxx)*

- **Pause/stop path** (CTRL-001):
  - `set_compression(0)` ou a tecla `c`;
  - `stop` e pausa com o fade (agora depois do limitador);
  - o limitador não desliga, mas é a identidade abaixo do teto.
- **State exposure** (CTRL-002):
  - `Status.compression_target`, `compression`, `compression_clamps`, `compression_reduction_db` e `limiter_reduction_db`;
  - linha no HUD.

### Evaluation Plan *(EVAL-xxx)*

- **Protocol**: o Carlos ouve `dynamics_sweep` (Rust/Python) e usa a tecla na demo (EVAL-001/002). Colegas entram na primeira versão.
- **Instruments**: SC-001..SC-005, SC-007 e SC-008 por teste; SC-006 e SC-009 por escuta. Amostra de uma pessoa, o Carlos (EVAL-002). Critério de aceite: SC-001..SC-009 atendidos (EVAL-003).
- **Instrumentation needed**: campos de redução no `Status` (novo); `--timing` como antes.

### Audio Pipeline *(hri-audio)*

- **Format & device**: inalterado.
- **Output latency** *(AUD-004)*: core ~68 ms + 2 ms do limitador.
- **Real-time constraints**:
  - anéis e atraso alocados em `Engine::new`;
  - coeficientes por bloco de 32 frames;
  - log/exp por amostra só com compressão ativa;
  - nada de alocação ou log no callback.
- **Level limiting** *(AUD-001)*: o limitador com lookahead garante pico ≤ 0 dBFS; a guarda final pega arredondamento e NaN.
- **Smoothing** *(AUD-002)*:
  - a queda de ganho é uma rampa de 2 ms antes do pico;
  - soltura com hold, sem bombeamento;
  - rampa de 200 ms na compressão;
  - fade depois do limitador, para a pausa não clicar.
- **Underrun handling** *(AUD-003)*: inalterado. O compressor não tem realimentação (estável por construção); os testes cobrem ruído baixo e silêncio.
- **Mapping** *(AUD-005, AUD-006)*: tecla explícita, 0 ↔ 0,7; volume da demo 0,8; compensação calibrada para o nível não saltar.
