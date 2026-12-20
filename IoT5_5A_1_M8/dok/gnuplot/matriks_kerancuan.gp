# Masukan: dat/matriks_kerancuan.dat
# Kolom: 1 indeks_prediksi 2 indeks_acuan 3 jumlah 4 proporsi_baris
load "gnuplot/umum.gp"
set terminal pdfcairo enhanced font "Helvetica,9" size 13cm,11cm
set output "gbr/matriks_kerancuan.pdf"
unset grid
unset key
set border 0
set xlabel "Kelas prediksi"
set ylabel "Kelas acuan"
set xrange [-0.5:11.5]
set yrange [11.5:-0.5]
set size ratio -1
set palette defined (0 "#FFFFFF", 1 "#265C91")
set cbrange [0:1]
set cblabel "Proporsi per baris acuan"
set xtics rotate by 50 right ("eth-0.1" 0, "eth-0.3" 1, "eth-1" 2, "ace-0.1" 3, "ace-0.3" 4, "ace-1" 5, \
  "ace-0.1-eth-0.1" 6, "ace-0.1-eth-0.3" 7, "ace-0.3-eth-0.1" 8, "ace-0.1-eth-1" 9, "ace-1-eth-0.1" 10, "air" 11) scale 0
set ytics ("eth-0.1" 0, "eth-0.3" 1, "eth-1" 2, "ace-0.1" 3, "ace-0.3" 4, "ace-1" 5, \
  "ace-0.1-eth-0.1" 6, "ace-0.1-eth-0.3" 7, "ace-0.3-eth-0.1" 8, "ace-0.1-eth-1" 9, "ace-1-eth-0.1" 10, "air" 11) scale 0
plot "dat/matriks_kerancuan.dat" using 1:2:4 with image, \
     "" using 1:2:($3 > 0 && $4 < 0.5 ? sprintf("%d", $3) : "") with labels tc rgb "#1A1A1A", \
     "" using 1:2:($4 >= 0.5 ? sprintf("%d", $3) : "") with labels tc rgb "#FFFFFF"
