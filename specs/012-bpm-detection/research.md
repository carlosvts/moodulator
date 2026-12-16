# Research: Detecção automática de BPM (012)

## R1 — Método de estimativa

- **Decision** (Carlos, 2026-12-16): implementação própria do método clássico, com uma dependência nova, **`rustfft`** (FFT em Rust puro, MIT/Apache, 6.x). Passos:
  1. **Mono**: média dos canais.
  2. **Envelope de ataques (fluxo espectral)**:
     - janela Hann de ~93 ms (4096 amostras a 44,1/48 kHz; potência de 2 mais próxima), passo de 512 amostras: ~86 envelopes/s a 44,1 kHz e ~94/s a 48 kHz. *Implementação*: começou com 2048 (46 ms), mas um acorde parado dava BPM falso pelo batimento entre notas próximas; 93 ms é o tamanho do librosa;
     - magnitude comprimida `ln(1 + 1000·|X|)`;
     - diferença positiva entre quadros (só subidas acima de 0,05), somada nos bins de 30 Hz a 8 kHz;
     - *Implementação*: **piso de 5 por quadro** na soma. Um acorde sustentado ainda dá até ~2,5 por quadro (batimento); numa música real a mediana é ~28. Sem o piso, o acorde parado virava "101 BPM" com confiança 0,7.
  3. **Limpeza do envelope**: subtrai a média móvel (~0,5 s) e zera os valores negativos. Assim sobra só o "pulso", sem o volume geral.
  4. **Autocorrelação** do envelope nos atrasos que correspondem a 30–400 BPM. A faixa larga serve para comparar candidatos de metade e dobro.
  5. **Peso por andamento (R2)**: a nota de cada BPM é a autocorrelação vezes `w(bpm)`. O escolhido é o máximo dentro de 60–200 BPM.
  6. **Refinamento**: interpolação parabólica em volta do pico, para ter resolução abaixo de um atraso. A 120 BPM, um atraso vale ~1,2 %, e SC-001 pede ±2 %.
- **Rationale**:
  - É o método de Ellis (2007) e do librosa (`beat.tempo`). É bem documentado e cabe em ~250 linhas que o Carlos consegue ler.
  - É determinístico e controlamos o limiar e a regra de metade/dobro (FR-004, FR-009).
  - O fluxo espectral acerta mais em música sem bateria marcada do que a energia por bandas.
- **Alternatives considered**:
  - **Energia por bandas com os biquads do `filter.rs`**: zero dependência, mas mais fraco sem bateria.
  - **Crate `stratum-dsp` 2.x**: traz BPM, tom e beat grid. É muito mais do que precisamos, a regra de confiança é dele e a manutenção não foi verificada.
  - **`bpm-analyzer`**: é para tempo real a partir do dispositivo (fora do escopo).
  - **`beat-this`**: rede neural (ONNX). É pesado e não seria determinístico entre máquinas.

## R2 — Metade/dobro

- **Decision** (Carlos): **preferência suave centrada em 120 BPM**, como no librosa:

  ```
  w(bpm) = exp(-0.5 · (log2(bpm / 120) / σ)²),  σ = 1,0 oitava
  ```

  Exemplos: 70 vs 140 → 140; 50 → 100. Só concorrem candidatos dentro de 60–200.
- **Rationale**: é o padrão da literatura e acerta a maioria da música popular. Quem discordar informa o BPM (CTRL-001).
- **Alternative**: dobrar ou dividir até cair em 80–160. Corta valores na borda (165 → 82,5).

## R3 — Confiança e limiar

- **Decision**: a confiança é o **coeficiente de autocorrelação** do envelope limpo no atraso escolhido, `acf(lag*) / acf(0)`, limitado a 0..1.
  - Clique regular dá ~1; ruído, tom contínuo ou fala dão perto de 0.
  - Silêncio deixa `acf(0) = 0`, então a confiança é 0.
- **Limiar**: **0,30** (mantido após a calibração do T020, 2026-12-16). Confianças medidas:

  | Sinal | Confiança |
  |---|---|
  | ruído branco | 0,07–0,10 |
  | seno, acorde parado, silêncio | 0 |
  | `i-wish-you-love.mp3` | 0,44 (108,1 BPM) |
  | 100 → 140 BPM no meio | 0,54 (escolhe 140) |
  | cliques 60–200 BPM | 0,95–0,99 |

  As músicas do Carlos (SC-003) podem pedir ajuste; se mudar, atualizar aqui e no `contracts/api.md`.
