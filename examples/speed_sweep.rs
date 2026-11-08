use moodulator::player::play_file_with_speed;
use moodulator::stretch::Speed;
use std::env;
use std::thread;
use std::time::Duration;

// Uso: cargo run --release --example speed_sweep <arquivo>
// Fase 1: alterna 1.0 -> 1.5 -> 0.75 -> 1.0 a cada 2 s (SC-003).
// Fase 2: muda a velocidade 30x por segundo por 30 s, como um loop de webcam (SC-004).
fn main() {
    let args: Vec<String> = env::args().collect();
    let path = args.get(1).expect("[ERR] no path for music file");

    let speed = Speed::new(1.0);
    let control = speed.clone();
    thread::spawn(move || {
        for v in [1.0, 1.5, 0.75, 1.0, 1.5, 0.75, 1.0] {
            println!("[INFO] speed -> {v}x");
            control.set(v);
            thread::sleep(Duration::from_secs(2));
        }
        println!("[INFO] 30 Hz phase");
        for frame in 0..(30 * 30) {
            // Oscila suavemente entre 0.75x e 1.25x, um valor novo por "frame".
            let t = frame as f32 / 30.0;
            control.set(1.0 + 0.25 * (t * 0.5).sin());
            thread::sleep(Duration::from_millis(33));
        }
        control.set(1.0);
        println!("[INFO] back to 1.0x");
    });

    play_file_with_speed(path, speed);
}
