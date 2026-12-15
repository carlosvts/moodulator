#!/usr/bin/env bash
# Baixa o modelo de mão do MediaPipe (hand_landmarker.task) para demo/models/
# e confere o SHA-256. Versão fixa (não "latest"), para a demo ser repetível.
set -euo pipefail

URL="https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/1/hand_landmarker.task"
SHA256="fbc2a30080c3c557093b5ddfc334698132eb341044ccee322ccf8bcf3607cde1"

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/models"
FILE="$DIR/hand_landmarker.task"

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
