# Visão

## Resumo

**moodulator** (mood + modulate) é uma biblioteca em Rust de mixagem de áudio, com bindings para Python via PyO3. Mixa qualquer áudio (músicas e áudio em geral), mas a construção é guiada por **HRI**.

## Problema / motivação

Em projetos de HRI, o áudio costuma ser estático. A ideia é que um robô, ou um pipeline de visão computacional (ex.: OpenCV), controle o áudio **em tempo real**, reagindo à pessoa:

- mudar o BPM conforme a expressão facial (ex.: acelerar quando a pessoa está feliz);
- mudar o timbre conforme o gesto ou a posição da mão.

## Camadas

O core em Rust é **só modulação de áudio** (velocidade, volume, transporte), desacoplado da visão. Quem reage à pessoa é uma máquina de estados no código Python; o "mood" vem dessa camada (D-16).

## Público

Qualquer pessoa do grupo de pesquisa (incluindo o autor) deve conseguir usar a lib **a partir do Python**, sem conhecer Rust.

## Origem

Inspirada na mixagem de áudio do projeto Moktak (via attention-aware-toy), mas feita para ser mais robusta, com mais mecanismos e útil para qualquer áudio, não só aquele caso.

## Identidade

- Nome: **moodulator**. Não usar "Lain": é marca registrada, e Lain continua sendo o nome do projeto separado em C (lain-audio).
- Mascote: vaca em pixel art atrás de uma mesa de mixagem; wordmark **m●●dulator** (os dois "o" são os olhos). Arquivos em `assets/` (D-42).

## Relação com o lain-audio

São projetos **separados**. O lain-audio (C) nasceu para estudo de DSP; o moodulator é a lib em Rust, maior e voltada a HRI.

## Contexto de uso do autor

O Carlos vem de C/C++ e está aprendendo Rust escrevendo o código à mão. O moodulator também é o primeiro caso de uso do spec kit de HRI dele (SDD para o software, não para o robô), usado para acelerar o desenvolvimento com IA e testar a viabilidade do kit.
