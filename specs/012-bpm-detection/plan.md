# Implementation Plan: Detecção automática de BPM

**Branch**: `012-bpm-detection` (sem branch git; trabalho na `main`) | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/012-bpm-detection/spec.md`

## Summary

Quando a música é aberta sem `bpm`, o `Player::open_with` estima um BPM global antes de abrir o stream. A estimativa usa as amostras já decodificadas, e o método é próprio, com `rustfft` (decisão do Carlos):

1. Mono.
2. Fluxo espectral.
3. Autocorrelação.
4. Preferência suave por 120 BPM.
5. Interpolação.

A confiança é o coeficiente de autocorrelação no período escolhido, e abaixo do limiar (0,30 inicial) o BPM fica desconhecido, com um aviso `MOODULATOR[WARN]`. O BPM informado vence e pula a análise. O `Status` ganha `bpm_source` (`Given`/`Detected`/`Unknown`) e `bpm_confidence`, em Rust e em Python. As decisões estão em [research.md](research.md).

## Technical Context

**Language/Version**: Rust 2024; Python ≥ 3.10

**Primary Dependencies**:
- As existentes.
- **Nova: `rustfft` 6.x** (aprovada pelo Carlos em 2026-12-16; MIT/Apache, Rust puro, sem FFI), só no core.

**Storage**: N/A

**Testing**:
- `cargo test`, com testes unitários em `src/tempo.rs` sobre sinais sintéticos:
  - cliques de 60–200 BPM a 44,1 e 48 kHz;
  - sem pulso: silêncio, ruído, seno, ruído lento;
  - curto (5 s);
  - andamento que muda;
  - determinismo.
- Um teste `#[ignore]` de desempenho.
- `pytest` com um WAV de cliques; pula sem dispositivo.
- Testes de API para os nomes novos.

**Target Platform**: Linux (D-33)

**Project Type**: biblioteca (+ binding)

**Performance Goals**:
- A análise de uma música de 4 min leva ≤ 0,5 s em release (meta interna), com o limite da spec em ≤ 1 s (SC-004).
- Com BPM informado, o custo é zero.

**Constraints**:
- O callback de áudio não muda.
- A análise roda na abertura, na thread de quem chamou.
- Sem cópia da música.

**Scale/Scope**:
- 1 módulo interno novo (`src/tempo.rs`, ~250 linhas).
- `player.rs`: enum `BpmSource`, 2 campos no `Status`, a chamada na abertura e o aviso.
- `error.rs`: mensagem nova.
- Binding: enum + 2 campos.
- 1 exemplo (`examples/bpm.rs`).
- Documentação.

## Constitution Check

- **I. Wellbeing & Safety** — pass: o pedido de BPM continua limitado à faixa de velocidade 0,25–4,0 (SAFE-001); sem mudança de nível (AUD-001).
- **II. Privacy & Consent** — pass: só analisa o arquivo, localmente; nada sai do processo (PRIV-001..003).
- **III. Inferred State Uncertain** — pass: o BPM é uma estimativa com confiança; abaixo do limiar fica desconhecido e nunca é inventado (SAFE-002, FAIL-001).
- **IV. Explicit Signal Contracts** — pass: origem, confiança, limiar e regra de metade/dobro em `contracts/api.md`.
- **V. Timing Is a Requirement** — pass: orçamento de abertura medido (TIM-001); `set_bpm` ≤ 1 ms (TIM-002).
- **VI. Graceful, Legible Failure** — pass: falha da estimativa → desconhecido + aviso + erro claro; nunca um erro de abertura (FAIL-001..003).
- **VII. Transparency & Control** — pass: `Status` com origem e confiança; o BPM informado sempre vence (CTRL-001/002).
- **VIII. Evaluate With People** — pass: testes sintéticos + 5 músicas do Carlos + escuta (EVAL-001..003).

Re-check pós-design: a única mudança de regra é a dependência nova (`rustfft`), aprovada pelo Carlos. Nenhuma violação.

## Project Structure

### Documentation (this feature)

```text
specs/012-bpm-detection/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/api.md
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
Cargo.toml                    # + rustfft
src/
├── lib.rs                    # + mod tempo (interno)
├── tempo.rs                  # NOVO: estimate(samples, rate, channels) -> TempoEstimate + testes
├── player.rs                 # BpmSource, Status.bpm_source/bpm_confidence, análise no open_with, aviso
└── error.rs                  # mensagem nova de BpmUnknown
examples/
└── bpm.rs                    # NOVO: BPM, origem, confiança e tempo de abertura de um arquivo
moodulator-py/
├── src/lib.rs                # enum BpmSource + campos no Status
├── python/moodulator/_core.pyi (e __init__ reexporta BpmSource)
├── README.md
└── tests/test_bpm.py         # NOVO
ci/smoke.py                   # BpmSource no módulo
docs/                         # arquitetura, marcos, escopo_mvp, decisoes (D-52)
README.md
```

**Structure Decision**: segue o padrão do core (um módulo por responsabilidade; módulo interno, sem `pub mod` novo). A API pública cresce só pelo enum e pelos 2 campos do `Status`.

