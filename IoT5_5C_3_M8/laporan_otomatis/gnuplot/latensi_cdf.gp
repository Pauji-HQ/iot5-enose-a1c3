load "gnuplot/umum.gp"
set output "gbr/latensi_cdf.pdf"

set xlabel "Waktu Inferensi (ms)"
set ylabel "Proporsi Kumulatif"
set yrange [0:1]
set key bottom right
if (!exists("HAS_DATA")) HAS_DATA = 1
if (HAS_DATA == 1) {
    set xrange [0:*]
    plot "dat/latensi_cdf.dat" using 1:2 ls 1 with lines title "CDF Empiris"
} else {
    set xrange [0:1]
    set label 1 "Belum ada data pada periode ini" at graph 0.5,0.5 center
    plot -1 notitle
}