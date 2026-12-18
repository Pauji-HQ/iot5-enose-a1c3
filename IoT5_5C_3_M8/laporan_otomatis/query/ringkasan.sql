SELECT
    menit * 60000 AS ts_ms,
    diterima,
    ditolak,
    duplikat
FROM penghitung_menit
WHERE menit * 60000 BETWEEN :awal_ms AND :akhir_ms
ORDER BY menit ASC;