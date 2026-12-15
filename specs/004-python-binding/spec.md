# Feature Specification: Binding Python (004-python-binding)

**Feature Branch**: `004-python-binding`

**Created**: 2026-12-15

**Status**: Draft

**Input**: User description: "Marco 4: binding Python do moodulator (PyO3 + maturin), com `import moodulator` funcionando. Expõe a API do Player (specs/002-control-api + 003-enhancing) para Python, espelhando a Rust 1:1 (D-36): Player.open/open_with com opções, play/pause/stop, wait(timeout=None) -> bool (D-31), set_speed/set_bpm/set_volume/set_looping/seek, status() com estado (incluindo DeviceLost) e telemetria. Erros como hierarquia de exceções com base MoodulatorError (D-37). Código do binding num crate separado dentro de um Cargo workspace; o core continua sem pyo3 (D-35). Distribuição: maturin develop para desenvolvimento e wheel abi3 Linux x86_64 gerada à mão para os colegas instalarem só com pip, sem Rust (D-38). Inclui o teste com colegas usando a API em Python (D-27, EVAL-002). Fora do escopo: PyPI, Windows/macOS (D-33), demo com OpenCV (marco 5), máquina de estados/mood (D-16)."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Tocar e controlar uma música a partir do Python (Priority: P1)

Uma pessoa do grupo, que sabe Python mas não Rust, importa a lib num script, abre um arquivo de áudio, toca, muda a velocidade e o volume, pausa, pula de posição e para, com os mesmos nomes e o mesmo comportamento da API Rust (marco 3 e 003). O script continua livre enquanto a música toca, como num loop de visão.

**Why this priority**: É o objetivo do marco 4 e o ponto forte do projeto (D-02): usar a lib sem saber Rust. Sem isso, nada mais do marco faz sentido.

**Independent Test**: Num ambiente Python com a lib instalada, rodar um script curto que abre a música, toca 3 s, muda velocidade para 1,5, muda volume, pausa, retoma, pula para 30 s e para; o áudio responde a cada comando e o script nunca fica preso.

**Acceptance Scenarios**:

1. **Given** a lib instalada, **When** o script importa `moodulator` e abre um arquivo válido, **Then** recebe um player pausado em 0 s, como no Rust (D-26).
2. **Given** um player aberto, **When** o script chama tocar, pausar, parar, mudar velocidade/BPM/volume/loop e pular de posição, **Then** cada chamada tem o mesmo efeito e os mesmos limites da API Rust (D-18, D-19) e volta na hora.
3. **Given** valores fora da faixa, **When** o script os envia, **Then** a lib limita, avisa no terminal uma vez (`MOODULATOR[WARN]`) e a música continua, como no Rust.
4. **Given** um player tocando, **When** o script roda um laço de ~30 chamadas por segundo mudando a velocidade, **Then** a música acompanha sem travar o laço.

---

### User Story 2 - Ler o retrato do player no Python (Priority: P1)

O script consulta o retrato do player (estado, posição, duração, velocidade e volume alvo e efetivos, BPM, saúde do stream, contadores de limitação) para decidir o que fazer e para mostrar na tela.

**Why this priority**: A demo do marco 5 e qualquer máquina de estados em Python (D-16) dependem de saber o estado atual; sem o retrato o programa fica "cego".

**Independent Test**: Tocar, consultar o retrato várias vezes e comparar com o que se ouve; comparar o estado com os valores possíveis (tocando, pausado, parado, terminado, dispositivo perdido).

**Acceptance Scenarios**:

1. **Given** um player tocando, **When** o script pede o retrato, **Then** recebe todos os campos do retrato Rust (D-20) com os mesmos nomes, legíveis como atributos.
2. **Given** qualquer estado, **When** o script compara o estado do retrato com os estados possíveis, **Then** consegue distinguir os cinco estados, incluindo "dispositivo perdido" (D-29), sem comparar textos.
3. **Given** um estado terminal (parado, terminado, dispositivo perdido), **When** o script pergunta se o estado é terminal, **Then** a resposta é a mesma do Rust.

---

