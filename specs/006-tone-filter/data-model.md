# Data Model: 006-tone-filter

| Entidade | Campos | Onde vive | Regras |
|---|---|---|---|
| Pedido de timbre | `tone_target: AtomicF32` | `Shared` (Player → callback) | já limitado a -1..1 pelo `Player`; o engine limita de novo (SAFE-002) |
| Pedido de ressonância | `resonance_target: AtomicF32` | `Shared` | 0,707..4,0; limitado de novo no engine |
| Telemetria | `tone_now: AtomicF32` | `Shared` (callback → Player) | publicado a cada buffer |
| Limites | `tone_limit`, `resonance_limit: LimitTracker` | `Shared` (thread de quem chama) | aviso único por entrada no limite; contagem |
| Estado SVF | `ic1, ic2: f32` | `filter::Svf` | 1 por filtro por canal; zerado se não finito ou no seek |
| Coeficientes | `a1, a2, a3, k: f32` | `filter::Svf` | recalculados a cada 32 frames a partir das rampas |
| Tone filter | `lp: Vec<Svf>`, `hp: Vec<Svf>` (um por canal), `tone: Ramp`, `resonance: Ramp`, `comp`, `mix`, contador de bloco, `bypass` | `filter::ToneFilter` dentro do `Engine` | `Vec` alocados em `Engine::new` (fora do callback), nunca no callback; sem limite de canais |

## Cadeia por frame (no callback)

```text
wsola.next_sample() por canal
  → ToneFilter: lp = LP(x); wet = HP(lp)·comp; y = x·(1−m) + wet·m
  → × fade × volume
  → clamp ±1,0
```

## Derivados (a cada 32 frames)

```text
t = tone.current; q = resonance.current
m    = min(1, |t| / 0,05)
q_ef = 0,707 + (q − 0,707)·min(1, |t| / 0,25)
LP: fc = t<0 ? 20000·(0,01)^|t| : 20000     Q = t<0 ? q_ef : 0,707
HP: fc = t>0 ? 20·(100)^t       : 20        Q = t>0 ? q_ef : 0,707
fc ≤ 0,45·fs
comp = 1 / pico(q_ef)
```

## Demo

| Entidade | Campos | Regras |
|---|---|---|
| Eixo genérico | One Euro + limite 3/s + segurar 0,5 s + voltar em 2 s ao neutro | mesma lógica do `HandSpeedController` (005) |
| Eixo de timbre | `x` espelhado (câmera) → `tone = 2·clip((x−0,15)/0,70) − 1` | neutro 0; `--no-tone` → sempre 0 |
