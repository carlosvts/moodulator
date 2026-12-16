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

- Detecção automática de BPM (para `set_bpm` sem informar o BPM original): **feito**, `specs/012-bpm-detection` (D-52).
- Pitch shift (mudar o tom sem mudar a velocidade): **feito**, `specs/007-pitch-shift` (D-44).
- Reverb (um botão, segunda mão na demo): **feito**, `specs/008-reverb` (D-45).
- Limitador sempre ligado + compressão opcional: **feito**, `specs/009-limiter-compressor` (D-46); substituiu o clamp da soma seco+molhado do reverb.
- Ideia futura (fora do 009, D-46): parâmetros clássicos da compressão (limiar, razão, ataque, soltura) e limitador por "true peak".
- Múltiplas faixas / stems, crossfade entre músicas.
- Helper de máquina de estados em Python (D-16): estados → parâmetros, com transições suaves e histerese. **Feito**, `specs/010-mood-state-machine` (D-47).
- Ideias futuras (fora do 010): detector de expressão/emoção (com cuidado de privacidade e incerteza), várias máquinas sincronizadas, estados aprendidos.
- Nó ROS 2 expondo o player (tópicos/serviços).
- Novas demos: presença/distância, gesto → timbre, expressão → BPM (esta infere emoção: princípio III).
- CI (GitHub Actions) + wheels manylinux x86_64/aarch64 em Releases privadas: **feito**, `specs/011-release-infra` (D-48). Ainda fora: PyPI, repositório público e licença.
- Windows/macOS (D-33).

## Fora do projeto

- Mudanças no lain-audio (projeto separado, em C).
- Uso de "Lain" no nome da lib.

## Regra

Se uma ideia nova aparecer, registre-a aqui como "pós-marco 6" em vez de implementá-la. Em dúvida, pergunte ao Carlos.
