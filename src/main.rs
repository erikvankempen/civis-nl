mod economy;
mod elections;
mod government;
mod neural;
mod parties;
mod people;
mod press;
mod rng;
mod simulation;
mod world;

use std::path::PathBuf;

use simulation::{Config, Simulation};

fn usage() {
    println!(
        "Civis — a small fictional democracy simulated day by day\n\n\
         USAGE:\n  civis [OPTIONS]\n\n\
         OPTIONS:\n\
           --seed N                 RNG seed (default 2027)\n\
           --days N                 simulated days (default 365)\n\
           --population N           micro-citizens (default 4000)\n\
           --out DIR                output directory (default runs/seed<N>)\n\
           --first-election-day N   day of the first national election (default 45)\n\
           --lr F                   neural learning rate (default 0.002)\n\
           --no-censor              switch off censorship\n\
           --freeze-nets            freeze all networks (ablation)\n\
           --quiet                  no progress lines\n\
           --fast / --live          accepted; pacing is not slept in this build\n\
           --help                   this text"
    );
}

fn main() {
    let mut cfg = Config::default();
    let mut out_set = false;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let next = |i: &mut usize| -> Option<String> {
            *i += 1;
            args.get(*i).cloned()
        };
        match a.as_str() {
            "--seed" => {
                if let Some(v) = next(&mut i) {
                    cfg.seed = v.parse().unwrap_or(cfg.seed);
                }
            }
            "--days" => {
                if let Some(v) = next(&mut i) {
                    cfg.days = v.parse().unwrap_or(cfg.days);
                }
            }
            "--population" => {
                if let Some(v) = next(&mut i) {
                    cfg.population = v.parse().unwrap_or(cfg.population);
                }
            }
            "--out" => {
                if let Some(v) = next(&mut i) {
                    cfg.out_dir = PathBuf::from(v);
                    out_set = true;
                }
            }
            "--first-election-day" => {
                if let Some(v) = next(&mut i) {
                    cfg.first_election_day = v.parse().unwrap_or(cfg.first_election_day);
                }
            }
            "--lr" => {
                if let Some(v) = next(&mut i) {
                    cfg.learning_rate = v.parse().unwrap_or(cfg.learning_rate);
                }
            }
            "--no-censor" => cfg.no_censor = true,
            "--freeze-nets" | "--no-neural" => cfg.freeze_nets = true,
            "--quiet" => cfg.quiet = true,
            "--fast" | "--live" => {}
            "--help" | "-h" => {
                usage();
                return;
            }
            other => {
                eprintln!("Unknown argument: {}. Try --help.", other);
                std::process::exit(2);
            }
        }
        i += 1;
    }
    if !out_set {
        cfg.out_dir = PathBuf::from(format!("runs/seed{}", cfg.seed));
    }
    let out = cfg.out_dir.clone();
    let mut sim = match Simulation::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to start simulation: {e}");
            std::process::exit(1);
        }
    };
    if let Err(e) = sim.run() {
        eprintln!("Simulation error: {e}");
        std::process::exit(1);
    }
    println!("\n{}", sim.summary());
    println!("Output: {}", out.display());
}
