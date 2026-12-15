# Contrato: demo `hand_speed` (005)

## Linha de comando

```text
python demo/hand_speed.py --music <arquivo> [--camera N | --video <arquivo>] [--loop-video] [--timing]
```

| Opção | Padrão | Efeito |
|---|---|---|
| `--music` | obrigatório | música tocada em loop, `max_volume=0.8` (AUD-001) |
| `--camera N` | `0` | webcam `/dev/videoN` |
| `--video` | — | arquivo de vídeo no lugar da câmera (exclusivo com `--camera`) |
| `--loop-video` | desligado | recomeça o vídeo no fim em vez de sair |
| `--timing` | desligado | mede por etapa e imprime o resumo ao sair |

Saídas: código 0 ao sair normalmente; ≠ 0 com mensagem se a câmera/vídeo/música/modelo não abrir (FR-010). Mensagens da demo com prefixo `[demo]`; as da lib continuam `MOODULATOR[...]`.

Teclas na janela: **espaço** pausa/retoma; **q** ou **Esc** sai; fechar a janela sai; Ctrl+C no terminal sai.

## Módulo de lógica `demo/control.py` (puro, sem câmera nem áudio)

```python
SPEED_MIN, SPEED_MAX = 0.5, 2.0

def palm_height(landmarks) -> float: ...
    # landmarks: 21 pontos normalizados (x, y); devolve h em 0..1 (0 = embaixo), com margem 0,15

def height_to_speed(h: float) -> float: ...
    # 2 ** (2h - 1), limitado a [SPEED_MIN, SPEED_MAX]

class OneEuroFilter:
    def __init__(self, min_cutoff=1.0, beta=0.5, d_cutoff=1.0): ...
    def __call__(self, t: float, x: float) -> float: ...   # t em segundos
    def reset(self, x: float, t: float) -> None: ...

class HandSpeedController:
    """Leitura da mão (ou None) + instante → velocidade a pedir."""
    HOLD_S = 0.5      # segura sem mão
    RETURN_S = 2.0    # volta até 1,0
    def update(self, t: float, h: float | None) -> float: ...
    @property
    def height(self) -> float: ...        # h suavizado atual
    @property
    def hand_visible(self) -> bool: ...
```

Determinismo: `update` só depende das entradas (sem relógio interno) → mesmo vídeo, mesmas velocidades (SC-007).
