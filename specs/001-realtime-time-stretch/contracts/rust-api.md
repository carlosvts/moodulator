# Contrato: API Rust do marco 2

Provisória: a API definitiva é do marco 3 (D-13).

```rust
// moodulator::stretch
#[derive(Clone)]
pub struct Speed { /* Arc<AtomicU32> */ }

impl Speed {
    pub const MIN: f32 = 0.25;
    pub const MAX: f32 = 4.0;
    pub fn new(initial: f32) -> Self;   // valida como set(); inválido → 1.0
    pub fn set(&self, value: f32);      // ignora NaN/inf/<=0; clamp [MIN, MAX]
    pub fn get(&self) -> f32;           // alvo atual
}

// moodulator::player
pub fn play_file(path: &str);                          // inalterado (velocidade 1.0)
pub fn play(audio: RawAudio);                          // inalterado (velocidade 1.0)
pub fn play_file_with_speed(path: &str, speed: Speed); // bloqueia até o fim
pub fn play_with_speed(audio: RawAudio, speed: Speed); // bloqueia até o fim
```

Garantias: `set` é seguro de chamar de qualquer thread, a qualquer taxa, sem bloquear.
