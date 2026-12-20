# Masukan: dat/skor_lipatan_batch.dat
# Kolom: 1 lipatan 2 batch_uji 3 n_uji 4 macro_f1_utama 5 balanced_acc_utama 6 macro_f1_dasar 7 balanced_acc_dasar
load "gnuplot/umum.gp"
set output "gbr/skor_per_lipatan.pdf"
set xlabel "Batch yang diuji pada lipatan luar"
set ylabel "Macro-F1"
set yrange [0:1.05]
set xrange [0.5:5.5]
set key bottom left
plot "dat/skor_lipatan_batch.dat" using 1:4:xtic(stringcolumn(2)) with linespoints ls 1 title "LDA-shrinkage (utama)", \
     "" using 1:6 with linespoints ls 2 title "Regresi logistik (garis dasar)"
