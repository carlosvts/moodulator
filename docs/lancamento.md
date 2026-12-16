# Como lançar uma versão

Spec `specs/011-release-infra`, decisão D-48. A versão segue SemVer 0.x: em 0.x, quebra de API sobe o número do meio (0.1 → 0.2); correção sobe o último (0.1.0 → 0.1.1).

## O que acontece sozinho

- **A cada push no `main` e a cada pull request** (`.github/workflows/ci.yml`; um branch sem PR roda à mão com `gh workflow run CI --ref <branch>`): formatação, clippy (avisos são erro), `cargo test`, build do pacote Python e `pytest` do binding e da demo. Testes que precisam de placa de som ou da música (`musics/`, fora do git) são **pulados com motivo** (aparecem no log do `pytest -rs`).
- **Ao enviar uma tag `vX.Y.Z`** (`.github/workflows/release.yml`), nesta ordem, e cada passo só roda se o anterior passou:
  1. `version`: a tag tem de ser igual à versão do `Cargo.toml` (`[workspace.package]`).
  2. `ci`: as mesmas checagens de cima.
  3. `build`: wheels `manylinux_2_28` para x86_64 e aarch64 (runner ARM nativo).
  4. `verify`: cada wheel é instalada num Python 3.10 e 3.13 limpos e roda o `ci/smoke.py`; sem a ALSA, o import tem de dar a dica de instalação.
  5. `release`: cria a Release com notas geradas a partir dos commits/PRs e as duas wheels anexadas.
  6. `pypi` (spec 013, D-53): publica as **mesmas** wheels no [PyPI](https://pypi.org/project/moodulator/), por trusted publishing (sem token guardado). Só para tags sem sufixo: `vX.Y.Z-rc.N` fica só na Release do GitHub, como pré-release.
- Tudo ou nada: se qualquer passo até o 5 falhar, **nenhuma** Release é criada e nada vai ao PyPI.
- Se **só** o `pypi` falhar (PyPI fora do ar, publicador mal configurado), a Release já vale: corrija e use **Re-run failed jobs** na página do workflow; não refaça a tag.
- Uma versão publicada no PyPI **não pode ser substituída** nem reenviada (só marcada como *yanked*). Para corrigir, suba a versão (0.2.0 → 0.2.1).

## Configuração única do PyPI (Carlos)

Feita uma vez, na conta do Carlos no [pypi.org](https://pypi.org); o agente não cria contas nem digita credenciais.

1. Conferir que o nome `moodulator` está livre (`https://pypi.org/project/moodulator/` dá 404).
2. *Your account → Publishing → Add a new pending publisher → GitHub*:

   | Campo | Valor |
   |---|---|
   | PyPI Project Name | `moodulator` |
   | Owner | `carlosvts` |
   | Repository name | `moodulator` |
   | Workflow name | `release.yml` |
   | Environment name | `pypi` |

3. O primeiro lançamento cria o projeto no PyPI. Opcional: em *Settings → Environments → pypi* no GitHub, exigir aprovação manual antes de publicar.

## Passo a passo

Sempre a partir do `main` com o CI verde.

1. Suba a versão no `Cargo.toml` da raiz:

   ```toml
   [workspace.package]
   version = "0.2.0"
   ```

2. Atualize o `Cargo.lock` e confira localmente:

   ```sh
   cargo check
   cargo fmt --all --check && cargo clippy --all-targets -- -D warnings && cargo test
   ```

3. Commit e push no `main`:

   ```sh
   git commit -am "Versão 0.2.0"
   git push origin main
   ```

4. Crie e envie a tag (igual à versão, com `v`):

   ```sh
   git tag v0.2.0
   git push origin v0.2.0
   ```

5. Acompanhe em **Actions → Release** (~25–35 min) ou com `gh run watch`.
6. Confira a Release em **Releases** (ou `gh release view v0.2.0`): duas wheels (`..._x86_64.whl` e `..._aarch64.whl`) e as notas. Edite as notas se quiser destacar algo.

### Pré-lançamento (ensaio)

Versão `0.2.0-rc.1` no `Cargo.toml` e tag `v0.2.0-rc.1`: sai uma Release marcada como **pre-release**, com wheels `moodulator-0.2.0rc1-...`. Bom para testar o lançamento sem anunciar.

## Quando falha

1. Abra o job vermelho em **Actions** e veja o passo que falhou.
2. **A Release não foi criada** (falhou em `version`, `ci`, `build` ou `verify`): apague a tag, corrija no `main` e repita com a mesma versão:

   ```sh
   git tag -d v0.2.0
   git push origin :refs/tags/v0.2.0
   ```

3. **A Release foi criada mas está errada**: apague a Release e a tag (`gh release delete v0.2.0 --cleanup-tag`) e lance de novo. Se alguém já pode ter instalado, prefira subir a versão (0.2.1).
4. **"Release já existe"**: o lançamento nunca sobrescreve. Apague a Release antiga primeiro, se for mesmo para substituir.
5. **"a tag ... não bate com a versão"**: a tag e o `[workspace.package] version` precisam ser iguais (sem o `v`). Apague a tag (passo 2) e corrija um dos dois.

## Minutos do CI

Com o repositório público, os minutos do Actions em runners padrão (x86_64 e ARM) são gratuitos. Enquanto era privado, contavam na cota da conta (GitHub Free: 2.000 min/mês; ~10 min por push, ~35 min por lançamento). Uso: **Settings → Billing → Usage**.
