#!/usr/bin/env bash
set -euo pipefail

AWAL="${1:?periode awal wajib diisi (YYYY-MM-DD)}"
AKHIR="${2:?periode akhir wajib diisi (YYYY-MM-DD)}"
if [ -n "${3:-}" ]; then
  DB_PATH="$3"
elif [ -f "../platform.db" ]; then
  DB_PATH="../platform.db"
else
  DB_PATH="../platform/platform.db"
fi

if python3 -c "import sys; assert sys.version_info[0] == 3" >/dev/null 2>&1; then
  PY="python3"
elif python -c "import sys; assert sys.version_info[0] == 3" >/dev/null 2>&1; then
  PY="python"
else
  echo "Python 3 tidak ditemukan" >&2
  exit 1
fi

KERJA="$(mktemp -d)"
trap 'rm -rf "$KERJA"' EXIT

mkdir -p dat gbr hasil

"$PY" tools/agregasi.py --db "$DB_PATH" --awal "$AWAL" --akhir "$AKHIR" --keluar dat/
"$PY" tools/statistik.py --masukan dat/ --keluar hasil/stat.json
sha256sum hasil/stat.json > hasil/stat.json.sha256

for gp in gnuplot/*.gp; do
  if [ "$(basename "$gp")" != "umum.gp" ]; then
    base="$(basename "$gp" .gp)"
    if [ -s "dat/${base}.dat" ]; then
      gnuplot -e "HAS_DATA=1" "$gp"
    else
      gnuplot -e "HAS_DATA=0" "$gp"
    fi
  fi
done

"$PY" tools/bangkit_nilai.py --stat hasil/stat.json --keluar nilai.tex

for _ in 1 2; do
  timeout 120 pdflatex -interaction=nonstopmode -no-shell-escape -output-directory "$KERJA" templat/laporan.tex
done

OUT_PDF="hasil/laporan_$(date -u +%Y%m%d).pdf"
cp "$KERJA/laporan.pdf" "$OUT_PDF"
sha256sum "$OUT_PDF" >> hasil/laporan.sha256