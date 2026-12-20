# Masukan: dat/waktu_inferensi.dat
# Kolom: 1 waktu_us 2 proporsi_kumulatif (1000 ulangan cache panas, ESP32-S3 240 MHz)
load "gnuplot/umum.gp"
set output "gbr/waktu_inferensi.pdf"
set xlabel "Waktu satu inferensi (µs)"
set ylabel "Proporsi kumulatif"
set yrange [0:1.02]
set key bottom right
stats "dat/waktu_inferensi.dat" using 1 nooutput
set arrow from graph 0, first 0.95 to graph 1, first 0.95 nohead ls 9
set label "p95" at graph 0.02, first 0.92 tc rgb "#842020"
plot "dat/waktu_inferensi.dat" using 1:2 with steps ls 1 title "Distribusi kumulatif empiris"
