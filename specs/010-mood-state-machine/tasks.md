---
description: "Task list for 010-mood-state-machine"
---

# Tasks: Máquina de estados de humor (010-mood-state-machine)

**Input**: `specs/010-mood-state-machine/` (plan.md, spec.md, research.md, data-model.md, contracts/api.md, quickstart.md)

**Tests**: pedidos pelos SCs (SC-001..SC-006 por teste, com relógio e player falsos); tarefas HRI obrigatórias pelo kit.

**Regras**:
- sem dependência nova;
- o core de áudio não muda (só as constantes `SPEED_MIN/MAX` e o nome do módulo nativo);
- `import moodulator` e os testes existentes continuam iguais (FR-015);
- a máquina não usa thread nem temporizador (FR-009).

## Phase 1: Setup (pacote misto, constantes)

- [X] T001 Em `src/player.rs`, `pub const SPEED_MIN: f32 = Speed::MIN;` e `pub const SPEED_MAX: f32 = Speed::MAX;` (doc: faixa de `set_speed`), sem mudar o comportamento; `cargo test` verde [HRI:SAFE-001]
- [X] T002 Pacote misto (research R1):
  - `moodulator-py/pyproject.toml`: `[tool.maturin] module-name = "moodulator._core"`, `python-source = "python"`;
  - `moodulator-py/src/lib.rs`: `#[pymodule(name = "_core")]`, com as classes mantendo `module = "moodulator"`;
  - criar `moodulator-py/python/moodulator/__init__.py`: reexporta todos os nomes públicos de `moodulator._core` com `__all__` explícito, e `from . import mood`;
  - mover `moodulator-py/moodulator.pyi` → `moodulator-py/python/moodulator/_core.pyi`;
  - `py.typed`.
- [X] T003 Em `moodulator-py/src/lib.rs`, exportar `SPEED_MIN/MAX`, `TONE_MIN/MAX`, `RESONANCE_MIN/MAX`, `PITCH_MIN/MAX`, `REVERB_MIN/MAX`, `COMPRESSION_MIN/MAX` (de `moodulator::player`) e declará-los em `_core.pyi` e no `__all__` [HRI:SAFE-001]
- [X] T004 `maturin develop --release -m moodulator-py/Cargo.toml` + `pytest moodulator-py/tests demo/tests`, todos verdes antes de seguir. Em `moodulator-py/tests/test_api.py`, conferir as constantes (valores iguais aos do Rust) e que `moodulator.mood` existe; os nomes antigos continuam no módulo e nos stubs.

## Phase 2: Foundational (modelo, validação, segurança)

- [X] T005 Criar `moodulator-py/python/moodulator/mood.py`:
  - doc do módulo em português: spec 010, D-16/D-47; rótulos são estimativas do detector, não fatos sobre a pessoa; nada é guardado em disco;
  - tabela `_PARAMS` com, por parâmetro: setter, faixa, combinação (`"mul"`/`"add"`), ajuste neutro, interpolação (`"log"`/`"lin"`) e campo do status para o neutro, exatamente como em data-model.md (volume: faixa `0..max_volume`; ressonância: `status().resonance`).
  [HRI:PRIV-001] [HRI:PRIV-002] [HRI:SAFE-001]
- [X] T006 Em `mood.py`, dataclasses congeladas:
  - `MoodState(name, speed=None, volume=None, tone=None, resonance=None, pitch=None, reverb=None, compression=None)`: `__post_init__` exige nome não vazio e valores finitos dentro da faixa fixa (`ValueError` citando estado e parâmetro);
  - `MoodConfig(enter=0.6, exit=0.4, confirm=1.0, min_stay=3.0, no_estimates=2.0, transition=2.0)`: regras `0 < enter ≤ 1`, `0 ≤ exit < enter`, `confirm ≥ 0`, `min_stay ≥ 0`, `no_estimates > 0`, `transition ≥ 0`;
  - `ChangeReason(Enum)`: `ESTIMATE`, `BELOW_EXIT`, `NO_ESTIMATES`, `FORCED`;
  - `MoodChange(previous, current, reason, time)`;
  - `MoodStatus` com os campos de data-model.md.
  [HRI:FAIL-004] [HRI:SAFE-001] [HRI:AUD-004]
