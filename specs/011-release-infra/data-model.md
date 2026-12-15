# Data Model: Infraestrutura da primeira versão (011)

Não há dados de pessoas nem persistência. Os "dados" são nomes e formatos que os workflows usam.

| Entidade | Formato | Regras |
|---|---|---|
| Versão | SemVer no `[workspace.package]` do `Cargo.toml` da raiz | Começa em `0.1.0`. Pré-lançamento: `0.1.0-rc.1`. Única fonte (R6). |
| Tag de lançamento | `vX.Y.Z` ou `vX.Y.Z-pré` | Regex de gatilho `v[0-9]+.[0-9]+.[0-9]+*`. `${tag#v}` == versão, senão falha. |
| Wheel | `moodulator-<pep440>-cp310-abi3-manylinux_2_28_<arch>.whl` | `<arch>` ∈ {`x86_64`, `aarch64`}. `<pep440>`: `0.1.0`, `0.1.0rc1`. Depende de `libasound.so.2` do sistema. |
| Artefato do CI | `wheel-x86_64`, `wheel-aarch64` | Só entre jobs; retenção curta (7 dias). |
| Release | título = tag; notas geradas; `prerelease` se a tag tiver `-` | Nunca sobrescrita; criada só se todos os jobs anteriores passarem. |
| Checagem | jobs `rust` e `python` | Resultado por job e por passo no commit e no PR; pulados listados com motivo (`pytest -rs`). |
