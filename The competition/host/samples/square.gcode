(A 40 mm square, cut 1 mm deep, then back home)
G21 G90 G17        (mm, absolute, XY plane)
G0 Z5              (lift the tool before travelling)
G0 X10 Y10         (travel to the corner)
S8000 M3           (spindle on, clockwise, 8000 rpm)
G1 Z-1 F200        (plunge slowly)
G1 X50 F1200       (cut the four sides)
Y50
X10
Y10
G0 Z5              (lift)
M5                 (spindle off)
G0 X0 Y0           (go home)
M30                (program end)
