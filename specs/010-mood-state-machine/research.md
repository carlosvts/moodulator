# Research: Máquina de estados de humor (010)

Decisões técnicas do plano. As escolhas de projeto (pacote, composição, aviso de troca, estados da demo, faixas) foram confirmadas pelo Carlos em 2026-12-15 (D-47).

## R1 — Empacotamento: pacote misto no maturin

- **Decision**: layout misto. O módulo nativo vira `moodulator._core` (`[tool.maturin] module-name = "moodulator._core"`, `python-source = "python"`, `#[pymodule(name = "_core")]`). Em `moodulator-py/python/moodulator/` ficam `__init__.py` (reexporta tudo de `_core`, com `__all__`), `mood.py`, `_core.pyi` (o `moodulator.pyi` atual, movido) e `py.typed`. As classes nativas mantêm `module = "moodulator"`, então `repr` e `moodulator.Player` continuam iguais.
- **Rationale**: é o layout documentado do maturin para Python + Rust; um pacote só (D-47); `import moodulator` não muda.
- **Alternatives**: pacote Python separado (dois pacotes para instalar, contra a D-47); `mood` escrito em Rust (contra a D-16).

## R2 — Faixas dos parâmetros vindas do binding

- **Decision**: o binding exporta `SPEED_MIN/MAX`, `TONE_MIN/MAX`, `RESONANCE_MIN/MAX`, `PITCH_MIN/MAX`, `REVERB_MIN/MAX`, `COMPRESSION_MIN/MAX`. Para isso o `player.rs` ganha `pub const SPEED_MIN/MAX` (reexportando `Speed::MIN/MAX`, hoje `pub(crate)`). O volume usa `0..status().max_volume`.
- **Rationale**: fonte única; útil para qualquer usuário (só adição à API).
- **Alternatives**: copiar no `mood.py` com teste de conferência (duplica números).

## R3 — Regras de troca (histerese)

- Cada rótulo guarda a última estimativa `(confiança, instante)`; ela vale enquanto tiver no máximo `no_estimates` s (2 s). Confiança do estado atual = estimativa válida do seu rótulo, ou 0.
- **Candidato**: rótulo ≠ estado atual, com estimativa válida ≥ `enter` e maior que a confiança do estado atual; entre vários, o de maior confiança; empate mantém o candidato atual, senão a ordem de definição. Trocar de candidato zera a contagem.
- **Entrada**: candidato firme por `confirm` s **e** `min_stay` s desde a última troca → troca, motivo `ESTIMATE`.
- **Saída**: estado atual ≠ neutro com confiança < `exit` por `confirm` s, e `min_stay` cumprido → neutro, motivo `BELOW_EXIT`.
- **Sem estimativas**: nenhuma estimativa válida de nenhum rótulo, estado ≠ neutro, `min_stay` cumprido → neutro, motivo `NO_ESTIMATES` (as estimativas expiram em 2 s, então isso acontece 2 s após a última).
- O nome do neutro também pode ser um rótulo (um detector pode estimar "neutro").
- No máximo uma troca por `update()`. Prioridade: candidato > saída > sem estimativas.
- **Modo manual** (`go`): nenhuma das regras acima roda; as estimativas continuam guardadas e visíveis. `release()` volta ao automático e zera as contagens; o `min_stay` passa a contar do `go`.

## R4 — Relógio e atualização

- **Decision**: `MoodMachine(..., clock=time.monotonic)`. `observe()` e `go()` carimbam com `clock()`; `update()` lê `clock()` uma vez. Tempo que não avança (≤ último) → `update()` não faz nada e devolve `None`. Sem thread nem temporizador (FR-009).
- **Rationale**: testes com um relógio falso, determinísticos (SC-004); a demo usa o relógio real.

## R5 — Transição

- **Decision**: a cada troca, guarda os valores-base atuais (onde a transição está) como início e os do novo estado como fim; progresso `p = (t − t0) / transition`, limitado a 0..1, com curva *smoothstep* `3p² − 2p³`.
- Velocidade, tom e ressonância interpolam na escala logarítmica (razões: subir de 0,5 a 1 soa como de 1 a 2). Volume, timbre, reverb e compressão interpolam de forma linear.
- A inclinação máxima da smoothstep é 1,5× a da reta: esse é o limite do SC-003, medido na escala de interpolação de cada parâmetro.
- Relógio que pula (ex.: processo parado): `p` vai a 1 e a transição termina de uma vez; quem suaviza o som é a rampa do próprio player (~200 ms), sem estalo. Isso ajusta o edge case da spec (lá dizia "sem saltos maiores que um passo").
- `transition = 0`: o valor final vai direto na troca.

