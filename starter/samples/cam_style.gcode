%
(This imitates the structure of a typical CAM post-processor output:)
(safety line, tool change, work offset, G43, G28 retract.)
N10 G90 G94 G91.1 G40 G49 G17
N15 G21
N20 G28 G91 Z0.
N25 G90

(Tool 1: 3 mm flat end mill)
N30 T1 M6
N35 S9000 M3
N40 G54
N45 M8
N50 G0 X5. Y5.
N55 G43 Z15. H1
N60 G0 Z5.
N65 G1 Z-0.5 F150.
N70 G1 X35. F900.
N75 G3 X40. Y10. I0. J5.
N80 G1 Y35.
N85 G3 X35. Y40. I-5. J0.
N90 G1 X10.
N95 G3 X5. Y35. I0. J-5.
N100 G1 Y10.
N105 G3 X10. Y5. I5. J0.
N110 G0 Z15.
N115 M9
N120 M5
N125 G28 G91 Z0.
N130 G90
N135 M30
%
