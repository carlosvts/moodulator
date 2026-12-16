# Decisões

Formato: ID, data, decisão, motivo. Só entra aqui o que o Carlos decidiu.

## Tomadas

### D-01 — Reutilizar crates do ecossistema Rust (out/2026)
Usar crates existentes (I/O, decodificação, reprodução) em vez de reinventar a roda.

### D-02 — Foco da construção é HRI (out/2026)
Apesar de mixar qualquer áudio, o que guia a construção é o controle em tempo real por robô/visão. A lib deve ser fácil de usar por qualquer pessoa do grupo, a partir do Python.

### D-03 — Nome e identidade (out/2026)
Nome **moodulate**, mascote vaca. Não usar "Lain" (marca registrada; continua sendo o projeto em C).

### D-04 — Estrutura lib + `examples/`, sem `main.rs` (2026-10-11)
O pacote é uma biblioteca. Executáveis de demonstração ficam em `examples/`.

### D-05 — cpal + symphonia em vez de rodio (2026-10-11)
Motivo: ter controle sobre os samples (necessário para modificar velocidade/BPM e timbre em tempo real).

### D-06 — Módulos em arquivos próprios (2026-10-17)
- Decoder (symphonia) em `src/decoder.rs`, com `pub mod decoder;` no `lib.rs`.
- Player (cpal) em `src/player.rs`.
- Estilo de uso desejado: `moodulate::modulo::fn`.
- O `main` do exemplo só chama a lib; a lógica toda fica abstraída.

### D-07 — Time-stretch no marco 2 (2026-10-17)
Mudar velocidade/BPM **sem alterar o tom**, e não apenas "acelerar a música" (que também sobe o tom).

### D-08 — Roteiro por marcos, sem datas fixas
Seis marcos (ver `marcos.md`), ajustáveis. Recursos extras de mixagem só depois do marco 6.

### D-09 — Spec kit de HRI como método (nov/2026)
O moodulate é o primeiro caso de uso do spec kit de HRI (repo `speckit-hri`, voltado ao software). A IA é usada para acelerar o desenvolvimento e testar a viabilidade do kit; **as decisões de projeto continuam sendo do Carlos**.

### D-10 — Time-stretch por WSOLA próprio (2026-11-07)
Implementação própria de WSOLA (overlap-add no domínio do tempo), em Rust puro, sem crate de DSP. Motivo: simples, sem dependências, cabe no callback sem alocar e serve de aprendizado. Aceita-se algum artefato em transientes.

### D-11 — Parâmetro de velocidade via atomic (2026-11-07)
A velocidade chega ao callback como `f32` guardado em `AtomicU32` (bits). Motivo: lock-free, zero dependência, suficiente para um escalar. Comandos mais ricos (pause, seek) ficam para o marco 3.

### D-12 — Spec kit a partir do marco 2 (2026-11-07)
`hri-core` + `hri-audio` instalados (`.specify/`). Specs só do marco 2 em diante; o marco 1 fica sem spec.

### D-13 — Controle de velocidade no marco 2: handle `Speed` + play bloqueante (2026-11-07)
Um handle clonável (`Speed`, wrapper de `Arc<AtomicU32>`) é passado ao play, que continua bloqueante; outra thread chama `speed.set(x)`. A API definitiva (struct/enum de controle) continua sendo do marco 3.

### D-14 — WSOLA roda dentro do callback de áudio (2026-11-07)
Lê do áudio já decodificado em memória, com buffers pré-alocados. Sem thread produtora nem ring buffer. Motivo: sem dependência extra e menor latência.

### D-15 — TIM-001 aceito por estimativa no marco 2 (2026-11-07)
A latência pedido→audível fica estimada (~76 ms ≤ 100 ms), sem medição: medir exigiria mudar a API ou quebrar D-06. Revisitar no marco 5, quando a latência ponta a ponta (webcam → áudio) importar.