## R6 — Base + ajuste

- **Decision** (Carlos): multiplicam (ajuste neutro 1,0): velocidade, tom, volume, ressonância. Somam (ajuste neutro 0): timbre, reverb, compressão.
- `adjust(param, value)`; o valor final é limitado à faixa (R2). Ajuste NaN/infinito → ignorado, aviso único, contagem. Ajuste multiplicativo ≤ 0 → inválido.
- Um parâmetro passa a ser controlado se algum estado o define ou se recebeu um ajuste.
- Valor neutro de cada parâmetro: o do estado neutro, ou o do player na criação (`*_target` do status; ressonância: `status().resonance`).

## R7 — Envio ao player

- **Decision**: no `update()`, calcula o valor final de cada parâmetro controlado e chama `player.set_*` só se ele mudou mais que 1e-6 desde o último envio (ou na primeira vez). Com o player parado, terminado ou com dispositivo perdido, os `set_*` do player já ignoram com aviso: a máquina não trata nem lança nada.
- **Rationale**: evita 7 chamadas por quadro sem necessidade; cada `set_*` custa ~0,02 ms (009).

## R8 — Aviso de troca

- **Decision** (Carlos): `update()` devolve a `MoodChange` (de, para, motivo, instante) ou `None`. `go()` também devolve a `MoodChange` dele. `status().last_change` guarda a última.
- **Alternatives**: callback na criação; os dois juntos.

## R9 — Erros e avisos

- Definições inválidas (faixa, NaN, nome vazio ou repetido, volume > `max_volume`, `exit ≥ enter`, tempos negativos, neutro ausente) → `ValueError` na criação, com o estado e o parâmetro na mensagem. Parâmetro desconhecido → `TypeError` (keyword do construtor). `go()` com estado inexistente → `ValueError`.
- Estimativas e ajustes inválidos → aviso único no stderr, no mesmo formato do core (`MOODULATOR[WARN]: ...`), uma vez por rótulo ou tipo de erro, e contagem no status.

## R10 — Status

- `MoodStatus` (dataclass congelada): `state`, `manual`, `candidate`, `candidate_for`, `confidences` (só as válidas), `transition` (0..1), `values` (finais), `last_change`, `unknown_labels`, `invalid_estimates`, `invalid_adjustments`. O `__str__` gera uma linha legível. A docstring diz que os rótulos são estimativas.

## R11 — Desempenho

- `update()` percorre ≤ 10 rótulos e 7 parâmetros, em Python puro: bem abaixo de 1 ms. É medido num teste com 10 estados e 5 rótulos por quadro, 60 s a 30 por segundo, relógio falso e player falso (SC-005).

## R12 — Demo

- Estados (Carlos): `calmo` (velocidade 0,85, timbre −0,3, reverb 0,5), `alegre` (velocidade 1,1, tom 2^(2/12) ≈ 1,122, timbre +0,2), `agitado` (velocidade 1,25, timbre +0,4, compressão 0,7). O neutro não define nada: valores do player na abertura.
- Teclas `1/2/3` → `go(...)`; `0` → `go(neutro)` + `release()`. A demo não tem detector, então só as teclas trocam o humor.
- Os gestos viram ajustes: altura → velocidade (×), horizontal → timbre (+), pinça → tom (×), segunda mão → reverb (+), tecla `c` → compressão (+0 ou +0,7). No neutro o som é igual ao de hoje (1×a, 0+b, ...).
- Linha no HUD: `mood calmo (manual) 63%`, e a ajuda das teclas ganha `1/2/3: mood  0: auto`.

## R13 — Exemplo e testes

- `moodulator-py/examples/mood_demo.py <música>`: roteiro de ~50 s com ruído de semente fixa.
  - trecho sem estimativas;
  - "alegre" ruidoso em torno de 0,5, que não troca;
  - "agitado" firme a 0,8, que troca;
  - "agitado" ruidoso entre 0,45 e 0,55, que se mantém;
  - silêncio, que volta ao neutro;
  - "calmo";
  - `go`/`release`.
  O exemplo imprime cada troca e o status a cada 1 s.
- `moodulator-py/tests/test_mood.py`: player falso (grava os `set_*`, `status()` com alvos e `max_volume`) e relógio falso, sem áudio. Mais um teste com player real (pula sem dispositivo) e um teste das faixas exportadas (bater no extremo não gera clamp).
- `demo/tests`: os estados da demo são válidos e o neutro + ajustes reproduz os valores de hoje.
