#!/usr/bin/env bash
# Verifica a wheel de dist/ num container Python limpo (sem Rust, sem compilador).
# Uso: ci/verify-wheel.sh <imagem> with-alsa|without-alsa
#   with-alsa:    instala a libasound do sistema, a wheel e roda ci/smoke.py
#   without-alsa: sem a libasound, `import moodulator` tem de falhar com a dica de instalação
# Roda no CI (release.yml) e localmente com Docker.
set -euo pipefail

image="$1"
mode="$2"
root="$(cd "$(dirname "$0")/.." && pwd)"

case "$mode" in
  with-alsa)
    # 013 (SC-002): a licença MIT vai dentro da wheel.
    python3 - "$root"/dist/*.whl <<'PY'
import sys, zipfile
for whl in sys.argv[1:]:
    z = zipfile.ZipFile(whl)
    names = z.namelist()
    lic = [n for n in names if n.endswith(".dist-info/licenses/LICENSE")]
    assert lic, f"{whl}: falta dist-info/licenses/LICENSE"
    meta = z.read(next(n for n in names if n.endswith(".dist-info/METADATA"))).decode()
    assert "License-Expression: MIT" in meta, f"{whl}: METADATA sem License-Expression: MIT"
    assert "Carlos Vin" in z.read(lic[0]).decode(), f"{whl}: LICENSE sem o aviso de copyright"
    print(f"ok  licença MIT dentro de {whl.rsplit('/', 1)[-1]}")
PY
    script='
      apt-get update -qq && apt-get install -y -qq --no-install-recommends libasound2 >/dev/null
      pip install -q --disable-pip-version-check dist/*.whl
      cd /tmp && python /work/ci/smoke.py'
    ;;
  without-alsa)
    script='
      pip install -q --disable-pip-version-check dist/*.whl
      cd /tmp
      if out=$(python -c "import moodulator" 2>&1); then
        echo "import funcionou sem a libasound (esperava a dica)"; exit 1
      fi
      echo "$out" | tail -n 3
      echo "$out" | grep -q "apt install libasound2" || { echo "faltou a dica de instalação"; exit 1; }
      echo "ok  sem ALSA → mensagem com a dica"'
    ;;
  *)
    echo "modo inválido: $mode" >&2; exit 2 ;;
esac

docker run --rm -v "$root:/work" -w /work "$image" bash -c "$script"
