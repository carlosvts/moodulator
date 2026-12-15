# AGENTS.md — moodulator

Instruções para agentes de IA que trabalham neste repositório. Leia este arquivo e os de `docs/` antes de agir.

## O que é o projeto

**moodulator** é uma biblioteca em Rust de mixagem de áudio (músicas e áudio em geral) com bindings para Python via PyO3. O foco é **HRI (interação humano-robô)**: um robô ou um pipeline de visão computacional (ex.: OpenCV) controla o áudio em tempo real, por exemplo mudando o BPM conforme a expressão ou o gesto de uma pessoa. O nome vem de "mood + modulate"; o mascote é uma vaca em pixel art.

Ponto forte pretendido: qualquer pessoa do grupo de pesquisa deve conseguir usar a lib **a partir do Python**, sem saber Rust.

> Atenção: o **lain-audio** (em C) é outro projeto. Não misturar.

## Fonte da verdade

1. `docs/` — visão, decisões, arquitetura, marcos e escopo.
2. Spec kit de HRI (ver seção abaixo).
3. O código.

Se algo aqui contradiz o código ou o spec, **pare e pergunte**; não resolva sozinho.

## Regras de decisão (importante)

- **Decisões de projeto são do Carlos** (arquitetura, escolha de crate, forma da API, escopo). Em qualquer decisão em aberto, apresente as opções com prós e contras e espere ele escolher.
- Não adicione dependências, módulos públicos ou mudanças de API sem aprovação explícita.
- Não amplie o escopo. O MVP vem primeiro; recursos extras de mixagem só **depois do marco 6** (ver `docs/marcos.md`).
- Decisões já tomadas estão em `docs/decisoes.md`. Não as reverta; se achar que uma está errada, diga e justifique.
- Itens "em aberto" em `docs/decisoes.md` não podem ser assumidos.

## Convenções técnicas já decididas

- Estrutura: **lib + `examples/`**, sem `src/main.rs`.
- Áudio: **cpal** (saída) + **symphonia** (decodificação). Não usar rodio (queremos controle sobre os samples).
- Preferir crates existentes do ecossistema a reinventar a roda.
- Módulos em arquivos próprios (`src/decoder.rs`, `src/player.rs`), declarados com `pub mod` no `lib.rs`; o estilo de uso desejado é `moodulator::modulo::funcao`.
- O `main` dos exemplos só chama a lib; toda a lógica fica abstraída na lib.
- Bindings: **PyO3 + maturin**; meta é `import moodulator` funcionando.
- Áudio em tempo real: não alocar, bloquear ou fazer I/O dentro do callback de áudio.

## Como trabalhar

- Trabalhe em **um marco por vez**, em tarefas pequenas e revisáveis.
- Mudanças pequenas, com explicação curta do porquê (o Carlos está aprendendo Rust).
- Rode `cargo fmt`, `cargo clippy` e `cargo test` antes de dizer que terminou; reporte o resultado real.
- Não declare algo como funcionando sem ter executado.
- Ao retomar o trabalho, leia `docs/marcos.md` e o estado do repositório para descobrir onde o projeto está; só pergunte o que o repositório não responde.

## Spec kit de HRI

Este repositório usa o spec kit de HRI do Carlos (SDD, voltado ao software, não ao robô). O moodulator é o primeiro caso de uso do kit, que também está sendo testado quanto à viabilidade. Siga o fluxo do kit (spec → plano → tarefas → implementação).

<!-- TODO (Carlos): informar aqui o caminho do spec kit no repo e os comandos/fluxo, ex.: .speckit/ ou specs/ -->

Se o kit for ambíguo, incompleto ou atrapalhar o trabalho, **registre a observação** (ex.: em `docs/feedback-speckit.md`) em vez de contorná-lo em silêncio: o objetivo também é validar o kit.
