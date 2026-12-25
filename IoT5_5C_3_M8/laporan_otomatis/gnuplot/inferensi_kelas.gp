load "gnuplot/umum.gp"
set output "gbr/inferensi_kelas.pdf"

set xlabel "Kelas Gas (Dataset D1)"
set ylabel "Jumlah Sampel Inferensi"
set xtics rotate by -35 scale 0
set style fill solid 0.85 border lc rgb "#1B3F66"
set boxwidth 0.7
if (!exists("HAS_DATA")) HAS_DATA = 1
if (HAS_DATA == 1) {
    set yrange [0:*]
    plot "dat/inferensi_kelas.dat" using 1:3:xtic(2) with boxes lc rgb "#265C91" notitle
} else {
    set xrange [0:1]
    set yrange [0:1]
    set label 1 "Belum ada data pada periode ini" at graph 0.5,0.5 center
    plot -1 notitle
}