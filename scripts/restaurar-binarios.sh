#!/usr/bin/env bash
# Restaura os binários (ícones e mascote) a partir dos .b64 versionados
# em assets-base64/ (publicação por snapshot só-texto). Ver README.
set -euo pipefail
raiz="$(cd "$(dirname "$0")/.." && pwd)"
find "$raiz/assets-base64" -name '*.b64' | while read -r f; do
  rel="${f#$raiz/assets-base64/}"; rel="${rel%.b64}"
  mkdir -p "$raiz/$(dirname "$rel")"
  base64 -d "$f" > "$raiz/$rel"
  echo "Restaurado $rel"
done
