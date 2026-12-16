# Marcos

Ajustáveis, sem datas fixas. Um por vez.

| # | Marco | Estado |
|---|---|---|
| 1 | Rust puro: tocar um arquivo de áudio | **Concluído** (toca arquivo completo; decoder e player em módulos) |
| 2 | Alterar velocidade/BPM em tempo real (time-stretch, sem mudar o tom) | **Concluído** (WSOLA; teste de escuta ok em 2026-11-07; latência estimada em ~76 ms, D-15) |
| 3 | API Rust limpa e pequena | **Concluído** (2026-11-07; latência medida ~68 ms; pior chamada 111 µs e escuta ok em 2026-12-10; teste com colegas → marco 4, D-27) |
| 3.5 | Robustez antes do binding (`specs/003-enhancing`, D-29 a D-34): `DeviceLost`, `wait_timeout`, `rewind_on_end`, mensagens `MOODULATOR[...]` | **Implementado** (2026-12-10); T019 ok em 2026-12-15 (WSL); validação manual pendente (T017–T018) |
| 4 | Binding PyO3 + maturin, `import moodulator` funcionando (`specs/004-python-binding`, D-35 a D-39; teste com colegas → primeira versão) | **Implementado** (2026-12-15; 30 testes pytest, wheel abi3 local); escuta ok; pendente: T031 (Bluetooth, Linux nativo) |
| 5 | Demo com OpenCV controlando o áudio (`specs/005-hand-speed-demo`, D-40, D-41; `demo/`) | **Validado ao vivo** (2026-12-15, Fedora: segue a mão sem tremor nem estalo; quadro → comando 55–66 ms, mão → som ~130 ms; D-15 fechado); pendente: T025 (vídeo, SC-007) e T027 (10 min) |
| 6 | README, GIF da demo e repositório organizado (D-42) | **Concluído** (2026-12-15): README em inglês, artes em `assets/` (SVG), `musics/` fora do git; GIF da demo fica para depois |

Depois do marco 6: recursos extras de mixagem (ver `escopo_mvp.md`).

| Pós-6 | Feature | Estado |
|---|---|---|
| 006 | Filtro de timbre (`specs/006-tone-filter`, D-43): `set_tone`/`set_resonance`, Python e demo (eixo horizontal, retirado da demo em 2026-12-16, D-49) | **Implementado** (2026-12-15; testes e exemplos ok no WSL); escuta ok; pendente: demo ao vivo no Fedora (T034) |
| 007 | Pitch shift (`specs/007-pitch-shift`, D-44): `set_pitch(ratio)` 0,5..2,0, reamostrador próprio, velocidade vence no conflito, Python e demo (pinça) | **Implementado** (2026-12-15; testes e exemplos ok no WSL); escuta ok; pendente: demo ao vivo no Fedora com calibração da pinça (T034) |
| 008 | Reverb (`specs/008-reverb`, D-45): `set_reverb(0..1)`, FDN própria, cauda (pausa congela, seek apaga, fim soa até sumir), Python e demo (segunda mão) | **Implementado** (2026-12-15; testes e exemplos ok no WSL); escuta ok (T031); pendente: demo ao vivo no Fedora com duas mãos (T033) |
| 009 | Limitador e compressor (`specs/009-limiter-compressor`, D-46): limitador sempre ligado (lookahead 2 ms, teto `min(1, max_volume)`), `set_compression(0..1)`, Python e tecla `c` na demo | **Implementado** (2026-12-15; testes e exemplos ok no WSL); escuta ok (T028); pendente: demo ao vivo no Fedora (T030) |
| 010 | Máquina de estados de humor (`specs/010-mood-state-machine`, D-16/D-47): `moodulator.mood` em Python puro (pacote misto), estimativas com histerese, transições suaves, base + ajuste, `go`/`release`; teclas 1/2/3/0 na demo | **Implementado** (2026-12-15; testes e exemplo ok no WSL); escuta ok (T027); pendente: demo ao vivo no Fedora (T029) |
| Demo | Altura da mão + teclado escolhe o parâmetro (D-51; antes: poses → humores, D-50): v/p/t/r, valores somam, x reseta, 1/2/3 humores por cima | **Validado ao vivo** (2026-12-16, Fedora: Carlos testou, ficou bom) |
| 011 | Infraestrutura da primeira versão (`specs/011-release-infra`, D-48): CI a cada push no `main` e PR, versão única no workspace, Release por tag com wheels `manylinux_2_28` x86_64 e aarch64 verificadas, dica de ALSA, `docs/lancamento.md` | **Concluído** (2026-12-16): CI verde em push/PR, ensaios ok, **v0.1.0 lançada** (wheels x86_64 e aarch64); pendente: T013 (Carlos instalar a wheel e ouvir) |
| 012 | Detecção automática de BPM (`specs/012-bpm-detection`, D-52): BPM global ao abrir quando não informado, 60–200, confiança, `BpmSource` e campos no `Status`, Rust e Python | **Implementado** (2026-12-16; testes sintéticos, `pytest` e exemplo ok no WSL); pendente: T021 (Carlos: ≥ 5 músicas com BPM de referência + escuta) |

## Marco 2

- Spec, plano e tarefas: `specs/001-realtime-time-stretch/`. Decisões D-10 a D-14.
- Critério de pronto: mudar o BPM durante a reprodução sem alterar o tom e sem estalos audíveis (validar com `quickstart.md`).

## Critério de pronto do MVP

Uma pessoa do grupo roda a demo do marco 5 em Python e controla o áudio pela webcam.
