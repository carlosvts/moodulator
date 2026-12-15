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
maturin build --release --compatibility linux -m moodulator-py/Cargo.toml   # sem empacotar a libasound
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

### Automático (2026-12-15, WSL2 + WSLg, Python 3.14.4, PyO3 0.30.1, maturin 1.16.0)

- Core: `cargo fmt --all --check` ok; `cargo clippy --all-targets` e `cargo clippy -p moodulator-py --all-targets` sem avisos; `cargo test` 32 passaram (sem Python, FR-014).
- `maturin develop` ok, **sem** a feature `extension-module`; `import moodulator` e `help(md.Player.wait)` ok (FR-001, FR-013, FR-015).
- `pytest moodulator-py/tests`: **30 passaram, 0 pulados** (o WSLg tem saída de áudio). Cobre: transporte e retrato (US1/US2), `wait(1.0)` 1 s ±50 ms, após `stop` rápido, `wait(0/-1)`, `NaN/inf` → `ValueError`, Ctrl+C 10× ≤ 1 s com o player seguindo, outra thread andando (US3, SC-003); exceções por categoria + base (SC-004); valores extremos dentro das faixas (SAFE-001); sair tocando → processo termina (SAFE-002); nomes do contrato no módulo e no `.pyi` (SC-006).
- `control_demo.py`: roteiro completo ok; `wait(1.0)` tocando → `False` em 1000 ms; após `stop` → `True` em 8 ms; `rewind_on_end` → `Paused` em 0,0 s; pior chamada de controle do Python **32,5 µs**; linhas da lib só com `MOODULATOR[WARN]: ` (e os `MOODULATOR[ERR]` de `snd_pcm_avail_delay` do WSLg, ver 003) (FR-011, SC-002).
- 30 s a 30 Hz mudando a velocidade: 897 iterações, pior `set_speed` + `status` **147,5 µs** (SC-002).
- Wheel: `moodulator-0.1.0-cp310-abi3-linux_x86_64.whl`; num venv novo fora do repo, `pip install` + `import` + tocar ok (SC-005 local). O pacote traz `__init__.py`, `__init__.pyi`, `py.typed` e `moodulator.abi3.so`.
- n/a confirmados (T033): PRIV-001..003 (nenhum dado de pessoa; nada gravado ou enviado), SAFE-003, AUD-004..006 (inalterados, D-16).
- EVAL (T034): validação técnica acima; EVAL-002/003 (colegas) adiados para a primeira versão (D-39).

### Escuta (Carlos, 2026-12-15)

- `control_demo.py` rodado pelo Carlos no terminal: todos os comandos audíveis, sem picotes; rampas e rewind como no Rust (SC-001, T030). Pior chamada nessa execução: 241,8 µs (≤ 1 ms). Reapareceu a mistura de stdout/stderr numa linha `MOODULATOR[ERR]` (mesmo caso registrado no 003; só estético).

### Pendente (Carlos)

- T031 (Linux nativo, junto com T017 do 003): desligar o fone Bluetooth durante `wait()` no Python → `True`, `DeviceLost`, `MOODULATOR[ERR]`.