**Atualização (2026-12-15, marco 5)**: medido ao vivo no Linux nativo (Fedora) com a demo `demo/hand_speed.py --timing`: quadro → comando à lib 22–33 ms p50 (35–45 ms p95); com ~33 ms estimados da câmera, **55–66 ms ≤ 100 ms**. Mão → som estimado **~125–135 ms** (+68 ms do core, D-27). A parte da câmera continua estimada (não mensurável sem hardware). Pendência de latência ponta a ponta fechada.

### D-16 — Core desacoplado da visão (2026-11-07)
O core em Rust é só modulação de áudio. Quem reage à visão é uma máquina de estados no código Python; o "mood" do moodulator vem da camada Python/bindings.

### D-17 — Forma da API de controle (2026-11-07)
`Player` não bloqueante com thread de áudio própria e métodos (`play/pause/stop/wait`, `set_speed/set_bpm/set_volume/set_looping/seek`, `status()`). Criação por `Player::open`/`open_with(PlayerOptions)` com `Default`. Contrato: `specs/002-control-api/contracts/rust-api.md`.

### D-18 — Política de erros (2026-11-07)
Falhas de abertura/dispositivo e `set_bpm` sem BPM → `Result<_, MoodError>`. Valores de controle fora da faixa → limitados, aviso no terminal uma vez por entrada no limite, a música continua. Comando após `stop` → ignorado com aviso.

### D-19 — Volume e BPM (2026-11-07)
Teto de volume configurável na criação (padrão 1,0, máximo absoluto 4,0). BPM original opcional nas opções; habilita `set_bpm`. Rampa de volume ~200 ms.

### D-20 — Telemetria por snapshot (2026-11-07)
`status()` devolve estado, posição/duração, velocidade/volume alvo e efetivos, BPM, saúde do stream (erros, buffer, latência) e contadores de limitação.

### D-21 — Remover API do marco 2 (2026-11-07)
`play_file`, `play_with_speed` etc. saem; `stretch::Speed` vira `pub(crate)`.

### D-22 — Thread de áudio própria dona do stream (2026-11-07)
`Player::open` cria uma thread que monta e mantém o stream do cpal; erro de abertura volta por canal. `Player` fica `Send + Sync` (vira `#[pyclass]` normal no marco 4).

### D-23 — Comandos só por atomics (2026-11-07)
Um atomic por parâmetro; seek é "posição pendente" (último pedido vence). Sem fila nem dependência nova (estende D-11).

### D-24 — Superfície pública: `player` + `error` (2026-11-07)
`decoder` e `stretch` viram `pub(crate)`. Uso: `moodulator::player::Player`, `moodulator::error::MoodError`. Sem re-export na raiz.

### D-25 — Status sem sincronia estrita (2026-11-07)
`status()` lê atomics separados; campos podem divergir em até um callback. Documentado no `Status`.

### D-26 — Criação, fim e estado inicial (2026-11-07)
Opções inválidas em `PlayerOptions` → `Err(InvalidOption)`. `Finished` é terminal como `Stopped` (`play()` depois do fim: ignorado + aviso). Estado após `open`: `Paused` em 0 s.

### D-27 — Fechamento do marco 3 (2026-11-07)
Marco 3 fechado com `control_demo` ok e latência medida (~68 ms pior caso, fecha D-15). Ficam pendentes: medir o pior tempo de chamada (`speed_sweep`, SC-001) e confirmar por escuta a ausência de estalos em pause/seek/loop. O teste com colegas (T016) vai para o marco 4, com a API em Python.
Atualização (2026-12-10): pendências fechadas — pior chamada 111,5 µs; sem estalos em pause/seek/loop. Observado: com fone Bluetooth a latência do dispositivo sobe para ~200 ms (alto-falante: ~18 ms); a meta de 100 ms (TIM-001) pressupõe saída de baixa latência.

### D-28 — Nome único `moodulator` (2026-12-10)
Crate, repositório e módulo Python usam o mesmo nome: `import moodulator` (fecha o item em aberto sobre o nome). A origem continua "mood + modulate".

