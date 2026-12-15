# Feature Specification: Demo — altura da mão controla a velocidade (005-hand-speed-demo)

**Feature Branch**: `005-hand-speed-demo`

**Created**: 2026-12-15

**Status**: Draft

**Input**: User description: "Marco 5: demo em Python em que a webcam controla o áudio pelo moodulator. Sinal: altura da mão → velocidade da música (D-40). Visão com OpenCV + MediaPipe. A demo fica em `demo/` na raiz, com dependências próprias, fora da lib. Câmera ao vivo (webcam passada ao WSL via usbipd) ou arquivo de vídeo no lugar da câmera. A lógica que transforma o que a câmera vê em comandos de áudio fica na demo em Python (D-16); o core não muda. Revisitar a latência ponta a ponta webcam → áudio (D-15)."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Levantar a mão acelera a música (Priority: P1)

Uma pessoa fica em frente à webcam com a música tocando. Quando levanta a mão, a música acelera (sem mudar o tom); quando abaixa, desacelera; com a mão na altura do meio, toca na velocidade original. A mudança é suave e acompanha a mão de perto.

**Why this priority**: É a demo do MVP (critério de pronto: "uma pessoa controla o áudio pela webcam"). Sem isso, não há marco 5.

**Independent Test**: Com a câmera ligada e a música tocando, mover a mão de baixo para cima e de volta, devagar e depressa; ouvir a música acelerar e desacelerar acompanhando a mão, sem estalos.

**Acceptance Scenarios**:

1. **Given** a música tocando e a mão visível no meio do quadro, **When** a pessoa sobe a mão até o topo, **Then** a velocidade sobe até o máximo da faixa, de forma gradual.
2. **Given** a mão no topo, **When** a pessoa desce a mão até embaixo, **Then** a velocidade desce até o mínimo da faixa, de forma gradual.
3. **Given** a mão parada, **When** a detecção oscila um pouco de um quadro para outro, **Then** a velocidade não "treme" de forma audível.
4. **Given** duas mãos visíveis, **When** a demo escolhe qual seguir, **Then** segue uma só, de forma estável (não alterna entre elas a cada quadro).

---

### User Story 2 - Sem mão, a música volta ao normal (Priority: P1)

Quando a mão sai do quadro (ou a detecção falha), a demo não deixa a música presa numa velocidade extrema: depois de um curto intervalo, a velocidade volta suavemente para a original.

**Why this priority**: É a falha mais comum (a pessoa abaixa o braço, sai do quadro, a luz muda) e a que mais incomoda se não for tratada (FAIL-001).

**Independent Test**: Levantar a mão (música rápida) e tirar a mão do quadro; a velocidade se mantém por um instante e então volta gradualmente ao normal.

**Acceptance Scenarios**:

1. **Given** a música acelerada pela mão, **When** a mão some do quadro, **Then** a velocidade fica onde estava por um curto período e depois volta gradualmente à original.
2. **Given** a mão sumiu por um instante (um ou dois quadros), **When** ela volta, **Then** a velocidade continua a partir de onde estava, sem salto.

---

### User Story 3 - Ver o que a demo está percebendo e poder parar (Priority: P2)

A pessoa e quem está ao redor veem numa janela a imagem da câmera, um indicador claro de que a câmera está ativa, se uma mão foi detectada (e quão confiante a detecção está), a altura considerada e a velocidade atual. Uma tecla pausa/retoma a música e outra encerra a demo.

**Why this priority**: Transparência e controle (princípio VII): a pessoa entende por que a música mudou e pode parar tudo. Não é necessário para a música reagir, mas é necessário para a demo ser segura e compreensível.

**Independent Test**: Rodar a demo, conferir na janela o indicador de câmera, o marcador da mão, a confiança e a velocidade; apertar a tecla de pausa e a de sair.

**Acceptance Scenarios**:

1. **Given** a demo rodando, **When** a câmera está capturando, **Then** a janela mostra um indicador visível de "câmera ativa".
2. **Given** uma mão detectada, **When** a pessoa olha a janela, **Then** vê onde a mão foi detectada, a confiança da detecção e a velocidade atual da música.
3. **Given** a demo rodando, **When** a pessoa aperta a tecla de pausa, **Then** a música pausa (e retoma ao apertar de novo) em até 0,5 s.
4. **Given** a demo rodando, **When** a pessoa aperta a tecla de sair ou fecha a janela, **Then** a música para, a câmera é liberada e o programa termina.