- [X] T007 Em `mood.py`, helper `_warn_once(key, msg)` que escreve `MOODULATOR[WARN]: msg` no stderr uma vez por chave (por instância) [HRI:FAIL-002]
- [X] T008 [P] Em `moodulator-py/tests/test_mood.py`, fixtures:
  - `FakeClock` (`t`, `advance(dt)`, `__call__`);
  - `FakePlayer`: grava cada `set_*` (nome, valor, t), tem `status()` com os `*_target` padrão, `resonance` e `max_volume` configurável, e contadores de clamp que sobem se um valor sair da faixa exportada;
  - `run(machine, clock, script, fps=30)`: aplica estimativas por quadro e devolve as trocas e os valores enviados.
- [X] T009 [P] Testes de definição em `test_mood.py`:
  - inválidos → `ValueError`: faixa, NaN, nome vazio, nome repetido, estado com o nome do neutro, `exit ≥ enter`, tempo negativo, volume > `max_volume` do player;
  - parâmetro desconhecido → `TypeError`.
  [HRI:FAIL-004] [HRI:SAFE-001]

## Phase 3: US1 — detector → humor (P1) 🎯 MVP

**Goal**: estimativas firmes trocam o estado; sem estimativas, volta ao neutro; valores-base enviados ao player.
**Independent test**: roteiros com relógio e player falsos (SC-001, SC-002).

- [X] T010 [US1] `MoodMachine.__init__(player, states, neutral="neutral", *, config=MoodConfig(), clock=time.monotonic)`:
  - lê `player.status()` uma vez para os neutros e o `max_volume`; não chama `set_*`;
  - `neutral` é um `MoodState` ou o nome de um estado vazio;
  - `controlled` = parâmetros que algum estado define;
  - valor neutro = o do neutro ou o do player;
  - estados que não definem um parâmetro controlado usam o neutro (FR-003).

  Começa no neutro, automática, transição em 1.
- [X] T011 [US1] `observe(label, confidence)`:
  - rótulo desconhecido → `unknown_labels += 1` e `_warn_once` por rótulo;
  - não finita → `invalid_estimates += 1` e aviso único;
  - fora de 0..1 → limitada;
  - guarda `(conf, clock())`;
  - não envia nada.
  [HRI:SIG-001] [HRI:FAIL-002]
- [X] T012 [US1] `update()` — regras do R3:
  - lê `now = clock()` uma vez; `now ≤ último` → devolve `None` sem fazer nada;
  - estimativas válidas = idade ≤ `no_estimates`; confiança do atual = a sua estimativa válida, ou 0;
  - candidato = rótulo ≠ atual, ≥ `enter`, > confiança do atual; o de maior confiança vence; empate mantém o candidato, senão vale a ordem de definição;
  - `candidate_since` zera ao trocar de candidato;
  - troca `ESTIMATE` com candidato firme há `confirm` s e `min_stay` cumprido;
  - senão, `BELOW_EXIT` se o atual ≠ neutro ficou < `exit` por `confirm` s e `min_stay` cumprido;
  - senão, `NO_ESTIMATES` se não há nenhuma estimativa válida, atual ≠ neutro e `min_stay` cumprido;
  - no máximo uma troca por `update`; nada disso roda em modo manual.

  Devolve a `MoodChange` ou `None`; guarda `last_change`.
  [HRI:SIG-001] [HRI:SAFE-003] [HRI:FAIL-001] [HRI:AUD-003] [HRI:TIM-001] [HRI:TIM-003] [HRI:CTRL-003]