### D-29 — Dispositivo perdido (2026-12-10)
Detecção em duas camadas: (a) watchdog — o callback incrementa um contador atômico e a thread de áudio verifica se ele anda (limiar no plano, proposta ~500 ms); (b) callback de erro do cpal com dispositivo indisponível. Qualquer uma leva ao novo estado terminal `PlaybackState::DeviceLost` e libera `wait()`.

### D-30 — `rewind_on_end` (2026-12-10)
Nova opção em `PlayerOptions` (padrão `false`): ao chegar no fim sem loop, o player volta para `Paused` em 0 s, esperando um `play()`. Sem a opção, `Finished` continua terminal (D-26 mantido).

### D-31 — `wait` com timeout (2026-12-10)
Rust: mantém `wait()` e adiciona `wait_timeout(Duration) -> bool` (`true` se terminou). Python: `wait(timeout=None) -> bool`.

### D-32 — Padrão das mensagens (2026-12-10)
Avisos e erros da lib vão crus para o stderr, via helper interno, no formato `MOODULATOR[WARN]: msg` / `MOODULATOR[ERR]: msg`. Sem emoji (portabilidade futura para Windows/macOS).

### D-33 — Adiados da review de 2026-12-10
Compatibilidade de configuração do dispositivo (canais/sample rate exatos; Windows/macOS) fica para depois. Otimizações (WSOLA lento em debug, clipping com volume > 1, mensagens de `set_bpm`, decoder sem contador de erros, posição adiantada) não entram agora.

### D-34 — Plano do 003-enhancing (2026-12-10)
Limiares do watchdog: 500 ms parado (2 s antes do primeiro callback); ajustáveis se der falso positivo. Correção junto: `stop` com callback morto termina em `Stopped` (antes ficava `Playing`). Aceita a quebra de compatibilidade (`DeviceLost` no enum, campo novo em `PlayerOptions`). Mensagens via macros internas em `src/log.rs`.

### D-35 — Binding em crate separado num workspace (2026-12-15)
Cargo workspace: o core continua sem pyo3; o binding (pyo3 + maturin) fica num crate próprio. Motivo: `cargo test` do core não depende de Python e o core não ganha `#[cfg]` de binding.

### D-36 — API Python espelha a Rust 1:1 (2026-12-15)
Mesmos nomes e métodos do contrato `specs/002-control-api/contracts/rust-api.md` (`set_speed`, `play`, `status()`...), sem properties. Motivo: uma documentação só; o 002 já foi desenhado para mapear 1:1. Inclui `wait(timeout=None) -> bool` (D-31).

### D-37 — Erros como hierarquia de exceções (2026-12-15)
Exceção base `MoodulatorError` e subclasses por tipo de erro, para permitir `except` específico. Nomes e mapeamento a partir de `MoodError` ficam no plano.

### D-38 — Distribuição por wheel abi3 (2026-12-15)
No marco 4: `maturin develop` para o desenvolvimento e uma wheel abi3 (Linux x86_64, manylinux) gerada à mão para os colegas, que instalam só com `pip`, sem Rust. PyPI depois, quando o projeto crescer (marco 6 ou além). Python mínimo do abi3: **3.10** (padrão do Ubuntu 22.04, ainda com suporte).

### D-39 — Plano do 004-python-binding (2026-12-15)
- Workspace: core continua na raiz; binding em `moodulator-py/` (`default-members = ["."]`, `cargo test` na raiz sem Python).
- Opções: `PlayerOptions(...)` + `Player.open_with(path, options)`, 1:1 com o Rust (sem kwargs no `open`).
- Exceções: 5 categorias sob `MoodulatorError` — `FileError`, `FormatError`, `DeviceError`, `BpmUnknownError`, `InvalidOptionError`.
- Testes Python com `pytest` (só no venv de desenvolvimento).
- Wheel gerada localmente por enquanto; compatibilidade com glibc mais antiga (manylinux) e uso por outras pessoas só a partir da primeira versão.
- O teste com colegas (D-27) sai do marco 4 e vai para a primeira versão; o marco 4 fecha com a validação técnica do Carlos.