- **Regras extras**:
  - Menos de **10 s** do primeiro ao último trecho com som (blocos acima de −60 dBFS RMS) → desconhecido. *Implementação*: contar só os blocos com som falhava em cliques esparsos (pausas entre batidas); vale o intervalo entre o primeiro e o último.
  - Estimativa até 3 % fora de 60–200 (ex.: 59,8) fica no limite da faixa.
  - Valor não finito em qualquer passo → desconhecido (FR-010).
- **Rationale**: a confiança é simples de explicar ("quanto o pulso se repete com esse período"). Andamento que varia espalha o pico e baixa a confiança, o que dá "desconhecido" (edge case da spec).
- **Alternative**: proeminência do pico (pico ÷ mediana). É mais sensível ao tamanho da faixa de atrasos e mais difícil de explicar.

## R4 — Onde roda e o custo

- **Decision**:
  - Roda em `Player::open_with`, logo depois de `load_music` e antes de abrir o stream, na thread de quem chamou. Usa as amostras já decodificadas e não copia a música, porque a análise lê o `Vec` por referência.
  - Só roda quando `options.bpm` é `None`.
- **Custo medido** (WSL, release): 4 min de cliques estéreo a 44,1 kHz → **~0,40 s** (teste `tempo_perf_4min`); `i-wish-you-love.mp3` (2,6 min, 48 kHz) → +150–280 ms na abertura (`examples/bpm.rs`). A autocorrelação direta é barata (~160 atrasos), então não foi preciso fazê-la por FFT.
  - Se a medição passar de 0,5 s, a autocorrelação passa a ser feita por FFT.
- **Memória**: o envelope tem ~20 mil `f32` (~80 KB), alocados só durante a abertura.
- **Tempo real**: o callback não muda (FR-001, AUD-003).

## R5 — API

- **Decision**:
  - `pub enum BpmSource { Given, Detected, Unknown }` em `player.rs`, ao lado de `PlaybackState`.
  - Campos novos em `Status`: `bpm_source: BpmSource` e `bpm_confidence: Option<f32>`. A confiança é `None` quando o BPM foi informado; em `Unknown` mostra a confiança obtida.
  - `Status.bpm` continua igual (original × velocidade) e agora também usa o BPM detectado.
  - O módulo `tempo` fica **interno** (`mod tempo`, não `pub`): não cria módulo público.
- **Mensagens**:
  - Aviso na abertura:

    ```
    MOODULATOR[WARN]: BPM not detected (confidence 0.12 < 0.30); pass `bpm` in PlayerOptions to use set_bpm
    ```

  - Erro `BpmUnknown` com texto novo:

    ```
    original BPM unknown (not given and not detected with confidence): pass `bpm` in PlayerOptions to use set_bpm
    ```

- **Python**:
  - Enum `moodulator.BpmSource` (`Given`, `Detected`, `Unknown`), como `PlaybackState`.
  - Campos `Status.bpm_source` e `Status.bpm_confidence`; stubs `.pyi` atualizados.
- **Rationale**: mesmos nomes nos dois lados (FR-011). Escolhemos o enum em vez de string porque o compilador e o Python pegam erros de digitação.

## R6 — Validação

- **Sintéticos** (testes unitários em `tempo.rs`, sem dispositivo), gerados em código e determinísticos:
  - **Cliques**: rajadas de ruído curtas de 60 a 200 BPM a 44,1 e 48 kHz; também com um acorde de fundo.
  - **Sem pulso**: silêncio, ruído branco, seno, ruído com envelope lento.
  - **Casos de borda**: trecho de 5 s com cliques; andamento que muda de 100 para 140 na metade.
- **Desempenho**: teste `#[ignore]` com 4 min sintéticos em release (SC-004 parcial).
- **Músicas reais**: exemplo `examples/bpm.rs <arquivo>`. Ele abre a música sem BPM e depois com BPM, e imprime o BPM, a origem, a confiança e a diferença no tempo de abertura (SC-003, SC-004). O Carlos roda com as suas 5 músicas.
- **Python**: `pytest` com WAV de cliques gerado no teste. Pula sem dispositivo, como os outros testes de `Player`.
