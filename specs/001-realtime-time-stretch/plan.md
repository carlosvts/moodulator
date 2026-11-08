# Implementation Plan: Velocidade em tempo real sem mudar o tom

**Branch**: `001-realtime-time-stretch` | **Date**: 2026-11-07 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/001-realtime-time-stretch/spec.md`

## Summary

Inserir um time-stretch WSOLA próprio (D-10) entre o áudio decodificado e o callback do cpal, rodando dentro do callback (D-14). A velocidade chega por um handle `Speed` (f32 em `AtomicU32`, D-11/D-13), é limitada a 0,25×–4,0× e segue uma rampa de ~200 ms.

## Technical Context

**Language/Version**: Rust, edition 2024 (toolchain 1.95)

**Primary Dependencies**: cpal 0.18, symphonia 0.6 (sem novas dependências)

**Storage**: N/A

**Testing**: `cargo test` (testes unitários do WSOLA e do `Speed`, sem dispositivo de áudio); testes de escuta manuais via `examples/`

**Target Platform**: Linux (Fedora, PipeWire/ALSA); deve compilar nas plataformas do cpal

**Project Type**: library (+ `examples/`)

**Performance Goals**: WSOLA processa 1 hop (1024 frames) bem abaixo de 23 ms em build `--release`

**Constraints**: callback sem alocação, lock ou I/O; latência pedido→audível ≤ 100 ms (TIM-001)

**Scale/Scope**: 1 faixa, mono ou estéreo, arquivo inteiro em memória

## Constitution Check

- **I. Wellbeing & Safety** — pass: clamp de velocidade (SAFE-001) e clamp de amplitude final (AUD-001) aplicados no código.
- **II. Privacy & Consent** — pass: nenhum dado de pessoa é capturado.
- **III. Inferred State Uncertain** — pass (n/a): nenhum estado é inferido no marco 2.
- **IV. Explicit Signal Contracts** — pass: velocidade tem unidade (razão), faixa, taxa (lida 1×/hop) e comportamento para inválidos.
- **V. Timing Is a Requirement** — pass: orçamento abaixo; medido no quickstart.
- **VI. Graceful Failure** — pass: valor inválido ignorado; erro de stream reportado; fim de arquivo limpo.
- **VII. Transparency & Control** — pass: `Speed::get()` expõe a velocidade; pause/stop ficam para o marco 3 (spec CTRL-001).
- **VIII. Evaluate With People** — pass: teste de escuta (EVAL-001..003).

Re-check pós-design: sem mudanças.

## Project Structure

### Documentation (this feature)

```text
specs/001-realtime-time-stretch/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/rust-api.md
└── tasks.md            # /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── lib.rs          # + pub mod stretch;
├── decoder.rs      # sem mudança
├── player.rs       # + play_with_speed / play_file_with_speed; play() delega com Speed 1.0
└── stretch.rs      # NOVO: Speed (público) + Wsola (pub(crate))

examples/
├── play_file.rs    # sem mudança (FR-006)
├── play_speed.rs   # NOVO: toca em velocidade fixa (US1)
└── speed_sweep.rs  # NOVO: alterna velocidades / 30 Hz (US2, SC-003, SC-004)
```

**Structure Decision**: segue D-04/D-06 (lib + examples, módulo em arquivo próprio). Testes unitários em `#[cfg(test)] mod tests` dentro de `stretch.rs`.

## Complexity Tracking

Sem violações.

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-001)*

| Stage | Input (type, units, rate) | Output (type, units, rate) | Component | Spec IDs |
|-------|---------------------------|----------------------------|-----------|----------|
| Pedido | `f32` razão, qualquer valor, taxa livre (ex.: 30 Hz) | alvo validado e limitado [0,25; 4,0] | `Speed::set` | SIG-001, SAFE-001 |
| Rampa | alvo, lido 1×/hop (~43 Hz a 44,1 kHz) | velocidade efetiva, rampa de ~200 ms | `Wsola` | TIM-002 |
| Stretch | samples f32 interleaved + velocidade efetiva | samples f32 no rate do arquivo | `Wsola::next_hop` | FR-001 |
| Saída | samples | dispositivo | callback cpal | AUD-001, AUD-003 |