### D-40 — Escopo da demo do marco 5 (2026-12-15)
- Sinal: **altura da mão → velocidade** (sinal explícito, controlado pela pessoa; não infere emoção).
- Visão: OpenCV + MediaPipe (detecção de mão).
- Local: `demo/` na raiz, com dependências próprias (fora da lib e da wheel).
- Câmera: webcam passada ao WSL via usbipd; a demo também aceita um arquivo de vídeo no lugar da câmera (testes sem webcam e repetíveis).
- Faixa de velocidade da demo: **0,5–2,0** (mão embaixo → 0,5, meio → 1,0, em cima → 2,0); artefatos nas pontas aceitos.
- Latência mão → comando à lib: **≤ 100 ms** típico (total até o som ~170 ms com o core).

### D-41 — Plano do 005-hand-speed-demo (2026-12-15)
- Modelo do MediaPipe (`hand_landmarker.task`) baixado por `demo/get_model.sh` (versão fixa + SHA-256), fora do git.
- Suavização da altura com filtro One Euro.
- Lógica de controle pura em `demo/control.py`, testada com pytest; `demo/hand_speed.py` só integra câmera, detecção, janela e lib.
- Dependências da demo (`mediapipe`, que traz `opencv-contrib-python`) no mesmo `.venv` do marco 4, via `demo/requirements.txt`.
- Limite de variação da altura: **3 alturas/s** (`HandSpeedController.MAX_RATE`), aplicado depois do One Euro e independente dele (SAFE-002): o filtro quase não suaviza movimentos rápidos; com o limite, a velocidade muda no máximo ~15 % por quadro a 30 Hz. Confirmado pelo Carlos após o teste ao vivo (sem tremor nem estalo).

### D-42 — Marco 6: identidade visual, README e repositório (2026-12-15)
- Sem o fluxo completo do spec kit (escolha do Carlos: só artes, README e organização).
- Artes do artefato "Moodulate Logo" adaptadas para o nome certo: wordmark **m●●dulator** (os dois "o" são os olhos amarelos da vaca).
- Formato: SVG em `assets/`, com o texto da fonte Fredoka (OFL) convertido em contornos; o mascote já é pixel art em SVG.
- `musics/` sai do git (`git rm --cached`; a música tem direitos autorais); cada um usa o próprio arquivo de áudio. O histórico antigo não é reescrito.
- README da raiz em **inglês**; os docs continuam em português.

### D-43 — Escopo do filtro de timbre (2026-12-15)
- Primeira feature pós-marco 6 (ver `escopo_mvp.md`).
- Controle: um eixo **tone** em -1..+1 (0 = original; negativo = passa-baixa, mais abafado; positivo = passa-alta, mais brilhante).
- Ressonância **ajustável com teto Q 4** (expressivo: o moodulator é um modulador, não só musical), sem nunca passar do teto de volume.
- Orçamento de CPU do filtro: **≤ +10 %** sobre o callback sem filtro.
- Plano (`specs/006-tone-filter/research.md`): filtro **SVF TPT** escrito à mão (`src/filter.rs`, sem crate); **compensação de ganho pelo pico do Q** (som fora do pico abaixa até ~12 dB com Q 4); API **`set_tone`/`set_resonance`** + campos em `PlayerOptions`/`Status`; NaN/inf **ignorados com aviso**, como os demais controles.
- Filtro **depois do time-stretch** (decodificador → WSOLA → filtro → volume → saída).
- A demo da mão ganha o eixo horizontal → timbre (altura continua sendo velocidade).