- [X] T013 [US1] Envio (R7): `update()` calcula o valor final de cada parâmetro controlado e chama `player.set_*` só se ele mudou mais que 1e-6 desde o último envio (ou na primeira vez); não captura nem lança por estado do player [HRI:FAIL-003] [HRI:SAFE-001]
- [X] T014 [P] [US1] Testes em `test_mood.py`:
  - (a) "agitado" 0,8 a 30 por segundo → troca em 1 s ± 1 quadro, motivo `ESTIMATE` (SC-001);
  - (b) ruído ±0,15 em torno de 0,5 por 60 s, semente fixa → 0 trocas (SC-001);
  - (c) no estado, confiança 0,5 → continua; < 0,4 por 1 s → `BELOW_EXIT`;
  - (d) sem estimativas → neutro em 2 s ± 1 quadro, ou no fim do `min_stay` se vier depois (SC-002);
  - (e) troca bloqueada antes de 3 s no estado;
  - (f) dois rótulos acima de `enter` → vence o maior; empate mantém o candidato;
  - (g) troca de A direto para B;
  - (h) estado sem reverb → reverb vai ao neutro; parâmetro que nenhum estado define nunca é enviado;
  - (i) rótulo desconhecido e NaN contados, aviso único (capsys);
  - (j) tempo parado → `None`, nada enviado.
  [HRI:SIG-001] [HRI:SAFE-003] [HRI:FAIL-001] [HRI:FAIL-002] [HRI:AUD-003] [HRI:TIM-001] [HRI:TIM-003]

## Phase 4: US2 — trocas suaves e estáveis (P1)

**Goal**: toda troca é gradual, mesmo no meio de outra; resultado determinístico.
**Independent test**: passo máximo entre atualizações, transição interrompida, determinismo (SC-003, SC-004).

- [X] T015 [US2] Transição (R5):
  - na troca, `start_values` = base atual (onde a transição está) e `end_values` = base do novo estado; `t0 = now`;
  - `p = clamp((now − t0)/transition)` e `s = 3p² − 2p³`;
  - velocidade, tom e ressonância interpolam em log; o resto é linear;
  - `transition == 0` → vai direto ao fim;
  - `status().transition` = `p`.
  [HRI:SAFE-002] [HRI:AUD-002] [HRI:TIM-003]
- [X] T016 [P] [US2] Testes:
  - (a) em cada parâmetro, o passo entre atualizações a 30 por segundo é ≤ 1,5× o passo linear (diferença total / (transition·30)), na escala de interpolação (SC-003);
  - (b) a transição termina em 2 s ± 1 quadro;
  - (c) troca no meio da transição começa dos valores atuais, sem salto maior que o limite de (a);
  - (d) mesmo roteiro duas vezes → listas de trocas e de envios idênticas (SC-004);
  - (e) relógio que pula 10 s → transição em 1, sem erro;
  - (f) `transition=0` → valor final na hora.
  [HRI:SAFE-002] [HRI:AUD-002] [HRI:TIM-003]

## Phase 5: US3 — mão e humor juntos (P2)

**Goal**: ajuste do código combinado com a base, sempre dentro da faixa.
**Independent test**: base + ajuste no player falso; contadores de clamp em 0 (SC-006).

- [X] T017 [US3] `adjust(param, value)` (R6):
  - nome fora dos 7 → `ValueError`;
  - não finito, ou ≤ 0 num multiplicativo → `invalid_adjustments += 1` e aviso único;
  - senão guarda e inclui o parâmetro em `controlled` (neutro do player se nenhum estado o define);
  - no `update`, final = base × ajuste ou base + ajuste, limitado à faixa (volume a `0..max_volume`).
  [HRI:SIG-003] [HRI:SAFE-001] [HRI:FAIL-002]
- [X] T018 [P] [US3] Testes:
  - (a) ajuste neutro → base; ajuste × e + → valor esperado;
  - (b) ajuste de parâmetro sem estado → neutro combinado;
  - (c) combinações extremas (base no limite × ajuste 4, + ajuste 1) em todos os parâmetros, com `max_volume` 0,8 → nenhum clamp no player falso (SC-006);
  - (d) ajuste NaN e 0 multiplicativo ignorados e contados.
  [HRI:SIG-003] [HRI:SAFE-001] [HRI:AUD-001]

