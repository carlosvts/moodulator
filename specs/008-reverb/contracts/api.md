# Contrato da API: Reverb (008)

## Rust (`moodulator::player`)

```rust
pub const REVERB_MIN: f32 = 0.0;
pub const REVERB_MAX: f32 = 1.0;

impl Player {
    /// Reverb, 0.0..=1.0: 0 = seco (som original), 1 = sala grande e bem molhada.
    /// Tamanho da sala e mistura sobem juntos. Rampa de 200 ms.
    /// Fora da faixa: limita e avisa uma vez. NaN/infinito: ignora e avisa.
    /// Pausa congela a cauda; seek/rewind a apagam; no fim da música a cauda
    /// soa até sumir antes de Finished.
    pub fn set_reverb(&self, amount: f32);
}

pub struct PlayerOptions {
    // ...
    /// Reverb inicial, 0.0..=1.0 (padrão 0.0).
    pub reverb: f32,
}

pub struct Status {
    // ...
    pub reverb_target: f32,
    /// Reverb efetivo (com rampa).
    pub reverb: f32,
    pub reverb_clamps: u64,
}
```

`open_with` com `reverb` fora de 0..1 ou não finito → `MoodError::InvalidOption`.

## Python (`moodulator`)

```python
player.set_reverb(0.6)
md.PlayerOptions(reverb=0.3)
s = player.status(); s.reverb_target, s.reverb, s.reverb_clamps
```

Mesmos nomes, tipos e regras (D-36); `moodulator.pyi` atualizado.

## Demo

```text
--no-reverb   desliga a segunda mão (reverb fica 0)
```

A janela mostra a mão principal ("1"), a segunda ("2") e o reverb.