### D-44 — Escopo do pitch shift (2026-12-15)
- Segunda feature pós-marco 6; a máquina de estados (D-16) fica para o fim da lista.
- Técnica: **WSOLA + reamostragem** (estica por velocidade ÷ tom e reamostra pelo tom, com anti-aliasing); sem dependência nova.
- API em **razão de frequência** (como `set_speed`), faixa **±12 semitons** = 0,5..2,0.
- Conflito com a faixa do WSOLA (velocidade ÷ tom fora de 0,25..4): **a velocidade vence**, o tom efetivo é limitado e informado no status.
- Demo: **pinça polegar–indicador** controla o tom (altura = velocidade e horizontal = timbre continuam).
- Plano (`specs/007-pitch-shift/research.md`): **reamostrador próprio** (sinc janelado com Kaiser, `src/resample.rs`), sem crate — `rubato` avaliada e descartada para não ficar preso a ela; tom 1,0 por caminho direto (som original, bit a bit, sem atraso) com crossfade de 10 ms; API **`set_pitch(ratio)`**, `PlayerOptions.pitch`, `Status.pitch_target/pitch/pitch_clamps`, `PITCH_MIN/MAX`.

### D-45 — Próximas features: reverb e limitador (2026-12-15)
- Ordem pós-007: **reverb** (`specs/008-...`) → **limitador/compressor** (`specs/009-...`) → máquina de estados (D-16) por último. Duas specs separadas, como 006/007.
- Reverb: **um botão `set_reverb(0..1)`** (0 = seco; 1 = sala grande e molhada; tamanho e mistura andam juntos).
- Limitador: **sempre ligado** no fim da cadeia, transparente, protegendo o teto de volume; **compressão opcional** ajustável pelo usuário (ex.: `set_compression(0..1)`, nome a confirmar no plano do 009).
- Demo: o reverb é controlado pela **altura da segunda mão** (embaixo = seco, em cima = sala grande); **sem a segunda mão, sem reverb** (volta a 0), mesmo com a mão principal no quadro.
- Cauda do reverb: **pausa congela** (some com o fade e continua ao retomar), **seek apaga** (trecho novo começa limpo), **fim da música deixa a cauda soar até sumir** antes de `Finished`; no loop a cauda passa por cima do recomeço.
- Plano do 008 (`specs/008-reverb/research.md`): **FDN de 8 linhas** com matriz Householder, escrita à mão em `src/reverb.rs` (sem crate); Freeverb e placa de Dattorro avaliados e descartados.

### D-46 — Escopo do limitador/compressor (009) (2026-12-15)
- **Limitador sempre ligado com teto fixo em 0 dBFS**, no fim da cadeia (depois do volume): substitui o clipping duro de hoje e só atua onde ele aconteceria (volume > 1, ressonância, reverb). Sem opção de teto na API.
- **Compressão por um botão `set_compression(0..1)`**: 0 = desligada; 1 = bem comprimida. Limiar, razão e ganho de compensação andam juntos (como o reverb). Parâmetros clássicos ficam fora.
- **Demo**: sem gesto novo; uma **tecla** alterna a compressão (ex.: `c`, 0 ↔ 0,7) com linha no HUD.
- Plano do 009 (`specs/009-limiter-compressor/research.md`): limitador com **lookahead de 2 ms** (atraso fixo; identidade abaixo do teto); **compressão antes do volume**; **clamp ±1 do reverb (008) removido** (o limitador cuida do pico); o fade de pausa/seek/stop passa para depois do limitador.
- Na implementação do 009 (Carlos): o teto do limitador passa a ser **`min(1, max_volume)`** (0 dBFS no máximo), para manter a garantia do 008 (pico ≤ teto de volume) sem o clamp do reverb. Continua sem opção na API.

