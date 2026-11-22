//! Command-line front end.
//!
//! ```text
//! cnc_host <file.gcode> [--config machine.cfg] [--svg out.svg] [--print] [--port COM3] [--baud 115200]
//! cnc_host --list-ports
//! ```
//! The program ALWAYS compiles and simulates first. Only if the simulation passes does it
//! touch the real machine (`--port`). Catch mistakes on screen, not in aluminium.

use cnc_host::backend::{run_all, Backend, PrintBackend, SerialBackend, SimBackend};
use cnc_host::{compile, MachineConfig, Op};
use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "usage: cnc_host <file.gcode> [--config machine.cfg] [--svg out.svg] [--print] \
                     [--port COM3] [--baud 115200]\n       cnc_host --list-ports";

#[derive(Debug, Default)]
struct Args {
    file: Option<String>,
    config: Option<String>,
    svg: Option<String>,
    port: Option<String>,
    baud: Option<u32>,
    print: bool,
    list_ports: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1); // skip the program name
    while let Some(arg) = it.next() {
        // A little closure that grabs the value after a flag, e.g. the "COM3" in "--port COM3".
        let mut value = |flag: &str| it.next().ok_or(format!("{flag} needs a value\n{USAGE}"));
        match arg.as_str() {
            "--config" => args.config = Some(value("--config")?),
            "--svg" => args.svg = Some(value("--svg")?),
            "--port" => args.port = Some(value("--port")?),
            "--baud" => {
                let v = value("--baud")?;
                args.baud = Some(v.parse().map_err(|_| format!("bad baud rate `{v}`"))?);
            }
            "--print" => args.print = true,
            "--list-ports" => args.list_ports = true,
            "-h" | "--help" => return Err(USAGE.to_string()),
            flag if flag.starts_with("--") => return Err(format!("unknown option {flag}\n{USAGE}")),
            file => args.file = Some(file.to_string()),
        }
    }
    Ok(args)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args = parse_args()?;

    if args.list_ports {
        for p in serialport::available_ports()? {
            println!("{}", p.port_name);
        }
        return Ok(());
    }

    let file = args.file.ok_or(USAGE)?;
    let cfg = match &args.config {
        Some(path) => MachineConfig::load(path)?,
        None => MachineConfig::default(),
    };

    let source = std::fs::read_to_string(&file).map_err(|e| format!("can't read {file}: {e}"))?;
    let started = Instant::now();
    let ops = compile(&source, &cfg)?;
    println!("compiled {file}: {} ops in {:.1} ms", ops.len(), started.elapsed().as_secs_f64() * 1e3);

    if args.print {
        let stdout = std::io::stdout();
        run_all(&mut PrintBackend::new(stdout.lock()), &ops)?;
    }

    // Always simulate before touching hardware.
    let mut sim = SimBackend::new(&cfg);
    run_all(&mut sim, &ops)?;
    println!("{}", sim.summary());
    if let Some(path) = &args.svg {
        std::fs::write(path, sim.to_svg())?;
        println!("toolpath preview written to {path}");
    }

    if let Some(port) = &args.port {
        let baud = args.baud.unwrap_or(115_200);
        println!("connecting to {port} @ {baud} baud...");
        let mut mcu = SerialBackend::open(port, baud)?;
        if let Err(e) = stream(&mut mcu, &ops) {
            mcu.abort(); // stop the machine if anything went wrong on our side
            return Err(e.into());
        }
        println!("\ndone.");
    }
    Ok(())
}

/// Send ops to the machine with a simple progress display.
fn stream(mcu: &mut SerialBackend, ops: &[Op]) -> Result<(), cnc_host::backend::BackendError> {
    let started = Instant::now();
    for (i, op) in ops.iter().enumerate() {
        mcu.execute(op)?;
        if i % 50 == 0 || i + 1 == ops.len() {
            print!("\rsent {}/{} ({:.0}%)  {:.1} s", i + 1, ops.len(), 100.0 * (i + 1) as f64 / ops.len() as f64, started.elapsed().as_secs_f64());
            use std::io::Write;
            let _ = std::io::stdout().flush();
        }
    }
    Ok(())
}
