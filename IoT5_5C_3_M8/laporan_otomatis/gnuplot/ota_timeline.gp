load "gnuplot/umum.gp"
set output "gbr/ota_timeline.pdf"

set xlabel "Waktu Sejak Kampanye Dimulai (s)"
set ylabel "Indeks Perangkat"
set ytics 1
unset grid
if (!exists("HAS_DATA")) HAS_DATA = 1
if (HAS_DATA == 1) {
    set yrange [-0.5:*]
    set style fill solid 0.85 border lc rgb "#6E6E6E"
    plot "dat/ota_timeline.dat" using (($2+$3)/2):1:(($3-$2)/2):(0.35):4 with boxxyerror lc variable notitle
} else {
    set xrange [0:1]
    set yrange [0:1]
    set label 1 "Belum ada data pada periode ini" at graph 0.5,0.5 center
    plot -1 notitle
}