# Data Model: 007-pitch-shift

| Entidade | Campos | Onde vive | Regras |
|---|---|---|---|
| Pedido de tom | `pitch_target: AtomicF32` | `Shared` (Player → callback) | já limitado a 0,5..2,0 pelo `Player`; o engine limita de novo e aplica a regra de conflito |
| Telemetria | `pitch_now: AtomicF32` | `Shared` (callback → Player) | tom efetivo (com rampa e conflito), publicado a cada buffer |
| Limites | `pitch_limit`, `pitch_conflict: LimitTracker` | `Shared` (thread de quem chama) | faixa: aviso + contagem (`pitch_clamps`); conflito: só aviso único por entrada |
| Fator do WSOLA | `pitch: f32` no `Wsola` | `stretch::Wsola` | `fator = speed_current / pitch`, limitado a 0,25..4; recebido do reamostrador antes de cada puxada |
| Reamostrador | `ring: Vec<f32>` (por canal, potência de 2 ≥ 4·H + 64), `write`, `read: f64`, `pitch: Ramp` (por amostra, 200 ms), `table: Vec<f32>`, `direct: bool`, `xfade: f32`, `xfade_step`, `draining`, `finished` | `resample::Resampler` dentro do `Engine` | tudo alocado em `Engine::new`; nada no callback |

## Cadeia por frame (callback)

```text
Resampler.next_frame(&mut wsola, frame):
  tom = ramp.tick()  (alvo = tom efetivo do buffer)
  wsola.set_pitch(tom)
  garante ring com dados até read + H (puxa frames do WSOLA; depois do fim, zeros)
  direto  = ring[read inteiro]
  sinc    = Σ h(k) · ring[k], |k − read| ≤ H(tom)
  saída   = mistura(direto, sinc, xfade)
  read   += tom
→ ToneFilter (006) → × fade × volume → clamp ±1,0
```

## Estados do reamostrador

```text
Direto (tom = 1, alvo = 1) --alvo ≠ 1--> Saindo (xfade 0→1, 10 ms) --> Reamostrando
Reamostrando --tom chegou a 1 e alvo = 1--> Entrando (xfade 1→0, 10 ms; read arredondado no fim) --> Direto
Qualquer --WSOLA terminou--> Drenando (alimenta zeros) --read passou do último dado--> Terminado
Qualquer --reset (seek/rewind)--> Direto/Reamostrando conforme o tom, buffer vazio
```

## Derivados

```text
fc = min(1, 1/tom) · 0,97
H(tom) = ceil(16 / fc)                (≤ 33)
alvo efetivo = clamp(pedido, v/4, v/0,25) ∩ [0,5, 2,0]   (v = velocidade pedida)
```

## Demo

| Entidade | Campos | Regras |
|---|---|---|
| Abertura da pinça | `o = |p4 − p8| / |p0 − p9|` | independe da distância à câmera |
| Eixo de tom | `SmoothedAxis(neutral=0,5)` sobre `v = clip((o − 0,15)/0,90)` | sem mão → volta a 0,5 com os outros eixos |
| Tom | `st = 24v − 12` (|st| < 1 → 0); `tom = 2^(st/12)` | `--no-pitch` → 1,0 |
