# Contrato: API do tom (007)

## Rust (`moodulator::player`)

```rust
impl Player {
    /// Tom como razão de frequência, 0.5..=2.0 (±12 semitons; 1.0 = original;
    /// 2.0 = uma oitava acima). Não muda a velocidade. Rampa de 200 ms.
    /// Fora da faixa: limita e avisa uma vez. NaN/inf: ignora e avisa. Parado: ignora e avisa.
    /// Se velocidade ÷ tom sair de 0.25..=4.0, a velocidade vence: o tom efetivo
    /// (Status::pitch) é limitado e um aviso é emitido uma vez.
    pub fn set_pitch(&self, ratio: f32);
}

pub struct PlayerOptions {
    // ...campos existentes...
    /// Tom inicial, 0.5..=2.0. Padrão 1.0.
    pub pitch: f32,
}

pub struct Status {
    // ...campos existentes...
    pub pitch_target: f32, // pedido (já limitado à faixa)
    pub pitch: f32,        // efetivo: com rampa e com a regra de conflito
    pub pitch_clamps: u64, // pedidos fora da faixa ou inválidos
}

pub const PITCH_MIN: f32 = 0.5;
pub const PITCH_MAX: f32 = 2.0;
```

`open_with` com `pitch` fora da faixa ou não finito → `Err(MoodError::InvalidOption)`.

Para semitons: `ratio = 2f32.powf(semitons / 12.0)`.

## Python (`moodulator`)

```python
player.set_pitch(ratio: float) -> None
PlayerOptions(*, ..., pitch=1.0)
Status.pitch_target: float; Status.pitch: float; Status.pitch_clamps: int
```

Erros: `PlayerOptions(pitch=3.0)` em `open_with` → `InvalidOptionError`. Stubs em `moodulator-py/moodulator.pyi`.

## Demo (`demo/hand_speed.py`)

```text
--no-pitch    desliga a pinça (tom fica 1.0)
```

HUD mostra o tom (razão e semitons).
