# hitung angka uji I6 dari log serial papan + .dat 5C
# pakai: python tools/analisis_i6.py
# keluaran: hasil/ringkasan_i6.json + hasil/penerimaan_5c_i6.csv
import json, re, datetime as dt
from pathlib import Path

AKAR = Path(__file__).resolve().parent.parent
LOG = AKAR / "hasil/log_serial_I6.txt"
DAT = AKAR / "kontrak/bukti_integrasi/I6_dat_5C"
DAT_I5 = AKAR / "kontrak/bukti_integrasi/I5_dat_5C"
SELISIH_JAM_5C = -3   # jam laptop 5C kecepetan ~2,5-3 menit (lihat berita acara I2), dibuletin 3

baris = [re.sub(r"\x1b\[[0-9;]*m", "", l.rstrip("\r\n")) for l in open(LOG, encoding="utf-8")]

# bagi log jadi segmen: sebelum wifi putus / sampai dicabut / setelah colok
data = {"sebelum_putus": 0, "pulih_sampai_cabut": 0, "setelah_colok": 0}
segmen = "sebelum_putus"
data_setelah_putus = 0      # [Data] yg sempet ketulis abis wifi putus, sebelum nyambung lagi
nyambung_lagi = False
reset = {"POWERON": 0, "BROWNOUT_RST": 0}
wifi_gagal = 0
for l in baris:
    if "rst:0x" in l:
        k = l.split("(")[1].split(")")[0]
        reset[k] = reset.get(k, 0) + 1
    if "Wi-Fi terputus" in l:
        segmen = "pulih_sampai_cabut"
    elif "Wi-Fi gagal" in l and segmen == "pulih_sampai_cabut" and not nyambung_lagi:
        wifi_gagal += 1
    elif "TLS + MQTT tersambung" in l and segmen == "pulih_sampai_cabut":
        nyambung_lagi = True
    elif "Serial port" in l and segmen != "sebelum_putus":
        segmen = "setelah_colok"
    elif "[Data]" in l:
        data[segmen] += 1
        if segmen == "pulih_sampai_cabut" and not nyambung_lagi:
            data_setelah_putus += 1


def baca(p):
    return [l.split() for l in open(p) if l.strip()]

per_menit = baca(DAT / "penerimaan.dat")
inf_i6 = sum(int(x[2]) for x in baca(DAT / "inferensi_kelas.dat"))
inf_i5 = sum(int(x[2]) for x in baca(DAT_I5 / "inferensi_kelas.dat"))
terima_i5 = sum(int(x[2]) for x in baca(DAT_I5 / "penerimaan.dat"))
terima_i6 = sum(int(x[2]) for x in per_menit)

# menit sesi I6 = menit yg belum ada di .dat I5
menit_i5 = {x[1] for x in baca(DAT_I5 / "penerimaan.dat")}
sesi = []
for x in per_menit:
    if x[1] in menit_i5:
        continue
    t5c = dt.datetime.fromtimestamp(int(x[1]) / 1000, dt.timezone.utc) + dt.timedelta(hours=7)
    sesi.append({"menit_5c_wib": t5c.strftime("%H:%M"),
                 "menit_asli_wib": (t5c + dt.timedelta(minutes=SELISIH_JAM_5C)).strftime("%H:%M"),
                 "diterima": int(x[2]), "ditolak": int(x[3]), "duplikat": int(x[4])})

# menit tanpa pesan ga muncul di .dat, cari lubangnya
kosong = []
for a, b in zip(sesi, sesi[1:]):
    ta = dt.datetime.strptime(a["menit_5c_wib"], "%H:%M")
    tb = dt.datetime.strptime(b["menit_5c_wib"], "%H:%M")
    while (ta := ta + dt.timedelta(minutes=1)) < tb:
        kosong.append(ta.strftime("%H:%M"))

with open(AKAR / "hasil/penerimaan_5c_i6.csv", "w") as f:
    f.write("menit_5c_wib,menit_asli_wib,diterima,ditolak,duplikat\n")
    for s in sesi:
        f.write(f"{s['menit_5c_wib']},{s['menit_asli_wib']},{s['diterima']},{s['ditolak']},{s['duplikat']}\n")

terkirim_sebelum_cabut = data["sebelum_putus"] + data["pulih_sampai_cabut"]
hasil = {
    "data_log_papan": data,
    "data_ketulis_abis_wifi_putus": data_setelah_putus,
    "wifi_gagal_sebelum_pulih": wifi_gagal,
    "reset": reset,
    "inferensi_5c_i5": inf_i5, "inferensi_5c_i6": inf_i6, "tambah_inferensi": inf_i6 - inf_i5,
    "diterima_5c_i5": terima_i5, "diterima_5c_i6": terima_i6, "tambah_diterima": terima_i6 - terima_i5,
    "menit_kosong_sesi_5c": kosong,
    "terkirim_papan_sebelum_cabut": terkirim_sebelum_cabut,
    "catatan": "inferensi tersimpan sebelum cabut dibaca dari SS dasbor 07.52 (3769), ditulis di berita acara",
}
json.dump(hasil, open(AKAR / "hasil/ringkasan_i6.json", "w"), indent=2)
print(json.dumps(hasil, indent=2))
for s in sesi:
    print(s)