## Complexity Tracking

Sem violações.

## HRI Design *(mandatory)*

### Signal Pipeline *(SIG-xxx)*

| Stage | Input (type, units, rate) | Output (type, units, rate) | Component | Spec IDs |
|-------|---------------------------|----------------------------|-----------|----------|
| Decodificação | arquivo | amostras `f32` intercaladas, taxa do arquivo | `decoder::load_music` (existente) | SIG-001 |
| Envelope | amostras, mono | fluxo espectral, ~86–94 valores/s | `tempo` | SIG-001 |
| Estimativa | envelope | BPM 60–200 + confiança 0..1 (uma vez) | `tempo` | SIG-001 |
| Decisão | estimativa + `options.bpm` | `BpmSource` + BPM original (ou nenhum) | `player::open_with` | SIG-001 |
| Comando | `set_bpm(alvo)` | `set_speed(alvo/original)`, limitado 0,25–4,0 | `player` (existente) | SIG-002 |

**Missing / out-of-range handling**:
- Menos de 10 s com som, confiança < limiar ou valor não finito → `Unknown`.
- `set_bpm` com `Unknown` → `BpmUnknown`.
- Alvo fora da faixa → velocidade limitada com aviso (como hoje).

### Timing Budget *(TIM-xxx)*

| Stage | Budget | Measured how (metric, percentile) | Spec IDs |
|-------|--------|-----------------------------------|----------|
| Análise (4 min, release) | ≤ 0,5 s (meta), ≤ 1 s (limite) | `examples/bpm.rs`: tempo de abertura sem BPM − com BPM, mediana de 5 | TIM-001 |
| Abertura com BPM informado | +0 | o mesmo exemplo (ramo sem análise) | TIM-001 |
| `set_bpm` | ≤ 1 ms | igual ao `set_speed` (já medido no 002) | TIM-002 |
| **End-to-end** | **abertura + ≤ 1 s** | — | TIM-001 |

**Pacing/smoothing**: `set_bpm` usa a rampa de velocidade de hoje.

### Failure Handling *(FAIL-xxx)*

| Failure | Detection | Fallback behavior | Recovery | Surfaced to person how | Spec IDs |
|---------|-----------|-------------------|----------|------------------------|----------|
| Sem pulso claro | confiança < limiar | `Unknown` | informar `bpm` ou usar `set_speed` | aviso único + status + erro | FAIL-001, FAIL-003 |
| Curto demais | < 10 s com som | `Unknown` | idem | idem | FAIL-001 |
| Valor inválido | não finito | `Unknown` | idem | idem | FAIL-001 |
| Metade/dobro errado | só o usuário percebe | velocidade errada dentro de 0,25–4,0 | informar `bpm` | origem "Detected" + confiança no status | FAIL-002 |

### Safety Enforcement *(SAFE-xxx)*

- **Where limits are enforced**: no limite de velocidade do `player`/`engine`, que é independente da estimativa (SAFE-001).
- **Limit values**: velocidade 0,25–4,0 (`SPEED_MIN..SPEED_MAX`); BPM detectado só em 60–200.
- **How verified**:
  - Teste: `set_bpm` com BPM detectado e alvos extremos → velocidade limitada.
  - Testes sintéticos de "nunca inventar" (SC-002, SAFE-002).

### Data Handling *(PRIV-xxx)*

- **Data flow**: as amostras já estão em memória (decodificadas). A análise devolve 2 números, e o envelope é descartado ao fim da abertura.
- **Storage & retention**: nada é gravado; BPM, origem e confiança vivem enquanto o `Player` existir.
- **Consent & indicators**: não se aplica (não há captura de pessoas).

### Control & Transparency *(CTRL-xxx)*

- **Pause/stop path**: inalterado.
- **State exposure**: `Status.bpm`, `bpm_source` e `bpm_confidence` (Rust e Python); aviso na abertura quando `Unknown`.

### Evaluation Plan *(EVAL-xxx)*

- **Protocol**:
  - O Carlos escolhe ≥ 5 músicas com BPM de referência (fonte pública ou contagem) e roda `examples/bpm.rs` em cada uma.
  - Depois pede o BPM da referência numa música detectada e escuta.
- **Instruments**: tabela no quickstart (referência, estimado, confiança, acerto ±4 % ou metade/dobro).
- **Instrumentation needed in the system**: só o que o exemplo imprime; nada é coletado.

### Audio Pipeline *(hri-audio)*

- **Format & device**: inalterados.
- **Output latency**: inalterada (~68 ms, D-27).
- **Real-time constraints**: o callback não muda; a análise roda antes de o stream existir.
- **Level limiting** *(AUD-001)*: limitador (009) inalterado.
- **Smoothing** *(AUD-002)*: a rampa de velocidade de hoje.
- **Underrun handling** *(AUD-003)*: inalterado; a análise não concorre com o callback porque termina antes do play.
- **Mapping** *(AUD-005)*: não se aplica; não há estado humano, só a conversão alvo/original.
