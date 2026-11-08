use moodulator::player::Player;
use std::env;
use std::error::Error;

// Uso: cargo run --release --example play_file <arquivo>
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    let path = args.get(1).ok_or("usage: play_file <file>")?;

    let player = Player::open(path)?;
    player.play();
    player.wait();
    Ok(())
}
