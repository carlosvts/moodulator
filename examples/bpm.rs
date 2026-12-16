use moodulator::player::{Player, PlayerOptions};
use std::env;
use std::error::Error;
use std::time::{Duration, Instant};

// Detecção automática de BPM (spec 012): mostra o BPM estimado, a origem e a
// confiança, e quanto a estimativa acrescenta à abertura (SC-003, SC-004).
// Não toca nada: abre e fecha.
//
// Uso: cargo run --release --example bpm <arquivo> [BPM de referência]
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    let path = args.get(1).ok_or("usage: bpm <file> [reference bpm]")?;
    let reference: Option<f32> = args.get(2).map(|v| v.parse()).transpose()?;

    const RUNS: usize = 5;
    let mut detect = Vec::new();
    let mut given = Vec::new();
    let mut status = None;
    for _ in 0..RUNS {
        let t = Instant::now();
        let p = Player::open(path)?;
        detect.push(t.elapsed());
        status = Some(p.status());
        p.stop();

        let t = Instant::now();
        let options = PlayerOptions {
            bpm: Some(120.0),
            ..PlayerOptions::default()
        };
        let p = Player::open_with(path, options)?;
        given.push(t.elapsed());
        p.stop();
    }
    let s = status.expect("RUNS > 0");

    match s.bpm {
        Some(b) => println!("[INFO] bpm: {b:.1} ({:?})", s.bpm_source),
        None => println!("[INFO] bpm: unknown ({:?})", s.bpm_source),
    }
    println!("[INFO] confidence: {:.2}", s.bpm_confidence.unwrap_or(0.0));
    if let (Some(r), Some(b)) = (reference, s.bpm) {
        let off = |t: f32| (b / t - 1.0).abs() * 100.0;
        let best = off(r).min(off(r * 2.0)).min(off(r / 2.0));
        println!("[INFO] reference {r}: off by {best:.1}% (best of x1, x2, /2)");
    }
    let (d, g) = (median(&mut detect), median(&mut given));
    println!(
        "[INFO] open, median of {RUNS}: {:.0} ms without bpm, {:.0} ms with bpm -> detection adds {:.0} ms",
        d.as_secs_f64() * 1e3,
        g.as_secs_f64() * 1e3,
        (d.as_secs_f64() - g.as_secs_f64()) * 1e3
    );
    Ok(())
}

fn median(v: &mut [Duration]) -> Duration {
    v.sort();
    v[v.len() / 2]
}
