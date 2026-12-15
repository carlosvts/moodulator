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
- Pendente: 1 (push), 2 (ensaio rc), 3 (instalação limpa) e 4 (0.1.0) — dependem de push aprovado pelo Carlos.
