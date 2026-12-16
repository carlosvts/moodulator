#!/usr/bin/env bash
# Baixa o reconhecedor de gestos do MediaPipe (gesture_recognizer.task, ~8 MB) para demo/models/
# e confere o SHA-256. Versão fixa (não "latest"), para a demo ser repetível.
set -euo pipefail

URL="https://storage.googleapis.com/mediapipe-models/gesture_recognizer/gesture_recognizer/float16/1/gesture_recognizer.task"
SHA256="97952348cf6a6a4915c2ea1496b4b37ebabc50cbbf80571435643c455f2b0482"

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/models"
FILE="$DIR/gesture_recognizer.task"

check() { echo "$SHA256  $1" | sha256sum --check --status; }

if [[ -f "$FILE" ]] && check "$FILE"; then
    echo "[demo] modelo já presente e conferido: $FILE"
    exit 0
fi

mkdir -p "$DIR"
TMP="$(mktemp "$DIR/.download.XXXXXX")"
trap 'rm -f "$TMP"' EXIT

echo "[demo] baixando $URL"
curl -fsSL -o "$TMP" "$URL"

if ! check "$TMP"; then
    echo "[demo] ERRO: SHA-256 do modelo não confere; arquivo descartado" >&2
    exit 1
fi

mv "$TMP" "$FILE"
echo "[demo] modelo salvo e conferido: $FILE"
