#!/usr/bin/env bash
set -euo pipefail

AWAL="${1:-2026-12-17}"
AKHIR="${2:-2026-12-18}"

if python3 -c "import sys; assert sys.version_info[0] == 3" >/dev/null 2>&1; then
  PY="python3"
elif python -c "import sys; assert sys.version_info[0] == 3" >/dev/null 2>&1; then
  PY="python"
else
  echo "Python 3 tidak ditemukan" >&2
  exit 1
fi

mkdir -p hasil

cargo run --manifest-path platform/Cargo.toml --bin uji_5c

REPROD_LOG="hasil/bukti_reprod.log"
{
  echo "=== UJI REPRODUKTIBILITAS T-REP-02 ==="
  echo "Periode: $AWAL .. $AKHIR"
} > "$REPROD_LOG"

(cd laporan_otomatis && ./jalankan.sh "$AWAL" "$AKHIR")
HASH1="$(sha256sum laporan_otomatis/hasil/stat.json | awk '{print $1}')"
echo "Jalan 1 stat.json SHA-256: $HASH1" >> "$REPROD_LOG"

sleep 2

(cd laporan_otomatis && ./jalankan.sh "$AWAL" "$AKHIR")
HASH2="$(sha256sum laporan_otomatis/hasil/stat.json | awk '{print $1}')"
echo "Jalan 2 stat.json SHA-256: $HASH2" >> "$REPROD_LOG"

if [ "$HASH1" = "$HASH2" ]; then
  echo "Kecocokan hash: IDENTIK" >> "$REPROD_LOG"
  echo "STATUS: LULUS" >> "$REPROD_LOG"
else
  echo "Kecocokan hash: BERBEDA" >> "$REPROD_LOG"
  echo "STATUS: GAGAL" >> "$REPROD_LOG"
  exit 1
fi

SEC_LOG="hasil/bukti_keamanan.log"
TMP_SEC="$(mktemp -d)"
trap 'rm -rf "$TMP_SEC"' EXIT

cp laporan_otomatis/templat/laporan.tex "$TMP_SEC/laporan.tex"
cp -r laporan_otomatis/gbr "$TMP_SEC/gbr"

cat > "$TMP_SEC/stat_sec.json" <<'EOF'
{
  "periode_awal": "2026-12-17",
  "periode_akhir": "2026-12-18",
  "versi_pembangkit": "test-sec & \\ % $ _ # { } $(whoami) $(touch PWNED_1) \\write18{echo PWNED} \\write18{touch PWNED_2}",
  "jumlah_perangkat": 1,
  "baris_dipakai": 10,
  "baris_dikecualikan": 0,
  "pesan_diterima": 10,
  "pesan_ditolak": 5,
  "pesan_duplikat": 5,
  "laju_penolakan_persen": 33.33,
  "latensi_median_ms": 0.45,
  "latensi_p95_ms": 0.45,
  "latensi_maks_ms": 0.45,
  "kampanye_ota_berhasil": 0,
  "kampanye_ota_rollback": 0
}
EOF

"$PY" laporan_otomatis/tools/bangkit_nilai.py --stat "$TMP_SEC/stat_sec.json" --keluar "$TMP_SEC/nilai.tex"

(
  cd "$TMP_SEC"
  for _ in 1 2; do
    timeout 120 pdflatex -interaction=nonstopmode -no-shell-escape laporan.tex >/dev/null
  done
)

ERR_COUNT="$(grep -c '^!' "$TMP_SEC/laporan.log" || true)"
PWNED_EXISTS=0
if [ -f "$TMP_SEC/PWNED_1" ] || [ -f "$TMP_SEC/PWNED_2" ]; then
  PWNED_EXISTS=1
fi

{
  echo "=== UJI KEAMANAN T-SEC-01 & T-SEC-02 ==="
  echo "Hasil sanitasi nilai.tex (versiPembangkit):"
  grep 'versiPembangkit' "$TMP_SEC/nilai.tex"
  echo "Jumlah error pdflatex (-no-shell-escape): $ERR_COUNT"
  echo "Berkas bukti eksekusi shell (PWNED_1/PWNED_2): $PWNED_EXISTS"
  if [ "$ERR_COUNT" -eq 0 ] && [ -f "$TMP_SEC/laporan.pdf" ] && [ "$PWNED_EXISTS" -eq 0 ]; then
    echo "STATUS T-SEC-01 & T-SEC-02: LULUS"
  else
    echo "STATUS T-SEC-01 & T-SEC-02: GAGAL"
    exit 1
  fi
  echo ""
  echo "=== UJI PEMINDAIAN KREDENSIAL T-SEC-04 ==="
} > "$SEC_LOG"

PATTERN='(mqtt_pass[[:space:]]*=[[:space:]]*"[^"]+"|mqtt_user[[:space:]]*=[[:space:]]*"[^"]+"|BEGIN [A-Z ]*PRIVATE KEY|ei_[0-9a-f]{20,}|x-api-key|12345678)'
WORKSPACE_HITS="$(grep -rnE \
  --exclude-dir=.git \
  --exclude-dir=target \
  --exclude-dir=gbr \
  --exclude=rahasia.toml \
  --exclude='*.db' \
  --exclude='*.db-wal' \
  --exclude='*.db-shm' \
  --exclude='*.pdf' \
  --exclude='*.png' \
  --exclude='bukti_keamanan.log' \
  --exclude='uji_5c.sh' \
  "$PATTERN" . || true)"

echo "Temuan pemindaian berkas kerja (di luar .gitignore):" >> "$SEC_LOG"
if [ -z "$WORKSPACE_HITS" ]; then
  echo "0 temuan" >> "$SEC_LOG"
else
  echo "$WORKSPACE_HITS" >> "$SEC_LOG"
  echo "STATUS T-SEC-04: GAGAL" >> "$SEC_LOG"
  exit 1
fi

if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  GIT_HITS="$(git log -p --all -G"$PATTERN" -- . ':!uji_5c.sh' ':!hasil/bukti_keamanan.log' || true)"
  echo "Temuan pemindaian riwayat git commit:" >> "$SEC_LOG"
  if [ -z "$GIT_HITS" ]; then
    echo "0 temuan" >> "$SEC_LOG"
  else
    echo "$GIT_HITS" >> "$SEC_LOG"
    echo "STATUS T-SEC-04: GAGAL" >> "$SEC_LOG"
    exit 1
  fi
else
  echo "Temuan pemindaian riwayat git commit: direktori belum diinisialisasi git (0 temuan)" >> "$SEC_LOG"
fi

echo "STATUS T-SEC-04: LULUS" >> "$SEC_LOG"