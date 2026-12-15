# Marcos

Ajustáveis, sem datas fixas. Um por vez.

| # | Marco | Estado |
|---|---|---|
| 1 | Rust puro: tocar um arquivo de áudio | **Concluído** (toca arquivo completo; decoder e player em módulos) |
| 2 | Alterar velocidade/BPM em tempo real (time-stretch, sem mudar o tom) | **Concluído** (WSOLA; teste de escuta ok em 2026-11-07; latência estimada em ~76 ms, D-15) |
| 3 | API Rust limpa e pequena | **Concluído** (2026-11-07; latência medida ~68 ms; pior chamada 111 µs e escuta ok em 2026-12-10; teste com colegas → marco 4, D-27) |
| 3.5 | Robustez antes do binding (`specs/003-enhancing`, D-29 a D-34): `DeviceLost`, `wait_timeout`, `rewind_on_end`, mensagens `MOODULATOR[...]` | **Implementado** (2026-12-10); T019 ok em 2026-12-15 (WSL); validação manual pendente (T017–T018) |
| 4 | Binding PyO3 + maturin, `import moodulator` funcionando (`specs/004-python-binding`, D-35 a D-39; teste com colegas → primeira versão) | **Implementado** (2026-12-15; 30 testes pytest, wheel abi3 local); escuta ok; pendente: T031 (Bluetooth, Linux nativo) |
| 5 | Demo com OpenCV controlando o áudio (`specs/005-hand-speed-demo`, D-40, D-41; `demo/`) | **Implementado** (2026-12-15; 21 testes pytest, vídeo sintético ok, quadro → comando ~15 ms p50); pendente: teste ao vivo no Linux nativo (webcam via usbipd no WSL chega corrompida) |
| 6 | README, GIF da demo e repositório organizado | Pendente |

Depois do marco 6: recursos extras de mixagem (ver `escopo.md`).

## Marco 2

- Spec, plano e tarefas: `specs/001-realtime-time-stretch/`. Decisões D-10 a D-14.
- Critério de pronto: mudar o BPM durante a reprodução sem alterar o tom e sem estalos audíveis (validar com `quickstart.md`).

## Critério de pronto do MVP

Uma pessoa do grupo roda a demo do marco 5 em Python e controla o áudio pela webcam.
