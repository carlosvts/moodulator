# Research: Limitador e compressor (009)

Decisões do Carlos no plano (2026-12-15): **lookahead de 2 ms**, **compressão antes do volume**, **tirar o clamp do reverb (008)**. Na implementação: **teto = `min(1, max_volume)`** (sem o clamp do reverb, o teto fixo em 0 dBFS quebrava o SC-003 do 008). O resto abaixo é proposta técnica para revisão.

## R1. Limitador: lookahead de 2 ms com ganho suavizado (Carlos)

- **Decision**: limitador de pico feed-forward com lookahead fixo `L = round(0,002 · fs)` frames (88 a 44,1 kHz, 96 a 48 kHz), escrito à mão em `src/limiter.rs`, sem crate.
  1. Para cada frame que entra: `need = min(1, 1/pico)`, com `pico` = maior |amostra| entre os canais (ligado em estéreo, FR-003).
  2. `hold` = mínimo de `need` nos últimos `L+1` frames (anel pré-alocado; varredura só quando há redução na janela, senão 1).
  3. `rel` = soltura: desce na hora para `hold`, sobe devagar (segura 10 ms, depois exponencial de 150 ms).
  4. `g` = média móvel de `rel` nos últimos `L+1` frames (soma corrida em f64).
  5. Sai o frame que entrou `L` frames atrás, multiplicado por `g`.
- **Por que garante o teto**: cada `rel[k]` da janela da média é ≤ `need` do frame que está saindo (a janela do mínimo cobre esse frame), então a média também é. A queda do ganho é uma rampa de 2 ms antes do pico, sem degrau (sem distorção nas batidas).
- **Identidade abaixo do teto**: sem pico na janela e `rel = 1`, o ganho é fixado em exatamente 1.0 (sem resíduo da soma corrida) → saída = entrada atrasada 2 ms, bit a bit (SC-001).
- **Alternatives considered**: sem lookahead (degrau de ganho em transientes = clique), clipper suave (THD 5–10 % num tom 6 dB acima, não bate SC-003). Carlos escolheu o lookahead.
- **Soltura**: 10 ms de hold evita que o ganho suba entre picos de graves (meio período de 50 Hz = 10 ms) e module o som (THD). Os valores (10 ms / 150 ms) serão calibrados pelos testes de THD a 1 kHz e 100 Hz e de estabilidade (SC-003).

## R2. Onde ficam o volume, o fade e o limitador

- **Decision**: cadeia `… → reverb → COMPRESSOR → × volume → LIMITADOR → × fade → guarda final → saída`.
  - O **fade** (pausa/seek/stop, 10 ms) passa para **depois** do limitador. Se ficasse antes, o fim do fade-out (2 ms) ficaria preso no atraso do limitador quando o som ficasse mudo, e o player calaria a ~20 % do nível: clique.
  - Com o fade depois, a pausa congela também o atraso: ao retomar, saem primeiro os 2 ms seguintes da música, sob o fade-in. Pausa sem perder nada.
  - **Guarda final**: valor não finito → 0, depois clamp ±1 (FAIL-003). Por construção o limitador já entrega ≤ 1; o clamp só pega arredondamento.
- **Alternatives considered**: fade antes do limitador e esvaziar o atraso alimentando zeros (mais estados, avança a cauda do reverb na pausa).

## R3. Compressão antes do volume (Carlos)

- **Decision**: o compressor fica depois do reverb e antes do volume: comprime a música em si; mudar o volume não muda o quanto comprime (estável para o robô).
- **Alternatives considered**: depois do volume (comportamento muda com o volume).

## R4. Compressor: um botão `c` 0..1

- **Decision**: compressor feed-forward, ligado em estéreo, em `src/compressor.rs`:
  - Detector: envoltória de pico (máximo |x| entre canais) com ataque 10 ms e soltura 150 ms (um polo).
  - Curva em dB com joelho suave de 6 dB: limiar `T(c) = −6 − 24·c` dBFS; razão `R(c) = 1 + 3·c` (até 4:1).
  - Compensação automática: `M(c) = k · (−T) · (1 − 1/R)`, `k` calibrado (começa em 0,5) para SC-005 (RMS ±3 dB numa música e em ruído com dinâmica).
  - `c` com rampa de 200 ms; `T`, `R`, `M` recalculados por bloco de 32 frames (como o reverb); log/exp por amostra só com `c > 0`.
  - Bypass: `c` atual = alvo = 0 → não processa (bit a bit, custo zero).
- **Conferência do SC-004** (c = 1, T = −30, R = 4): trecho a −6 dBFS → −24; trecho a −30 → ~−30 (no joelho). Diferença 24 dB → ~6 dB (≤ 12). Monotônico em `c` porque T desce e R sobe.
- **Ruído nas pausas**: abaixo do limiar o ganho é só `M`; com `k ≈ 0,5` o ruído sobe no máximo ~+4,5 dB em c = 1 (não "respira" porque não há expansão). Edge case coberto por teste de silêncio/ruído baixo.
- **Alternatives considered**: detector RMS (mais lento a picos, mais caro); parâmetros clássicos expostos (fora do escopo, D-46).

## R5. Clamp do reverb (008) sai (Carlos)

- **Decision**: remover o `clamp(-1, 1)` da soma seco+molhado em `src/reverb.rs`; o limitador cuida do pico. O teste do 008 que checa pico dentro do reverb passa a checar só nível; o pico fica coberto pelos testes de engine (`reverb_peak_and_level_are_safe` + limitador).

## R6. Transporte

- **Pausa**: nada roda no estado mudo → compressor e limitador congelam (como o reverb).
- **Seek/rewind**: `reset()` em compressor e limitador (envoltória, anel, atraso zerados) → trecho novo sem redução herdada; os primeiros 2 ms saem em silêncio sob o fade-in.
- **Loop**: nada muda (passa por cima).
- **Fim**: depois do dreno da cauda do reverb, mais `L` frames para esvaziar o atraso do limitador; só então `Finished`/rewind. Testes de engine que contam buffers até `Finished` podem precisar de 1 buffer a mais.
- **Stop**: fade de parada (agora depois do limitador).

## R7. Status e redução de ganho

- **Decision**: `compression_target`, `compression`, `compression_clamps`, `compression_reduction_db` e `limiter_reduction_db` (≥ 0, a maior redução vista no último buffer, publicada por buffer como os outros campos).
- **Alternatives considered**: um campo só de redução (perde a informação de "o limitador está agindo = volume alto demais").

## R8. Demo

- **Decision**: tecla `c` (livre; hoje: espaço, q, esc) alterna 0 ↔ 0,7; linha no HUD: `compression 0.70 (now 0.70) GR 3.1 dB  limiter 0.0 dB`. Sem opção de linha de comando nova.

## R9. Orçamento de CPU

- **Decision (proposta)**: compressão 0 e sem picos → ≤ +5 % em relação ao commit do 008 (o limitador sempre roda: cópia no atraso + pico + deque); compressão 1 com limitador agindo → callback ≤ 10 % do tempo real. Medição com A/B intercalado contra `e4d81ec` (worktree temporário), como no 007/008.

## R10. Exemplos e segurança auditiva

- `examples/dynamics_sweep.rs` e `moodulator-py/examples/dynamics_demo.py`: volume 2 com limitador (antes imprime aviso para baixar o volume do sistema), varredura da compressão, pausa/seek, pedidos fora da faixa, pior tempo de chamada.
