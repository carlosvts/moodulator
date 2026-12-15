# Escopo

## Dentro do MVP (marcos 1–6)

- Tocar arquivo de áudio.
- Mudar velocidade/BPM em tempo real, sem alterar o tom.
- API Rust pequena e limpa.
- Binding Python (PyO3 + maturin).
- Demo com OpenCV.
- README, GIF e repositório organizado.

## Fora do MVP (só depois do marco 6)

- Recursos extras de mixagem (múltiplas faixas, efeitos adicionais etc.).
- Qualquer coisa que não seja necessária para a demo do marco 5.

## Pós-marco 6 (ideias registradas em 2026-12-15)

Escolhida primeiro: **filtro de timbre** (`specs/006-...`). As demais ficam aqui até o Carlos escolher:

- Detecção automática de BPM (para `set_bpm` sem informar o BPM original).
- Pitch shift (mudar o tom sem mudar a velocidade): **feito**, `specs/007-pitch-shift` (D-44).
- Reverb (um botão, segunda mão na demo): **feito**, `specs/008-reverb` (D-45).
- Limitador sempre ligado + compressão opcional: **próxima**, `specs/009-...` (D-45); substitui o clamp da soma seco+molhado do reverb.
- Múltiplas faixas / stems, crossfade entre músicas.
- Helper de máquina de estados em Python (D-16): estados → parâmetros, com transições suaves e histerese. **Por último** (Carlos, 2026-12-15).
- Nó ROS 2 expondo o player (tópicos/serviços).
- Novas demos: presença/distância, gesto → timbre, expressão → BPM (esta infere emoção: princípio III).
- CI (GitHub Actions) + wheel manylinux + PyPI (D-38; exige licença).
- Windows/macOS (D-33).

## Fora do projeto

- Mudanças no lain-audio (projeto separado, em C).
- Uso de "Lain" no nome da lib.

## Regra

Se uma ideia nova aparecer, registre-a aqui como "pós-marco 6" em vez de implementá-la. Em dúvida, pergunte ao Carlos.