---

### User Story 4 - Rodar a demo com um arquivo de vídeo (Priority: P2)

Quem desenvolve ou testa a demo pode usar um arquivo de vídeo gravado (alguém levantando e abaixando a mão) no lugar da câmera, para repetir o mesmo teste e trabalhar sem webcam.

**Why this priority**: Permite testar sem câmera (o WSL não vê a webcam sem configuração extra) e repetir o mesmo cenário para medir.

**Independent Test**: Rodar a demo apontando para um vídeo; a velocidade da música segue a mão do vídeo como seguiria ao vivo.

**Acceptance Scenarios**:

1. **Given** um arquivo de vídeo com uma mão subindo e descendo, **When** a demo roda com ele, **Then** a música acelera e desacelera acompanhando o vídeo.
2. **Given** o vídeo terminou, **When** a demo chega ao fim do arquivo, **Then** a demo encerra (ou recomeça o vídeo) de forma limpa, sem travar.

---

### User Story 5 - Medir a latência mão → som (Priority: P3)

O Carlos consegue medir quanto tempo passa entre a câmera capturar um quadro e o pedido de velocidade chegar à lib, e estimar o total até o som, para fechar a pendência de latência ponta a ponta (D-15).

**Why this priority**: Fecha uma decisão adiada desde o marco 2; não muda a experiência da demo.

**Independent Test**: Rodar a demo com a medição ligada; ao sair, ver o tempo por etapa (captura, detecção, envio) e o total estimado.

**Acceptance Scenarios**:

1. **Given** a demo rodando com medição, **When** termina, **Then** mostra o tempo típico e o pior caso de cada etapa e o total estimado até o som.

### Edge Cases

- Mão parcialmente fora do quadro (só dedos visíveis) → usa a detecção se a confiança for suficiente; senão, trata como sem mão.
- Mão muito perto da câmera (ocupa o quadro) ou muito longe (pequena) → a altura usada é a posição no quadro; a distância não muda a velocidade.
- Pouca luz ou contraluz → a confiança cai; abaixo do limite, trata como sem mão (US2).
- Movimento rápido da mão → a velocidade segue com suavização; nunca salta de um extremo a outro de uma vez.
- Câmera não abre (ocupada, sem permissão, não existe) → a demo avisa e termina sem tocar música; nunca fica travada.
- Câmera trava ou some no meio → a velocidade volta ao normal (como sem mão) e a demo avisa; sair continua funcionando.
- Dispositivo de áudio perdido → a demo mostra o estado "dispositivo perdido" da lib e para de enviar comandos.
- A música chega ao fim → a demo reinicia a música do começo (loop), para a demonstração não parar sozinha.
- Quadros chegando mais devagar que o esperado (CPU lenta) → a música continua tocando normalmente; só o controle fica menos responsivo.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A demo MUST estimar a altura da mão no quadro a cada quadro, com uma confiança associada, e tratar como "sem mão" quando a confiança estiver abaixo de um limite.
- **FR-002**: A demo MUST mapear a altura da mão para uma velocidade de música dentro de uma faixa fixa: mão embaixo → mínimo, no meio → 1,0 (original), em cima → máximo. Faixa: **0,5–2,0** (exagerada de propósito, para a demonstração; artefatos do time-stretch nas pontas são aceitos).
- **FR-003**: A demo MUST suavizar a altura ao longo do tempo para que oscilações pequenas da detecção não causem variação audível.
- **FR-004**: Com duas ou mais mãos visíveis, a demo MUST seguir uma só, de forma estável.
- **FR-005**: Sem mão por mais que um curto período, a demo MUST levar a velocidade de volta à original, de forma gradual.
- **FR-006**: A demo MUST mostrar numa janela: imagem da câmera, indicador de câmera ativa, marcador da mão seguida, confiança, altura usada e velocidade atual.
- **FR-007**: A demo MUST ter uma tecla para pausar/retomar a música e uma para sair; fechar a janela também sai.
- **FR-008**: Ao sair (tecla, janela fechada, Ctrl+C, fim do vídeo ou erro), a demo MUST parar a música e liberar a câmera.
- **FR-009**: A demo MUST aceitar como fonte de imagem a câmera (índice) ou um arquivo de vídeo, e a música a tocar, escolhidos ao iniciar.
- **FR-010**: Se a câmera ou o vídeo não abrir, a demo MUST avisar o motivo e terminar sem tocar música.
- **FR-011**: A demo MUST tocar a música em loop enquanto estiver rodando.
- **FR-012**: A demo MUST oferecer uma medição opcional do tempo por etapa (captura, detecção, envio do comando) e mostrar um resumo ao sair.
- **FR-013**: A demo MUST usar só a API pública Python do moodulator (marco 4); o core e o binding não mudam.
- **FR-014**: As dependências da demo (visão computacional) MUST ficar separadas das da lib: instalar a lib não instala nada de visão.
- **FR-015**: Nenhuma imagem da câmera pode ser gravada em disco ou enviada pela rede.
- **FR-016**: MUST existir uma instrução curta de como rodar a demo (instalar dependências, passar a webcam ao WSL, rodar com câmera ou vídeo).