### D-47 — Escopo da máquina de estados (010) (2026-12-15)
- **Python puro dentro do pacote `moodulator`** (ex.: `moodulator.mood`), como pede a D-16: o grupo lê e estende sem Rust. O pacote vira "misto" no maturin (módulo nativo interno + `__init__.py` que reexporta tudo); `import moodulator` continua igual.
- **Entrada por rótulos com confiança**: o código do usuário informa estimativas (ex.: `observe("alegre", 0.8)`); a máquina só troca de estado com confiança acima de um limiar por um tempo mínimo (histerese) e volta ao neutro sem observações. Também aceita ir direto a um estado (ex.: `go("calmo")`). Estado inferido é tratado como incerto (princípio III).
- **Demonstração**: exemplo sem câmera com roteiro de observações simuladas (com ruído, para ver a histerese) e **teclas** na demo da mão escolhendo estados. Sem inferência nova de pessoa (sem rosto/emoção).
- **Estado define a base**: o estado dá a base de cada parâmetro e o código dá um ajuste em cima, pela própria máquina (ex.: velocidade = base do humor combinada com a mão); os dois não brigam pelo mesmo controle.
- **Tempos padrão "calmos"**: entrada 0,6, saída 0,4, confirmação 1 s, mínimo de 3 s no estado, neutro após 2 s sem estimativas, transição de 2 s (todos configuráveis).
- **Forçar um estado prende em modo manual**: estimativas não causam trocas até o código devolver o controle (automático); senão a volta ao neutro sem estimativas desfaria a tecla da demo em 2 s.
- Plano (`specs/010-mood-state-machine/research.md`): **pacote misto** no maturin (`moodulator._core` + `moodulator/__init__.py` + `moodulator/mood.py`); binding exporta as **constantes de faixa** (`SPEED_MIN/MAX` etc.); ajuste **natural por parâmetro** (velocidade, tom, volume e ressonância multiplicam; timbre, reverb e compressão somam); **`update()` devolve a troca** (ou `None`); demo com estados **calmo / alegre / agitado** nas teclas 1/2/3 e 0 = neutro automático.

### D-48 — Infraestrutura da primeira versão (011) (2026-12-15)
- **Distribuição**: Releases no GitHub com o repositório **privado**: uma tag dispara o CI, que gera as wheels e as anexa à Release; colegas com acesso instalam com `pip` a partir do arquivo. Licença, repositório público e PyPI ficam para depois (atualiza a D-38).
- **CI** a cada push no `main` e a cada pull request (ajuste de 2026-12-15: push em qualquer branch dobrava os minutos com PR aberto) (GitHub Actions, Ubuntu): `cargo fmt --check`, clippy nos dois crates, `cargo test`, `maturin build` + `pytest` (`moodulator-py/tests` e `demo/tests`); testes que precisam de áudio pulam sem dispositivo.
- **Plataformas das wheels**: Linux **x86_64 e aarch64** (PCs do laboratório e computadores de robô, ex.: Raspberry Pi, Jetson); o aarch64 só é verificado por importação, sem áudio.
- **Versão**: SemVer 0.x a partir de 0.1.0; a versão mora só no `Cargo.toml` e a tag `vX.Y.Z` tem de bater com ela (o CI confere); em 0.x, quebras de API sobem o número do meio.
- Plano (`specs/011-release-infra/research.md`): wheels **manylinux_2_28 com a ALSA do sistema** (não empacotada; o colega instala `libasound2`/`alsa-lib`); aarch64 em **runner ARM nativo** (`ubuntu-24.04-arm`); **dica clara** no `import moodulator` quando falta a `libasound`; **actions oficiais com versões fixas** (checkout, artifacts, maturin-action, rust-toolchain, rust-cache).

## D-49 — Demo sem eixo horizontal e com painel enxuto (2026-12-16)

- Teste ao vivo no Fedora: a posição horizontal da mão (timbre, 006) mexia no som quase o tempo todo e não dava para ouvir a música normalmente; a janela tinha ~10 linhas de texto.
- Decisão do Carlos: **tirar o eixo horizontal da demo** (a lib continua com `set_tone`; os humores ainda usam timbre) e **painel menor sempre visível**: humor, velocidade/tom, efeitos ligados e teclas, sem os números "now", GR e limitador. Indicador da câmera, mãos e barras continuam.

