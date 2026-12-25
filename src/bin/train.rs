//! `civis-nl-train` — offline dataset verification and model training entry point.
//!
//! Zero external dependencies, deterministic, f32. P0 only verifies the dataset
//! manifest (paths + sha256); the per-net trainers land in P5.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[path = "../train_nets.rs"]
mod nets;

#[path = "../sha256.rs"]
mod sha256;
pub use sha256::sha256_hex;

/// Extract a JSON string field value from one flat manifest line.
fn json_str<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{}\"", key);
    let i = line.find(&pat)?;
    let rest = &line[i + pat.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let after = after.strip_prefix('"')?;
    let end = after.find('"')?;
    Some(&after[..end])
}

struct Entry {
    path: String,
    sha256: String,
}

fn read_manifest(path: &Path) -> Result<Vec<Entry>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let p = json_str(line, "path").ok_or_else(|| format!("line {}: missing path", n + 1))?;
        let h = json_str(line, "sha256")
            .ok_or_else(|| format!("line {}: missing sha256", n + 1))?;
        out.push(Entry {
            path: p.to_string(),
            sha256: h.to_string(),
        });
    }
    Ok(out)
}

fn verify(manifest: &Path, base: &Path) -> Result<(usize, usize), String> {
    let entries = read_manifest(manifest)?;
    let mut ok = 0;
    let mut bad = 0;
    for e in &entries {
        let p = base.join(&e.path);
        match fs::read(&p) {
            Ok(bytes) => {
                let got = sha256_hex(&bytes);
                if got == e.sha256 {
                    ok += 1;
                } else {
                    bad += 1;
                    eprintln!("HASH MISMATCH {}: manifest {} got {}", e.path, e.sha256, got);
                }
            }
            Err(err) => {
                bad += 1;
                eprintln!("MISSING {}: {}", e.path, err);
            }
        }
    }
    Ok((ok, bad))
}

const USAGE: &str = "\
civis-nl-train — dataset verification and offline training for civis-nl

USAGE:
    train --data DIR [--check] [--offline] [--config nl] [--net NAME|all] [--seed N] [--out DIR]

  --data DIR     data root (contains manifest.jsonl, raw/, panel/, models/)
  --out DIR      checkpoint directory (default DIR/models)
  --check        verify manifest paths and sha256 hashes, then exit
  --offline      never fetch; only rebuild from raw/ (default in v1)
  --config       scenario config (nl)
  --net          net to train (economy|agenda|opinion|all)
  --seed N       base seed (default 7; trains 5 seeds and keeps the median val MSE)
";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{}", USAGE);
        return ExitCode::SUCCESS;
    }
    let mut data = PathBuf::from("data/nl");
    let mut out: Option<PathBuf> = None;
    let mut check = false;
    let mut net = String::new();
    let mut config = "nl".to_string();
    let mut seed = 7u64;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--data" => {
                i += 1;
                data = PathBuf::from(args.get(i).cloned().unwrap_or_default());
            }
            "--out" => {
                i += 1;
                out = Some(PathBuf::from(args.get(i).cloned().unwrap_or_default()));
            }
            "--check" => check = true,
            "--offline" => {}
            "--net" => {
                i += 1;
                net = args.get(i).cloned().unwrap_or_default();
            }
            "--config" => {
                i += 1;
                config = args.get(i).cloned().unwrap_or_default();
            }
            "--seed" => {
                i += 1;
                seed = args
                    .get(i)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(7);
            }
            other => {
                eprintln!("unknown argument: {}\n\n{}", other, USAGE);
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    let manifest = data.join("manifest.jsonl");
    let out_dir = out.unwrap_or_else(|| data.join("models"));
    match verify(&manifest, &data) {
        Ok((ok, bad)) => {
            println!(
                "manifest: {} entries ok, {} failed (config {}, seed {})",
                ok, bad, config, seed
            );
            if bad > 0 {
                return ExitCode::from(1);
            }
            if check {
                return ExitCode::SUCCESS;
            }
            if net.is_empty() {
                eprintln!("no --net given (economy|agenda|opinion|all)");
                return ExitCode::from(2);
            }
            let nets_to_run: Vec<&str> = match net.as_str() {
                "all" => vec!["economy", "agenda", "opinion"],
                "economy" | "agenda" | "opinion" => vec![net.as_str()],
                other => {
                    eprintln!(
                        "unknown or not-yet-built net: {} (available: economy, agenda, opinion, all)",
                        other
                    );
                    return ExitCode::from(2);
                }
            };
            let mut failed = false;
            for n in nets_to_run {
                let r = match n {
                    "economy" => nets::train_economy(&data, &out_dir, seed),
                    "agenda" => nets::train_agenda(&data, &out_dir, seed),
                    "opinion" => nets::train_opinion(&data, &out_dir, seed),
                    _ => unreachable!(),
                };
                match r {
                    Ok(msg) => println!("{}\n", msg),
                    Err(e) => {
                        eprintln!("{} training failed: {}", n, e);
                        failed = true;
                    }
                }
            }
            if failed {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(e) => {
            eprintln!("manifest error: {}", e);
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(&vec![b'a'; 1000]),
            "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
        );
    }

    #[test]
    fn manifest_field_parsing() {
        let line = r#"{"path":"raw/cbs/x.csv","sha256":"deadbeef","licence":"CC0"}"#;
        assert_eq!(json_str(line, "path"), Some("raw/cbs/x.csv"));
        assert_eq!(json_str(line, "sha256"), Some("deadbeef"));
        assert_eq!(json_str(line, "missing"), None);
    }
}
