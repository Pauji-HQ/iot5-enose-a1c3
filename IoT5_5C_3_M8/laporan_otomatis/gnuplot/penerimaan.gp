load "gnuplot/umum.gp"
set output "gbr/penerimaan.pdf"

set xlabel "Indeks Menit"
set ylabel "Jumlah Pesan"
if (!exists("HAS_DATA")) HAS_DATA = 1
if (HAS_DATA == 1) {
    set yrange [0:*]
    plot "dat/penerimaan.dat" using 1:3 ls 1 with linespoints title "Diterima", \
         "" using 1:4 ls 2 with linespoints title "Ditolak", \
         "" using 1:5 ls 3 with linespoints title "Duplikat"
} else {
    set xrange [0:1]
    set yrange [0:1]
    set label 1 "Belum ada data pada periode ini" at graph 0.5,0.5 center
    plot -1 notitle
}