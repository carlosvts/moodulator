# Data Model: 005-hand-speed-demo

Tudo em memória, durante a execução. Nada é gravado (FR-015, PRIV-001/003).

| Entidade | Campos | Onde vive | Regras |
|---|---|---|---|
| Quadro | imagem BGR, `t` (s) | laço da demo; descartado a cada iteração | nunca escrito em disco nem enviado |
| Leitura da mão | `h` 0..1 (0 = embaixo) ou `None`; `confidence` 0..1 | laço | `None` quando o MediaPipe não acha mão (limiar 0,5) |
| Estado do controle | `h` suavizado, `last_seen_t`, filtro One Euro | `HandSpeedController` | ver transições abaixo |
| Mapeamento | `SPEED_MIN=0.5`, `SPEED_MAX=2.0`, `2 ** (2h − 1)` | `control.py` | sempre dentro de [0,5, 2,0] ⊂ [0,25, 4,0] do core |
| Medição | listas de tempos por etapa (`read`, `detect`, `send`, `total`) | laço (só com `--timing`) | só números; resumo p50/p95/máx ao sair |

## Transições do controle

```text
            mão válida                       sem mão ≤ 0,5 s
 Seguindo ─────────────▶ Seguindo   Seguindo ───────────────▶ Segurando (h fixo)
 Segurando ── mão válida ──▶ Seguindo (filtro recomeça do h atual)
 Segurando ── > 0,5 s ──▶ Voltando (h → 0,5 linear em 2 s)
 Voltando  ── mão válida ──▶ Seguindo (sem salto)
 Voltando  ── h = 0,5 ──▶ Neutro (velocidade 1,0)
```

## Estado da lib observado

A cada quadro: `player.status().state`. `DeviceLost` → a demo mostra o aviso e para de chamar `set_speed` (AUD-003).
