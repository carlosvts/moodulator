# Quickstart: validar a infraestrutura (011)

Pré-requisitos: acesso de escrita ao repositório, `gh` autenticado e o Carlos fazendo os pushes de tag (cada push precisa de aprovação dele).

## 1. Checagens (SC-001)

- Fazer um push de um branch de teste com o `.github/` novo: os jobs `rust` e `python` ficam verdes; os pulados aparecem com motivo.
- Três ensaios no mesmo branch, um commit cada, revertidos depois:
  - formatação quebrada → falha no `fmt`;
  - `let x = 1;` sem uso → falha no clippy;
  - um `assert` falso num teste → falha no `test`/`pytest`.
- Abrir um PR do branch e conferir o resultado no PR.

## 2. Ensaio de lançamento (SC-002, SC-003)

- Versão `0.1.0-rc.1` no workspace; tag `v0.1.0-rc.1` → Release de pré-lançamento com 2 wheels, em ≤ 40 min.
- Tag `v0.1.1-rc.1` sem mudar a versão → o job `version` falha, sem Release.
- Repetir a mesma tag depois de apagar só a tag (a Release fica) → o job `release` falha, e nada é sobrescrito.

## 3. Instalação limpa (SC-004)

- Numa máquina, VM ou container Linux sem Rust, seguir só a documentação: instalar e tocar uma música (com som: Fedora do Carlos ou PC do laboratório).
- aarch64: conferido pelo job `verify` (e, se houver, num Raspberry Pi).

## 4. Lançar 0.1.0 (SC-006)

O Carlos segue só o `docs/lancamento.md`.

## Resultado

Parcial, 2026-12-15 (WSL, antes do primeiro push):

- Local: `cargo fmt --check` ok; clippy `-D warnings` 0 avisos nos dois crates; `cargo test` 96 passed, 5 ignored; `pytest` 129 passed.
- Sem `musics/` (como no CI): 88 passed, 41 skipped com motivo, 0 falhas. Nenhum teste Rust abre a placa de som.
- `ci/smoke.py` ok no venv de dev; dica de ALSA coberta por `test_missing_alsa_hint` (import simulado sem a lib).
- Versão única: `cargo metadata` dá 0.1.0 para os dois crates; YAML dos workflows válido.

GitHub, 2026-12-15:

- **1. Checagens (SC-001)**: primeiro push verde sem cache, Rust 2m17s e Python 1m38s (com cache: ~1m40s / ~40s). Ensaios: formatação → `cargo fmt`; variável sem uso → `clippy (core)`; `assert False` → `build + pytest`; o PR #1 mostra o resultado. Ajuste: push só no `main` (branch com PR rodava duas vezes).
- **2. Ensaio de lançamento (SC-002, SC-003)**:
  - 1ª tentativa de `v0.1.0-rc.1` falhou no `build` (`--compatibility` repetido no `release.yml`): **nenhuma Release** publicada; corrigido, tag apagada e recriada (fluxo do `docs/lancamento.md`).
  - 2ª tentativa: tag → Release de pré-lançamento em **~5 min**, com `moodulator-0.1.0rc1-cp310-abi3-manylinux_2_28_x86_64.whl` (1,5 MB) e `..._aarch64.whl` (1,4 MB). `verify` ok nas duas arquiteturas: Python 3.10 e 3.13 limpos, smoke completo (inclusive a máquina de estados no aarch64), `DeviceError` sem placa de som, e a dica quando falta a ALSA.
  - Tag `v0.1.1-rc.1` com versão `0.1.0-rc.1`: `version` falha com "a tag ... não bate", resto pulado, nenhuma Release.
  - Rerun do job `release` com a Release já existente: "a release with the same tag name already exists", nada sobrescrito.
- **SC-005 (estimativa)**: a API de cobrança precisa do escopo `user` no `gh` (não pedi). Pela duração dos jobs (cobrança por job, arredondada para cima): checagem de PR/main ≈ 4 min cobrados (2 jobs de ~1–2 min); lançamento ≈ 20 min (2 do CI + 2 builds de ~2,5 + 2 verificações de ~0,5 + publicação, cada um arredondado). Mês típico: 60 × 4 + 2 × 20 ≈ **280 min ≈ 14 %** da cota Free (2.000), folga ~86 % (meta ≥ 30 %). O valor real fica em Settings → Billing.
- Merge do PR #1 em `main` (a442673): CI do `main` verde.
- **4. Lançar 0.1.0** (2026-12-16): Release e tag `v0.1.0-rc.1` apagadas; tag `v0.1.0` em `23a77db` → Release em **4,5 min** (run 49854533957), com `moodulator-0.1.0-cp310-abi3-manylinux_2_28_x86_64.whl` e `..._aarch64.whl`, todos os jobs verdes. Feito pelo Claude seguindo o `docs/lancamento.md` (sem passos fora do doc); SC-006 "o Carlos lança sozinho" fica para o próximo lançamento.
- Pendente: 3 (o Carlos instalar a wheel da Release fora do venv de desenvolvimento e ouvir).
