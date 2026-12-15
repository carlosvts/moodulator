# Quickstart: validar a máquina de estados (010)

Pré-requisitos: WSL ou Linux com `.venv` ativo, `maturin` e `pytest` (como no 004); música em `musics/i-wish-you-love.mp3`.

## 1. Build e testes

```sh
maturin develop --release -m moodulator-py/Cargo.toml
pytest moodulator-py/tests demo/tests
cargo test
```

Esperado:
- `import moodulator` igual a antes (`test_api.py`, com as constantes novas);
- `test_mood.py` cobre SC-001..SC-006 com relógio e player falsos;
- `cargo test` continua verde.

## 2. Exemplo sem câmera (SC-001, SC-002, SC-009)

```sh
python moodulator-py/examples/mood_demo.py musics/i-wish-you-love.mp3
```

Esperado:
- nos trechos de ruído, nenhuma troca;
- "agitado" firme troca em ~1 s;
- o silêncio volta ao neutro em ~2 s (respeitado o mínimo de 3 s);
- as trocas impressas com motivo e instante, e as transições soam graduais.

## 3. Demo da mão (SC-008)

```sh
python demo/hand_speed.py --music musics/i-wish-you-love.mp3
python demo/hand_speed.py --music musics/i-wish-you-love.mp3 --video demo/videos/mao.mp4 --timing
```

Esperado:
- `1/2/3` escolhem calmo, alegre e agitado; `0` volta ao neutro automático;
- a janela mostra `mood <estado> (manual|auto) <transição>`;
- os gestos continuam mudando o som em cima do humor;
- quadro → comando com p50 ≤ 100 ms.

## Resultado

Medido no WSL (Ubuntu, WSLg), 2026-12-15.

| Critério | Como | Resultado |
|---|---|---|
| SC-001 histerese | `test_firm_estimate_switches_after_confirm`, `test_noise_between_thresholds_never_switches`; `mood_demo.py` | troca em 1 s ± 1 quadro; ruído ±0,15 por 60 s (no neutro e dentro de um estado): 0 trocas; no exemplo, trechos de ruído sem troca |
| SC-002 sem estimativas | `test_no_estimates_returns_to_neutral_in_two_seconds`, `test_min_stay_delays_no_estimates` | neutro em 2 s ± 1 quadro (ou no fim dos 3 s mínimos) |
| SC-003 sem saltos | `test_transition_steps_are_bounded_and_end_on_time`, `test_switch_mid_transition_starts_from_current_values` | passo ≤ 1,5× o linear; transição termina em 2 s ± 1 quadro; troca no meio parte dos valores atuais |
| SC-004 determinismo | `test_same_script_same_result` | trocas e envios idênticos |
| SC-005 tempo | `test_update_is_fast` (10 estados, 5 rótulos/quadro, 60 s; menor de 3 execuções por quadro); `mood_demo.py` | pior quadro 0,017 ms (p50 0,009 ms); no exemplo com player real, pior 0,495 ms (inclui o agendador do WSL) |
| SC-006 faixas | `test_extreme_combinations_never_leave_the_player_range`, `test_with_real_player` | 0 clamps no player falso e no real |
| SC-007 exemplo curto | README do binding | 14 linhas de usuário (estados + laço) |
| SC-008 demo | vídeo sintético `--timing`: p50 15 ms (envio + máquina 0,1 ms; o resto é a detecção da mão); HUD com a linha `mood` | teclas ao vivo **pendentes (T029, Fedora)** |
| SC-009 escuta | `mood_demo.py` | escuta do Carlos ok (T027) |

Observações:

- O teste de tempo pega o menor de 3 execuções por quadro: no WSL há picos isolados de até ~1,7 ms que vêm de preempção do sistema, não do código (mediana 10 µs).
- O pacote misto foi conferido também como wheel instalada num venv novo (`import moodulator`, `moodulator.mood`); `__pycache__` fica fora da wheel.
- `cargo test`: 96 passed, 5 ignored; `pytest moodulator-py/tests demo/tests`: 127 passed.
