use moodulator::player::Player;
use std::env;
use std::error::Error;
use std::thread::sleep;
use std::time::{Duration, Instant};

// Uso: cargo run --release --example speed_sweep <arquivo>
//
// O loop roda no main, como um loop de visão a 30 Hz: sem threads (US1).
// Fase 1: alterna 1.0 -> 1.5 -> 0.75 a cada 2 s (SC-003).
// Fase 2: muda a velocidade a cada frame por 30 s (SC-001, SC-004).
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    let path = args.get(1).ok_or("usage: speed_sweep <file>")?;

    let player = Player::open(path)?;
    player.play();

    let frame = Duration::from_millis(33);
    let mut worst = Duration::ZERO;
    let start = Instant::now();

    for i in 0..(44 * 30) {
        let t = i as f32 / 30.0;
        let speed = if t < 14.0 {
            [1.0, 1.5, 0.75][(t / 2.0) as usize % 3]
        } else {
            1.0 + 0.25 * (t * 0.5).sin()
        };

        // Mede quanto as chamadas da API demoram (TIM-003: <= 1 ms).
        let before = Instant::now();
        player.set_speed(speed);
        let status = player.status();
        worst = worst.max(before.elapsed());

        if i % 30 == 0 {
            println!(
                "[{:5.1}s] speed {:.2} -> {:.2} | pos {:5.1}/{:.1}s | buffer {} frames | latency {:?} ms",
                start.elapsed().as_secs_f32(),
                status.speed_target,
                status.speed,
                status.position,
                status.duration,
                status.buffer_frames,
                status.latency_ms,
            );
        }
        if status.state.is_terminal() {
            break;
        }
        sleep(frame);
    }

    player.stop();
    player.wait();
    let s = player.status();
    println!("[INFO] worst API call: {worst:?}");
    println!(
        "[INFO] buffer {} frames, latency {:?} ms, stream errors {}",
        s.buffer_frames, s.latency_ms, s.stream_errors
    );
    Ok(())
}
