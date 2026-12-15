use moodulator::player::{PITCH_MAX, PITCH_MIN, Player, PlayerOptions};
use std::env;
use std::error::Error;
use std::thread::sleep;
use std::time::{Duration, Instant};

// Uso: cargo run --release --example pitch_sweep <arquivo>
//
// Ouve o pitch shift (spec 007) sem câmera:
// 1. varre o tom 1 → 2 → 0,5 → 1 com pedidos a 30 Hz (como a demo da mão);
// 2. tom 1,5 (+7 semitons) com a velocidade indo de 0,5 a 2,0: tom fixo, andamento muda;
// 3. conflito: velocidade 0,25 com tom 2,0 → a velocidade vence (tom efetivo menor);
// 4. pedidos fora da faixa: um aviso só.
// Imprime o status 2x/s e o pior tempo de chamada (SC-006: ≤ 1 ms).
fn main() -> Result<(), Box<dyn Error>> {
    let path = env::args().nth(1).ok_or("usage: pitch_sweep <file>")?;
    let player = Player::open_with(
        &path,
        PlayerOptions {
            max_volume: 0.8,
            looping: true,
            ..Default::default()
        },
    )?;
    let mut worst = Duration::ZERO;

    player.play();
    println!("== original (tom 1.0)");
    watch(&player, 3.0);

    println!("== tom 1.0 → {PITCH_MAX} (uma oitava acima)");
    sweep(&player, &mut worst, 4.0, |x| 1.0 + x, |p, v| p.set_pitch(v));
    println!("== tom {PITCH_MAX} → {PITCH_MIN} (passa pelo original, termina uma oitava abaixo)");
    sweep(
        &player,
        &mut worst,
        6.0,
        |x| PITCH_MAX - (PITCH_MAX - PITCH_MIN) * x,
        |p, v| p.set_pitch(v),
    );
    println!("== tom {PITCH_MIN} → 1.0");
    sweep(
        &player,
        &mut worst,
        3.0,
        |x| 0.5 + 0.5 * x,
        |p, v| p.set_pitch(v),
    );

    println!("== tom 1.5 (+7 st) fixo, velocidade 0.5 → 2.0");
    timed(&mut worst, || player.set_pitch(1.5));
    sweep(
        &player,
        &mut worst,
        6.0,
        |x| 0.5 + 1.5 * x,
        |p, v| p.set_speed(v),
    );
    timed(&mut worst, || player.set_speed(1.0));

    println!("== conflito: velocidade 0.25 com tom 2.0 (a velocidade vence)");
    timed(&mut worst, || player.set_pitch(2.0));
    timed(&mut worst, || player.set_speed(0.25));
    watch(&player, 3.0);
    println!("== velocidade volta a 1.0: o tom 2.0 volta");
    timed(&mut worst, || player.set_speed(1.0));
    watch(&player, 2.0);

    println!("== 100x set_pitch(9.0) e set_pitch(NaN): um aviso só");
    for _ in 0..100 {
        timed(&mut worst, || player.set_pitch(9.0));
        timed(&mut worst, || player.set_pitch(f32::NAN));
    }
    watch(&player, 1.5);

    println!("== set_pitch(1.0): volta ao original");
    timed(&mut worst, || player.set_pitch(1.0));
    watch(&player, 2.0);

    player.stop();
    println!(
        "pior chamada: {:.3} ms (SC-006: ≤ 1 ms)",
        worst.as_secs_f64() * 1e3
    );
    Ok(())
}

/// Manda `value(x)` (x de 0 a 1) a 30 Hz por `seconds`, imprimindo o status a cada 0,5 s.
fn sweep(
    player: &Player,
    worst: &mut Duration,
    seconds: f32,
    value: impl Fn(f32) -> f32,
    send: impl Fn(&Player, f32),
) {
    let start = Instant::now();
    let mut next_print = 0.0;
    loop {
        let t = start.elapsed().as_secs_f32();
        if t >= seconds {
            break;
        }
        timed(worst, || send(player, value(t / seconds)));
        if t >= next_print {
            print_status(player);
            next_print += 0.5;
        }
        sleep(Duration::from_millis(33));
    }
}

fn watch(player: &Player, seconds: f32) {
    let start = Instant::now();
    while start.elapsed().as_secs_f32() < seconds {
        print_status(player);
        sleep(Duration::from_millis(500));
    }
}

fn timed(worst: &mut Duration, f: impl FnOnce()) {
    let t = Instant::now();
    f();
    *worst = (*worst).max(t.elapsed());
}

fn print_status(player: &Player) {
    let s = player.status();
    let semitones = 12.0 * s.pitch.log2();
    println!(
        "  {:?} pos {:6.2}s  vel {:.2}  tom {:.3} ({:+.1} st, alvo {:.3})  clamps {}",
        s.state, s.position, s.speed, s.pitch, semitones, s.pitch_target, s.pitch_clamps
    );
}
