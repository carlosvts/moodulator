use moodulator::player::play_file_with_speed;
use moodulator::stretch::Speed;
use std::env;

// Uso: cargo run --release --example play_speed <arquivo> [velocidade]
fn main() {
    let args: Vec<String> = env::args().collect();
    let path = args.get(1).expect("[ERR] no path for music file");
    let value: f32 = args
        .get(2)
        .map(|v| v.parse().expect("[ERR] speed must be a number"))
        .unwrap_or(1.0);
    let speed = Speed::new(value);
    println!("[INFO] playing at {}x", speed.get());
    play_file_with_speed(path, speed);
}