### User Story 3 - Esperar o fim sem prender o programa (Priority: P1)

O script espera a música acabar, com ou sem tempo limite (D-31). Durante a espera, a pessoa consegue interromper o script pelo terminal (Ctrl+C), e outras threads Python continuam rodando.

**Why this priority**: Um script Python preso numa espera que não responde a Ctrl+C é a falha mais irritante para quem está começando, e trava a sessão com pessoas (CTRL-001).

**Independent Test**: Esperar com limite de 1 s numa música longa → retorna em ~1 s dizendo "não terminou"; esperar sem limite e apertar Ctrl+C → o script é interrompido em até 1 s; numa segunda thread Python, um contador continua andando durante a espera.

**Acceptance Scenarios**:

1. **Given** tocando uma música longa, **When** espera com limite de 1 s, **Then** retorna em 1 s (±50 ms) indicando que não terminou.
2. **Given** um estado terminal, **When** espera com ou sem limite, **Then** retorna na hora indicando que terminou.
3. **Given** uma espera sem limite em andamento, **When** a pessoa aperta Ctrl+C, **Then** o script é interrompido em até 1 s, do jeito normal do Python.
4. **Given** uma espera em andamento, **When** outra thread Python roda, **Then** ela não fica parada esperando a espera acabar.

---

### User Story 4 - Erros com tipos próprios (Priority: P2)

Quando algo dá errado (arquivo não abre ou não é áudio, dispositivo de áudio indisponível, opção inválida na criação, mudar BPM sem BPM original), o script recebe uma exceção da lib. Todas derivam de uma exceção base do moodulator (D-37), então o script pode tratar "qualquer erro do moodulator" ou um tipo específico.

**Why this priority**: Permite reagir certo (ex.: dispositivo indisponível → avisar e tentar de novo); não bloqueia tocar música.

**Independent Test**: Provocar cada erro (arquivo inexistente, arquivo que não é áudio, opção inválida, BPM sem BPM original) e conferir o tipo da exceção e que todas são capturadas pela base.

**Acceptance Scenarios**:

1. **Given** um caminho inexistente ou um arquivo que não é áudio, **When** o script tenta abrir, **Then** recebe uma exceção do tipo "não abriu/não decodificou", com mensagem que diz o motivo.
2. **Given** opções inválidas, **When** o script tenta abrir, **Then** recebe uma exceção do tipo "opção inválida" que diz qual opção.
3. **Given** um player sem BPM original, **When** o script muda o BPM, **Then** recebe uma exceção do tipo "BPM desconhecido", e a música continua.
4. **Given** qualquer erro da lib, **When** o script captura a exceção base, **Then** ela é capturada.

---

### User Story 5 - Instalar sem Rust (Priority: P2)

Um colega recebe um arquivo de instalação e instala a lib num ambiente Python com um único comando do gerenciador de pacotes do Python, sem instalar Rust nem compilar nada (D-38). O Carlos continua desenvolvendo com recompilação rápida no próprio ambiente.

**Why this priority**: É o que permite o teste com colegas (US6) refletir o público real; sem isso, o teste mediria a instalação do Rust.

**Independent Test**: Num Linux x86_64 sem Rust, num ambiente Python novo, instalar o arquivo e rodar o script da US1.

**Acceptance Scenarios**:

1. **Given** um Linux x86_64 com Python suportado e sem Rust, **When** o colega instala o arquivo com um comando, **Then** `import moodulator` funciona.
2. **Given** o arquivo gerado uma vez, **When** instalado em versões diferentes de Python suportadas, **Then** funciona em todas sem gerar outro arquivo.
3. **Given** o ambiente do Carlos, **When** ele muda o código e reinstala para desenvolvimento, **Then** o próximo `import` já usa a versão nova.

---

### User Story 6 - Teste com colegas (Priority: P3) — **adiada para a primeira versão** (D-39)

> Fora do marco 4 (Carlos, 2026-12-15): ninguém além do Carlos usa a lib antes da primeira versão. Fica descrita aqui para não se perder.

