# Feedback do spec kit de HRI

Observações coletadas ao usar o `speckit-hri` no moodulator.

## 2026-11-07 — Kit não inicializado num projeto já em andamento

- O repo tem `speckit-hri/` copiado, mas não tem `.specify/`: os presets nunca foram instalados (`specify preset add --dev ...`).
- O marco 1 foi feito sem spec/plano/tarefas. O README do kit não diz como entrar no fluxo no meio de um projeto (fazer spec retroativa do que já existe? começar só do próximo marco?).
- Também não fica claro se o kit deve ficar vendorizado dentro do repo do projeto ou ser referenciado por caminho externo.

## 2026-11-07 — Primeira spec (001-realtime-time-stretch)

- `specify init --here --force --non-interactive --integration claude --preset <hri-core>` funcionou sem tocar em `CLAUDE.md`/`AGENTS.md`/`docs/`. Bom.
- A constituição semeada deixa "Project Principles" com placeholders; o fluxo não obriga a preenchê-los antes da spec.
- Features sem sensoriamento (marco 2 é só a lib de áudio) forçam várias linhas "Não se aplica" em Signal Contract, Privacy e AUD-004/005. Talvez valha um atalho tipo "feature sem sensoriamento: PRIV-* n/a".
- Os templates são em inglês; o projeto documenta em português. A spec mistura os dois (cabeçalhos em inglês).
- `/speckit-tasks` exige 1 tarefa de implementação + 1 de verificação para **todo** ID HRI, inclusive os "n/a". Resolvi com uma tarefa única de "confirmar n/a" (T017), mas a regra não prevê esse caso.
- O plano cobre bem o que é HRI, mas não tem lugar para "decisões de design que precisam do dono" (ex.: forma da API, onde o DSP roda). Tive que perguntar fora do fluxo.
- O princípio V pede timing "verificado por medição", mas para uma lib o ponto de medição pode estar atrás da API. O kit não diz se uma estimativa justificada é aceitável; registrei como D-15.

## 2026-11-07 — Spec 002-control-api (marco 3)

- Para uma feature cujo "produto" é a própria API (lib), a regra "spec sem detalhes de API" briga com o objetivo. Mantive a spec agnóstica e pus o formato da API em `contracts/` já na fase de spec, antes do `/speckit-plan`. O kit poderia prever isso para projetos do tipo biblioteca.
- A entrevista (3 rodadas) rendeu mais que o limite de 3 `[NEEDS CLARIFICATION]` do `/speckit-specify`; usei a seção Clarifications para registrar tudo.
- O Signal Contract presume que o software infere estados; num core de áudio desacoplado da visão (D-16) a coluna "Inferred state" vira sempre "não se aplica".

## 2026-12-15 — Marco 6 (README, artes, organização)

- O marco 6 foi feito sem spec/plano/tarefas, por escolha do Carlos: é trabalho de documentação e identidade visual, sem comportamento novo. O kit não diz quando uma feature é "pequena demais" para o fluxo completo; um caminho curto (ex.: só checklist) ajudaria.
- No 005 (demo com câmera), o Signal Contract e o PRIV- funcionaram bem; a seção HRI pegou o indicador de câmera ativa e o "nada gravado" antes da implementação.

## 2026-12-15 — 006 (filtro de timbre) e 007 (pitch shift)

- No 007, uma decisão técnica do plano mudou na implementação: o reamostrador ficou **sem atraso** (lê adiantado da fonte), em vez do atraso fixo de 33 amostras do plano. O `/speckit-implement` não tem passo para "desvio do plano"; registrei à mão no research, plan, spec e tasks. Um campo "Desvios" no quickstart/resultado, ou uma regra no implement, ajudaria.
- Metas de desempenho (SC-007) definidas na spec antes de se conhecer o custo real da técnica (o time-stretch dobra o trabalho com tom alto). Foi preciso revisar o SC no plano com o OK do Carlos. O kit poderia sugerir marcar metas de CPU como "a confirmar no plano".
- O SC-007 só ficou confiável com um A/B intercalado contra o commit anterior (worktree temporário): números absolutos variam ±10 % entre execuções no WSL. Vale o kit recomendar A/B para metas de "+X % de custo".

## 2026-12-15 — 008 (reverb)

- Duas decisões de UX surgiram só no plano (o que fazer com a cauda no fim e no loop). A spec tinha "definir comportamento" para pausa/seek, mas não para fim/loop; o loop acabou exigindo um ajuste na spec durante o plano (apagar a cauda ali seria um corte). O template de spec de áudio poderia listar os eventos de transporte (pausa, seek, loop, fim, stop) como checklist para efeitos com memória.
- Testes de "sem saltos" com limite baseado no sinal de entrada não servem para efeitos que acrescentam agudos (reverb): o limite precisa vir do próprio efeito fora do evento testado. Vale uma nota no kit/hri-audio.

## 2026-12-15 — 009 (limitador/compressor)

- Uma decisão do plano (tirar o clamp do reverb) quebrou uma garantia de outra feature (SC-003 do 008: pico ≤ teto de volume), e isso só apareceu ao rodar os testes do 008. O plano poderia ter um passo "garantias de features anteriores que esta mudança toca" (checar SC/SAFE das specs vizinhas), não só a constituição.
- Ajustar uma decisão no meio da implementação (teto `min(1, max_volume)`) exigiu editar spec, research, data-model, contrato e plano à mão; o kit não tem um fluxo leve de "emenda" registrada.

## 2026-12-15 — 010 (máquina de estados)

- O template de tasks assume que tudo vira código numa linguagem só; aqui a feature é Python dentro de um pacote Rust, e a primeira tarefa (layout misto do maturin) é pré-requisito de todas as outras. Funcionou bem como "Setup", mas o template não sugere uma checagem de "nada quebrou" depois de mexer no empacotamento (fiz à mão: pytest + wheel num venv novo).
- Critério de tempo "pior caso ≤ 1 ms" em Python no WSL é sensível a preempção do sistema; a spec poderia dizer como medir (ex.: menor de N execuções por quadro, ou p99) para não depender de interpretação na implementação.

## 011 (infraestrutura)

- Feature sem pessoas sensoriadas: quase toda a seção HRI vira "não se aplica" com justificativa. O kit poderia ter um perfil "infra/build" com subseções enxutas, em vez de exigir AUD-001..006 um a um.
- Parte da validação só acontece depois de push/tag (efeito externo, precisa de aprovação). O template de tasks não distingue tarefas "locais" de "com efeito externo"; marquei na mão ("aprovação do Carlos").

## Demo D-49/D-50 (fora do fluxo)

- Mudanças de interação vindas de teste ao vivo (tirar o eixo horizontal; trocar gestos contínuos por poses → humores) foram feitas direto na demo, sem spec, por escolha do Carlos. O kit não tem um caminho leve para "ajuste de UX depois do teste com gente" (EVAL → mudança): ou é feature nova completa ou fica fora. Um "amendment" curto (spec delta + tarefas) ajudaria.

## 012-bpm-detection (2026-12-16)

- O template HRI pede Signal Contract, Privacy & Consent, Evaluation etc. mesmo quando a feature não sensoria pessoas (aqui só analisa o arquivo de áudio). Preencher com "não se aplica" funcionou, mas o kit poderia ter um atalho para features sem pessoa sensoriada.
- A spec citou de memória uma faixa de velocidade errada (0,5–2,0 da demo, em vez de 0,25–4,0 do core); só apareceu na implementação. Sugestão para o kit: o plano conferir os valores numéricos da spec contra o código antes de fechar.
