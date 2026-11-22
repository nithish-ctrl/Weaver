# Build a CNC Controller in Rust, in One Week

> A field guide from **G-code text** to **stepper motors moving**. Written for someone who is
> still learning Rust, has about seven days, and wants to *understand* the result, not just own it.

## Contents

- [0. Start here](#0-start-here)
- [1. "Am I making sense?" Yes. Here's your idea in industry terms](#1-am-i-making-sense-yes-heres-your-idea-in-industry-terms)
- [2. Which language? My recommendation, before any answers](#2-which-language-my-recommendation-before-any-answers)
- [3. Architecture: a brain and a muscle](#3-architecture-a-brain-and-a-muscle)
- [4. The 7-day plan](#4-the-7-day-plan)
- [5. Rust crash course: only what this project needs](#5-rust-crash-course-only-what-this-project-needs)
- [6. G-code, properly](#6-g-code-properly)
- [7. Day 1: the parser (text → words)](#7-day-1-the-parser-text--words)
- [8. Day 2: the interpreter (words → meaning)](#8-day-2-the-interpreter-words--meaning)
- [9. Day 3 (morning): arcs → straight lines](#9-day-3-morning-arcs--straight-lines)
- [10. Day 3 (afternoon): planner part 1, millimetres → steps](#10-day-3-afternoon-planner-part-1-millimetres--steps)
- [11. Day 4: acceleration, segments, protocol, simulator](#11-day-4-acceleration-segments-protocol-simulator)
- [12. Day 5: step generation and the firmware](#12-day-5-step-generation-and-the-firmware)
- [13. Day 6: the serial link, the config file, first real G-code](#13-day-6-the-serial-link-the-config-file-first-real-g-code)
- [14. Day 7: look-ahead and cornering](#14-day-7-look-ahead-and-cornering)
- [15. Hardware and safety: read before powering motors](#15-hardware-and-safety-read-before-powering-motors)
- [16. Beyond the week: what I'd add next](#16-beyond-the-week-what-id-add-next)
- [17. Resources: the legit references](#17-resources-the-legit-references)
- [18. Glossary](#18-glossary)

---

## 0. Start here

### 0.1 What you're building

You will write G-code like this:

```gcode
G21 G90            (millimetres, absolute coordinates)
G0 X10 Y10         (rapid move to the start)
S8000 M3           (spindle on)
G1 Z-1 F200        (plunge at 200 mm/min)
G1 X50 F1200       (cut)
G2 X60 Y20 I0 J10  (cut a clockwise arc)
M30                (end)
```

Your software reads that text, works out where every axis must go and how fast it may get there,
and sends a stream of tiny, precisely timed instructions to a microcontroller. The
microcontroller turns those into electrical **STEP/DIR pulses** for the stepper-motor drivers,
and the motors move the machine.

```text
 G-code text
    │  parser        "G1 X10 F600"  ->  [G1, X10, F600]                (words, no meaning yet)
    ▼
 Blocks
    │  interpreter   modal state machine (units, G90/G91, G92 ...)    (meaning)
    ▼
 Commands          Linear { to: [10, 0, 0] mm, feed: 600 mm/min }
    │  planner       arcs -> lines, mm -> motor steps, speed limits, look-ahead
    ▼
 Planned moves     800 X-steps, enter at 0 mm/s, cruise 10 mm/s, leave at 0 mm/s
    │  segments      speed ramp chopped into 10 ms slices
    ▼
 Ops               "L 2 0 0 10000", "L 6 0 0 10000", ...  (steps per axis, microseconds)
    │  serial (USB)
    ▼
 Microcontroller   evenly spreads the steps in time -> STEP/DIR pins -> drivers -> motors
```

By the end of the week every arrow in that diagram will be code you wrote and tested.

### 0.2 What's in this folder

```text
Daemon Compiler/
├── README.md                        overview + the 7-day plan on one page
├── learn/
│   ├── CNC-Controller-Guide.md      this guide (plain Markdown, readable in VS Code / GitHub)
│   └── CNC-Controller-Guide.html    the same guide, nicer: sidebar, collapsible hints, progress ticks
├── starter/                         YOUR project. Compiles. Every function body is todo!().
│   ├── src/*.rs                     one file per pipeline stage, with step-by-step hints in the docs
│   ├── tests/end_to_end.rs          whole programs through the whole pipeline
│   ├── firmware/cnc_mcu/            Arduino skeleton for the microcontroller
│   └── firmware/pc_test/            runs YOUR firmware on the PC against a fake Arduino
└── The competition/                 my complete, tested solution. SPOILERS. Compare after each stage.
```

The starter and the competition have **the same module layout and the same 85 tests**. Your
job is to make the tests in `starter/` pass. The tests are the specification: when you're
unsure what a function should do, read its tests.

### 0.3 How to use this guide

Every stage follows the same loop:

1. **Read** the chapter: concept → design → pitfalls. Don't skim the "why" parts; they're the
   part you'd otherwise learn by breaking things.
2. **🧠 Think**: answer the questions on paper *before* coding. Five minutes here saves an hour later.
3. **✍️ Build** in `starter/`, run `cargo test <module>` until green. Open the **💡 Hints** only
   after you've been stuck for ~20 minutes. Struggling a bit is how this sticks.
4. **🔍 Compare** with the same file in `The competition/`. Answer the comparison questions.
   Sometimes your version will be better. Note why.
5. Tick the **✅ Checkpoint** (in the HTML version, ticks are saved in your browser).

Markers used throughout:

| Marker | Meaning |
|---|---|
| 🧠 **Think** | Questions to answer before you write code |
| ✍️ **Exercise** | Something to implement or try |
| 💡 **Hint** | Collapsible. Open only when stuck |
| ⚠️ **Pitfall** | A mistake almost everyone makes |
| 🔍 **Compare** | Questions for when you read the competition's code |
| ✅ **Checkpoint** | You're done with the stage when all of these are true |
| 🛑 **Safety** | Read it. Machines don't have an undo button |

### 0.4 Setup checklist (do this tonight)

- [ ] Rust is installed: `rustc --version` (you have 1.96, which is great: it supports edition 2024)
- [ ] VS Code with the **rust-analyzer** extension. Inline types and errors as you type are the best Rust teacher there is
- [ ] Arduino IDE 2 installed. For an Uno/Nano nothing else is needed; for ESP32 add the Espressif board package, for a Pico add "Raspberry Pi Pico/RP2040" (Earle Philhower's core)
- [ ] In a terminal: `cd starter` then `cargo test`. You should see the unit tests fail with *"not yet implemented"*. That's the starting line
- [ ] `git init` in the project folder. Commit every time a stage goes green. When you break something at 1 a.m. on day 5 you'll be glad
- [ ] Skim chapter 3 (architecture) so the whole week has a shape in your head

---

## 1. "Am I making sense?" Yes. Here's your idea in industry terms

You said: *"I will be writing G and M codes and that will be converted to the code to control
the actuators through some microcontroller or microprocessor."* That's exactly what a **CNC
motion controller** does. In industry terms you're building:

- a **G-code interpreter** (text → meaning),
- a **motion planner** (meaning → physically possible movement, with acceleration),
- a **step generator** (movement → precisely timed pulses),
- and a **firmware** that runs the last step on a microcontroller.

One refinement to your mental model: G-code isn't usually *compiled into code* that then runs;
it's **interpreted**: each line changes some state and produces motion. That said, your folder is
called "Daemon Compiler" and the design in this guide *is* compiler-shaped, so the name fits better
than you might think:

| Compiler concept | In your CNC controller |
|---|---|
| Lexer / parser | `parser.rs`: text → words |
| Semantic analysis | `interpreter.rs`: modal state, units, error checking |
| Optimiser | `planner.rs`: look-ahead keeps speed through corners |
| Code generation | `segments.rs` + `protocol.rs`: emit `L dx dy dz us` "instructions" |
| Runtime / VM | the firmware executing those instructions with µs timing |

### Real systems that do this (your reference designs)

| Project | Language | Where the work happens | What to borrow |
|---|---|---|---|
| **GRBL** | C | Everything on an Arduino Uno (ATmega328P) | Planner, junction deviation, step segments: the algorithms in this guide |
| **Marlin** | C++ | Everything on the MCU (3D printers) | G-code dialect notes, lots of hardware support |
| **Klipper** | Python host + C MCU | Host plans, MCU only times steps | The *architecture* you'll use: brain on the PC, muscle on the MCU |
| **LinuxCNC** | C | A PC with a real-time Linux kernel | The G-code reference documentation, the best there is |

You are, roughly, building **GRBL's maths with Klipper's architecture**.

---

## 2. Which language? My recommendation, before any answers

There isn't one program here; there are **two**, with opposite needs:

| | Host (PC / Raspberry Pi) | Firmware (microcontroller) |
|---|---|---|
| Does | parsing, maths, planning, files, UI | toggle pins at exact microseconds |
| Hard part | correctness, edge cases, testing | timing, tiny RAM (Uno: 2 KB!), no OS |
| Timing needs | none: milliseconds don't matter | hard real-time: microseconds matter |
| Size | ~1500 lines | ~250 lines |

A desktop OS can't generate step pulses itself: Windows may pause your program for several
milliseconds whenever it likes, and a motor running at 10 000 steps/s needs a pulse every 100 µs.
That's the whole reason a microcontroller is involved.

### The options

| Option | Host | Firmware | Verdict for *one week* |
|---|---|---|---|
| **A** ✅ | **Rust** (std) | **C++ (Arduino)** | **Recommended.** All the hard logic in Rust, where you have tests, a debugger and good errors. The firmware is small and C-like. |
| B | Rust | Rust (Embassy on RP2040) | Beautiful, all-Rust. But `no_std`, HAL crates, peripheral ownership and interrupt-safe state are each a new topic. Budget +1–2 days. A great *next* project. |
| C | Python | C++ | Fastest to type. But a modal interpreter is exactly where Rust's enums and `match` pay off, and you want to learn Rust. |
| D | — | C/C++, everything on the MCU | This is re-writing GRBL. The hardest to debug: no `println!`, 2 KB of RAM. |
| E | (any sender) | GRBL, unmodified | Not your goal, but a **great fallback and benchmark**: flash GRBL, send the same G-code, compare behaviour. |

### Why Rust for the host

- **Enums + `match`** model G-code naturally (`MotionMode::Rapid | Linear | ArcCw | ArcCcw`), and
  the compiler tells you when you forgot a case.
- **`Result` + `?`** make "line 42: G1 needs a feed rate" the normal path, not an afterthought.
- **`cargo test`** is built in. This guide leans on it heavily: 85 tests define the project.
- **The `serialport` crate** handles USB-serial on Windows, Linux and macOS.
- The same code runs unchanged on a **Raspberry Pi** if you later want a standalone machine.

### Why not Rust on the microcontroller (this week)

Embedded Rust is excellent, but it front-loads several new topics: `#![no_std]` (no heap, no
`println!`), HAL vs PAC crates, peripherals as owned singletons, sharing state with interrupts
(`critical_section`, `Mutex<RefCell<…>>`), flashing tools (probe-rs / UF2), and usually async
executors (Embassy). Each is a day of learning when you're new. The Arduino firmware for this
project is about 250 lines of very plain C++ that you can read even if you've never written C++.
Chapter 16 shows how to port it to Rust later.

> **My recommendation:** Rust on the PC, Arduino C++ on the microcontroller, a hard split
> between them over USB serial. If you finish early, port the firmware to Embassy on a Pico.

### Hardware I'd suggest (if you don't have it yet)

| Part | Suggestion | Why |
|---|---|---|
| MCU | Arduino **Uno** (or Nano) + **CNC Shield V3** | Cheap, sockets for 4 drivers, pin layout everyone documents |
| Alternative MCU | ESP32 or Raspberry Pi **Pico** | Faster (pulse rates 10× higher), 3.3 V logic (check your drivers accept it; A4988/DRV8825 do) |
| Drivers | **DRV8825** or **A4988** (or TMC2208 for quiet) | STEP/DIR interface, microstepping, adjustable current |
| Motors | NEMA 17, ~1.5 A | The default for small machines |
| Power | 12–24 V supply, sized for your motors | Motor power is separate from the USB power |
| Safety | **Physical E-stop switch** that cuts motor/spindle power | Software is never an emergency stop |

If you already have different hardware: only the pin numbers at the top of the firmware change.

---

## 3. Architecture: a brain and a muscle

```text
┌────────────────────── PC: Rust (std) ──────────────────────┐   USB serial    ┌──── MCU: C++ ─────┐
│ parse → interpret → plan → segment → protocol → backend    │ "L 12 -3 0 10000"│ queue → step loop │──▶ STEP/DIR
│   (all pure functions, all unit-tested, ms don't matter)   │ ───────────────▶ │ (µs timing)       │    drivers
│                                                            │ ◀─────── "ok" ── │                   │    motors
└────────────────────────────────────────────────────────────┘                  └───────────────────┘
```

### The data that flows between stages

Getting these types right is half the design. Each stage has one job and hands a simpler,
lower-level description to the next.

| Stage (file) | Input | Output | Day |
|---|---|---|---|
| `parser.rs` | `&str` (one line) | `Block { line_no, words: Vec<Word> }` | 1 |
| `interpreter.rs` | `&Block` + modal state | `Vec<Command>` (mm, absolute) | 2 |
| `arc.rs` | an arc `Command` | `Vec<Vec3>` points | 3 |
| `planner.rs` | `&[Command]` + config | `Vec<Action>` (moves in **steps** with speeds) | 3–4, 7 |
| `segments.rs` | `&PlannedMove` | `Vec<Segment>` (steps + µs) | 4 |
| `protocol.rs` | `&[Action]` | `Vec<Op>` and the text lines | 4 |
| `backend.rs` | `&Op` | side effects (SVG, stdout, serial) | 4–6 |
| `dda.rs` / firmware | `Segment` | pulses at exact times | 5 |

### Three rules that make this design work

**Rule 1: one concept, one owner.** Inches, G91 and G92 exist *only* in the interpreter. After
it, everything is absolute millimetres. Millimetres exist only until the planner; after it,
everything is integer steps. When each concept lives in one place, bugs have one place to hide.

**Rule 2: pure stages, hardware behind a trait.** Every stage is a function from data to data.
Only the very last step touches the outside world, through this trait:

```rust
pub trait Backend {
    fn execute(&mut self, op: &Op) -> Result<(), BackendError>;
}
```

A simulator, a printer and the real serial port all implement it. That's how you'll test 95%
of the project without a single motor connected.

**Rule 3: positions are integers.** The machine's position is kept as a step count (`i64`), never
as a float. Floats are used to *compute* targets; the result is rounded once and subtracted.
Chapter 10 shows the bug this prevents.

---

## 4. The 7-day plan

Assumes ~6 focused hours a day. Each day ends with something you can *run*.

| Day | Goal | Chapters | Done when |
|---|---|---|---|
| **0** (tonight) | Setup, Rust refresher | 0, 5 | `cargo test` runs in `starter/` |
| **1** | Parser | 6, 7 | `cargo test parser` green |
| **2** | Interpreter | 8 | `cargo test interpreter` green |
| **3** | Arcs + planner part 1 (mm → steps, speed limits, exact stop) | 9, 10 | `cargo test arc` green, planner tests that don't need cornering green |
| **4** | Speed profiles, segments, protocol, simulator | 11 | `cargo run -- samples\square.gcode --svg sq.svg` draws your square 🎉 |
| **5** | Step generation + firmware | 12 | `cargo test dda` green, `firmware\pc_test` passes, a motor turns when you type `L 800 0 0 1000000` in the Serial Monitor |
| **6** | Serial link + config, first real G-code motion | 13 | `cargo run -- samples\square.gcode --port COM3` moves the machine (pen or air!) |
| **7** | Look-ahead cornering, a CAM file, safety review, demo | 14, 15 | All 85 tests green, `samples\cam_style.gcode` runs smoothly |

### If you fall behind: the cut lines

Cut from the bottom up. Each line still leaves a working machine:

1. **Cornering (junction deviation)**: use exact stop (every junction speed = 0). Correct, just slower.
2. **Config file parsing**: hard-code your numbers in `MachineConfig::default()`.
3. **R-format arcs, G18/G19, G28, G92**: IJK arcs in G17 cover most CAM output.
4. **Arcs entirely**: most CAM programs can be set to output only straight lines.
5. **Acceleration**: never cut this one. Without acceleration, real motors stall and lose position.

> 🛑 **Safety:** Day 6 is the first time software drives a real machine. Read chapter 15
> before then, set the motor current properly, and have a way to cut power within reach.


---

## 5. Rust crash course: only what this project needs

This isn't a full Rust tutorial (see Resources for those). It's the subset you'll use this week,
each idea shown with CNC-flavoured code.

### 5.1 Cargo, crates and modules

```text
starter/
├── Cargo.toml        package name, edition, dependencies (serialport)
├── src/lib.rs        the LIBRARY crate: declares the modules, holds `compile()`
├── src/main.rs       the BINARY crate: command-line tool, uses the library like any user would
├── src/parser.rs     `pub mod parser;` in lib.rs makes this file the module `crate::parser`
└── tests/            integration tests: can only see the library's `pub` items
```

The commands you'll type a hundred times:

```powershell
cargo test                      # all tests
cargo test parser               # only tests whose name contains "parser"
cargo test parser -- --nocapture  # ...and show println! output from tests
cargo run -- samples\square.gcode --svg out.svg   # args after `--` go to YOUR program
cargo clippy                    # the linter: catches non-idiomatic code. Read its advice!
cargo fmt                       # formats everything. Never argue about formatting again
cargo doc --open                # your own code's docs in the browser, hints included
```

Visibility: everything is private by default. `pub` makes it visible outside the module.
Inside `interpreter.rs` you write `use crate::parser::{Block, Word};` to use the parser's types.

### 5.2 Ownership and borrowing in five minutes

Every value has exactly **one owner**. When the owner goes out of scope, the value is dropped.
You can lend it out:

- `&T`: a shared borrow. Many at once, read-only.
- `&mut T`: an exclusive borrow. Only one at a time, can modify.

Look at the interpreter's main method and read the signature like a contract:

```rust
impl Interpreter {
    pub fn execute(&mut self, block: &Block) -> Result<Vec<Command>, InterpError> { ... }
}
```

- `&mut self`: "I will change the interpreter" (its modal state and position). True: `G91` changes the mode.
- `block: &Block`: "I only need to *read* the block; you keep ownership."
- returns `Vec<Command>`: "I create new commands and hand ownership of them to you."

The borrow checker's most common complaint for beginners, and the fix:

```rust
// ❌ error[E0502]: cannot borrow `self.run` as mutable because it is also borrowed as immutable
let prev = self.run.last().unwrap();   // immutable borrow of self.run...
self.run.push(new_move);               // ...still alive here, because we use `prev` below
println!("{:?}", prev);

// ✅ copy out what you need first; the borrow ends at the end of that statement
let prev_unit = self.run.last().unwrap().unit;   // [f64; 3] is Copy: this is a copy
self.run.push(new_move);
```

> 🧠 **Think:** why is `[f64; 3]` `Copy` but `Vec<f64>` isn't? (Hint: what would copying a
> `Vec` have to do with the heap memory it owns?)

### 5.3 Structs, enums and `match`: modelling G-code

A `struct` is "this AND that". An `enum` is "this OR that", and each variant can carry data:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    Mm,    // G21
    Inch,  // G20
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Rapid  { to: [f64; 3] },
    Linear { to: [f64; 3], feed_mm_min: f64 },
    Dwell  { seconds: f64 },
    ProgramEnd,
}
```

`match` must handle **every** variant. Add a new variant later and the compiler lists every
`match` you forgot to update. For a controller where "forgot a case" can mean a crashed tool,
this is gold:

```rust
fn describe(cmd: &Command) -> String {
    match cmd {
        Command::Rapid { to } => format!("rapid to {to:?}"),
        Command::Linear { to, feed_mm_min } => format!("feed to {to:?} at {feed_mm_min}"),
        Command::Dwell { seconds } if *seconds > 60.0 => "a very long dwell".to_string(),
        Command::Dwell { seconds } => format!("wait {seconds} s"),
        Command::ProgramEnd => "end".to_string(),
    }
}
```

Useful extras: `matches!(cmd, Command::Rapid { .. })` returns a bool; `if let Some(x) = opt { … }`
handles one case; `let Command::Arc { center, .. } = cmd else { panic!() };` destructures or bails.

`#[derive(...)]` asks the compiler to write common impls for you: `Debug` (`{:?}` printing),
`Clone` (`.clone()`), `Copy` (implicit copies for small plain values), `PartialEq` (`==`),
`Default` (`T::default()`).

> ⚠️ **Pitfall:** `f64` can't derive `Eq` (because `NaN != NaN`). Structs containing floats get
> `PartialEq` only.

### 5.4 `Option`, `Result` and the `?` operator

There is no `null` and there are no exceptions. "Maybe absent" is `Option<T>`; "may fail" is
`Result<T, E>`:

```rust
let feed: Option<f64> = state.feed;                 // Some(600.0) or None
let feed = feed.ok_or(InterpErrorKind::MissingFeedRate)?;   // None -> return the error early

fn parse_program(text: &str) -> Result<Vec<Block>, ParseError> {
    let mut blocks = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if let Some(block) = parse_line(line, i + 1)? {   // `?`: on Err, return it right now
            blocks.push(block);
        }
    }
    Ok(blocks)
}
```

`?` also *converts* the error, using the `From` trait. That's how `compile()` can use `?` on a
`ParseError` and on an `InterpError` while returning a `CompileError`:

```rust
impl From<ParseError> for CompileError {
    fn from(e: ParseError) -> Self { CompileError::Parse(e) }
}
```

Good error types are enums with data, plus a `Display` impl for humans:

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum ParseErrorKind { UnexpectedChar(char), MissingNumber(char), BadNumber(String), UnclosedComment }

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line_no)?;
        match &self.kind {
            ParseErrorKind::MissingNumber(l) => write!(f, "letter `{l}` has no number after it"),
            // ...
        }
    }
}
```

> ⚠️ **Pitfall:** `.unwrap()` is fine in tests and prototypes. In the pipeline, every
> `.unwrap()` is a potential crash on a user's G-code file. Prefer `?` or a real error.

### 5.5 Arrays, `Copy`, and small numeric helpers

The project uses fixed-size arrays everywhere: `[f64; 3]` for a point, `[i64; 3]` for step
counts. They live on the stack, are `Copy`, and the length is part of the type.

```rust
pub const AXES: usize = 3;
pub type Vec3 = [f64; AXES];                 // a type alias: just a nicer name

let p: Vec3 = [10.0, 5.0, -1.0];
let doubled = p.map(|v| v * 2.0);           // [20.0, 10.0, -2.0]
let steps: [i64; AXES] = std::array::from_fn(|a| (p[a] * 80.0).round() as i64);
let length = p.iter().map(|v| v * v).sum::<f64>().sqrt();
```

Numbers you'll meet:

```rust
let x = 2.7_f64;
x as i64;            // 2     ⚠️ `as` TRUNCATES toward zero, and saturates on overflow
x.round() as i64;    // 3     ✅ round first, then cast
(-2.5_f64).round();  // -3.0  (rounds half away from zero)
3.0_f64.hypot(4.0);  // 5.0   sqrt(x² + y²), numerically safer than doing it by hand
1.0_f64.atan2(0.0);  // π/2   angle of the vector (x=0, y=1): note the order, y.atan2(x)
std::f64::consts::TAU   // 2π
(a - b).abs() < 1e-9    // ✅ how to compare floats. Never `a == b` after arithmetic
```

### 5.6 Iterators and closures

You'll use these constantly; they replace most hand-written loops:

```rust
text.lines().enumerate()                            // (0, "G21"), (1, "G0 X1"), ...
chars[i..].iter().position(|&c| c == ')')           // Option<usize>: index of the next ')'
w.axes.iter().any(Option::is_some)                  // was any of X/Y/Z given?
moves.iter().map(|m| m.steps[0]).sum::<i64>()       // total X steps
actions.iter().filter_map(|a| match a { Action::Move(m) => Some(m), _ => None })
ops.extend(segments.into_iter().map(Op::Segment))   // an enum variant is a function!
```

A closure (`|x| x * 2`) is an anonymous function that can capture variables from its
surroundings. `let err = |kind| ParseError { line_no, kind };` captures `line_no`, so every error
site in the parser can just write `err(ParseErrorKind::UnclosedComment)`.

### 5.7 Traits, generics and trait objects

A trait is a set of methods a type promises to provide (an "interface"):

```rust
pub trait Backend {
    fn execute(&mut self, op: &Op) -> Result<(), BackendError>;
}

impl Backend for SimBackend { fn execute(&mut self, op: &Op) -> Result<(), BackendError> { ... } }
impl Backend for SerialBackend { fn execute(&mut self, op: &Op) -> Result<(), BackendError> { ... } }
```

Two ways to write code that works with *any* backend:

```rust
// 1. Generics: the compiler makes a separate copy per type ("static dispatch"). Fastest.
fn run_all_generic<B: Backend>(b: &mut B, ops: &[Op]) -> Result<(), BackendError> { ... }

// 2. Trait objects: one function, the method is looked up at runtime ("dynamic dispatch").
//    Lets you choose the backend at runtime (from command-line flags, say).
fn run_all(b: &mut dyn Backend, ops: &[Op]) -> Result<(), BackendError> { ... }
```

Generics on a struct, for the printer that can write to stdout *or* to a `Vec<u8>` in tests:

```rust
pub struct PrintBackend<W: Write> { out: W }
impl<W: Write> Backend for PrintBackend<W> { ... }   // works for ANY writer
```

### 5.8 Lifetimes: just enough

When a struct holds a reference, Rust needs to know the struct can't outlive the thing it
points to. You write that with a lifetime parameter:

```rust
struct Planner<'a> {
    cfg: &'a MachineConfig,   // "a Planner borrows a MachineConfig for some lifetime 'a"
    // ...
}
```

Read `'a` as "as long as the config lives". 95% of the time you don't write lifetimes at all;
the compiler infers them. If they confuse you, it's completely fine to **clone** the config
into the struct instead (`cfg: MachineConfig`). It's a few dozen bytes.

### 5.9 Tests

```rust
#[cfg(test)]          // only compiled for `cargo test`
mod tests {
    use super::*;     // everything from the parent module, including private items

    #[test]
    fn simple_line() {
        let block = parse_line("G1 X10", 1).unwrap().unwrap();
        assert_eq!(block.words.len(), 2);
    }

    #[test]
    fn floats_need_tolerance() {
        let v = 0.1 + 0.2;
        assert!((v - 0.3).abs() < 1e-12, "got {v}");   // custom message with values
    }
}
```

`assert_eq!` prints both sides when it fails, so prefer it over `assert!(a == b)`. Integration
tests in `tests/` are separate crates: they only see `pub` items, like a real user would.

### ✍️ Warm-up exercises (30–45 min, in a scratch project: `cargo new scratch`)

1. Write `fn steps_per_mm(full_steps: u32, microsteps: u32, mm_per_rev: f64) -> f64` and test it
   with a GT2 belt (20-tooth pulley: 40 mm/rev) and an 8 mm-lead screw. Expected: 80 and 400 with
   200 full steps and 16 microsteps.
2. Make an enum `Axis { X, Y, Z }` with a method `fn index(self) -> usize` and a function
   `fn from_letter(c: char) -> Option<Axis>`. Test both.
3. Write `fn parse_triple(s: &str) -> Result<[f64; 3], String>` for `"80, 80, 400"`. Wrong count
   or a bad number must return `Err` with a helpful message.
4. Read this and predict the output before running it:
   ```rust
   let a = [1.4_f64, 1.4, 1.4];
   let sum_then_round = (a.iter().sum::<f64>()).round() as i64;
   let round_then_sum: i64 = a.iter().map(|x| x.round() as i64).sum();
   println!("{sum_then_round} {round_then_sum}");
   ```
   Why are they different? Which one would you want for motor positions? (Keep the answer; it's
   chapter 10's big idea.)

<details markdown="1">
<summary>💡 Answer to 4</summary>

`4 3`. Rounding each piece throws away 0.4 three times (1.2 total); rounding the sum loses
nothing until the end. For motors: if each move rounds its own distance, the errors accumulate
and the machine drifts. If you round the *target position* and subtract the current position,
each move's error is bounded and never accumulates.

</details>


---

## 6. G-code, properly

G-code is formally **RS274/NGC** (the NIST standard), and every controller speaks a dialect of it.
We follow the **LinuxCNC / GRBL** dialect, which is what CAM software (Fusion 360, FreeCAD,
Carbide Create, etc.) produces for mills and routers.

### 6.1 Anatomy of a line

```text
N120  G1  X10.5  Y-3  F600   (cut the slot)   ; trailing comment
└┬─┘  └┬┘ └─┬──┘ └┬─┘ └┬─┘   └──────┬──────┘   └──────┬───────┘
line  word word  word word     comment            comment
number
```

A line is called a **block**. A **word** is one letter followed by a number. Spaces are
optional (`G1X10.5Y-3F600` is identical), letters are case-insensitive, and comments come in
two styles: `( ... )` anywhere, or `;` to the end of the line.

| Letter | Meaning | Example |
|---|---|---|
| `G` | preparatory: motion and modes | `G1`, `G90`, `G92.1` |
| `M` | miscellaneous: spindle, coolant, program flow | `M3`, `M8`, `M30` |
| `X Y Z` | target position | `X10.5` |
| `I J K` | arc centre offset from the start point (X, Y, Z direction) | `I5 J0` |
| `R` | arc radius (alternative to I/J/K) | `R10` |
| `F` | feed rate (units per minute) | `F600` |
| `S` | spindle speed (RPM) | `S8000` |
| `P` | parameter: dwell time for `G4`, in seconds | `G4 P1.5` |
| `T` | tool number | `T2` |
| `H` | tool length offset index (used with `G43`) | `H1` |
| `N` | line number: meaningless to the machine | `N120` |

### 6.2 Modal vs non-modal: the most important idea in G-code

Most codes are **modal**: they switch a mode on, and it stays on until changed:

```gcode
G1 X10 F600     (G1 = linear feed move, F = 600 mm/min)
X20             (no G code: still G1, still F600)
Y5              (still G1, still F600)
G0 X0           (switch to rapid mode)
Y0              (still G0)
```

Modal codes are organised in **modal groups**. Only one code per group may appear on a line,
because they contradict each other (`G0 G1 X5`: rapid or feed?).

| Group | Codes | Default |
|---|---|---|
| Motion | G0 rapid, G1 linear, G2 arc CW, G3 arc CCW | G0 (like GRBL) |
| Plane | G17 XY, G18 ZX, G19 YZ | G17 |
| Units | G20 inch, G21 mm | G21 |
| Distance | G90 absolute, G91 incremental | G90 |
| Spindle | M3 CW, M4 CCW, M5 stop | M5 |
| Coolant | M7 mist, M8 flood, M9 off | M9 |
| Stop | M0/M1 pause, M2/M30 end | — |
| Non-modal | G4 dwell, G28 home, G92 / G92.1 offsets | (act once, on that line only) |

`F` and `S` are modal *values*: set once, remembered.

### 6.3 The subset you'll support

| Code | Meaning | Notes |
|---|---|---|
| `G0` | rapid move | as fast as each axis allows; no F needed |
| `G1` | linear feed move | needs a feed rate (F, now or earlier) |
| `G2` / `G3` | clockwise / counter-clockwise arc | I/J/K centre or R radius; helix if the 3rd axis changes |
| `G4 P…` | dwell | P in **seconds** (Marlin uses milliseconds!) |
| `G17/18/19` | arc plane XY / ZX / YZ | |
| `G20/21` | inches / mm | |
| `G28` | go home | our "home" = machine 0 (no switches) |
| `G90/91` | absolute / incremental | |
| `G92 X…` | "call the current position X…" | creates an offset |
| `G92.1` | clear G92 offsets | |
| `M0 M1` | pause until the operator continues | |
| `M2 M30` | program end | lines after it are ignored |
| `M3 M4 M5` | spindle CW / CCW / off | |
| `M6` | tool change | we pause and ask the operator |
| `M7 M8 M9` | coolant on / on / off | |
| accept, no effect | `G40 G43 G49 G54 G80 G91.1 G94` | CAM "safety lines"; see 6.6 |

Anything else must be an **error**, not silently ignored. A controller that skips a code it
doesn't understand will happily cut in the wrong place.

### 6.4 Coordinates: absolute, incremental, units, offsets

Three things change what `X10` means:

```text
G90 (absolute):     X10 means "go to X = 10"
G91 (incremental):  X10 means "move 10 in +X from where you are"
G20 (inch):         X10 means 10 inches = 254 mm
G92 offset:         X10 means machine X = 10 + offset
```

A worked trace. Start: position (0,0,0), offset 0, G90, G21.

| Line | Mode after | Offset X | Machine X after | Command emitted |
|---|---|---|---|---|
| `G0 X10` | G0 G90 | 0 | 10 | Rapid to X10 |
| `G92 X0` | G0 G90 | 10 | 10 | *(none)*: "here is now X0" → offset = 10 − 0 |
| `G1 X5 F100` | G1 G90 | 10 | 15 | Linear to X15 (5 + offset 10) |
| `G91 X-5` | G1 G91 | 10 | 10 | Linear to X10 (15 − 5) |
| `G20 X1` | G1 G91 G20 | 10 | 35.4 | Linear to X35.4 (10 + 25.4), feed 100 **inch**/min = 2540 mm/min |

That last line is a real trap: F is "units per minute" in whatever units are active *when the
move happens*. Store F exactly as written; convert when you use it.

### 6.5 Order of execution within one line

A single line can contain several things: `S8000 M3 G1 X10 F600 M8`. They execute in a fixed
order, not left-to-right. Simplified from the standard:

```text
 1. F (feed rate)           6. M7/M8/M9 (coolant)        11. G28 / G92 / G92.1
 2. S (spindle speed)       7. G4 (dwell)                12. motion (G0 G1 G2 G3)
 3. T (select tool)         8. G17/18/19 (plane)         13. M0/M1 pause, M2/M30 end
 4. M6 (tool change)        9. G20/21 (units)
 5. M3/M4/M5 (spindle)     10. G90/91 (distance mode)
```

So in `G91 G1 X10 F600`, G91 is applied (step 10) *before* the move (step 12): it's incremental.
And in `G1 X10 M5`, the spindle stops (step 5) *before* the move. (Real CAM output never does that
while cutting, but your interpreter must still be predictable.)

### 6.6 What CAM output really looks like

`samples/cam_style.gcode` mimics a typical post-processor:

```gcode
%
N10 G90 G94 G91.1 G40 G49 G17    (the "safety line": put every mode in a known state)
N15 G21
N20 G28 G91 Z0.                  (retract Z to home: incremental Z0 = "via here, then home")
N25 G90
N30 T1 M6                        (tool change)
N35 S9000 M3
N40 G54                          (work coordinate system 1)
N55 G43 Z15. H1                  (tool length compensation, then move to Z15)
...
```

That safety line is full of *cancel* codes: G40 (cutter compensation off), G49 (tool length
compensation off), G80 (cancel canned cycle), G94 (feed per minute: our only mode), G91.1
(IJK are incremental: our only mode). For our controller they change nothing, so we **accept and
ignore** them. `G43 H1` asks for tool length compensation; with no tool table every tool length
is 0, so it's harmless to accept. Note in your head that these are deliberate simplifications.

### 6.7 Dialects: the same letters, different meanings

| | LinuxCNC / GRBL (we follow this) | Marlin (3D printers) |
|---|---|---|
| `G4 P2` | wait 2 **seconds** | wait 2 **milliseconds** |
| `G28` | go to stored home position | run the homing *sequence* with switches |
| `M3 S…` | spindle | spindle/laser (if enabled) |
| Default after `G0`/`G1` | rapids can be faster than F | `G0` often treated like `G1` |

When you download G-code from the internet, check which machine it was made for.


---

## 7. Day 1: the parser (text → words)

### 7.1 The concept: lexing

A **lexer** (or tokenizer) turns a string of characters into a list of meaningful pieces. For
most languages that's the first of several steps; for G-code it's nearly the whole parse,
because the grammar is just *"a line is a list of words"*. We deliberately keep it *dumb*: the
parser doesn't know that `G1` means "linear move", or that `X` on a line without a motion code is
still a move. It only splits text. Meaning belongs to the interpreter (rule 1: one concept, one
owner).

```text
"N10 g1x10 Y-.5 (go) F600 ; done"
        │ parse_line
        ▼
Block { line_no: 1, words: [G 1.0, X 10.0, Y -0.5, F 600.0] }    (N dropped, comments gone)
```

### 7.2 The design (given in `starter/src/parser.rs`)

```rust
pub struct Word  { pub letter: char, pub value: f64 }
pub struct Block { pub line_no: usize, pub words: Vec<Word> }

pub enum ParseErrorKind { UnexpectedChar(char), MissingNumber(char), BadNumber(String), UnclosedComment }
pub struct ParseError { pub line_no: usize, pub kind: ParseErrorKind }

pub fn parse_line(line: &str, line_no: usize) -> Result<Option<Block>, ParseError>;
pub fn parse_program(text: &str) -> Result<Vec<Block>, ParseError>;
```

Why `Result<Option<Block>, _>`? Three outcomes: a block (`Ok(Some)`), an empty or comment-only
line (`Ok(None)`), or garbage (`Err`). The types say exactly that, so callers can't forget a case.

Why store the value as `f64` even for `G1`? Because `G92.1` and `G38.2` exist. The interpreter
will turn G/M values into exact integers (chapter 8).

### 7.3 How to scan: the index-walking pattern

The cleanest beginner-friendly approach: collect characters into a `Vec<char>` and walk an
index. Here is the pattern for one piece (skipping a run of digits). It's *not* the whole parser:

```rust
let chars: Vec<char> = line.chars().collect();
let mut i = 0;
// ...
let start = i;
while i < chars.len() && chars[i].is_ascii_digit() {
    i += 1;
}
let digits: String = chars[start..i].iter().collect();
```

Every branch of your main `match chars[i]` must **advance `i`** or **leave the loop**. If one
branch forgets, you have an infinite loop. That's the classic lexer bug.

> 🧠 **Think** (answer before coding; the tests have the answers):
> 1. `G1 X` — error? Which one?
> 2. `G1 X-` — same error as 1, or a different one?
> 3. `X.5`, `X5.`, `X+5`: valid?
> 4. `G1 X1.2.3` — what text is in your `BadNumber`?
> 5. `G0 X1 (comment` — what happens?
> 6. Where does `N10` go?
> 7. Why work on `char`s and not bytes, when G-code is ASCII? (Hint: comments.)

### 7.4 ✍️ Exercise

Implement `parse_line` and `parse_program` in `starter/src/parser.rs`. The doc comments there
give the algorithm step by step. Run:

```powershell
cargo test parser
```

<details markdown="1">
<summary>💡 Hint 1: the skeleton of the loop</summary>

```rust
while i < chars.len() {
    match chars[i] {
        ' ' | '\t' | '\r' | '%' => i += 1,
        ';' => break,
        '(' => { /* find ')' with .position(), jump past it, or return the error */ }
        c if c.is_ascii_alphabetic() => { /* letter + number */ }
        other => return Err(/* UnexpectedChar(other) */),
    }
}
```

A *match guard* (`c if c.is_ascii_alphabetic()`) lets a match arm test a condition.

</details>

<details markdown="1">
<summary>💡 Hint 2: reading the number</summary>

After the letter: optionally skip spaces, remember `start = i`, accept one `+` or `-`, then
accept digits and dots. The text `chars[start..i]` is your candidate. If it contains no digit and
no dot, it's `MissingNumber(letter)` (so `X` and `X-` are both missing numbers). Otherwise try
`text.parse::<f64>()`; if that fails, it's `BadNumber(text)`. Rust's float parser happily accepts
`.5`, `5.` and `+5`, and rejects `1.2.3` and `.`.

</details>

<details markdown="1">
<summary>💡 Hint 3: building errors without repeating yourself</summary>

```rust
let err = |kind| ParseError { line_no, kind };
// ...
return Err(err(ParseErrorKind::UnclosedComment));
```

</details>

> ⚠️ **Pitfalls**
> - Forgetting `to_ascii_uppercase()`: `g1` and `G1` must be identical.
> - Treating `-` as its own token. It belongs to the number.
> - Off-by-one line numbers. `enumerate()` starts at 0; files start at line 1.
> - Swallowing errors with `.ok()` or `unwrap_or(0.0)`. A typo must stop the program, not
>   become a zero (a zero could mean "move to X0" — straight into a clamp).

### 7.5 🔍 Compare with `The competition/host/src/parser.rs`

- How did each of us detect "missing number"? Which is easier to read?
- Did you build the number string char by char, or slice once? Any difference in behaviour?
- Did you handle `X 10` (space between the letter and the number)? Should you? (Arguments both ways.)
- Count the `unwrap()`s in your non-test code. Can each one *really* never fail?

### ✅ Checkpoint: Day 1

- [ ] `cargo test parser` is all green (14 tests)
- [ ] You can explain why the parser doesn't know what `G1` means
- [ ] Committed to git

---

## 8. Day 2: the interpreter (words → meaning)

### 8.1 The concept: a state machine

The interpreter holds the machine's **modal state** and its **position**, and processes one block
at a time. Each block may change state and may emit commands:

```text
              ┌─────────────────────────────────────────┐
   Block ───▶ │ Interpreter                             │ ───▶ Vec<Command>
              │   state:    motion G1, units mm, G90,   │      (mm, absolute machine coordinates)
              │             feed 600, spindle CW 8000   │
              │   position: [12.0, 4.5, -1.0]           │
              │   offset:   [0.0, 0.0, 0.0]   (G92)     │
              └─────────────────────────────────────────┘
```

The output is deliberately simple: **absolute machine coordinates in millimetres**. After this
stage nothing else in the program knows that inches, G91 or G92 exist. That single decision
removes a whole category of bugs from the planner.

### 8.2 The design (given)

```rust
pub enum MotionMode { Rapid, Linear, ArcCw, ArcCcw }
pub enum Units { Mm, Inch }
pub enum DistanceMode { Absolute, Incremental }
pub enum Plane { XY, ZX, YZ }
pub enum SpindleState { Off, Cw, Ccw }

pub struct ModalState {
    pub motion: MotionMode, pub units: Units, pub distance: DistanceMode, pub plane: Plane,
    pub feed: Option<f64>,            // as written; None until the first F
    pub spindle: SpindleState, pub spindle_rpm: f64, pub coolant: bool, pub tool: u32,
}

pub enum Command {
    Rapid  { to: Vec3 },
    Linear { to: Vec3, feed_mm_min: f64 },
    Arc    { to: Vec3, center: Vec3, clockwise: bool, plane: Plane, feed_mm_min: f64 },
    Dwell  { seconds: f64 },
    Spindle { state: SpindleState, rpm: f64 },
    Coolant { on: bool },
    Pause  { reason: String },
    ProgramEnd,
}
```

### 8.3 Step A: sort the words

Walking the words once and putting each into a labelled slot makes everything after it easy.
A good shape (private to your module; design it your way):

```rust
#[derive(Default)]
struct Codes {                       // one slot per modal group
    motion: Option<MotionMode>,
    units: Option<Units>,
    distance: Option<DistanceMode>,
    // ... plane, non_modal, spindle, coolant, stop, tool_change
}

#[derive(Default)]
struct Words {                       // one slot per value letter
    axes: [Option<f64>; 3],          // X Y Z
    offsets: [Option<f64>; 3],       // I J K
    f: Option<f64>,
    // ... r, s, p, t, h
}
```

**The float trap.** You need to tell `G92` from `G92.1`. Never `match` or `==` on floats after
arithmetic. Convert once into an exact integer and match on that:

```rust
fn code10(value: f64) -> Option<i32> {          // given in the starter
    let scaled = value * 10.0;
    let rounded = scaled.round();
    if (scaled - rounded).abs() < 1e-6 { Some(rounded as i32) } else { None }
}

match code10(word.value) {
    Some(0)   => put(&mut codes.motion, MotionMode::Rapid, "motion")?,
    Some(10)  => put(&mut codes.motion, MotionMode::Linear, "motion")?,
    Some(921) => put(&mut codes.non_modal, NonModal::ClearOffset, "non-modal")?,   // G92.1
    // ...
    _ => return Err(InterpErrorKind::UnsupportedG(word.value)),
}
```

`put` is a tiny generic helper you can write: if the slot is already `Some`, return
`ModalGroupConflict(group)`; otherwise fill it. Writing it generic (`fn put<T>(slot: &mut Option<T>, …)`)
means one function serves every group.

### 8.4 Step B and C: validate, then execute in order

Validate first, mutate second. Then follow the order of execution (chapter 6.5). A sketch of
the shape, not the full thing:

```rust
fn execute_inner(&mut self, block: &Block) -> Result<Vec<Command>, InterpErrorKind> {
    let (codes, w) = classify(block)?;
    let mut out = Vec::new();

    // validation: I/J/K/R without an arc? P without G4? negative F? ...

    if let Some(f) = w.f { self.state.feed = Some(f); }            // 1. F
    // 2..11 ...
    if let Some(m) = codes.motion { self.state.motion = m; }       // 12. motion
    if has_axes && !axes_used_by_g28_or_g92 {
        out.push(self.motion(&w)?);
    }
    // 13. M0/M1/M2/M30
    Ok(out)
}
```

**Targets.** For each axis that has a word (others keep their current position):

```text
value_mm = units.to_mm(value)
G90:  machine[a] = value_mm + offset[a]
G91:  machine[a] = position[a] + value_mm          (offsets don't matter for relative moves)
```

**G92 X5** ("pretend the current position is X5"): `offset[a] = position[a] − 5 mm`. No motion.
**G28** (no switches, so home = machine 0): with axis words, rapid to that intermediate point
first, then rapid **only those axes** to 0. `G28 G91 Z0` = "Z goes home, X/Y stay". Without axis
words, everything rapids to 0. (Make sure the tool is lifted first! That's why CAM emits the Z-only form.)

### 8.5 Arcs: finding the centre

**I/J/K format** (what CAM produces): I, J, K are offsets from the **start point** to the centre,
along X, Y, Z. In the XY plane, `center = (start.x + I, start.y + J)`. Validate: the distance from
centre to start and from centre to end must match (a small tolerance is fine: 0.005 mm + 0.1%).
If they don't, the program is wrong. Reject it.

**R format**: you get start S, end E, radius r and the direction. Picture the chord S→E:

```text
                    C (centre, CCW case)
                    ●
                    │ h
          S ●───────┼───────● E            chord length c = |E − S|
                    M                       M = midpoint
                                            h = sqrt(r² − (c/2)²)     (Pythagoras)
```

The centre lies on the perpendicular through M, at distance h, on one of two sides:

- Going **counter-clockwise** around a centre, the centre is on your **left**. Clockwise: on your **right**.
- **Negative R** means "the long way round" (more than 180°): the centre flips to the other side.

```rust
let left = (-dy / c, dx / c);              // chord direction rotated 90° CCW = "left"
let mut side = if clockwise { -1.0 } else { 1.0 };
if r < 0.0 { side = -side; }
center = midpoint + side * h * left;
```

Errors: start == end (R can't describe a full circle), and `|r| < c/2` (the radius can't reach).
Allow a tiny tolerance before calling `|r| < c/2` an error, because CAM rounds numbers.

> 🧠 **Think**
> 1. `G1 X10` on the very first line, no F anywhere. What should happen, and why is "use a
>    default feed" a dangerous answer?
> 2. `G0 G1 X5` — error, or "last one wins"? What does the test expect?
> 3. After `G20`, the line `G1 X1` with an `F10` set earlier *while in G21*. What feed in mm/min?
> 4. What should `M30` do to the lines after it?
> 5. `G17 G2 X10 Y0 I5 J0` starting at (0,0): where's the centre, and is the arc above or below the X axis?

<details markdown="1">
<summary>💡 Answers to 1, 3, 5</summary>

1. Error (`MissingFeedRate`). A "default" feed might be far too fast for the material or tool,
   and the programmer clearly forgot something. Fail loudly.
3. F is "current units per minute" at the time of the move: 10 inch/min = 254 mm/min. That's why
   we store F as written and convert when moving.
5. Centre (5, 0), radius 5. Clockwise from (0,0) to (10,0) around (5,0): starting at the left
   of the circle, CW goes *up* and over: the arc is above the X axis.

</details>

### 8.6 ✍️ Exercise

Implement `Units::to_mm`, `Interpreter::execute` and `interpret_program` in
`starter/src/interpreter.rs`. Suggested order, running `cargo test interpreter` after each:

1. `to_mm`, then sorting the words (unsupported codes/duplicates/conflicts tests go green).
2. G0/G1 with G90/G91/G20/G21 and F (the motion tests).
3. Spindle, coolant, dwell, tool change, M0/M2/M30.
4. G92, G92.1, G28.
5. Arcs: IJK first, then R.

<details markdown="1">
<summary>💡 Hint: attaching line numbers in one place</summary>

```rust
pub fn execute(&mut self, block: &Block) -> Result<Vec<Command>, InterpError> {
    self.execute_inner(block)
        .map_err(|kind| InterpError { line_no: block.line_no, kind })
}
```

Every error deep inside only needs to say *what* went wrong; `execute` adds *where*.

</details>

<details markdown="1">
<summary>💡 Hint: the "stop after M30" loop</summary>

```rust
for block in blocks {
    let cmds = interp.execute(block)?;
    let ended = cmds.contains(&Command::ProgramEnd);
    out.extend(cmds);
    if ended { break; }
}
```

</details>

> ⚠️ **Pitfalls**
> - Creating a new `Interpreter` per line. State must carry over: that's the whole point.
> - Converting F to mm/min when you *store* it instead of when you *use* it.
> - Updating `position` before computing an incremental target (you'd add twice).
> - Forgetting that `G92` doesn't move anything.
> - Arc sides: test CW *and* CCW, positive *and* negative R. Draw them on paper.

### 8.7 🔍 Compare with `The competition/host/src/interpreter.rs`

- Did you validate before mutating state? Does it matter, given that an error stops the whole program?
- How did you represent "which group did this code belong to"? Enum per group, or something else?
- My `classify` returns two structs. Did you do it in one pass or two? Which is clearer?
- What does your interpreter do with `G1 X1 I5 F100`? Is that the right call?

### ✅ Checkpoint: Day 2

- [ ] `cargo test interpreter` is all green (22 tests)
- [ ] You can explain modal vs non-modal and give an example of each
- [ ] You can derive the R-format centre on paper
- [ ] Committed to git


---

## 9. Day 3 (morning): arcs → straight lines

### 9.1 Why

Stepper motors can only do "N steps on this axis, M on that one". A straight line is easy (keep
the step ratio constant); a circle isn't. Every controller, GRBL included, turns arcs into many
short chords. The question is only *how many*.

### 9.2 The geometry

Work in the arc's plane, with the centre as origin. With `a0, a1` the plane's two axes:

```text
start vector  s = (start[a0] − c[a0], start[a1] − c[a1])      radius r = |s|
end vector    e = (end[a0] − c[a0],   end[a1] − c[a1])

angle_start = s.1.atan2(s.0)          // atan2(y, x): angle in (−π, π]
angle_end   = e.1.atan2(e.0)
sweep       = angle_end − angle_start // ⚠️ might be the wrong sign / the short way
```

**Fixing the sweep.** atan2 doesn't know about direction. Clockwise means a *negative* sweep,
counter-clockwise *positive*:

```text
CW:  if sweep >= −ε  then sweep −= 2π       (also turns "start == end" into a full circle)
CCW: if sweep <=  ε  then sweep += 2π
```

Example: CCW from (10,0) to (0,10) around the origin: angles 0 and π/2, sweep = +π/2 ✓.
CW between the same points: sweep = +π/2 is wrong for CW, so it becomes π/2 − 2π = −3π/2:
the long way round, 270°, through −Y. That's correct: clockwise from +X to +Y *is* 270°.

**How many segments.** A chord spanning angle θ on radius r deviates from the arc by the
*sagitta*:

```text
            chord
      ●───────────────●
       ╲      │ s     ╱       s = r − r·cos(θ/2) = r·(1 − cos(θ/2))
        ╲     │      ╱
         ╲    │     ╱         want s ≤ tolerance  ⇒  θ ≤ 2·acos(1 − tolerance / r)
          ╲   │θ/2 ╱
           ╲  │   ╱
              ● centre
```

With `max_angle = 2·acos(1 − tol/r)`: `n = ceil(|sweep| / max_angle)`, at least 1. (If
`tol ≥ r` the formula breaks; use a fixed angle like π/2 for tiny arcs.) For r = 10 mm and
tol = 0.002 mm that's ~0.04 rad, so a full circle becomes ~157 chords.

**Points.** For k = 1..=n, at fraction f = k/n: angle = angle_start + sweep·f, point =
centre + r·(cos, sin) in the plane, and the third axis moves linearly (`start + (end − start)·f`):
a helix if it changes. **The last point is exactly `end`**, copied, not computed. Otherwise
the tiny cos/sin error moves the machine slightly off the programmed end point, and the next
straight move starts from the wrong place.

**Planes.** `Plane::axes()` (given) returns (first, second, perpendicular): XY → (X, Y, Z),
ZX → (**Z, X**, Y), YZ → (Y, Z, X). The odd G18 order is so "counter-clockwise" follows the
right-hand rule around the perpendicular axis. With that, the same code works for every plane.

### 9.3 ✍️ Exercise

Implement `linearize_arc` in `starter/src/arc.rs`. Run `cargo test arc`.

<details markdown="1">
<summary>💡 Hint: building each point</summary>

Start from a copy of `start` so all three coordinates are initialised, then overwrite the two
plane axes and the perpendicular one:

```rust
let mut p = start;
p[a0] = center[a0] + radius * angle.cos();
p[a1] = center[a1] + radius * angle.sin();
p[lin] = start[lin] + (end[lin] - start[lin]) * frac;
```

</details>

> ⚠️ **Pitfall:** `atan2` takes `(y, x)`: in Rust that's `y.atan2(x)`. Swapping them mirrors
> every arc across the diagonal, and the tests catch it immediately.

### ✅ Checkpoint: arcs

- [ ] `cargo test arc` green (6 tests)
- [ ] You can explain why start == end means a full circle and not "do nothing"

---

## 10. Day 3 (afternoon): planner part 1, millimetres → steps

### 10.1 Steps per millimetre

A stepper motor has (usually) 200 full steps per revolution. The driver subdivides each step
(**microstepping**, typically ×16). The mechanics turn revolutions into millimetres:

```text
steps_per_mm = (full_steps_per_rev × microsteps) / mm_per_rev

GT2 belt, 20-tooth pulley:   mm_per_rev = 20 teeth × 2 mm = 40     → 200×16/40 = 80 steps/mm
T8 lead screw (8 mm lead):   mm_per_rev = 8                        → 200×16/8  = 400 steps/mm
M8 threaded rod (1.25 pitch): mm_per_rev = 1.25                    → 200×16/1.25 = 2560 steps/mm
```

Measure, don't trust: command a 100 mm move and measure with calipers. If it moves 98.5 mm,
`new = old × 100 / 98.5`.

### 10.2 Positions are integers: the drift bug

Remember warm-up exercise 4? Here it is in motor form. 1000 moves of 0.0123 mm at 80 steps/mm:

```text
each move: 0.0123 × 80 = 0.984 steps → rounds to 1 step
"round each move":   1000 × 1  = 1000 steps = 12.5 mm      ❌  0.2 mm too far, and growing
"round the target":  round(12.3 × 80) = 984 steps = 12.3 mm ✅  error never exceeds half a step
```

So the planner keeps `pos_steps: [i64; 3]` and for every move does:

```rust
let target: [i64; AXES] = std::array::from_fn(|a| (to[a] * cfg.steps_per_mm[a]).round() as i64);
let steps:  [i64; AXES] = std::array::from_fn(|a| target[a] - pos_steps[a]);
pos_steps = target;
```

The test `position_is_tracked_in_steps_without_drift` checks exactly this case.

### 10.3 Speed limits along a direction

Each axis has its own top speed and acceleration (Z is usually much slower: a fine lead screw).
For a move with unit direction `u` (length 1), travelling at path speed `v` makes axis `a` move
at `v·|u[a]|`. To keep every axis within its limit:

```text
v_max = min over moving axes of   axis_max_rate[a] / |u[a]|
a_max = min over moving axes of   axis_max_accel[a] / |u[a]|
nominal speed = min(F / 60, v_max)    (feed moves; F is mm/min, we use mm/s)
nominal speed = v_max                 (G0 rapids)
```

Example: X and Y may each do 50 mm/s. A 45° XY move has `u = (0.707, 0.707, 0)`, so
`v_max = 50 / 0.707 = 70.7 mm/s` along the path: each axis still only does 50. (That's why
diagonal rapids on GRBL machines look "fast".)

### 10.4 The planner's state (design it yourself)

The starter only fixes the inputs and outputs:

```rust
pub struct PlannedMove {
    pub steps: [i64; AXES], pub length_mm: f64, pub unit: Vec3, pub accel: f64,
    pub nominal_speed: f64, pub entry_speed: f64, pub exit_speed: f64,
}
pub enum Action { Move(PlannedMove), Dwell { seconds: f64 }, Spindle { pwm: u8, reverse: bool },
                  Coolant { on: bool }, Pause { reason: String } }
pub fn plan(commands: &[Command], cfg: &MachineConfig) -> Vec<Action>;
```

While walking the commands you need: the position in steps, the last position in mm (an arc
needs its exact start), the current **run** of moves (moves since the last barrier) with each
one's maximum entry speed, and the output list. A private struct with a few methods (`line()`,
`barrier()`, `flush_run()`) keeps `plan` short.

**Barriers.** Spindle on/off, coolant, dwell and pause must happen with the machine *stopped*:
you don't want the spindle stopping mid-cut. So when you meet one: plan the current run so it
ends at speed 0, emit its moves, then emit the barrier action.

### 10.5 ✍️ Exercise (exact-stop version first)

Implement `plan` with **every junction speed = 0** (each move starts and ends at rest), and
`plan_speeds` with the two passes from chapter 14 (or, for today, just `entry = exit = 0`).
This passes most planner tests and is enough to get the whole pipeline running tomorrow. The
cornering tests (`straight_continuation_keeps_speed`, `right_angle_corner…`) can wait for Day 7.

```powershell
cargo test planner
```

> 🧠 **Think:** a 10 mm move at F600 followed by an `M3`, then another move. Why must the first
> move end at speed 0 even with cornering enabled? What would happen otherwise?

### ✅ Checkpoint: Day 3

- [ ] `cargo test arc` green
- [ ] Planner: steps, nominal speeds, barriers and the drift test green
- [ ] Committed

---

## 11. Day 4: acceleration, segments, protocol, simulator

Today ends with your first picture: the toolpath of a G-code file, drawn by *your* pipeline.

### 11.1 Why acceleration is not optional

A stepper motor's torque drops as speed rises, and the machine's mass resists changes in speed.
Ask a motor to jump from 0 to 50 mm/s instantly and it can't produce the torque: the rotor falls
behind the magnetic field, **stalls**, buzzes, and silently **loses steps**. The controller
still *thinks* it's at the target, so every move after that is offset. Ramping speed up and down
keeps the required torque within what the motor has.

### 11.2 The trapezoid

Every move gets a velocity profile: accelerate, cruise, decelerate.

```text
 speed
   ▲
vc │        ┌────────────────────┐            vc = cruise speed (nominal)
   │       ╱                      ╲
v0 │──────╱                        ╲
   │                                ╲─────── v1        v0 = entry, v1 = exit
   └──────┬───────┬────────────────┬──────┬──▶ time
          0      t_a            t_a+t_c   total
          │accel │     cruise     │decel │
```

Everything follows from two constant-acceleration equations: **v = v0 + a·t** and
**v² = v0² + 2·a·d**. So:

```text
d_accel = (vc² − v0²) / (2a)          t_accel = (vc − v0) / a
d_decel = (vc² − v1²) / (2a)          t_decel = (vc − v1) / a
d_cruise = L − d_accel − d_decel      t_cruise = d_cruise / vc
```

**Too short to reach full speed?** If `d_accel + d_decel > L`, there's no cruise: the profile is
a **triangle**. The peak speed vp is where the two ramps meet:

```text
(vp² − v0²)/(2a) + (vp² − v1²)/(2a) = L    ⇒    vp = sqrt( (2aL + v0² + v1²) / 2 )
```

Worked example (one of the tests): L = 10 mm, v0 = v1 = 0, vc = 10 mm/s, a = 100 mm/s².
d_accel = 100/200 = 0.5 mm, t_accel = 0.1 s, same for decel; cruise = 9 mm at 10 mm/s = 0.9 s.
Total: **1.1 s**. Change L to 1 mm and vc to 100: triangle, vp = sqrt(100·1) = 10 mm/s, total 0.2 s.

**Distance at time t** (you need it to slice the profile):

```text
t ≤ 0                 : 0
t < t_a               : v0·t + ½·a·t²
t < t_a + t_c         : d_accel + vc·(t − t_a)
t < total             : τ = t − t_a − t_c;   d_accel + d_cruise + vc·τ − ½·a·τ²
otherwise             : L
```

### 11.3 Segments: time slices the MCU can execute

We could send the exact time of every step: thousands of numbers per second. Instead, chop
time into slices of ~10 ms. Inside a slice, the step rate is **constant**, so a slice is fully
described by "how many steps on each axis" and "how long": `Segment { steps: [i32; 3], duration_us: u32 }`.
A staircase of constant-rate slices approximates the ramp. That's precisely what GRBL does
internally (its "segment buffer").

```text
n = ceil(total_time / slice)         equal slices of total_time / n
for k in 1..=n:
    t      = total_time · k / n
    frac   = distance_at(t) / L      (exactly 1.0 for k == n)
    cum[a] = round(frac · steps[a])  → slice steps = cum[a] − previous cum[a]
    cum_us = round(t · 1e6)          → slice duration = cum_us − previous cum_us
```

Same trick as positions: **round the cumulative value, then subtract**. The sum of all slices is
then *exactly* the move's steps and *exactly* its duration, with no drift. The test
`segments_add_up_exactly` checks it with awkward numbers (800, −333, 7 steps).

> 🧠 **Think:** the first slice of a move starting from rest at a = 500 mm/s², 80 steps/mm:
> how many steps in the first 10 ms? (d = ½·500·0.01² = 0.025 mm = 2 steps.) Is that a problem?
> What does it mean for a very slow move (F10)?

### 11.4 The wire protocol

The host and the MCU need a contract. Ours is plain text, one command per line:

```text
L dx dy dz us   queue a segment: signed steps per axis, evenly spread over `us` microseconds
E 0|1           queue: drivers off/on
P pwm dir       queue: spindle PWM 0..255, direction 0=CW 1=CCW
C 0|1           queue: coolant off/on
F               flush: reply "ok" only when everything queued has finished
```

The MCU answers each line with `ok` (accepted into its queue) or `err <reason>`. The host sends
the next line only after the `ok`. This is **flow control**: the MCU's queue can never overflow,
because when it's full it simply doesn't answer yet.

Why text instead of compact binary? You can *type* it in a serial monitor, and *read* it in logs.
For a first controller, debuggability beats bandwidth. (At 115200 baud a line like
`L 40 0 0 10000` takes about 1.3 ms; each covers 10 ms of motion. Plenty of headroom.)

`actions_to_ops` wraps everything: `E 1` first; each move → its segments; a pause → `F` (wait until
the machine has stopped) then the host-only `Pause`; and **always** finish with spindle off,
coolant off and `F`, even if the G-code forgot `M5`.

### 11.5 Backends: the simulator, and your first picture

`SimBackend` pretends to be the MCU: it adds up steps, adds up time, tracks the fastest step
rate, refuses motion while drivers are disabled, and records the path. Its SVG drawing is
given; you write `execute`. `PrintBackend<W: Write>` writes protocol lines to any writer.

### 11.6 ✍️ Exercise

In order, testing as you go:

1. `segments.rs`: `Profile::new`, `total_time`, `distance_at`, then `segment_move`, `dwell_segments`
2. `protocol.rs`: `Op::to_line`, `actions_to_ops`
3. `backend.rs`: `run_all`, `PrintBackend::execute`, `SimBackend::execute`

Then the moment of truth:

```powershell
cargo run -- samples\square.gcode --svg square.svg
cargo run -- samples\square.gcode --print | Select-Object -First 15
```

Open `square.svg` in a browser. Blue = tool down (Z ≤ 0), dashed red = travel. Then try
`samples\arcs.gcode`.

<details markdown="1">
<summary>💡 Hint: the triangle case and floating-point noise</summary>

After computing the triangle's peak, recompute `d_accel` from it and set `d_decel = L − d_accel`.
Clamp tiny negatives to zero with `.max(0.0)`: with floats, `L − d_accel − d_decel` can come out as
`-1e-16`, and a negative cruise time breaks `distance_at`.

</details>

<details markdown="1">
<summary>💡 Hint: turning Vec&lt;Segment&gt; into ops</summary>

```rust
ops.extend(segment_move(m, slice_s).into_iter().map(Op::Segment));
```

`Op::Segment` is a function `fn(Segment) -> Op`, so it can be passed to `map` directly.

</details>

### 11.7 🔍 Compare with the competition's `segments.rs`, `protocol.rs`, `backend.rs`

- How do you guarantee the step totals are exact? Same trick, or different?
- What happens in your `segment_move` for a move whose total time is shorter than one slice?
- Did your simulator catch anything? (Try making `actions_to_ops` forget `E 1`: the simulator
  should refuse to move. That's a safety net you designed in.)

### ✅ Checkpoint: Day 4

- [ ] `cargo test -- segments protocol backend` green (13 tests; several filters after `--` are allowed)
- [ ] `square.svg` shows a 40 mm square, starting from the origin
- [ ] The simulator summary's time looks plausible (`samples\square.gcode` with the default config: about 12 s)
- [ ] Committed. This is a big one 🎉


---

## 12. Day 5: step generation and the firmware

### 12.1 Stepper drivers in one page

A stepper driver (A4988, DRV8825, TMC2208…) hides the motor's coils behind three logic pins:

| Pin | Meaning |
|---|---|
| **STEP** | each LOW→HIGH edge = move one (micro)step |
| **DIR** | which way the next steps go. Must be stable *before* the STEP edge (≥ ~200 ns) |
| **EN** (enable) | usually **active LOW**: LOW = motor powered and holding, HIGH = free |

Timing requirements from the datasheets: the STEP pulse must stay HIGH for a minimum time
(A4988: 1 µs; DRV8825: 1.9 µs), and the motor/driver has a maximum step rate. Our firmware uses
a 4 µs pulse to be safe on any common driver.

So "move X by 10 mm at 80 steps/mm" means: set DIR, then produce 800 pulses on STEP, spaced
according to the speed profile. That spacing is the entire job of the MCU.

### 12.2 Bresenham / DDA: which axes step when

One segment says e.g. "X: 10 steps, Y: 5 steps, over 1000 µs". We need the pulses interleaved
so the tool moves along the straight line, not X-first-then-Y. The classic answer is the
**DDA** (digital differential analyser), Bresenham's line algorithm in disguise. It uses only
integer additions, which is why it's fast enough for an 8-bit microcontroller.

- `total` = the largest |steps| (the dominant axis). There will be `total` **ticks**.
- Each axis has an accumulator, starting at `total / 2` (this centres the minor-axis steps).
- Every tick: `acc[a] += |steps[a]|`; if `acc[a] >= total`, subtract `total` and **step axis a**.

Worked through for X = 10, Y = 5 (total = 10, both accumulators start at 5):

| tick | acc X (+10) | X steps? | acc Y (+5) | Y steps? |
|---|---|---|---|---|
| 0 | 5+10 = 15 → 5 | ✔ | 5+5 = 10 → 0 | ✔ |
| 1 | 15 → 5 | ✔ | 0+5 = 5 | |
| 2 | 15 → 5 | ✔ | 10 → 0 | ✔ |
| 3 | 15 → 5 | ✔ | 5 | |
| … | every tick | ✔ | every other tick | |

The dominant axis steps every tick; the others are spread perfectly evenly, and the totals are
exact (the test `exact_step_counts` checks awkward ones like 37/−12/5).

### 12.3 The same trick, for time

Tick k should happen at `k · duration / total` µs. Multiplying and dividing 32-bit numbers every
tick is slow on an AVR, and `duration / total` usually isn't whole (10 000 / 7 = 1428.57…).
So reuse the accumulator idea on time:

```text
interval  = duration / total      (integer division)    10000 / 7 = 1428
remainder = duration % total                            10000 % 7 = 4
every tick:  t += interval
             rem_acc += remainder
             if rem_acc >= total { rem_acc -= total; t += 1 }
```

Tick times come out as 1428, 2857, 4285, 5714, 7142, 8571, **10000**: exactly
`floor(k · 10000 / 7)`, and the last tick lands *exactly* on the duration. Segments therefore
join seamlessly.

### 12.4 ✍️ Exercise: write it on the PC first

`starter/src/dda.rs` is the PC twin of the firmware's inner loop. Implement `run_segment` and run
`cargo test dda`. Once it's green, translating it into C++ is mechanical: same variables, same
order. Debugging timing on a microcontroller means oscilloscopes and guesswork; here it means
`assert_eq!`.

### 12.5 How microcontroller programs are shaped

An Arduino program is two functions: `setup()` runs once, then `loop()` runs forever, as fast as
it can. There's no operating system and no threads. The golden rules:

1. **`loop()` must never block.** No `delay(10)` while a move is running: during that delay no
   steps happen and no serial bytes are read. Instead, check the time and return:

   ```cpp
   unsigned long now = micros();
   if ((long)(now - next_tick) >= 0) {   // is it time yet?
       step_tick();                       // yes: pulse, schedule the next tick
   }
   // no: return immediately; loop() will call us again in a few microseconds
   ```

2. **`micros()` wraps around** after ~71 minutes (2³² µs). `now >= next_tick` breaks at the wrap;
   `(long)(now - next_tick) >= 0` doesn't, because unsigned subtraction wraps too and the cast
   turns "slightly past" into a small positive number. Use this pattern everywhere.

3. **RAM is tiny.** An Uno has 2048 bytes for *everything*. A 24-item queue of ~20-byte items is
   fine; `String` objects and big buffers aren't. `F("text")` keeps string constants in flash.

4. **Polling vs interrupts.** Our firmware *polls* `micros()` in `loop()`. Simple, and good to
   roughly 10–20 kHz step rates on an Uno. GRBL instead uses a **hardware timer interrupt** that
   fires exactly when the next step is due, plus direct port writes instead of `digitalWrite`
   (which costs ~4 µs on an AVR). That's the upgrade path if you need speed (chapter 16).

### 12.6 The firmware's structure

```text
            serial bytes
                │
        read_serial()  ── '!' → abort now      '?' → print status now
                │
          a complete line
                │
        handle_line()  ── parse "L 12 -3 0 10000" with strtol → push onto the queue → "ok"
                │
          ┌─────▼──────────── ring buffer (24 items) ─────────────┐
          │  L   L   P   L   L   C   L   ...                      │
          └─────┬─────────────────────────────────────────────────┘
                │ oldest first
        run_executor() ── E/P/C: do it instantly
                       ── L: set DIR pins, init accumulators + timing, then
                             one tick per due time: pulse STEP pins (DDA)
```

**The ring buffer.** A fixed array plus `head` (oldest item) and `count`. Push writes at
`(head + count) % SIZE`; pop advances `head`. No allocation, no shifting.

**Why spindle and coolant go through the queue.** If `P 0 0` (spindle off) were executed the
moment it arrived, the spindle would stop while the previous cut is still in the queue. Queued
items happen *in order with the motion*. That's also why the host makes them barriers (the moves
before them end at speed 0).

**Seamless joins.** When a segment ends and the next one is already queued, start it at the
exact time the previous one ended (`timeline`), not at "now". Otherwise the microseconds spent
parsing serial input add a tiny gap between every pair of segments. If the queue ran empty
(an underrun), restart the timeline from "now", or the machine would try to "catch up" with a
burst of steps.

**Flush (`F`).** Don't reply immediately. Set a `flushing` flag; in `loop()`, when nothing is
running and the queue is empty, print `ok` and clear the flag. The host uses this to know when the
machine has *really* finished (before a pause, and at the end of the program).

**Real-time characters.** `!` and `?` are handled the moment they're *read*, even halfway
through a line and even when the queue is full: an abort must never wait in line.

### 12.7 ✍️ Exercise: the firmware

1. Fill in `starter/firmware/cnc_mcu/cnc_mcu.ino` (the TODOs guide you). Translate `dda.rs`.
2. Test it **on the PC**: run `starter\firmware\pc_test\build_and_run.bat`. It compiles your
   `.ino` against a fake `Arduino.h` that simulates `micros()`, records every pin change and fakes
   the serial port. It checks: step counts, tick timing, seamless joins, back-pressure (25 lines
   accepted, the 26th must wait), abort, and `err` replies.
3. When that passes: open it in the Arduino IDE, select board and port, **Upload**.
4. Open the Serial Monitor: **115200 baud**, line ending **"Newline"**. You should see `ready`.
   With one motor and driver wired to the X slot, type:

```text
E 1                    → ok      (motor should now hold position: try turning the shaft)
L 800 0 0 1000000      → ok      (800 steps in 1 s: 10 mm at 80 steps/mm, or 1/4 rev at 16x)
L -800 0 0 1000000     → ok      (and back)
F                      → ok      (after the moves finish)
?                      → pos 0 0 0 q 0
E 0                    → ok      (motor goes limp)
```

If the motor turns: congratulations, you've just driven hardware with your own protocol.

<details markdown="1">
<summary>💡 Hint: parsing numbers in C/C++</summary>

```cpp
bool parse_long(char *&p, long &out) {     // char *&p: the pointer itself is updated
  char *end;
  out = strtol(p, &end, 10);               // skips leading spaces, reads an optional sign + digits
  if (end == p) return false;              // nothing was read: not a number
  p = end;                                 // continue after the number next time
  return true;
}
```

</details>

<details markdown="1">
<summary>💡 Hint: the executor's two states</summary>

```cpp
void run_executor() {
  if (!busy) {
    if (q_count == 0) return;
    start_next_item();          // E/P/C happen right here; L sets busy = true
    if (!busy) return;
  }
  unsigned long now = micros();
  if (ticks_done < total_ticks) {
    if ((long)(now - next_tick) >= 0) { step_tick(); ticks_done++; /* schedule next */ }
  } else if ((long)(now - seg_end) >= 0) {
    busy = false;               // and remember where the timeline is
  }
}
```

</details>

> ⚠️ **Pitfalls**
> - Copy the queue item out *before* popping it, or the slot may be overwritten.
> - `abs()` on a `long` on AVR: use `labs()`.
> - A dwell segment (`L 0 0 0 500000`) has zero ticks: don't divide by `total_ticks`. Just wait.
> - Forgetting the DIR setup delay: the first step of a reversal goes the wrong way. Intermittently.
> - The Serial Monitor's line ending must be "Newline", or nothing ever gets processed.

### 12.8 🔍 Compare with `The competition/firmware/cnc_mcu/cnc_mcu.ino`

- Where does your firmware spend time when nothing is due? Is anything blocking?
- How do you handle a full queue: refuse the line, or just not read it yet? What does the host see in each case?
- What happens in yours if a line is longer than the buffer?

### ✅ Checkpoint: Day 5

- [ ] `cargo test dda` green (4 tests)
- [ ] `firmware\pc_test\build_and_run.bat` prints `all firmware checks passed`
- [ ] A real motor moved because you typed `L 800 0 0 1000000`
- [ ] Committed

---

## 13. Day 6: the serial link, the config file, first real G-code

### 13.1 Serial ports from Rust

The `serialport` crate (already in `Cargo.toml`) gives you a port that implements `Read` and
`Write`:

```rust
use std::time::Duration;

let mut port = serialport::new("COM3", 115_200)
    .timeout(Duration::from_millis(20))   // reads give up after 20 ms with ErrorKind::TimedOut
    .open()?;
port.write_all(b"E 1\n")?;

let mut buf = [0u8; 256];
match port.read(&mut buf) {
    Ok(n) => { /* got n bytes: may be half a line, or three lines! */ }
    Err(e) if e.kind() == std::io::ErrorKind::TimedOut => { /* nothing yet: normal */ }
    Err(e) => return Err(e.into()),
}
```

Find the port name with `cargo run -- --list-ports` (or Device Manager → Ports). On Linux it's
`/dev/ttyACM0` or `/dev/ttyUSB0`.

Things that bite everyone:

- **The Arduino reboots when you open the port.** Classic Uno/Nano boards wire the USB chip's DTR
  line to reset, so opening the port restarts your firmware. Its bootloader takes 1–2 s, then
  your firmware prints `ready`. Wait for that banner (with a timeout) before sending anything.
  Boards with native USB (ESP32-S3, Pico…) often don't reboot: if you never see `ready`, carry on.
- **Bytes arrive in arbitrary chunks.** One `read` can return `"o"`, the next `"k\nok\n"`. Keep a
  buffer, append whatever arrives, and split off complete lines at `\n`.
- **Only one program can own a port.** Close the Arduino Serial Monitor before running your host.
- **A `ready` in the middle of a job means the MCU rebooted.** Usually electrical: motor noise on
  USB, a brown-out when motors start, a ground loop. Stop the job and report it loudly.

### 13.2 The send / wait-for-ok loop

```text
send_line("L 12 -3 0 10000"):
    write the line + "\n", flush
    loop until a deadline:
        read a line
        "ok"       → done
        "err ..."  → error: the MCU rejected it. Stop everything.
        "ready"    → error: the MCU restarted.
        "aborted"  → error
        other      → print it (debug output, status) and keep waiting
```

Deadlines: use `std::time::Instant`: `let deadline = Instant::now() + Duration::from_secs(30);`
and `if Instant::now() >= deadline { return Err(Timeout) }`. A flush can legitimately take a while
(the whole queue must finish), which is why dwells are split into ≤ 0.5 s pieces: the longest
possible wait stays bounded (24 items × 0.5 s).

**If anything fails on the host side, send `!`.** The MCU may still have 24 segments queued. The
competition's `main.rs` calls `mcu.abort()` on any streaming error.

### 13.3 The config file

`machine.cfg` is `key = value` lines with `#` comments; triples are comma-separated:

```text
steps_per_mm    = 80, 80, 400
max_rate_mm_min = 3000, 3000, 600   # Z is a slow lead screw
segment_ms      = 10
```

Rules worth copying: start from defaults, override what's present, and make **unknown keys an
error**. A typo like `step_per_mm` silently ignored means the machine runs with the default value
and the part comes out 4× too big. Validate after parsing: no zero or negative steps/mm, rates or
accelerations (they'd divide by zero later).

### 13.4 ✍️ Exercise

1. `backend.rs`: `SerialBackend::open`, `read_line`, `send_line`, `abort`, `execute`.
2. `config.rs`: `parse`, `validate` (`cargo test config`). Optional if you're behind: edit `Default`.
3. Measure your machine and fill in `machine.cfg` (chapter 10.1 for steps/mm; start with
   *conservative* speeds and accelerations, e.g. half of the defaults).
4. First G-code-driven motion. **Use a pen, or cut air.** Follow chapter 15's bring-up order.

```powershell
cargo run -- samples\square.gcode --config machine.cfg --svg check.svg     # simulate first, always
cargo run --release -- samples\square.gcode --config machine.cfg --port COM3
```

The host always simulates before touching the port. If the simulation fails, the machine
never moves.

### ✅ Checkpoint: Day 6

- [ ] The square sample runs on the real machine and ends exactly where it started
- [ ] Measure a 100 mm move with calipers; steps/mm corrected if needed
- [ ] Unplugging USB mid-job gives a clear error, not a hang
- [ ] Committed


---

## 14. Day 7: look-ahead and cornering

With exact stop, the machine halts at every junction between moves. It's correct, but an arc made
of 150 chords becomes 150 stop-start jerks: slow, noisy, and it leaves marks on the part. Real
controllers keep moving through gentle corners. Two questions: **how fast may we take a corner?**
and **how do we make sure we can still brake in time for what comes later?**

### 14.1 How fast through a corner: junction deviation

GRBL's model: pretend the tool rounds the corner on a small circle that touches both lines,
and allow it to deviate at most `δ` (the `junction_deviation_mm` setting, e.g. 0.02 mm) from the
sharp corner. Moving on a circle of radius R at speed v needs centripetal acceleration v²/R; we
allow at most `a` (the machine's acceleration). So **v² = a·R**. The geometry gives R:

```text
                 incoming line
   ─────────────────────●  corner
                       ╱│ δ  (closest point of the circle to the corner)
                      ╱ ○ ← circle of radius R, touching both lines
                     ╱
        outgoing    ╱       θ = angle between the reversed incoming direction and the outgoing direction
        line       ╱        distance corner→centre = R / sin(θ/2)
                            δ = R / sin(θ/2) − R    ⇒    R = δ · sin(θ/2) / (1 − sin(θ/2))
```

Computing θ needs no trigonometry. With unit vectors `u1` (incoming) and `u2` (outgoing):

```text
cos θ   = −(u1 · u2)                      (dot product)
sin(θ/2) = sqrt((1 − cos θ) / 2)          (half-angle identity)
v_junction = sqrt( a · δ · sin(θ/2) / (1 − sin(θ/2)) )
```

Sanity checks: straight on, `u1 = u2`, cos θ = −1, sin(θ/2) = 1 → infinite (no limit; cap it at
the moves' own speeds). Full reversal, `u2 = −u1`, cos θ = 1 → 0: must stop. A 90° corner with
a = 500 mm/s² and δ = 0.02 mm: sin 45° = 0.707 → v = sqrt(500·0.02·0.707/0.293) ≈ 4.9 mm/s.
(The test `right_angle_corner_slows_down_but_not_to_zero` checks exactly this.)

### 14.2 Making every speed reachable: two passes

Each move `i` has length `L_i`, acceleration `a_i`, and a maximum entry speed (its junction
limit). From any speed `v`, within one move you can reach at most `sqrt(v² + 2·a·L)` (speeding
up) and must be able to get down from it the same way (braking). The program must end at 0.

Keep an array `v[0..=n]`: `v[i]` is the speed at the start of move `i`, `v[n]` the final speed.

```text
v[0] = 0,   v[n] = 0,   v[1..n] = junction limits

backward pass  (i = n−1 down to 0):  v[i]   = min(v[i],   sqrt(v[i+1]² + 2·a_i·L_i))
    "from the start of move i, I must be able to brake to v[i+1] by its end"

forward pass   (i = 0 up to n−1):    v[i+1] = min(v[i+1], sqrt(v[i]²   + 2·a_i·L_i))
    "I can't arrive at the end of move i faster than I could accelerate to"
```

Worked example: three collinear 1 mm moves, a = 100 mm/s², nominal 20 mm/s (so junction limits
are 20). Note `2·a·L = 200`, `sqrt(200) ≈ 14.1`.

| | v[0] | v[1] | v[2] | v[3] |
|---|---|---|---|---|
| start | 0 | 20 | 20 | 0 |
| after backward | 0 | min(20, √(14.1²+200)) = **20** | min(20, √200) = **14.1** | 0 |
| after forward | 0 | min(20, √200) = **14.1** | min(14.1, √(14.1²+200)) = **14.1** | 0 |

With only the backward pass, move 0 would have to go from 0 to 20 mm/s in 1 mm, which needs
2·a·L = 400 but only 200 is available. Impossible: the motor would stall. Both passes are needed.

The test `speeds_are_always_reachable` checks the invariant on a zig-zag of 50 short moves:
for every move, `exit² ≤ entry² + 2aL` **and** `entry² ≤ exit² + 2aL`.

### 14.3 ✍️ Exercise

1. Implement `junction_speed` and the real `plan_speeds`. In `plan`, use `junction_speed(...)`
   capped by both moves' nominal speeds as each move's entry limit.
2. `cargo test` — everything, all 85.
3. Compare the simulated time of `samples\arcs.gcode` with `junction_deviation_mm = 0` and `0.02`.
   Explain the difference. (For reference, the competition takes ~53 s with exact stop and ~27 s with cornering.)
4. Run `samples\cam_style.gcode` (CAM-like output with tool change pause) in the simulator, then on
   the machine (pen/air).

<details markdown="1">
<summary>💡 Hint: n == 0, and the slicing in plan_speeds</summary>

Return early when there are no moves, or `v[1..n]` panics with `1 > 0`. To fill `v[1..n]` from
`junction_limit[1..n]`: `v[1..n].copy_from_slice(&junction_limit[1..n]);`

</details>

### 14.4 🔍 Compare with `The competition/host/src/planner.rs`

- My planner plans the **whole file** at once. Real controllers can't (they stream with a
  look-ahead *window* of ~16–32 moves). What would change in yours to support a window? What
  must the last move in the window assume about the future? (Answer: that it ends at 0, because
  you don't know what comes next. That's always safe.)
- What happens to the junction speed between the last chord of an arc and the next line?

### ✅ Checkpoint: Day 7

- [ ] All 85 tests green, `cargo clippy` clean
- [ ] Remove `#![allow(unused_variables, dead_code, …)]` from `lib.rs`; fix what it reveals
- [ ] Arcs run smoothly on the machine (no stop-start stutter)
- [ ] Demo ready (see 14.5)

### 14.5 A demo script (10 minutes)

1. Show the architecture diagram (chapter 3) and explain brain vs muscle in two sentences.
2. `cargo test`: 85 green. "Everything above the serial port is tested without hardware."
3. `cargo run -- samples\arcs.gcode --svg arcs.svg`: show the preview.
4. Type a few protocol lines in the Serial Monitor: show the motor obey `L` lines directly.
5. Run the square on the machine with a pen. Measure it.
6. Talk about one bug you hit and how a test now prevents it.

---

## 15. Hardware and safety: read before powering motors

### 15.1 Wiring (Arduino Uno + CNC Shield V3, the usual layout)

| Function | X | Y | Z |
|---|---|---|---|
| STEP | D2 | D3 | D4 |
| DIR | D5 | D6 | D7 |
| Enable (all drivers) | D8 (LOW = on) | | |

Spindle PWM is commonly D11, spindle direction D13, coolant A3, but shield revisions differ. Use
the pin constants at the top of the firmware and **check them against your own board**.

- Motor power (12–24 V) goes to the shield's screw terminal, **not** through the Arduino.
- Both supplies must share **ground** (the shield does this for you).
- Microstepping is set with jumpers under each driver (all three on = 1/16 for A4988, 1/32 for DRV8825).
  Your `steps_per_mm` must match!

### 15.2 Setting the motor current (do this, every driver)

Drivers limit the coil current with a small potentiometer. Too low: weak, skips steps. Too high:
hot motors, dead drivers. You set it by measuring a reference voltage **VREF** (between the pot's
wiper and GND, driver powered) and turning the pot:

```text
A4988:    I_max = VREF / (8 × R_cs)       R_cs = sense resistor on YOUR board (0.05, 0.068 or 0.1 Ω: read it)
DRV8825:  I_max = VREF / (5 × R_sense)    (with the common 0.1 Ω: I_max = 2 × VREF)
TMC2208:  see the board's documentation (several variants exist)
```

Start around **70% of the motor's rated current**, check that the motor and driver are only warm
after a few minutes of running, and add heatsinks to the drivers.

### 15.3 The rules

> 🛑 **Never connect or disconnect a motor while its driver is powered.** The voltage spike can
> destroy the driver instantly.

> 🛑 **Software is not an emergency stop.** Install a physical, latching E-stop button that cuts
> power to the motors and spindle. `!` is a convenience, not a safety device.

> 🛑 **Limit switches: wire them normally-closed (NC)** so a broken wire reads as "triggered" and
> stops the machine, instead of silently doing nothing.

> 🛑 **Spindles and lasers.** Eye protection, no loose clothing or long hair near the spindle, and
> lasers need proper laser goggles *for that wavelength*. Never leave a running machine.

### 15.4 Bring-up order (each step must work before the next)

1. Firmware PC test passes (no hardware at all).
2. Arduino alone, no drivers: upload, type the protocol in the Serial Monitor, watch `?`.
3. One driver, one motor, **not attached to the machine**: `E 1`, then `L 800 0 0 1000000`.
4. All axes, motors attached, **at low speeds**: `L` lines by hand. Check every axis goes the
   right way (`+X` = tool moves right, `+Y` = away from you, `+Z` = **up**). Fix with `DIR_INVERT`.
5. Host + square sample with a **pen** taped to the Z axis (a plotter is a CNC that can't hurt anyone).
6. Air cutting: spindle on, tool above the material, full program.
7. Real material, conservative feeds, hand on the E-stop.

### 15.5 Troubleshooting

| Symptom | Likely cause | Fix |
|---|---|---|
| Motor buzzes/vibrates but doesn't turn | coil pairs wired wrong, or speed too high | check pairs with a multimeter (≈ few Ω across a pair), lower speed |
| Moves, but loses position over time | acceleration or speed too high, current too low | lower `max_accel_mm_s2` / `max_rate_mm_min`, raise current a bit |
| Moves the wrong distance | wrong `steps_per_mm` or microstep jumpers | recompute; measure 100 mm |
| Axis goes the wrong way | motor/DIR polarity | `DIR_INVERT` in firmware (or flip one coil pair, power OFF) |
| Nothing moves, `ok`s come back | drivers disabled (EN high), no motor power | `E 1`; check 12–24 V supply |
| `ready` appears mid-job | MCU reset: electrical noise or brown-out | separate USB from motor wiring, ferrites, shielded cables, good ground |
| Host times out waiting for `ok` | wrong port/baud, Serial Monitor still open, firmware stuck | close other programs, check 115200, test with the Serial Monitor |
| Arcs look like polygons | `arc_tolerance_mm` too large | 0.002–0.01 mm is typical |
| Stuttering on arcs | exact stop (no look-ahead) or serial too slow | junction deviation > 0; bigger `segment_ms`; `--release` build |

---

## 16. Beyond the week: what I'd add next

Roughly in order of value:

1. **Homing and limit switches.** On start-up, move each axis slowly towards its switch, back off,
   approach again even slower, and call that position 0. Now "machine coordinates" mean something
   physical, and you can add **soft limits** (refuse any move outside the travel, *before*
   sending it: you know the whole program in advance!).
2. **Feed hold / resume.** Decelerate smoothly *mid-move* and stop; resume later. Needs the MCU to
   re-plan its current segment, or the host to send slower segments. GRBL's `!`/`~` is the model.
3. **Jogging and a UI.** Arrow keys move the machine; a status line shows position. In Rust:
   `crossterm` for a terminal UI, or `egui` for a window with a live toolpath view.
4. **Faster, steadier steps.** Move the step loop into a hardware **timer interrupt**, replace
   `digitalWrite` with direct port writes. 30–100 kHz becomes possible.
5. **Port the firmware to Rust.** Embassy on a Raspberry Pi Pico is the friendliest start. The
   RP2040's **PIO** blocks can even generate step pulses in hardware. The shape (a sketch, not
   tested; check Embassy's examples for your version):

   ```rust
   #![no_std]
   #![no_main]
   use embassy_executor::Spawner;
   use embassy_rp::gpio::{Level, Output};
   use embassy_time::{Duration, Instant, Timer};
   use {defmt_rtt as _, panic_probe as _};

   #[embassy_executor::main]
   async fn main(_spawner: Spawner) {
       let p = embassy_rp::init(Default::default());
       let mut step_x = Output::new(p.PIN_2, Level::Low);
       let mut next = Instant::now();
       loop {
           next += Duration::from_micros(100);   // same "timeline" idea as the C++ firmware
           Timer::at(next).await;                // sleep until exactly the tick time
           step_x.set_high();
           Timer::after_micros(4).await;
           step_x.set_low();
       }
   }
   ```
6. **A streaming planner** with a fixed look-ahead window, so files of any size start instantly.
7. **A binary protocol with checksums** (e.g. COBS framing + CRC-8). Faster, and corrupted bytes
   are detected instead of executed.
8. **More G-code:** work offsets G54–G59, a tool table for G43, canned drilling cycles (G81–G83),
   probing (G38.2) to find the stock's surface.
9. **S-curve (jerk-limited) acceleration.** Smoother than trapezoids, gentler on the machine.
10. **Fuzz the parser** with `cargo fuzz`, and property-test the planner with `proptest`. The
    planner invariants from chapter 14 make perfect properties.

Habits worth keeping from this week: one concept per module, hardware behind a trait, invariants
written down as tests, and simulate before you move metal.

---

## 17. Resources: the legit references

**G-code**

- LinuxCNC G-code reference: <https://linuxcnc.org/docs/html/gcode/g-code.html> (G codes, with
  arc maths and error conditions) and <https://linuxcnc.org/docs/html/gcode/m-code.html>
- LinuxCNC "G Code Overview": <https://linuxcnc.org/docs/html/gcode/overview.html> (modal groups,
  order of execution: the source for chapter 6)
- *The NIST RS274NGC Interpreter, Version 3* (Kramer, Proctor, Messina; NIST, 2000): the standard
  itself. Search the title on nist.gov
- GRBL wiki (commands, settings, what GRBL supports): <https://github.com/gnea/grbl/wiki>
- Marlin G-code index (to see dialect differences): <https://marlinfw.org/meta/gcode/>

**Motion planning and step generation**

- GRBL source: <https://github.com/gnea/grbl>. Read `grbl/planner.c` (look-ahead, junction
  deviation) and `grbl/stepper.c` (segments, Bresenham). Now that you've written both, it's readable
- Sonny Jeon (GRBL's author), *"Improving Grbl: Cornering Algorithm"*, blog post, 2011: the
  junction deviation idea in his own words
- Klipper documentation, *Kinematics*: <https://www.klipper3d.org/Kinematics.html>. Excellent
  explanation of acceleration, look-ahead and the host/MCU split
- David Austin, *"Generate stepper-motor speed profiles in real time"*, Embedded Systems
  Programming, 2005: the classic article on computing step timing on small MCUs
- Microchip (Atmel) application note **AVR446**, *"Linear speed control of stepper motor"*
- Bresenham's line algorithm: <https://en.wikipedia.org/wiki/Bresenham%27s_line_algorithm>

**Rust**

- *The Rust Programming Language* ("the Book"): <https://doc.rust-lang.org/book/>. Chapters 4
  (ownership), 6 (enums), 9 (errors), 10 (traits, generics, lifetimes), 11 (tests)
- *Rust by Example*: <https://doc.rust-lang.org/rust-by-example/>
- Rustlings (small exercises): <https://github.com/rust-lang/rustlings>
- Standard library docs: <https://doc.rust-lang.org/std/> (look up `Option`, `Result`, `Vec`, `f64`)
- `serialport` crate: <https://docs.rs/serialport>
- *The Embedded Rust Book*: <https://docs.rust-embedded.org/book/> and Embassy: <https://embassy.dev>

**Hardware**

- Pololu A4988 carrier (wiring, current limit, warnings): <https://www.pololu.com/product/1182>
- Pololu DRV8825 carrier: <https://www.pololu.com/product/2133>
- Arduino language reference: <https://docs.arduino.cc/language-reference/>
- Protoneer "Arduino CNC Shield" documentation (pinout of the shield used in chapter 15)

---

## 18. Glossary

| Term | Meaning |
|---|---|
| **Block** | one line of G-code |
| **Word** | a letter + a number, e.g. `X10.5` |
| **Modal** | stays in effect on later lines until changed |
| **Modal group** | set of mutually exclusive modal codes (e.g. G0/G1/G2/G3) |
| **Feed rate (F)** | cutting speed, units per minute |
| **Rapid (G0)** | move as fast as the machine allows, not cutting |
| **Work offset (G92, G54…)** | shifts program coordinates relative to machine coordinates |
| **Interpreter** | turns blocks into commands, owning all modal state |
| **Planner** | decides speeds so every move respects the machine's limits |
| **Look-ahead** | planning several moves together so speed carries through junctions |
| **Junction** | the point where one move ends and the next begins |
| **Junction deviation** | GRBL's cornering tolerance, in mm |
| **Trapezoid profile** | accelerate → cruise → decelerate |
| **Segment** | a short constant-rate time slice: steps per axis + duration |
| **STEP / DIR / EN** | the driver's logic inputs: pulse to step, direction, enable |
| **Microstepping** | the driver subdividing each full step (×16 etc.) for smoothness |
| **steps/mm** | how many (micro)steps move an axis 1 mm |
| **DDA / Bresenham** | integer algorithm spreading the steps of several axes evenly |
| **Tick** | one step of the dominant axis in a segment |
| **Ring buffer** | fixed-size queue with wrap-around indices |
| **Flow control** | stopping the sender from overflowing the receiver (our `ok` handshake) |
| **Underrun** | the MCU's queue runs empty mid-motion: the machine stutters |
| **Stall / lost steps** | the motor can't follow: the controller's position is now wrong |
| **E-stop** | physical emergency stop that removes power. Not software |
| **VREF** | reference voltage that sets a driver's current limit |

---

*Built for you with care. When you're done, delete nothing: the difference between your
`starter/` and `The competition/` is the best record of what you learned this week.*