### Key Entities

- **Leitura da mão**: altura no quadro (0 = embaixo, 1 = em cima), confiança, instante; ou "sem mão".
- **Estado do controle**: altura suavizada, tempo desde a última mão válida, velocidade pedida.
- **Mapeamento**: faixa de velocidade e regra altura → velocidade.
- **Fonte de imagem**: câmera ou arquivo de vídeo.
- **Medição**: tempo por etapa por quadro; resumo (típico e pior caso).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Com a mão subindo e descendo, a velocidade pedida acompanha a altura da mão: correlação visível no registro da demo, e a pessoa percebe a música mudar em 10 de 10 movimentos.
- **SC-002**: Com a mão parada, a velocidade pedida varia no máximo ±0,02 (sem tremor audível).
- **SC-003**: Tempo entre o quadro ser capturado e o comando chegar à lib: típico ≤ 100 ms e pior caso registrado; total estimado até o som documentado (fecha D-15).
- **SC-004**: Sem mão, a velocidade começa a voltar ao normal em ≤ 1 s e chega a 1,0 em ≤ 3 s.
- **SC-005**: Pausar/retomar e sair respondem em ≤ 0,5 s.
- **SC-006**: 10 minutos de demo contínua sem travar, sem estalos e sem erro.
- **SC-007**: Com o mesmo arquivo de vídeo, duas execuções produzem a mesma sequência de velocidades pedidas (dentro de ±0,02).

## Assumptions

- Escopo fechado por D-40: altura da mão → velocidade; volume e transporte não são controlados pela visão (exceto pausa por tecla).
- A lógica visão → comando fica na demo em Python (D-16); o core e o binding (marcos 3 e 4) não mudam.
- Uma pessoa por vez em frente à câmera; com várias mãos, segue uma (a mais confiante ou a primeira detectada; detalhe no plano).
- Webcam comum (~30 quadros/s); no WSL, passada via usbipd (configurado uma vez pelo Carlos); a demo também roda com vídeo.
- A janela é local (não é uma interface para distribuição); textos curtos em inglês ou português ficam a critério do plano.
- Só Linux, como a lib (D-33); Python e venv do marco 4.
- A medição de latência (US5) mede até o comando chegar à lib; a parte comando → som usa a medida do core (~68 ms com alto-falante, D-27).
- Teste com outras pessoas fica para a primeira versão, como no marco 4 (D-39): aqui a validação é do Carlos.

## Human-Robot Interaction *(mandatory)*

### Interaction Context *(Principles I, VIII)*

- **People**: uma pessoa em frente à webcam controlando a música; quem estiver por perto pode aparecer no quadro (bystanders).
- **Setting**: laboratório ou mesa de trabalho, luz interna variável, alto-falante ou fone.
- **Duration & frequency**: demonstrações de alguns minutos; testes de até ~10 min.
- **Vulnerable groups**: nenhum esperado (demo para o grupo de pesquisa).

### Signal Contract *(Principles III, IV)*

| ID | Sensed (what, from whom) | Inferred state (+ confidence) | Output effect | When missing / out of range |
|----|--------------------------|-------------------------------|---------------|-----------------------------|
| **SIG-001** | Imagem da câmera: a mão da pessoa em frente à câmera (e de quem estiver no quadro) | Posição vertical da mão no quadro (0–1) + confiança da detecção; **não** infere emoção nem intenção | Velocidade da música sobe/desce suavemente dentro da faixa | Confiança baixa ou sem mão → mantém por um instante e volta gradualmente a 1,0 |
| **SIG-002** | Teclas pressionadas pela pessoa (pausar, sair) | Não se aplica | Pausa/retoma ou encerra | — |

