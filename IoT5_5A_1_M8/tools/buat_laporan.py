#!/usr/bin/env python3
"""Build laporan sekali jalan: nilai.tex -> grafik gnuplot -> PDF.

    python tools/buat_laporan.py

perlu gnuplot + latexmk (MiKTeX / TeX Live) udah ke-install.
"""
import subprocess
import sys
from pathlib import Path

AKAR = Path(__file__).resolve().parents[1]
DOK = AKAR / "dok"


def jalan(perintah, cwd):
    print("+", " ".join(perintah))
    subprocess.run(perintah, cwd=cwd, check=True)


def main() -> None:
    jalan([sys.executable, str(AKAR / "tools" / "buat_nilai.py")], AKAR)
    (DOK / "gbr").mkdir(exist_ok=True)
    for gp in sorted((DOK / "gnuplot").glob("*.gp")):
        if gp.name != "umum.gp":
            jalan(["gnuplot", f"gnuplot/{gp.name}"], DOK)
    jalan(["latexmk", "-pdf", "-interaction=nonstopmode", "-halt-on-error", "laporan.tex"], DOK)
    print("Selesai:", DOK / "laporan.pdf")


if __name__ == "__main__":
    main()
