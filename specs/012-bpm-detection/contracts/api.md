# Contrato da API: Detecção automática de BPM (012)

## Rust (`moodulator::player`)

```rust
/// De onde veio o BPM original da música.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BpmSource {
    /// Informado em `PlayerOptions::bpm`.
    Given,
    /// Estimado ao abrir, com confiança ≥ limiar.
    Detected,
    /// Não informado e sem confiança suficiente: `set_bpm` dá `BpmUnknown`.
    Unknown,
}

pub struct Status {
    // ... campos existentes ...
    /// BPM atual (original × velocidade), se o original é conhecido (informado ou detectado).
    pub bpm: Option<f32>,
    /// Origem do BPM original.
    pub bpm_source: BpmSource,
    /// Confiança da estimativa (0..1); `None` quando o BPM foi informado.
    pub bpm_confidence: Option<f32>,
}
```

Comportamento:

- **`Player::open` / `open_with`**:
  - Com `options.bpm == None`, estimam o BPM antes de devolver o `Player`.
  - Nunca falham por causa da estimativa.
- **Aviso** (uma vez por abertura, só com `Unknown`):

  ```
  MOODULATOR[WARN]: BPM not detected (confidence {c:.2} < 0.30); pass `bpm` in PlayerOptions to use set_bpm
  ```

- **`set_bpm(alvo)`**:
  - Com `Given` ou `Detected`: `set_speed(alvo / original)`, com os limites de hoje.
  - Com `Unknown`: `Err(MoodError::BpmUnknown)`.
- **Display de `BpmUnknown`**:

  ```
  original BPM unknown (not given and not detected with confidence): pass `bpm` in PlayerOptions to use set_bpm
  ```

- **Regras da estimativa**:
  - Faixa: 60–200 BPM.
  - Preferência suave por 120 BPM (σ = 1 oitava) entre candidatos de metade e dobro.
  - Limiar de confiança: 0,30.
  - Precisa de ≥ 10 s do primeiro ao último trecho com som.
  - Determinística.

## Python (`moodulator`)

```python
class BpmSource:
    Given: BpmSource
    Detected: BpmSource
    Unknown: BpmSource

class Status:
    bpm: Optional[float]            # original × velocidade, se conhecido
    bpm_source: BpmSource
    bpm_confidence: Optional[float] # None quando informado
```

- `Player.set_bpm` com `Unknown` → `BpmUnknownError`, com a mensagem acima.
- `BpmSource` compara com `==` e tem `__repr__`, como `PlaybackState`.
- O `.pyi`, o `__all__` e o `test_api.py` incluem `BpmSource`.
