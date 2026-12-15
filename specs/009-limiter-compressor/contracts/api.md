# Contrato da API: Limitador e compressor (009)

## Rust (`moodulator::player`)

```rust
pub const COMPRESSION_MIN: f32 = 0.0;
pub const COMPRESSION_MAX: f32 = 1.0;

impl Player {
    /// Compressão, 0.0..=1.0: 0 = desligada (som original), 1 = bem comprimida
    /// (partes baixas e altas mais próximas). Limiar, razão e compensação de
    /// nível andam juntos. Rampa de 200 ms. Atua antes do volume.
    /// Fora da faixa: limita e avisa uma vez. NaN/infinito: ignora e avisa.
    pub fn set_compression(&self, amount: f32);
}

pub struct PlayerOptions {
    // ...
    /// Compressão inicial, 0.0..=1.0 (padrão 0.0).
    pub compression: f32,
}

pub struct Status {
    // ...
    pub compression_target: f32,
    /// Compressão efetiva (com rampa).
    pub compression: f32,
    pub compression_clamps: u64,
    /// Quanto a compressão está reduzindo agora, em dB (≥ 0; sem contar a compensação).
    pub compression_reduction_db: f32,
    /// Quanto o limitador está reduzindo agora, em dB (≥ 0). > 0 = a saída
    /// chegaria acima de 0 dBFS (ex.: volume alto demais).
    pub limiter_reduction_db: f32,
}
```

- `open_with` com `compression` fora de 0..1 ou não finito → `MoodError::InvalidOption`.
- O limitador não tem API: sempre ligado, teto `min(1, max_volume)` (D-46). Acrescenta 2 ms fixos de atraso.
- `Finished` chega 2 ms mais tarde (esvaziar o atraso do limitador).

## Python (`moodulator`)

```python
player.set_compression(0.7)
md.PlayerOptions(compression=0.5)
s = player.status()
s.compression_target, s.compression, s.compression_clamps
s.compression_reduction_db, s.limiter_reduction_db
```

Mesmos nomes, tipos e regras (D-36); `moodulator.pyi` atualizado.

## Demo

```text
tecla c   alterna a compressão 0 ↔ 0,7
```

HUD: `compression 0.70 (now 0.70) GR 3.1 dB  limiter 0.0 dB`.
