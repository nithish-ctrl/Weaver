# Weaver Compiler: a CNC controller in Rust, built in a week

G-code in → motion planned on the PC (Rust) → timed step segments over USB → microcontroller
(Arduino C++) → STEP/DIR pulses → motors.

## Start here

1. **Read** `learn/CNC-Controller-Guide.html` (open it in a browser: sidebar, collapsible hints,
   progress ticks) or the same content as `learn/CNC-Controller-Guide.md`.
   Chapters 1–4 answer "which language?" and "what's the plan?" before any code.
2. **Build** in `starter/`. Everything compiles; every function body is `todo!()` with
   step-by-step hints in its doc comment; 85 tests define what "done" means.
3. **Compare** with `The competition/` only *after* finishing each stage. It's my complete
   solution (all tests passing, firmware verified on the PC). Spoilers inside.

```powershell
cd starter
cargo test parser            # Day 1: make these green
cargo test interpreter       # Day 2, and so on
cargo run -- samples\square.gcode --svg square.svg    # works once Day 4 is done
```

## The language decision (short version: chapter 2 has the full reasoning)

**Rust on the PC, Arduino C++ on the microcontroller.** All the hard logic (parsing, the modal
interpreter, arcs, acceleration planning) runs on the PC where Rust's enums, `Result` and
`cargo test` shine. The microcontroller only does what a PC can't: microsecond-accurate pulses.
That firmware is ~250 lines of plain C++. Embedded Rust (Embassy on a Pico) is a great follow-up
once this works.

## The week

| Day | Build | Done when |
|---|---|---|
| 0 | Setup, Rust refresher (ch. 5) | `cargo test` runs in `starter/` |
| 1 | `parser.rs` | `cargo test parser` green |
| 2 | `interpreter.rs` | `cargo test interpreter` green |
| 3 | `arc.rs`, planner part 1 (steps, limits, exact stop) | arc + most planner tests green |
| 4 | `segments.rs`, `protocol.rs`, simulator | your pipeline draws `square.svg` |
| 5 | `dda.rs` + firmware | PC firmware test passes, a motor turns from a typed `L` line |
| 6 | serial link + config | the square runs on the machine (pen / air) |
| 7 | look-ahead cornering, CAM file, safety review | all 85 tests green, smooth arcs |

Behind schedule? Cut in this order: cornering → config parsing → R-format arcs/G18/G19/G28/G92 → arcs.
Never cut acceleration.

## Layout

```text
Daemon Compiler/
├── learn/              the guide (.md + .html)
├── starter/            YOUR code: Rust host + firmware skeleton + PC firmware test
└── The competition/    reference solution (host + firmware + PC firmware test)
```

> 🛑 Before powering motors, read chapter 15 (current limits, E-stop, bring-up order).
> Start with a pen, not a spindle.