## Phase 6: US4 — ver e controlar (P2)

**Goal**: forçar, devolver o automático, status legível.
**Independent test**: `go`/`release` com estimativas chegando; `str(status())`.

- [X] T019 [US4] `go(state)`:
  - estado inexistente → `ValueError`;
  - mesmo estado → só `manual = True`, devolve `None`;
  - senão troca na hora (`FORCED`), inicia a transição, `manual = True`, `entered_at = now`, e devolve a troca.

  `release()`: `manual = False`, zera o candidato e o `below_since`. Propriedade `state`.
  [HRI:SIG-002] [HRI:CTRL-001] [HRI:TIM-002]
- [X] T020 [US4] `status()` → `MoodStatus`: confianças só das válidas, `candidate_for`, valores finais, contadores e `last_change`. `__str__` gera uma linha como a do contrato. A docstring diz que são estimativas.
  [HRI:CTRL-002] [HRI:CTRL-003]
- [X] T021 [P] [US4] Testes:
  - (a) `go("calmo")` → troca na hora, motivo `FORCED`, estimativas fortes de outro rótulo por 10 s não trocam;
  - (b) `release()` → as regras voltam (sem estimativas → neutro);
  - (c) `go` inexistente → `ValueError`;
  - (d) `status()` e `str()` têm estado, modo, candidato, confianças, transição e motivo;
  - (e) `go()` devolve a troca e o `update()` seguinte não a repete.
  [HRI:SIG-002] [HRI:CTRL-001] [HRI:CTRL-002] [HRI:CTRL-003] [HRI:TIM-002]

## Phase 7: US5 — exemplo e demo (P3)

**Goal**: ouvir sem câmera; teclas na demo, com gestos em cima.
**Independent test**: rodar o exemplo; vídeo sintético na demo.

- [X] T022 [US5] `moodulator-py/examples/mood_demo.py <música>`:
  - estados calmo/alegre/agitado (os mesmos da demo);
  - roteiro de ~50 s a 30 por segundo com ruído de semente fixa (R13);
  - imprime cada troca (instante, de → para, motivo) e `str(status())` a cada 1 s, e o pior tempo de `observe`+`update` no fim (SC-005);
  - volume moderado.
  [HRI:EVAL-001] [HRI:AUD-006] [HRI:TIM-004]
- [X] T023 [US5] Em `demo/control.py`:
  - `MOOD_STATES` (calmo: velocidade 0,85, timbre −0,3, reverb 0,5; alegre: velocidade 1,1, tom 2**(2/12), timbre 0,2; agitado: velocidade 1,25, timbre 0,4, compressão 0,7);
  - `MOOD_KEYS = {"1": "calmo", "2": "alegre", "3": "agitado"}` e `MOOD_NEUTRAL = "neutro"`;
  - teste em `demo/tests/test_control.py`: estados válidos, e neutro + ajustes (velocidade × altura, timbre + x, tom × pinça, reverb + segunda mão, compressão + tecla) = valores enviados hoje.
  [HRI:AUD-006] [HRI:SAFE-001]
- [X] T024 [US5] Em `demo/hand_speed.py`:
  - cria `MoodMachine(player, MOOD_STATES, MOOD_NEUTRAL)`;
  - os gestos e a tecla `c` viram `mood.adjust(...)`; `mood.update()` uma vez por quadro, respeitando `DeviceLost` como hoje;
  - teclas `1/2/3` → `go`; `0` → `go(neutro)` + `release()`;
  - linha no HUD `mood <estado> (manual|auto) <p>%` e ajuda `1/2/3: mood  0: auto`;
  - pausa, stop e captura inalterados.
  [HRI:SIG-002] [HRI:SIG-003] [HRI:CTRL-001] [HRI:CTRL-002] [HRI:PRIV-003] [HRI:TIM-004]