Colegas do grupo, sem saber Rust, recebem a lib e uma folha curta de instruções e escrevem um script pequeno que toca uma música e muda a velocidade e o volume. O Carlos observa e pergunta "o que foi confuso?" (D-27, EVAL-002 do 002).

**Why this priority**: Valida o objetivo do projeto com o público real; depende das US1–US5.

**Independent Test**: Sessão com os colegas, registro do que travou e do tempo até o primeiro som.

**Acceptance Scenarios**:

1. **Given** a lib instalada e a folha de instruções, **When** um colega escreve o script, **Then** consegue ouvir a música e mudar a velocidade sem ajuda de quem conhece Rust.
2. **Given** a sessão terminada, **When** o Carlos registra as respostas, **Then** os pontos confusos viram observações na spec (ou no feedback do kit), não mudanças silenciosas.

### Edge Cases

- O objeto do player sai de escopo (ou o script termina) com música tocando → o som para e o dispositivo é liberado, sem travar a saída do Python.
- Ctrl+C durante a espera → a espera é interrompida; o player continua existindo (o script decide parar ou não).
- Chamadas ao mesmo player de várias threads Python → seguras, como no Rust (`Player` é compartilhável, D-22).
- Velocidade, volume ou posição passados como inteiro (`1` em vez de `1.0`) → aceitos como número.
- Valor que não é número (texto, `None`) → erro de tipo do próprio Python, antes de chegar na lib.
- Espera com limite zero ou negativo → só consulta, sem esperar.
- Dispositivo perdido durante a espera → a espera retorna "terminou" e o retrato mostra "dispositivo perdido".
- Python fora das versões suportadas ou sistema que não é Linux x86_64 → a instalação recusa com mensagem do instalador, em vez de instalar algo que quebra.
- Sistema sem a biblioteca de áudio de runtime (ALSA) → falha ao importar ou abrir com mensagem que diz o que falta.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A lib MUST poder ser importada em Python como `moodulator` (D-28).
- **FR-002**: O Python MUST expor o player com as mesmas operações e nomes do contrato Rust (`specs/002-control-api/contracts/rust-api.md` + 003): abrir (com e sem opções), tocar, pausar, parar, esperar, mudar velocidade, BPM, volume, loop, posição, e pedir o retrato (D-36).
- **FR-003**: As opções de criação MUST ser as mesmas do Rust (teto de volume, BPM original, voltar ao início ao terminar, etc.), com os mesmos padrões; opções omitidas usam o padrão.
- **FR-004**: Comportamento, faixas, limites e avisos MUST ser os do core Rust; o binding não reimplementa regras (D-18, D-19).
- **FR-005**: A espera MUST aceitar um limite opcional e indicar se terminou (D-31); sem limite, espera até um estado terminal.
- **FR-006**: Durante a espera, o script MUST poder ser interrompido com Ctrl+C em até 1 s, e outras threads Python MUST continuar rodando.
- **FR-007**: As chamadas de controle MUST voltar na hora (mesmo critério do 002: ≤ 1 ms medido do Python), sem esperar o áudio.
- **FR-008**: O retrato MUST trazer todos os campos do retrato Rust, com os mesmos nomes, acessíveis como atributos; o estado MUST ser um valor enumerado com os cinco estados e a consulta "é terminal".
- **FR-009**: Erros MUST virar exceções de uma hierarquia com base comum do moodulator, com um tipo por categoria de erro do core; a mensagem MUST dizer o motivo (D-37).
- **FR-010**: Ao liberar o player (fim do escopo ou do script), o som MUST parar e o dispositivo MUST ser liberado sem travar o interpretador.
- **FR-011**: Avisos e erros da lib MUST continuar saindo no terminal com o formato `MOODULATOR[...]` (D-32), também quando usada pelo Python.
- **FR-012**: MUST existir um arquivo de instalação único para Linux x86_64 que funciona em todas as versões de Python suportadas e instala sem Rust (D-38).
- **FR-013**: MUST existir um caminho de desenvolvimento em que uma mudança no código chega ao `import` com um comando.
- **FR-014**: O core MUST continuar compilando e passando nos testes sem nada de Python instalado (D-35).
- **FR-015**: As operações, opções, campos do retrato e exceções MUST ter documentação visível pela ajuda do próprio Python e pelo autocompletar dos editores.
- **FR-016**: MUST existir pelo menos um exemplo em Python equivalente ao `control_demo` e uma folha curta de instruções para os colegas (instalar, tocar, mudar velocidade).

