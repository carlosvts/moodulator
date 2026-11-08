use moodulator::player::Player;
use std::env;
use std::error::Error;

// Uso: cargo run --release --example play_speed <arquivo> [velocidade]
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    let path = args.get(1).ok_or("usage: play_speed <file> [speed]")?;
    let speed: f32 = match args.get(2) {
        Some(v) => v.parse()?,
        None => 1.0,
    };

    let player = Player::open(path)?;
    player.set_speed(speed);
    println!("[INFO] playing at {}x", player.status().speed_target);
    player.play();
    player.wait();
    Ok(())
}
