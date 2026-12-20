# ubah berita acara kontrak/berita_acara_integrasi_*.md jadi lampiran LaTeX (dok/lampiran_ba.tex)
# tanda tangan (<img ...>) diganti \includegraphics biar ikut kecetak di laporan.pdf
# pakai: python tools/buat_lampiran_ba.py   (butuh pandoc)
import re, subprocess
from pathlib import Path

AKAR = Path(__file__).resolve().parent.parent
BERKAS = ["I1", "I2", "I3_I4", "I5", "I6"]

hasil = []
for k in BERKAS:
    md = (AKAR / f"kontrak/berita_acara_integrasi_{k}.md").read_text(encoding="utf-8")
    # gambar ttd -> penanda dulu, pandoc ngebuang html mentah
    md = re.sub(r'<img src="bukti_integrasi/ttd/([\w.]+)\.png"[^>]*>', r"TTDGBR\1TTDAKHIR", md)
    tex = subprocess.run(["pandoc", "-f", "gfm", "-t", "latex", "--wrap=preserve", "--columns=20"],
                         input=md, capture_output=True, text=True, check=True).stdout
    tex = re.sub(r"TTDGBR(.+?)TTDAKHIR",
                 lambda m: r"\raisebox{-0.4\height}{\includegraphics[height=1.1cm]{../kontrak/bukti_integrasi/ttd/"
                 + m.group(1).replace("\\_", "_") + ".png}}", tex)
    # nama berkas panjang di \texttt -> \berkas (bisa patah di / dan _)
    tex = re.sub(r"\\texttt\{((?:[\w./=-]|\\_)+(?:[/.]|\\_)(?:[\w./=-]|\\_)+)\}",
                 lambda m: r"\berkas{" + m.group(1).replace("\\_", "_") + "}", tex)
    for a, b in {"≥": r"$\geq$", "≤": r"$\leq$", "→": r"$\rightarrow$", "±": r"$\pm$",
                 "−": "--", "µ": r"$\mu$", "×": r"$\times$", "≈": r"$\approx$"}.items():
        tex = tex.replace(a, b)
    # kolom tabel dari pandoc gfm cuma l/c/r (ga patah baris) -> ganti p{} biar muat
    def kolom(m):
        n = len(m.group(1))
        lebar = [0.27, 0.63] if n == 2 else [(0.98 - 0.035 * n) / n] * n
        isi = "".join(r">{\raggedright\arraybackslash}p{" + f"{w:.3f}" + r"\linewidth}" for w in lebar)
        return r"\begin{longtable}[]{@{}" + isi + "@{}}"
    tex = re.sub(r"\\begin\{longtable\}\[\]\{@\{\}([lcr]+)@\{\}\}", kolom, tex)
    # blok kode panjang -> listings biar patah baris
    tex = tex.replace(r"\begin{verbatim}",
                      r"\begin{lstlisting}[basicstyle=\ttfamily\scriptsize,breaklines=true,columns=fullflexible]")
    tex = tex.replace(r"\end{verbatim}", r"\end{lstlisting}")
    # hash panjang biar bisa patah baris
    tex = re.sub(r"\\texttt\{([0-9a-f]{40,})\}", r"\\texttt{\\seqsplit{\1}}", tex)
    # judul tiap berita acara jadi \section lampiran, sisanya turun satu tingkat
    tex = tex.replace("\\subsubsection", "\\paragraph").replace("\\subsection", "\\subsubsection")
    tex = re.sub(r"\\section\{", r"\\subsection{", tex)
    tex = re.sub(r"\\hypertarget\{[^}]*\}\{%\n", "", tex)
    tex = re.sub(r"\\label\{[^}]*\}\}", "", tex)
    hasil.append(f"% dari kontrak/berita_acara_integrasi_{k}.md\n\\clearpage\n" + tex)

kepala = (
    "% DIBANGKITKAN tools/buat_lampiran_ba.py, jangan diedit tangan\n"
    "\\providecommand{\\tightlist}{\\setlength{\\itemsep}{0pt}\\setlength{\\parskip}{0pt}}\n"
)
(AKAR / "dok/lampiran_ba.tex").write_text(kepala + "\n".join(hasil), encoding="utf-8")
print("dok/lampiran_ba.tex:", len(BERKAS), "berita acara")