## D-50 — Demo: poses da mão escolhem o humor (2026-12-16)

- Teste ao vivo: duas mãos confundiam, e mudar o tom (pinça) junto com a velocidade (altura) ficava ruim.
- Decisão do Carlos: **uma mão, poses → humores** pela máquina de estados (010). Reconhecedor de gestos do MediaPipe (`gesture_recognizer.task`, ~8 MB, versão 1, SHA-256 fixo no `get_model.sh`). Mapa: **punho → calmo, polegar para cima → alegre, paz → agitado, palma aberta → neutro**; sem mão → neutro pela própria máquina.
- **Saem** da demo: altura → velocidade, pinça → tom, segunda mão → reverb (a lib continua igual). **Ficam** as teclas: espaço, c, 1/2/3/0, q.
- Feito **direto na demo**, sem spec nova (escolha do Carlos; registrado no feedback do kit).

## D-51 — Demo: altura da mão + teclado escolhe o parâmetro (2026-12-16)

- Teste ao vivo das poses (D-50): não mostrava bem as mudanças para o professor; a altura da mão (marco 5) era o que funcionava.
- Decisão do Carlos: **a mão só sobe e desce**; o teclado escolhe o que ela muda: **v velocidade, p tom, t timbre, r reverb**. Ao trocar, o parâmetro anterior **fica no valor** (efeitos se somam); **x** volta tudo ao original; **sem mão, o escolhido volta ao original em ~2,5 s**. Humores **1/2/3** (0 = neutro) continuam como base, com a mão ajustando por cima; **c** liga/desliga a compressão. Substitui o D-50 (poses e o modelo de gestos saem; volta o `hand_landmarker.task`).

## D-52 — Detecção automática de BPM (2026-12-16)

- Spec `specs/012-bpm-detection`. Decisões do Carlos:
  - Estima um BPM global **ao abrir**, só quando `bpm` não foi informado; o informado sempre vence.
  - **Sem confiança → BPM desconhecido** + um aviso `MOODULATOR[WARN]`; nunca inventa.
  - Escopo: **um BPM global**, 60–200 BPM; sem beat grid nem andamento variável.
- Plano (Carlos):
  - **Método próprio** (fluxo espectral → autocorrelação), com a dependência nova **`rustfft`**.
  - Metade/dobro resolvido por **preferência suave por 120 BPM**.
  - Confiança = autocorrelação no período escolhido; limiar inicial 0,30, a calibrar.
  - API: `BpmSource` (`Given`/`Detected`/`Unknown`), `Status.bpm_source` e `Status.bpm_confidence`, em Rust e Python.

## D-53 — Abrir o projeto (2026-12-16)

- Spec `specs/013-public-release`. Decisões do Carlos:
  - **Licença MIT**: permite distribuir, mas exige o crédito "Copyright (c) 2026 Carlos Vinícius".
  - **Histórico do git mantido como está**: as músicas removidas em 2026-12-15 e o e-mail nos commits continuam lá; ele foi avisado do risco.
  - **PyPI + Releases**: publicado pelo CI na tag, por trusted publishing (sem token). Tags `-rc` ficam só na Release do GitHub.
  - **Só licença e metadados**: sem CONTRIBUTING, SECURITY, código de conduta nem templates de issue.
  - **Página do PyPI** com um README curto em inglês (`moodulator-py/README-pypi.md`).
- Plano:
  - Job `pypi` depois da Release, com as mesmas wheels verificadas, sem sdist.
  - `LICENSE` copiado no pacote Python.
  - Submódulo por HTTPS.
  - Ordem: tudo no `main` → abrir (aprovação do Carlos) → PyPI configurado pelo Carlos → tag `v0.2.0`.

## Em aberto (não assumir)

- **Princípios de projeto da constituição** (`.specify/memory/constitution.md`, seção "Project Principles"): a preencher pelo Carlos.
