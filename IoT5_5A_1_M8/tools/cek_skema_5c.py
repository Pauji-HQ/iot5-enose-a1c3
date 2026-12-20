"""cek contoh muatan firmware pakai skema JSON punya 5C (platform/skema/muatan_v1.0.json).

cara pakai (dari folder utama):
    CONTOH_MUATAN=hasil/contoh_muatan cargo run --release --manifest-path tools/uji_host/Cargo.toml > /dev/null
    python tools/cek_skema_5c.py <skema muatan_v1.0.json 5C> hasil/contoh_muatan
hasil ditulis juga ke hasil/cek_skema_5c.txt

ota/ack ga ada di skema 5C (platform 5C bacanya pakai struct serde), jadi dicek manual:
campaign_id string, seq angka, diterima & chunk_hash_cocok boolean
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

from jsonschema import Draft202012Validator

AKAR = Path(__file__).resolve().parent.parent

# nama file contoh -> definisi di skema 5C (sama kayak SUBTOPIK di validasi.rs 5C)
DEFINISI = {
    "inference": "inference",
    "health": "health",
    "raw": "raw",
    "state_": "state",
    "ota_status_": "ota_status",
}


def main() -> None:
    skema = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    folder = Path(sys.argv[2])
    baris = [f"skema: {sys.argv[1]}"]
    gagal = 0
    for f in sorted(folder.glob("*.json")):
        isi = json.loads(f.read_text(encoding="utf-8"))
        if f.stem == "ota_ack":
            ok = (isinstance(isi.get("campaign_id"), str) and isinstance(isi.get("seq"), int)
                  and isinstance(isi.get("diterima"), bool) and isinstance(isi.get("chunk_hash_cocok"), bool))
            pesan = "OK (struct OtaAckPayload 5C)" if ok else "GAGAL"
        else:
            nama = next(d for k, d in DEFINISI.items() if f.stem.startswith(k))
            v = Draft202012Validator({"$ref": f"#/$defs/{nama}", "$defs": skema["$defs"]})
            err = sorted(v.iter_errors(isi), key=lambda e: list(e.path))
            ok = not err
            pesan = f"OK ({nama})" if ok else f"GAGAL ({nama}): " + "; ".join(e.message for e in err)
        gagal += not ok
        baris.append(f"{f.name}: {pesan}")
    baris.append(f"{len(baris) - 1} contoh, {gagal} gagal")
    print("\n".join(baris))
    (AKAR / "hasil/cek_skema_5c.txt").write_text("\n".join(baris) + "\n", encoding="utf-8")
    sys.exit(1 if gagal else 0)


if __name__ == "__main__":
    main()
