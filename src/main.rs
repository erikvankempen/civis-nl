mod checkpoint;
mod control;
mod corpus;
mod economy;
mod editor;
mod elections;
mod government;
mod llm;
mod neural;
mod newsgen;
mod parties;
mod people;
mod press;
mod rng;
mod scenario;
mod sha256;
mod simulation;
mod web;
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
           --fast                   accepted; pacing is not slept in this build\n\
           --live                   run continuously and serve the web front end\n\
           --serve                  serve an existing run directory\n\
           --port N                 web port (default 8787)\n\
           --bind ADDR              bind address (default 127.0.0.1)\n\
           --day-seconds N          seconds per simulated day (accepts decimals; default 90)\n\
           --corpus PATH            headline TSV (default data/headlines.tsv or built-in)\n\
           --scenario PATH          seed scenario JSON (default data/nl/scenario/seed_2026-12-25.json)\n\
           --pretrained DIR         checkpoint dir (default data/nl/models if present)\n\
           --no-pretrained          ablation: ignore pretrained checkpoints\n\
           --help                   this text\n\n\
         SUBCOMMANDS:\n\
           gen-corpus [--out PATH]  write the 10,000-line headline corpus to data/headlines.tsv\n\
           serve|live|run           explicit mode selectors (same as --serve/--live)"
    );
}

fn main() {
    let mut cfg = Config::default();
    let mut out_set = false;
    let mut port: u16 = 8787;
    let mut bind = String::from("127.0.0.1");
    let mut live = false;
    let mut serve = false;
    let mut day_seconds: f64 = 90.0;
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|s| s == "gen-corpus").unwrap_or(false) {
        let mut out = PathBuf::from("data/headlines.tsv");
        let mut j = 1;
        while j < args.len() {
            if args[j] == "--out" && j + 1 < args.len() {
                out = PathBuf::from(&args[j + 1]);
                j += 1;
            }
            j += 1;
        }
        let hs = corpus::generate();
        if let Err(e) = corpus::write_tsv(&out, &hs) {
            eprintln!("Could not write corpus: {e}");
            std::process::exit(1);
        }
        println!("Wrote {} headlines to {}", hs.len(), out.display());
        return;
    }
    if let Some(first) = args.first().cloned() {
        match first.as_str() {
            "serve" => {
                serve = true;
                args.remove(0);
            }
            "live" => {
                live = true;
                args.remove(0);
            }
            "run" | "sim" => {
                args.remove(0);
            }
            _ => {}
        }
    }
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
            "--fast" => {}
            "--live" => live = true,
            "--serve" => serve = true,
            "--port" => {
                if let Some(v) = next(&mut i) {
                    port = v.parse().unwrap_or(port);
                }
            }
            "--bind" => {
                if let Some(v) = next(&mut i) {
                    bind = v;
                }
            }
            "--day-seconds" => {
                if let Some(v) = next(&mut i) {
                    day_seconds = v.parse().unwrap_or(day_seconds);
                }
            }
            "--corpus" => {
                if let Some(v) = next(&mut i) {
                    cfg.corpus = Some(PathBuf::from(v));
                }
            }
            "--scenario" => {
                if let Some(v) = next(&mut i) {
                    cfg.scenario = Some(PathBuf::from(v));
                }
            }
            "--pretrained" => {
                if let Some(v) = next(&mut i) {
                    cfg.pretrained = Some(PathBuf::from(v));
                }
            }
            "--no-pretrained" => cfg.no_pretrained = true,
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
    if serve {
        if let Err(e) = web::serve_forever(out.clone(), bind, port) {
            eprintln!("Server error: {e}");
            std::process::exit(1);
        }
        return;
    }
    let mut sim = match Simulation::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to start simulation: {e}");
            std::process::exit(1);
        }
    };
    if live {
        if let Err(e) = sim.start() {
            eprintln!("Simulation error: {e}");
            std::process::exit(1);
        }
        if let Err(e) = web::spawn(out.clone(), bind.clone(), port) {
            eprintln!("Could not start web server on {}:{}: {e}", bind, port);
            std::process::exit(1);
        }
        println!("Civis live on http://{}:{} (output {})", bind, port, out.display());
        let base_cfg = sim.cfg.clone();
        loop {
            match sim.poll_control() {
                Ok(true) => {
                    if let Err(e) = reset_world(&mut sim, &base_cfg, &out) {
                        eprintln!("Reset error: {e}");
                        std::process::exit(1);
                    }
                    if !sim_quiet(&sim) {
                        println!("day 0 — reset to seed {}", base_cfg.seed);
                    }
                    continue;
                }
                Ok(false) => {}
                Err(e) => {
                    eprintln!("Control error: {e}");
                }
            }
            if let Err(e) = sim.step() {
                eprintln!("Simulation error: {e}");
                std::process::exit(1);
            }
            if let Err(e) = sim.flush() {
                eprintln!("Output error: {e}");
                std::process::exit(1);
            }
            if !sim_quiet(&sim) {
                println!("day {} — {}", sim.day, crate::world::date_label(sim.day.saturating_sub(1)));
            }
            std::thread::sleep(std::time::Duration::from_secs_f64(day_seconds.max(0.01)));
        }
    }
    if let Err(e) = sim.run() {
        eprintln!("Simulation error: {e}");
        std::process::exit(1);
    }
    println!("\n{}", sim.summary());
    println!("Output: {}", out.display());
}

/// Rebuild the world from the seed (control-centre reset): archive current outputs, clear
/// directives, recreate the simulation and publish the day-0 state.
fn reset_world(sim: &mut Simulation, cfg: &simulation::Config, out: &std::path::Path) -> std::io::Result<()> {
    use std::fs;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let archive = out.join("archive").join(format!("reset-{stamp}"));
    fs::create_dir_all(&archive)?;
    for name in [
        "editions",
        "web",
        "journal.md",
        "events.jsonl",
        "opinion.jsonl",
        "politics.jsonl",
        "economy.jsonl",
        "regions.jsonl",
        "elections.jsonl",
        "learning.jsonl",
        "editor_learning.jsonl",
        "almanac.md",
        "profiles.md",
        control::DIRECTIVES_FILE,
    ] {
        let src = out.join(name);
        if src.exists() {
            let dst = archive.join(name);
            if dst.exists() {
                let _ = fs::remove_dir_all(&dst);
                let _ = fs::remove_file(&dst);
            }
            let _ = fs::rename(&src, &dst);
        }
    }
    let _ = fs::write(out.join(control::CONTROL_FILE), "");
    *sim = Simulation::new(cfg.clone())?;
    sim.start()?;
    sim.flush()?;
    Ok(())
}

fn sim_quiet(sim: &Simulation) -> bool {
    sim.cfg.quiet
}
