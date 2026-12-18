PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS versi_skema (versi INTEGER NOT NULL);
INSERT INTO versi_skema (versi) SELECT 1 WHERE NOT EXISTS (SELECT 1 FROM versi_skema);

CREATE TABLE IF NOT EXISTS pesan (
    device_id   TEXT    NOT NULL,
    msg_id      TEXT    NOT NULL,
    topik       TEXT    NOT NULL,
    subtopik    TEXT    NOT NULL,
    ts_terima   INTEGER NOT NULL,
    PRIMARY KEY (device_id, msg_id)
);

CREATE TABLE IF NOT EXISTS perangkat (
    device_id          TEXT PRIMARY KEY,
    tenant             TEXT    NOT NULL,
    pertama_terlihat   INTEGER NOT NULL,
    terakhir_terlihat  INTEGER NOT NULL,
    status             TEXT    NOT NULL DEFAULT 'tidak_diketahui',
    alasan_status      TEXT,
    status_sejak       INTEGER,
    fw_version         TEXT,
    slot_aktif         TEXT,
    mode               TEXT
);

CREATE TABLE IF NOT EXISTS telemetri_inferensi (
    id                   INTEGER PRIMARY KEY,
    device_id            TEXT    NOT NULL,
    msg_id               TEXT    NOT NULL,
    ts_terima            INTEGER NOT NULL,
    ts_perangkat         TEXT,
    ts_sync              INTEGER NOT NULL,
    uptime_ms            INTEGER NOT NULL,
    fw_version           TEXT    NOT NULL,
    schema_version       TEXT    NOT NULL,
    mode                 TEXT    NOT NULL,
    synthetic            INTEGER NOT NULL,
    model_id             TEXT    NOT NULL,
    model_sha256         TEXT    NOT NULL,
    label                TEXT    NOT NULL,
    label_idx            INTEGER NOT NULL,
    skor_maks            REAL    NOT NULL,
    skor_json            TEXT    NOT NULL,
    latensi_us           INTEGER NOT NULL,
    sumber_cuplikan      TEXT,
    label_acuan          TEXT,
    cuplikan_uji         INTEGER,
    penanda              TEXT,
    FOREIGN KEY (device_id, msg_id) REFERENCES pesan (device_id, msg_id)
);
CREATE INDEX IF NOT EXISTS ix_inferensi_perangkat_waktu ON telemetri_inferensi (device_id, ts_terima);

CREATE TABLE IF NOT EXISTS telemetri_kesehatan (
    id                   INTEGER PRIMARY KEY,
    device_id            TEXT    NOT NULL,
    msg_id               TEXT    NOT NULL,
    ts_terima            INTEGER NOT NULL,
    fw_version           TEXT    NOT NULL,
    schema_version       TEXT    NOT NULL,
    mode                 TEXT    NOT NULL,
    synthetic            INTEGER NOT NULL,
    uptime_ms            INTEGER NOT NULL,
    heap_bebas_byte      INTEGER NOT NULL,
    rssi_dbm             INTEGER,
    reconnect_count      INTEGER NOT NULL,
    publish_gagal_count  INTEGER NOT NULL,
    inferensi_count      INTEGER NOT NULL,
    reset_reason         TEXT    NOT NULL,
    slot_aktif           TEXT    NOT NULL,
    FOREIGN KEY (device_id, msg_id) REFERENCES pesan (device_id, msg_id)
);
CREATE INDEX IF NOT EXISTS ix_kesehatan_perangkat_waktu ON telemetri_kesehatan (device_id, ts_terima);

CREATE TABLE IF NOT EXISTS telemetri_raw (
    id                   INTEGER PRIMARY KEY,
    device_id            TEXT    NOT NULL,
    msg_id               TEXT    NOT NULL,
    ts_terima            INTEGER NOT NULL,
    schema_version       TEXT    NOT NULL,
    mode                 TEXT    NOT NULL,
    synthetic            INTEGER NOT NULL,
    kanal_json           TEXT    NOT NULL,
    nilai_adc_json       TEXT    NOT NULL,
    FOREIGN KEY (device_id, msg_id) REFERENCES pesan (device_id, msg_id)
);
CREATE INDEX IF NOT EXISTS ix_raw_perangkat_waktu ON telemetri_raw (device_id, ts_terima);

CREATE TABLE IF NOT EXISTS kejadian (
    id               INTEGER PRIMARY KEY,
    device_id        TEXT    NOT NULL,
    msg_id           TEXT    NOT NULL,
    ts_terima        INTEGER NOT NULL,
    jenis            TEXT    NOT NULL,
    schema_version   TEXT    NOT NULL,
    mode             TEXT,
    synthetic        INTEGER,
    isi_json         TEXT    NOT NULL,
    FOREIGN KEY (device_id, msg_id) REFERENCES pesan (device_id, msg_id)
);
CREATE INDEX IF NOT EXISTS ix_kejadian_perangkat_waktu ON kejadian (device_id, ts_terima);
CREATE INDEX IF NOT EXISTS ix_kejadian_jenis_waktu ON kejadian (jenis, ts_terima);

CREATE TABLE IF NOT EXISTS ota_kemajuan (
    device_id        TEXT    NOT NULL,
    campaign_id      TEXT    NOT NULL,
    state            TEXT    NOT NULL,
    state_sejak      INTEGER NOT NULL,
    chunk_diterima   INTEGER NOT NULL,
    chunk_total      INTEGER NOT NULL,
    alasan           TEXT,
    diperbarui       INTEGER NOT NULL,
    PRIMARY KEY (device_id, campaign_id)
);

CREATE TABLE IF NOT EXISTS surat_mati (
    id                       INTEGER PRIMARY KEY,
    ts_terima                INTEGER NOT NULL,
    topik                    TEXT    NOT NULL,
    muatan                   BLOB    NOT NULL,
    alasan                   TEXT    NOT NULL,
    versi_skema_diharapkan   TEXT    NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_surat_mati_waktu ON surat_mati (ts_terima);

CREATE TABLE IF NOT EXISTS penghitung_menit (
    menit        INTEGER PRIMARY KEY,
    diterima     INTEGER NOT NULL DEFAULT 0,
    ditolak      INTEGER NOT NULL DEFAULT 0,
    duplikat     INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS alarm (
    id               INTEGER PRIMARY KEY,
    device_id        TEXT,
    sumber           TEXT    NOT NULL,
    jenis            TEXT    NOT NULL,
    tingkat          TEXT    NOT NULL,
    mulai            INTEGER NOT NULL,
    selesai          INTEGER,
    nilai_pemicu     REAL,
    ambang           REAL,
    pesan            TEXT    NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_alarm_aktif ON alarm (selesai, jenis, device_id);