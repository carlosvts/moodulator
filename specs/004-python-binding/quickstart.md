# Quickstart: validar 004-python-binding

Pré-requisitos (Linux/WSL): Rust stable, `pkg-config`, `libasound2-dev`, Python ≥ 3.10 com `venv`. No WSL, áudio via WSLg (`libasound2-plugins` + `~/.asoundrc` apontando para o pulse).

```sh
# Core: continua sem Python (FR-014)
cargo fmt --check && cargo clippy --all-targets && cargo test

# Binding
cargo clippy -p moodulator-py --all-targets

# Ambiente de desenvolvimento (uma vez)
python3 -m venv .venv && . .venv/bin/activate
pip install "maturin>=1.16,<2" pytest

# Desenvolvimento: compila e instala no venv (FR-013, US5.3)
maturin develop --release -m moodulator-py/Cargo.toml
pytest moodulator-py/tests

# Exemplo equivalente ao control_demo (FR-016)
python moodulator-py/examples/control_demo.py musics/i-wish-you-love.mp3

# Wheel abi3 local (D-38; só glibc >= a desta máquina, ver research)
maturin build --release -m moodulator-py/Cargo.toml
pip install --force-reinstall target/wheels/moodulator-*-cp310-abi3-*.whl
```

Esperado:

- `import moodulator` funciona; `help(moodulator.Player)` mostra a documentação (FR-001, FR-015).
- `pytest`: exceções por categoria e capturadas pela base (SC-004); nomes do contrato presentes (SC-006); `wait(1.0)` tocando → `False` em 1 s ±50 ms (SC-003). Testes com dispositivo pulam se não houver saída de áudio.
- `control_demo.py`: todos os comandos audíveis (SC-001); pior chamada de controle ≤ 1 ms (SC-002); linhas da lib com `MOODULATOR[...]` (FR-011).
- Ctrl+C durante `wait()` sem limite → `KeyboardInterrupt` em ≤ 1 s, 10× (SC-003).
- Sair do script com música tocando → o som para e o processo termina (FR-010).

## Adiado para a primeira versão (D-39)

- SC-005 em máquina sem Rust e em duas versões de Python, teste com colegas (US6, SC-007) e wheel para glibc mais antiga (research, "Wheel e glibc").

## Resultado

(preencher na implementação)
