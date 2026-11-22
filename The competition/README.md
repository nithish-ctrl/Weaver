# The competition 🥊

> **SPOILER WARNING.** This is my complete solution. Don't open the source until you've
> written (or seriously attempted) your own version of a stage. Read this README freely:
> it explains *what* I built and *why*, not the code itself.
>
> The suggested way to use it: finish a stage in `starter/`, make its tests pass, **then**
> open the matching file here and compare. Ask yourself: *what did I do differently, and which
> is better, and why?* Sometimes yours will be better. That's the point.

## What's in here

```
The competition/
├── host/                    Rust: the "brain" (runs on your PC / Raspberry Pi)
│   ├── src/
│   │   ├── lib.rs           the pipeline in one function: compile()
│   │   ├── parser.rs        text -> words                      (Day 1)
│   │   ├── interpreter.rs   words -> commands (modal state)    (Day 2)
│   │   ├── arc.rs           G2/G3 -> short lines               (Day 3)
│   │   ├── config.rs        machine.cfg reader
│   │   ├── planner.rs       mm -> steps, speed limits, look-ahead (Day 4)
│   │   ├── segments.rs      trapezoid -> 10 ms slices          (Day 4)
│   │   ├── dda.rs           PC copy of the MCU step loop       (Day 5)
│   │   ├── protocol.rs      the wire format                    (Day 5)
│   │   ├── backend.rs       Sim / Print / Serial               (Day 5-6)
│   │   └── main.rs          command-line tool
│   ├── tests/end_to_end.rs  whole programs through the whole pipeline
│   ├── samples/*.gcode      try these (and their .svg previews)
│   └── machine.cfg          example machine configuration
└── firmware/
    ├── cnc_mcu/cnc_mcu.ino  C++/Arduino: the "muscle" (Uno/Nano/ESP32/Pico)
    └── pc_test/             runs the REAL firmware on your PC against a fake Arduino.h
```

Verified: `cargo test` → 85 tests pass, `cargo clippy` → 0 warnings, firmware PC test → all checks pass.

## Run it

```powershell
cd "The competition\host"
cargo test                                                   # everything should be green
cargo run -- samples\square.gcode --svg square.svg           # compile + simulate + draw
cargo run -- samples\arcs.gcode --config machine.cfg --print # see the exact lines sent to the MCU
cargo run -- --list-ports                                    # find your Arduino (e.g. COM3)
cargo run --release -- samples\square.gcode --port COM3      # the real thing (read the safety section first!)
```

Firmware: open `firmware/cnc_mcu/cnc_mcu.ino` in the Arduino IDE, check the pin numbers at the
top match your wiring, select your board + port, Upload. Then open the Serial Monitor at 115200
baud, line ending "Newline", and type by hand:

```
E 1
L 800 0 0 1000000      <- X moves 800 steps (10 mm at 80 steps/mm) in 1 second
F                      <- answers "ok" when the move is finished
?                      <- prints the position in steps
```

Typing the protocol by hand is the single best way to debug the hardware before the Rust side
is involved.

Firmware on the PC (no board needed): run `firmware\pc_test\build_and_run.bat`.

## The design decisions, and why

**1. Split brain / muscle (like Klipper), not everything-on-the-MCU (like GRBL).**
G-code parsing, arcs and look-ahead are maths- and memory-heavy and full of edge cases. On a
PC that's ordinary Rust with `println!`, a debugger and `cargo test`. The MCU only does the one
thing a PC can't do well: toggling pins with microsecond timing. Result: ~250 lines of C++ on
the MCU, everything hard is testable on your laptop.

**2. Every stage is a pure function; hardware sits behind a trait.**
`compile(text, cfg) -> Vec<Op>` never touches hardware. The `Backend` trait has three
implementations: `SimBackend` (fake MCU + SVG), `PrintBackend` (stdout), `SerialBackend` (real).
That's how 85 tests run without a single motor connected.

**3. The interpreter outputs absolute millimetres.** After it, nothing in the codebase knows
about inches, G91 or G92. One stage owns each concept.

**4. Positions are integers (steps), never floats.** Each move rounds its *target* to whole
steps and subtracts the current step position. Rounding error can't accumulate. (See the test
`position_is_tracked_in_steps_without_drift`: 1000 tiny moves, exact result.)

**5. Segments: constant-rate time slices.** The host chops each trapezoid into ~10 ms slices
(`L dx dy dz us`). The MCU doesn't need to know what acceleration is. The firmware is just
Bresenham + a timer.

**6. Look-ahead with junction deviation (GRBL's cornering model).** Exact stop at every corner
is correct but slow and leaves marks; junction deviation keeps speed through gentle corners
and arcs. Two passes (backward then forward) over each run of moves guarantee every speed is
reachable. Set `junction_deviation_mm = 0` to get exact-stop behaviour back.

**7. Barriers.** Spindle, coolant, dwell and pause always happen with the machine standing
still, in order with the motion. That's why they are *queued* on the MCU, not executed when
received.

**8. ASCII protocol with ok-per-line.** It's slower than binary, but you can type it in a serial
monitor and read it in a log. The `ok` handshake is the flow control: the host can never
overflow the MCU.

**9. Safety by default.** Simulate before streaming. Refuse motion with drivers disabled. Always
end with spindle off. Unknown G-codes are errors, not warnings. `!` aborts on the MCU instantly.

## Known limitations (good stretch goals)

- No homing switches / limit switches / soft limits. Machine zero = where it was at power-on.
- Feed hold / resume (pause *during* a move, decelerating smoothly) isn't implemented.
- Whole-file planning: fine for files up to millions of lines on a PC, but a streaming planner
  with a fixed look-ahead window is what real controllers do.
- Step rate tops out around ~10-20 kHz per axis on an Uno with this `digitalWrite` + `micros()`
  polling loop. Faster needs a hardware timer interrupt and direct port writes (GRBL does ~30 kHz).
- Only G54 (no G55-G59), no tool length table (G43 treated as length 0), no canned cycles (G81...),
  no cutter compensation (G41/G42), no inverse-time feed (G93).
