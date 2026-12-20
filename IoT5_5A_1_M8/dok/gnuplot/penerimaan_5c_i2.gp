# Masukan: dat/penerimaan_5c_i2.dat
# Kolom: 1 menit_ke 2 jam (jam laptop 5C) 3 diterima 4 ditolak 5 duplikat
load "gnuplot/umum.gp"
set terminal pdfcairo enhanced font "Helvetica,10" size 14cm,7cm
set output "gbr/penerimaan_5c_i2.pdf"
set xlabel "Jam (WIB, jam laptop 5C), 18 Desember 2026"
set ylabel "Pesan per menit"
set yrange [0:80]
set style fill solid 0.85 noborder
set boxwidth 0.75
set key top left
plot "dat/penerimaan_5c_i2.dat" using 1:3:xtic(int($1) % 5 == 0 ? stringcolumn(2) : "") with boxes lc rgb "#265C91" title "Diterima platform 5C", \
     "" using 1:($4+$5) with boxes lc rgb "#964B00" title "Ditolak + duplikat"
