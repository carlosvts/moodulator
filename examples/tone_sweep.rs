use moodulator::player::{Player, PlayerOptions, RESONANCE_MAX, RESONANCE_MIN};
use std::env;
use std::error::Error;
use std::thread::sleep;
use std::time::{Duration, Instant};

// Uso: cargo run --release --example tone_sweep <arquivo>
//
// Ouve o filtro de timbre (spec 006) sem câmera:
// 1. varre o timbre 0 → -1 → +1 → 0 com pedidos a 30 Hz (como a demo da mão);
// 2. com timbre -0,5, sobe a ressonância do mínimo ao máximo e volta;
// 3. pedidos fora da faixa: um aviso só.
// Imprime o status 2x/s e o pior tempo de chamada (SC-005: ≤ 1 ms).
fn main() -> Result<(), Box<dyn Error>> {
    let path = env::args().nth(1).ok_or("usage: tone_sweep <file>")?;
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
    println!("== original (tone 0)");
    sweep(&player, &mut worst, 3.0, |_| 0.0, |p, v| p.set_tone(v));

    println!("== tone 0 → -1 (abafado)");
    sweep(&player, &mut worst, 3.0, |x| -x, |p, v| p.set_tone(v));
    println!("== tone -1 → +1 (passa pelo original, termina fino)");
    sweep(
        &player,
        &mut worst,
        6.0,
        |x| -1.0 + 2.0 * x,
        |p, v| p.set_tone(v),
    );
    println!("== tone +1 → 0");
    sweep(&player, &mut worst, 3.0, |x| 1.0 - x, |p, v| p.set_tone(v));

    println!("== tone -0.5, ressonância {RESONANCE_MIN:.3} → {RESONANCE_MAX} → mínimo");
    player.set_tone(-0.5);
    let span = RESONANCE_MAX - RESONANCE_MIN;
    sweep(
        &player,
        &mut worst,
        4.0,
        |x| RESONANCE_MIN + span * x,
        |p, v| p.set_resonance(v),
    );
    println!("== \"wah\": tone varrendo -0.9 ↔ -0.2 com ressonância {RESONANCE_MAX}");
    sweep(
        &player,
        &mut worst,
        6.0,
        |x| -0.55 - 0.35 * (x * 6.0 * std::f32::consts::PI).cos(),
        |p, v| p.set_tone(v),
    );
    sweep(
        &player,
        &mut worst,
        2.0,
        |x| RESONANCE_MAX - span * x,
        |p, v| p.set_resonance(v),
    );

    println!("== 100x set_tone(5.0) e set_resonance(NaN): um aviso de cada");
    for _ in 0..100 {
        timed(&mut worst, || player.set_tone(5.0));
        timed(&mut worst, || player.set_resonance(f32::NAN));
    }
    watch(&player, 1.5);

    println!("== set_tone(0): volta ao original");
    timed(&mut worst, || player.set_tone(0.0));
    watch(&player, 2.0);

    player.stop();
    println!(
        "pior chamada: {:.3} ms (SC-005: ≤ 1 ms)",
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
    println!(
        "  {:?} pos {:6.2}s  tone {:+.2} (alvo {:+.2})  Q {:.2}  clamps tone {} Q {}",
        s.state, s.position, s.tone, s.tone_target, s.resonance, s.tone_clamps, s.resonance_clamps
    );
}