**Missing / out-of-range handling**: sem novo valor → mantém o último; NaN/inf/≤0 → ignorado em `set`; fora da faixa → clamp em `set` (antes de chegar ao callback).

### Timing Budget *(TIM-001)*

| Stage | Budget | Measured how | Spec IDs |
|-------|--------|--------------|----------|
| `set` → visível no atomic | ~0 ms | n/a | TIM-001 |
| Espera até o próximo hop ler o alvo | ≤ 23 ms (1024 frames @ 44,1 kHz) | cálculo | TIM-001 |
| Hop já gerado ainda tocando | ≤ 23 ms | cálculo | TIM-001 |
| Buffer do dispositivo (cpal) | ≤ 30 ms (assumido) | logar `OutputCallbackInfo` timestamps / tamanho do buffer no exemplo | TIM-001 |
| **End-to-end** | **≤ 76 ms ≤ 100 ms** | soma + escuta | TIM-001 |

**Pacing/smoothing** *(TIM-002)*: a cada hop, se o alvo mudou, recalcula `passo = (alvo − atual) / hops_em_200ms`; aplica até chegar no alvo. Mudança no meio da rampa reinicia a partir da velocidade atual.

### Failure Handling *(FAIL-001..003)*

| Failure | Detection | Fallback behavior | Recovery | Surfaced to person how | Spec IDs |
|---------|-----------|-------------------|----------|------------------------|----------|
| Sem atualização | n/a | mantém última velocidade | próximo `set` | n/a | FAIL-001 |
| Valor errado na faixa | n/a | só muda andamento, com rampa | próximo `set` | ouve-se a mudança | FAIL-002 |
| Erro do stream | callback de erro do cpal | log em stderr (como hoje) | nenhuma no marco 2 | mensagem no terminal | FAIL-003 |

### Safety Enforcement *(SAFE-001)*

- **Where limits are enforced**: `Speed::set` (clamp) — independente de qualquer mapeamento futuro (marco 5).
- **Limit values**: 0,25×–4,0× (Clarifications 2026-11-07).
- **How verified**: teste unitário com valores extremos, NaN, ±inf, 0 e negativos.

### Data Handling *(PRIV-001..003)*

- Não se aplica: nenhum dado de pessoa entra na lib no marco 2.

### Control & Transparency *(CTRL-001..002)*

- **Pause/stop path**: encerrar o processo/thread que chama `play` (marco 3 traz pause/stop).
- **State exposure**: `Speed::get()` retorna o alvo atual.

### Evaluation Plan *(EVAL-001..003)*

- **Protocol**: Carlos (+1–2 colegas) ouve `play_speed` em 0,5/1,0/1,5/2,0× e `speed_sweep` com 2–3 músicas.
- **Instruments**: perguntas sim/não ("tom mudou?", "ouviu estalo/corte?"); amostra pequena, não cega.
- **Instrumentation needed in the system**: nenhuma.

### Audio Pipeline *(hri-audio)*

- **Format & device**: rate e canais do arquivo (como no marco 1), f32, dispositivo padrão.
- **Output latency**: ver Timing Budget.
- **Real-time constraints**: `Wsola` aloca todos os buffers em `new()`, fora do callback; o callback só lê o atomic (Relaxed) e faz contas.
- **Level limiting** *(AUD-001)*: janela Hann periódica com 50% de overlap soma 1 (sem ganho); clamp final em [−1, 1].
- **Smoothing** *(AUD-002)*: rampa de velocidade (TIM-002); overlap-add com janela evita descontinuidades.
- **Underrun handling** *(AUD-003)*: fim do arquivo → zeros após drenar o overlap; callback nunca deixa samples sem escrever.
- **Sync** *(AUD-004)*: n/a no marco 2.
- **Mapping** *(AUD-005)*: n/a no marco 2.
- **Acoustic context** *(AUD-006)*: volume do sistema; a lib não altera nível.
