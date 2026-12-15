use moodulator::player::{PlaybackState, Player, PlayerOptions};
use std::env;
use std::error::Error;
use std::thread::sleep;
use std::time::{Duration, Instant};

// Uso: cargo run --release --example reverb_sweep <arquivo>
//
// Ouve o reverb (spec 008) sem câmera:
// 1. varre o reverb 0 → 1 → 0 com pedidos a 30 Hz (como a demo da mão);
// 2. reverb 1: pausa de 2 s (a cauda congela) e retomada (continua);
// 3. reverb 1: seek (o trecho novo começa sem a cauda antiga);
// 4. pedidos fora da faixa: um aviso só;
// 5. fim da música com reverb 1: a cauda soa até sumir, depois Finished.
// Imprime o status 2x/s e o pior tempo de chamada (SC-006: ≤ 1 ms).
fn main() -> Result<(), Box<dyn Error>> {
    let path = env::args().nth(1).ok_or("usage: reverb_sweep <file>")?;
    let player = Player::open_with(
        &path,
        PlayerOptions {
            max_volume: 0.8,
            ..Default::default()
        },
    )?;
    let mut worst = Duration::ZERO;

    player.play();
    println!("== seco (reverb 0)");
    watch(&player, 3.0);

    println!("== reverb 0 → 1 (sala pequena até salão grande)");
    sweep(&player, &mut worst, 6.0, |x| x, |p, v| p.set_reverb(v));
    println!("== reverb 1 por 4 s");
    watch(&player, 4.0);
    println!("== reverb 1 → 0 (volta ao seco)");
    sweep(
        &player,
        &mut worst,
        4.0,
        |x| 1.0 - x,
        |p, v| p.set_reverb(v),
    );

    println!("== reverb 1, pausa de 2 s (a cauda congela) e retomada (continua)");
    timed(&mut worst, || player.set_reverb(1.0));
    watch(&player, 3.0);
    player.pause();
    watch(&player, 2.0);
    player.play();
    watch(&player, 3.0);

    println!("== seek para 30 s com reverb 1 (trecho novo sem a cauda antiga)");
    timed(&mut worst, || player.seek(30.0));
    watch(&player, 3.0);

    println!("== 100x set_reverb(5.0) e set_reverb(NaN): um aviso só");
    for _ in 0..100 {
        timed(&mut worst, || player.set_reverb(5.0));
        timed(&mut worst, || player.set_reverb(f32::NAN));
    }
    watch(&player, 1.0);

    let end = player.status().duration - 4.0;
    println!("== fim da música com reverb 1 (seek para {end:.0} s): a cauda soa até sumir");
    timed(&mut worst, || player.seek(end));
    let start = Instant::now();
    while player.status().state == PlaybackState::Playing && start.elapsed().as_secs() < 15 {
        print_status(&player);
        sleep(Duration::from_millis(500));
    }
    print_status(&player);
    println!(
        "   terminou {:.1} s depois do seek (4 s de música + cauda)",
        start.elapsed().as_secs_f32()
    );

    if !player.status().state.is_terminal() {
        player.stop();
    }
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
    println!(
        "  {:?} pos {:6.2}s  reverb {:.2} (alvo {:.2})  clamps {}",
        s.state, s.position, s.reverb, s.reverb_target, s.reverb_clamps
    );
}
