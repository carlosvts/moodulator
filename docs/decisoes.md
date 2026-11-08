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

## Em aberto (não assumir)

- **API de controle**: a inclinação é uma struct ou enum para controlar a reprodução; formato exato não decidido.
- **Nome do repositório vs. nome da lib**: o repo é `github.com/carlosvts/moodulator`; a lib se chama `moodulate`. Confirmar se é intencional.
- **Princípios de projeto da constituição** (`.specify/memory/constitution.md`, seção "Project Principles"): a preencher pelo Carlos.
