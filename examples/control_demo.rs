use moodulator::player::{Player, PlayerOptions, Status};
use std::env;
use std::error::Error;
use std::thread::sleep;
use std::time::{Duration, Instant};

// Uso: cargo run --release --example control_demo <arquivo> [bpm_original]
//
// Passa por todos os controles do marco 3 (US2–US6) e do 003-enhancing
// (wait_timeout, rewind_on_end), imprimindo o status 2x/s.
// Se o dispositivo sumir no meio (ex.: desligar o fone), o estado vira DeviceLost.
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    let path = args.get(1).ok_or("usage: control_demo <file> [bpm]")?;
    let bpm = match args.get(2) {
        Some(b) => Some(b.parse()?),
        None => None,
    };

    let player = Player::open_with(
        path,
        PlayerOptions {
            max_volume: 0.8,
            bpm,
            ..Default::default()
        },
    )?;

    step("play", || player.play());
    watch(&player, 3.0);

    step("pause (2 s)", || player.pause());
    watch(&player, 2.0);
    step("resume", || player.play());
    watch(&player, 2.0);

    step(
        "100x set_volume(2.0): expect ONE warning, volume stays at 0.8",
        || {
            for _ in 0..100 {
                player.set_volume(2.0);
            }
        },
    );
    watch(&player, 1.0);
    step("set_volume(0.3) (200 ms ramp)", || player.set_volume(0.3));
    watch(&player, 2.0);
    step("set_volume(0.8)", || player.set_volume(0.8));

    step("seek(30.0)", || player.seek(30.0));
    watch(&player, 3.0);

    match player.set_bpm(140.0) {
        Ok(()) => println!("== set_bpm(140) ok"),
        Err(e) => println!("== set_bpm(140) -> Err: {e}"),
    }
    watch(&player, 3.0);
    player.set_speed(1.0);

    let near_end = player.status().duration - 4.0;
    step(
        "loop on + seek to 4 s before the end: should wrap to the start",
        || {
            player.set_looping(true);
            player.seek(near_end);
        },
    );
    watch(&player, 7.0);

    step("seek(99999): clamped, one warning", || player.seek(99999.0));
    watch(&player, 2.0);

    // 003: wait_timeout enquanto toca -> false depois de ~1 s.
    let t = Instant::now();
    let done = player.wait_timeout(Duration::from_secs(1));
    println!(
        "== wait_timeout(1 s) while playing -> {done} after {:.0} ms (expect false, ~1000)",
        t.elapsed().as_secs_f64() * 1000.0
    );

    step("stop", || player.stop());
    let t = Instant::now();
    let done = player.wait_timeout(Duration::from_secs(1));
    println!(
        "== wait_timeout(1 s) after stop -> {done} after {:.0} ms (expect true, fast)",
        t.elapsed().as_secs_f64() * 1000.0
    );
    step("set_speed after stop: ignored, one warning", || {
        player.set_speed(2.0)
    });
    print_status(&player.status());
    drop(player); // libera o dispositivo antes do próximo player

    // 003: rewind_on_end -> no fim, Paused em 0 s; play() recomeça do início.
    let player = Player::open_with(
        path,
        PlayerOptions {
            max_volume: 0.8,
            rewind_on_end: true,
            ..Default::default()
        },
    )?;
    let near_end = player.status().duration - 2.0;
    step("rewind_on_end: seek to 2 s before the end + play", || {
        player.seek(near_end);
        player.play();
    });
    watch(&player, 3.0);
    println!("== expect Paused at 0.0 above; play() again");
    player.play();
    watch(&player, 2.0);
    step("stop", || player.stop());
    player.wait();
    print_status(&player.status());
    Ok(())
}

fn step(name: &str, f: impl FnOnce()) {
    println!("== {name}");
    f();
}

fn watch(player: &Player, seconds: f32) {
    for _ in 0..(seconds * 2.0) as usize {
        sleep(Duration::from_millis(500));
        print_status(&player.status());
    }
}

fn print_status(s: &Status) {
    println!(
        "   {:?} {:6.1}/{:.1}s | speed {:.2}->{:.2} | vol {:.2}->{:.2} (max {:.1}) | bpm {:?} | clamps s{}/v{}/k{} | buf {} | lat {:?} ms | err {}",
        s.state,
        s.position,
        s.duration,
        s.speed_target,
        s.speed,
        s.volume_target,
        s.volume,
        s.max_volume,
        s.bpm.map(|b| b.round()),
        s.speed_clamps,
        s.volume_clamps,
        s.seek_clamps,
        s.buffer_frames,
        s.latency_ms.map(|l| (l * 10.0).round() / 10.0),
        s.stream_errors,
    );
}
