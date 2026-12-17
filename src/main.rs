use simulation::{Mode, Track};
use std::{env, fs, process::ExitCode};

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: simulation FILE.csv SECONDS COLUMN [COLUMN ...]".into());
    }
    let text = fs::read_to_string(&args[0]).map_err(|e| e.to_string())?;
    let t = args[1].parse::<f64>().map_err(|_| "invalid time")?;
    for col in &args[2..] {
        let track = Track::from_csv(&text, "TIME", col)?;
        let value = track.sample(t, Mode::Linear).ok_or("non-finite time")?;
        println!("{col} = {value:.9}");
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