### Key Entities

- **Player**: o mesmo do Rust, agora como objeto Python; compartilhável entre threads.
- **Opções de criação**: mesmas do Rust, com padrões.
- **Retrato (Status)**: mesmos campos do Rust (D-20), como atributos.
- **Estado**: tocando, pausado, parado, terminado, dispositivo perdido; os três últimos terminais.
- **Exceções**: base do moodulator + um tipo por categoria de erro do core.
- **Arquivo de instalação**: pacote binário para Linux x86_64, válido para uma faixa de versões de Python.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: O script da US1 roda do começo ao fim, com todos os comandos audíveis, em 5 de 5 execuções.
- **SC-002**: Num laço de 30 chamadas por segundo por 30 s, nenhuma chamada de controle feita do Python passa de 1 ms.
- **SC-003**: Espera com limite de 1 s retorna em 1 s ±50 ms; Ctrl+C durante a espera sem limite interrompe em ≤ 1 s, em 10 de 10 tentativas.
- **SC-004**: Cada categoria de erro do core gera seu tipo de exceção, e 100% delas são capturadas pela exceção base.
- **SC-005**: A instalação do arquivo leva um comando e `import moodulator` funciona. *Adiado para a primeira versão (D-39)*: fazer isso numa máquina sem Rust e em pelo menos duas versões de Python com o mesmo arquivo.
- **SC-006**: 100% das operações, opções, campos do retrato e exceções do contrato Rust existem no Python com o mesmo nome (checado contra o contrato).
- **SC-007** *(adiado para a primeira versão, D-39)*: No teste com colegas, cada participante ouve a música e muda a velocidade com o próprio script em até 15 min, sem ajuda com Rust.

## Assumptions

- Escopo fechado pelas decisões D-35 a D-38; fora do escopo: PyPI (D-38), Windows/macOS (D-33), demo com OpenCV (marco 5), máquina de estados/mood (D-16).
- A API Rust do 002 + 003 está estável; se o binding exigir mudar o core, isso é decisão do Carlos (não é feito em silêncio).
- Versões de Python suportadas: CPython 3.10 ou mais novo (D-38).
- Nomes exatos das exceções e mapeamento a partir dos erros do core ficam no plano (D-37).
- Só Linux x86_64 com glibc comum (ex.: Ubuntu 22.04 ou mais novo); a biblioteca de áudio de runtime (ALSA) já vem na maioria das distros com som.
- O Python é o CPython padrão; outras implementações (PyPy) não são alvo.
- Documentação na ajuda do Python e no autocompletar entra como padrão razoável para "usar sem saber Rust" (D-02).
- Teste com colegas (US6, SC-007) e a parte "sem Rust / duas versões de Python" do SC-005 ficam para a primeira versão (D-39); o marco 4 fecha com a validação técnica do Carlos.
- Interromper a espera com Ctrl+C não para o player; o script decide.

## Human-Robot Interaction *(mandatory)*

### Interaction Context *(Principles I, VIII)*

- **People**: colegas do grupo de pesquisa que programam em Python (usuários da API); no uso final, a pessoa interagindo com o robô e quem estiver por perto.
- **Setting**: laboratório e computador pessoal; saída por alto-falante ou fone (inclusive Bluetooth).
- **Duration & frequency**: sessões de desenvolvimento e um teste com colegas de ~30–60 min.
- **Vulnerable groups**: nenhum esperado.

### Signal Contract *(Principles III, IV)*

