# Contrato: workflows e instalação (011)

## `.github/workflows/ci.yml`

| Item | Valor |
|---|---|
| Gatilhos | `push` no `main`, `pull_request`, `workflow_call`, `workflow_dispatch` |
| Concorrência | grupo `ci-${{ github.ref }}`, `cancel-in-progress: true` |
| Permissões | `contents: read` |
| Job `rust` | fmt `--check`; clippy `-D warnings` no core e em `moodulator-py`; `cargo test` |
| Job `python` | Python 3.10; `maturin develop --release`; `pytest -rs moodulator-py/tests demo/tests` |
| Sucesso | todos os passos verdes; testes pulados só por "música ausente" ou "sem dispositivo de áudio" |

## `.github/workflows/release.yml`

| Job | Depende de | Faz | Falha quando |
|---|---|---|---|
| `version` | — | compara a tag com a versão do workspace | tag ≠ versão |
| `ci` | `version` | `uses: ./.github/workflows/ci.yml` | qualquer checagem |
| `build` (x86_64, aarch64) | `ci` | wheel manylinux_2_28 com `maturin-action`; artefato | erro de build |
| `verify` (x86_64, aarch64) | `build` | Python 3.10 e 3.13 limpos + `ci/smoke.py`; sem `libasound2` → dica | qualquer verificação |
| `release` | `verify` (todos) | `gh release create` com notas, wheels, `--prerelease` se houver `-` | Release já existe |

Permissões: `contents: read`; o job `release` recebe `contents: write`. Sem segredos além do `GITHUB_TOKEN`.

## `ci/smoke.py` (testes de fumaça da wheel instalada)

Sai com código ≠ 0 se algo falhar. Sem áudio, sem música.

1. `import moodulator as md`; `md.__all__` completo; constantes de faixa com os valores do contrato 010.
2. `MoodMachine` com player e relógio falsos:
   - estimativa firme → troca `ESTIMATE` em ~1 s;
   - `go()` → `FORCED`;
   - valores enviados dentro das faixas.
3. `md.Player.open("nao/existe.mp3")` → `md.FileError`.
4. `md.Player.open(<arquivo de áudio pequeno gerado no próprio script, WAV>)`: `DeviceError` (sem placa de som) ou player aberto e parado na hora; aceita os dois, nunca outro erro.

## Instalação (colega)

```sh
sudo apt install libasound2      # Ubuntu/Debian (24.04+: libasound2t64); Fedora: sudo dnf install alsa-lib
uname -m                         # x86_64 ou aarch64
gh release download v0.1.0 -R carlosvts/moodulator -p "*$(uname -m)*"   # ou pela página da Release
python3 -m venv .venv && . .venv/bin/activate
pip install moodulator-*.whl
python -c "import moodulator; print(moodulator.SPEED_MAX)"
```

## Mensagem sem ALSA (`import moodulator`)

```text
ImportError: o moodulator precisa da biblioteca de áudio ALSA do sistema (libasound.so.2):
sudo apt install libasound2 (Ubuntu/Debian; libasound2t64 no 24.04+) ou sudo dnf install alsa-lib (Fedora)
```
