# Research: Detecção automática de BPM (012)

## R1 — Método de estimativa

- **Decision** (Carlos, 2026-12-16): implementação própria do método clássico, com uma dependência nova, **`rustfft`** (FFT em Rust puro, MIT/Apache, 6.x). Passos:
  1. **Mono**: média dos canais.
  2. **Envelope de ataques (fluxo espectral)**:
     - janela Hann de 2048 amostras, passo de 512 amostras: ~86 envelopes/s a 44,1 kHz e ~94/s a 48 kHz;
     - magnitude comprimida `ln(1 + 1000·|X|)`;
     - diferença positiva entre quadros, somada nos bins de 30 Hz a 8 kHz.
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
- **Limiar inicial**: **0,30**. Ele é calibrado na implementação com as faixas sintéticas (SC-001, SC-002) e com as músicas do Carlos (SC-003). O valor final fica registrado aqui, nesta seção.
- **Regras extras**:
  - Menos de **10 s** de áudio com som (acima de −60 dBFS RMS por quadro) → desconhecido.
  - Valor não finito em qualquer passo → desconhecido (FR-010).
- **Rationale**: a confiança é simples de explicar ("quanto o pulso se repete com esse período"). Andamento que varia espalha o pico e baixa a confiança, o que dá "desconhecido" (edge case da spec).
- **Alternative**: proeminência do pico (pico ÷ mediana). É mais sensível ao tamanho da faixa de atrasos e mais difícil de explicar.

## R4 — Onde roda e o custo

- **Decision**:
  - Roda em `Player::open_with`, logo depois de `load_music` e antes de abrir o stream, na thread de quem chamou. Usa as amostras já decodificadas e não copia a música, porque a análise lê o `Vec` por referência.
  - Só roda quando `options.bpm` é `None`.
- **Custo estimado**: uma música de 4 min a 44,1 kHz são ~20,7 mil FFTs de 2048 pontos. Em release, isso dá algumas dezenas de ms; a autocorrelação direta (O(n·L)) leva ~20 mil × ~600 atrasos ≈ 12 M multiplicações, também na casa de ms. Fica bem abaixo de 1 s (SC-004).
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