| ID | Sensed (what, from whom) | Inferred state (+ confidence) | Output effect | When missing / out of range |
|----|--------------------------|-------------------------------|---------------|-----------------------------|
| **SIG-001** | Comandos vindos do script Python (velocidade/BPM, volume, transporte) | Não se aplica: a lib não infere estado de pessoas; isso fica na máquina de estados em Python (D-16) | Igual ao core (002/003) | Fora da faixa → limite + aviso; tipo errado → erro de tipo do Python; após estado terminal → ignorado + aviso |
| **SIG-002** | Pedidos de áudio do dispositivo (não de pessoas) | Não se aplica; dispositivo vivo/perdido como no 003 | Estado "dispositivo perdido", espera liberada | Igual ao 003 |

### Timing & Pacing *(Principle V)*

- **TIM-001**: A latência pedido→audível é a do core (~68 ms medida, D-27); o binding não acrescenta atraso perceptível.
- **TIM-002**: Suavidade igual ao core (rampas de velocidade e volume); o binding não muda transições.
- **TIM-003**: Chamadas de controle feitas do Python ≤ 1 ms (SC-002); espera com limite ±50 ms; Ctrl+C atendido em ≤ 1 s (SC-003).

### Failure & Degradation *(Principles III, VI)*

- **FAIL-001**: Dispositivo perdido → retrato "dispositivo perdido", espera liberada, mensagem `MOODULATOR[ERR]`, como no 003; o script Python nunca fica preso.
- **FAIL-002**: Uso errado da API (tipo errado, valor fora da faixa, comando após o fim) → erro de tipo do Python ou limite/aviso do core; nunca derruba o interpretador.
- **FAIL-003**: O desenvolvedor percebe a degradação pelo retrato, pelas linhas `MOODULATOR[...]` e pelo tipo da exceção.

### Privacy & Consent *(Principle II)*

- **PRIV-001**: Não se aplica: a lib não captura dados de pessoas; só lê arquivos de áudio indicados pelo script.
- **PRIV-002**: Não se aplica (sem sensoriamento de pessoas neste marco; a câmera chega no marco 5).
- **PRIV-003**: Mensagens vão só para o terminal local; nada é gravado ou enviado. No teste com colegas, só se anotam observações de uso, sem dados pessoais.

### Human Control & Transparency *(Principle VII)*

- **CTRL-001**: O script sempre pode parar o som (parar, liberar o player) e ser interrompido com Ctrl+C, inclusive durante a espera.
- **CTRL-002**: O retrato mostra o estado e os valores alvo e efetivos; erros têm tipo e mensagem claros.

### Safety Limits *(Principle I)*

- **SAFE-001**: Os tetos de volume e as faixas de velocidade do core continuam valendo a partir do Python; o binding não oferece caminho para contorná-los.
- **SAFE-002**: Liberar o player ou sair do script para o som; não fica áudio tocando "órfão".
- **SAFE-003**: Não se aplica: nenhuma emoção é inferida ou mostrada.

### Evaluation with People *(Principle VIII)*

- **EVAL-001**: No marco 4, validação técnica pelo Carlos. Teste com 2 a 4 colegas do grupo que programam em Python e não em Rust (D-27) adiado para a primeira versão (D-39).
- **EVAL-002**: Observação direta + pergunta aberta "o que foi confuso?"; tempo até o primeiro som. Amostra pequena e por conveniência (colegas do próprio grupo): serve para achar atritos, não para medir usabilidade de forma geral.
- **EVAL-003**: SC-007 atendido; pontos confusos registrados.

### Audio Output *(hri-audio)*

- **Listening setup**: fone (inclusive Bluetooth) ou caixa; no lab, outros ouvem.
- **AUD-001** *(I)*: Sem mudança no nível de saída; teto de volume do core mantido a partir do Python.
- **AUD-002** *(I, V)*: Rampas do core mantidas; o binding não introduz mudanças bruscas.
- **AUD-003** *(VI)*: Ao liberar o player ou sair do script, o som para sem ficar em loop ou travado.
- **AUD-004** *(V)*: Não se aplica: o áudio ainda não acompanha eventos visuais (marco 5).
- **AUD-005** *(III, VIII)*: Não se aplica ao core nem ao binding: o mapeamento estado → som fica na máquina de estados em Python, escrita por quem usa a lib (D-16).
- **AUD-006** *(I, II)*: Sem mudança; a lib não revela estado de pessoas.
