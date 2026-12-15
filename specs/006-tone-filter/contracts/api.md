# Contrato: API do timbre (006)

## Rust (`moodulator::player`)

```rust
impl Player {
    /// Timbre, -1.0..=1.0 (0 = original; < 0 abafado; > 0 brilhante). Rampa de 200 ms.
    /// Fora da faixa: limita e avisa uma vez. NaN/inf: ignora e avisa. Parado: ignora e avisa.
    pub fn set_tone(&self, tone: f32);
    /// Ressonância (Q), 0.707..=4.0. Sem ganho líquido: o nível nunca passa do teto.
    /// Mesmas regras de faixa/NaN/parado.
    pub fn set_resonance(&self, q: f32);
}

pub struct PlayerOptions {
    // ...campos existentes...
    /// Timbre inicial, -1.0..=1.0. Padrão 0.0.
    pub tone: f32,
    /// Ressonância inicial, 0.707..=4.0. Padrão 0.707 (sem realce).
    pub resonance: f32,
}

pub struct Status {
    // ...campos existentes...
    pub tone_target: f32,
    pub tone: f32,          // atual (no meio da rampa)
    pub resonance: f32,     // pedida (já limitada)
    pub tone_clamps: u64,
    pub resonance_clamps: u64,
}

// Constantes públicas (para quem chama saber a faixa):
pub const TONE_MIN: f32 = -1.0;
pub const TONE_MAX: f32 = 1.0;
pub const RESONANCE_MIN: f32 = std::f32::consts::FRAC_1_SQRT_2;
pub const RESONANCE_MAX: f32 = 4.0;
```

`open_with` com `tone`/`resonance` fora da faixa ou não finitos → `Err(MoodError::InvalidOption)`.

## Python (`moodulator`)

```python
player.set_tone(x: float) -> None
player.set_resonance(q: float) -> None
PlayerOptions(*, max_volume=1.0, bpm=None, looping=False, rewind_on_end=False, tone=0.0, resonance=0.7071)
Status.tone_target: float; Status.tone: float; Status.resonance: float
Status.tone_clamps: int; Status.resonance_clamps: int
```

Erros: `PlayerOptions` inválido → `InvalidOptionError`. Stubs em `moodulator-py/moodulator.pyi`.

## Demo (`demo/hand_speed.py`)

```text
--no-tone     desliga o eixo horizontal (timbre fica 0)
```

HUD mostra `tone` atual. Ressonância fixa 1.0.