## Phase 8: Verificação HRI

- [X] T025 Teste de desempenho em `test_mood.py`: 10 estados, 5 rótulos por quadro, 60 s a 30 por segundo, relógio e player falsos → pior `observe`+`update` por quadro ≤ 1 ms (SC-005) [HRI:TIM-004]
- [X] T026 Teste com player real em `test_mood.py` (pula sem dispositivo): `go("agitado")` → em ~2,3 s, `status()` do player com os alvos do estado e clamps em 0; o player parado depois → `update()` não lança [HRI:FAIL-003] [HRI:SAFE-001] [HRI:AUD-001]
- [X] T027 Rodar `mood_demo.py` no WSL: trocas impressas como no roteiro (nenhuma no ruído), pior chamada ≤ 1 ms; escuta do Carlos (SC-009: graduais, sem estalo, sem "piscar") [HRI:EVAL-001] [HRI:EVAL-002] [HRI:AUD-002] [HRI:AUD-003] [HRI:AUD-005]
- [X] T028 Demo com vídeo sintético `--timing`: p50 quadro → comando ≤ 100 ms; HUD com a linha `mood` [HRI:TIM-004] [HRI:AUD-004] [HRI:PRIV-003]
- [ ] T029 Demo ao vivo no Fedora (Carlos): SC-008 (teclas 10 de 10; gestos continuam agindo em cima do humor) [HRI:SIG-002] [HRI:EVAL-002] [HRI:EVAL-003] [HRI:AUD-005]
- [X] T030 Conferir:
  - PRIV-001/002: a máquina só guarda as estimativas recentes, em memória; o doc do módulo e o README orientam sobre consentimento;
  - PRIV-003: a demo continua sem gravar ou enviar nada;
  - CTRL-001: `go`, `release`, pausa e stop funcionam, e parar de chamar `update()` congela.
  [HRI:PRIV-001] [HRI:PRIV-002] [HRI:PRIV-003] [HRI:CTRL-001]
- [X] T031 Fechar EVAL-003: tabela SC-001..SC-009 em `quickstart.md` ("Resultado"); SC-007 = o exemplo do README com ≤ 20 linhas de usuário [HRI:EVAL-003]

## Phase 9: Polish

- [X] T032 `cargo fmt --all --check`, `cargo clippy --all-targets` (e `-p moodulator-py`), `cargo test`, `maturin develop --release`, `pytest moodulator-py/tests demo/tests`; reportar resultados reais
- [X] T033 [P] Docs:
  - `moodulator-py/README.md`: seção "Máquina de estados" com exemplo curto e tabela base + ajuste (FR-017);
  - `README.md`: feature e exemplo;
  - `demo/README.md`: teclas 1/2/3/0;
  - `docs/arquitetura.md`: pacote misto, `mood.py`;
  - `docs/marcos.md`: linha 010;
  - `docs/escopo_mvp.md`: máquina de estados feita.
- [X] T034 Marcar tarefas `[X]` e registrar fricções do kit em `docs/feedback-speckit.md`, se houver

## Dependencies

- Setup (T001–T004) → Foundational (T005–T009) → US1 (T010–T014) → US2 (T015–T016) → US3 (T017–T018) → US4 (T019–T021) → US5 (T022–T024) → Verificação → Polish.
- T024 (demo) depende de T017 (`adjust`) e T019 (`go`/`release`).
- T002 tem de passar no T004 antes de qualquer arquivo novo no pacote.

## Parallel examples

- Foundational: T008 e T009 depois de T006.
- Testes de cada história ([P]) depois da implementação dela, em paralelo com o começo da próxima.
- T022 e T023 juntos.

## Implementation strategy

MVP = Phases 1–3: pacote misto e constantes, depois estimativas → estado → valores-base no player. Em seguida vêm transição, ajustes, controle e status, exemplo e demo, verificação e docs.