### Timing & Pacing *(Principle V)*

- **TIM-001**: Mover a mão é refletido no comando à lib em ≤ 100 ms (típico); o total até o som soma a latência do core (~68 ms, D-27).
- **TIM-002**: A velocidade nunca muda de forma brusca: além da rampa do core (~200 ms), a demo suaviza a altura; sem mão, a volta ao normal leva até 3 s (SC-004).
- **TIM-003**: Pausar/retomar e sair em ≤ 0,5 s (SC-005).

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Sem mão / confiança baixa → mantém por um instante, depois volta gradualmente a 1,0 (US2, SC-004).
- **FAIL-002**: Detecção errada (ex.: outra mão, objeto) → efeito limitado à faixa de velocidade, suave e reversível; nunca volume ou parada inesperada.
- **FAIL-003**: A pessoa percebe a degradação pela janela: "sem mão", confiança baixa, câmera parada; e pelo estado da lib (ex.: dispositivo perdido).

### Privacy & Consent *(Principle II)*

- **PRIV-001**: As imagens da câmera são processadas localmente, só em memória; nada é gravado nem enviado (FR-015). A detecção roda localmente.
- **PRIV-002**: A câmera só liga quando a pessoa inicia a demo; a janela mostra "câmera ativa" enquanto captura; quem está no quadro pode ver que está sendo filmado. Pessoas próximas devem ser avisadas antes da demonstração.
- **PRIV-003**: Só a leitura da mão (altura, confiança) é mantida, em memória, durante a execução; a medição opcional guarda apenas tempos, sem imagem.

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: Uma tecla pausa/retoma, outra sai; fechar a janela ou Ctrl+C também sai; tudo em ≤ 0,5 s.
- **CTRL-002**: A janela mostra o que a demo percebe (mão, confiança, altura) e o que ela faz (velocidade), em tempo real.

### Safety Limits *(Principle I)*

- **SAFE-001**: A velocidade fica sempre dentro da faixa da demo (0,5–2,0), que está dentro da faixa do core (0,25–4,0); o volume não é controlado pela visão e fica no teto definido ao abrir.
- **SAFE-002**: Nenhuma leitura (por mais errada que seja) produz mudança brusca: suavização da demo + rampa do core.
- **SAFE-003**: A demo nunca apresenta nada sobre a pessoa como fato sobre ela: só mostra a posição da mão detectada e a confiança.

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: Validação técnica pelo Carlos, ao vivo (webcam) e com vídeo gravado. Teste com colegas fica para a primeira versão (D-39).
- **EVAL-002**: Observação direta + registro da demo (altura, velocidade, tempos); amostra de uma pessoa: serve para validar o funcionamento, não a experiência de outras pessoas.
- **EVAL-003**: SC-001 a SC-006 atendidos ao vivo; SC-007 com vídeo.

### Audio Output *(hri-audio)*

- **Listening setup**: alto-falante (pessoas próximas ouvem) ou fone.
- **AUD-001** *(I)*: Volume fixo, definido ao abrir com teto conservador (≤ 0,8 do nível do arquivo); a visão não mexe no volume.
- **AUD-002** *(I, V)*: Sem mudanças bruscas de andamento: suavização da altura + rampa do core; sem mudanças de volume causadas pela visão.
- **AUD-003** *(VI)*: Falhas de visão não interrompem o som (só voltam a velocidade ao normal); falha de áudio (dispositivo perdido) é mostrada e a demo para de enviar comandos.
- **AUD-004** *(V)*: O andamento acompanha a mão de forma perceptível: atraso total mão → som dentro da meta de TIM-001 + latência do core.
- **AUD-005** *(III, VIII)*: Mapeamento altura → andamento (mão alta = mais rápido). O objetivo é **expressar** o gesto da pessoa como andamento (controle explícito), não induzir um estado nela. Validado pela percepção do Carlos (EVAL-001).
- **AUD-006** *(I, II)*: A música não revela nada sobre a pessoa além do que ela faz de propósito (a mão); volume moderado para não incomodar quem está perto.
