; Arcs in every flavour: I/J centre format, R format, a full circle and a helix.
G21 G90 G17
G0 Z2
G0 X30 Y30
G1 Z-0.5 F300

; full circle, radius 20, counter-clockwise (I/J = offset from start to centre)
G3 X30 Y30 I-20 J0 F1500

; rounded rectangle using quarter arcs (R format)
G0 Z2
G0 X60 Y10
G1 Z-0.5 F300
G1 X90 F1500
G3 X100 Y20 R10
G1 Y40
G3 X90 Y50 R10
G1 X60
G3 X50 Y40 R10
G1 Y20
G3 X60 Y10 R10

; helix: two turns going 2 mm down (the Z words make it a helix)
G0 Z2
G0 X130 Y30
G1 Z0 F300
G2 X130 Y30 Z-1 I-10 J0 F1200
G2 X130 Y30 Z-2 I-10 J0

G0 Z5
G0 X0 Y0
M2
