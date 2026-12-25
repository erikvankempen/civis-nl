//! Checkpoint loader for pretrained civis-nl nets (P5 artifacts in data/nl/models).
//! Format: CVNL v1 binary + JSON manifest (see data/nl/panel/features.json).

use std::fs;
use std::path::{Path, PathBuf};

use crate::scenario::{parse, Json};
use crate::sha256::sha256_hex;

#[derive(Clone)]
pub struct SavedNet {
    pub name: String,
    pub shape: Vec<usize>,
    pub layers: Vec<(usize, usize, Vec<f32>, Vec<f32>)>,
    pub x_mean: Vec<f32>,
    pub x_std: Vec<f32>,
    pub y_mean: Vec<f32>,
    pub y_std: Vec<f32>,
    pub sha256: String,
    pub manifest: Json,
}

fn arr_f32(j: &Json, key: &str) -> Result<Vec<f32>, String> {
    let a = j.get(key).and_then(|v| v.as_arr()).ok_or(format!("manifest missing {}", key))?;
    a.iter().map(|v| v.as_f64().map(|x| x as f32).ok_or("non-numeric array".to_string())).collect()
}

impl SavedNet {
    pub fn load(dir: &Path, name: &str) -> Result<SavedNet, String> {
        let bin_path = dir.join(format!("{}.v1.bin", name));
        let man_path = dir.join(format!("{}.v1.json", name));
        let bytes = fs::read(&bin_path).map_err(|e| format!("{}: {}", bin_path.display(), e))?;
        let text = fs::read_to_string(&man_path).map_err(|e| format!("{}: {}", man_path.display(), e))?;
        let manifest = parse(&text)?;
        let expect_sha = manifest.str("weights_sha256").ok_or("manifest missing weights_sha256")?;
        let got = sha256_hex(&bytes);
        if got != expect_sha {
            return Err(format!("{}: weights sha mismatch ({} != {})", name, got, expect_sha));
        }
        if &bytes[..4] != b"CVNL" {
            return Err(format!("{}: bad magic", name));
        }
        let u32at = |i: usize| -> u32 {
            u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]])
        };
        let version = u32at(4);
        if version != 1 {
            return Err(format!("{}: unsupported version {}", name, version));
        }
        let n_layers = u32at(8) as usize;
        let mut off = 12usize;
        let mut layers = Vec::with_capacity(n_layers);
        let mut shape = Vec::new();
        for _ in 0..n_layers {
            let nin = u32at(off) as usize;
            let nout = u32at(off + 4) as usize;
            off += 8;
            if shape.is_empty() {
                shape.push(nin);
            }
            shape.push(nout);
            let mut w = Vec::with_capacity(nin * nout);
            for _ in 0..nin * nout {
                let v = f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
                w.push(v);
                off += 4;
            }
            let mut b = Vec::with_capacity(nout);
            for _ in 0..nout {
                let v = f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
                b.push(v);
                off += 4;
            }
            layers.push((nin, nout, w, b));
        }
        if off != bytes.len() {
            return Err(format!("{}: trailing bytes {}", name, bytes.len() - off));
        }
        Ok(SavedNet {
            name: name.to_string(),
            shape,
            layers,
            x_mean: arr_f32(&manifest, "x_mean")?,
            x_std: arr_f32(&manifest, "x_std")?,
            y_mean: arr_f32(&manifest, "y_mean")?,
            y_std: arr_f32(&manifest, "y_std")?,
            sha256: got,
            manifest,
        })
    }

    pub fn params(&self) -> usize {
        self.layers.iter().map(|(_, _, w, b)| w.len() + b.len()).sum()
    }

    fn forward(&self, x: &[f32]) -> Vec<f32> {
        let mut a = x.to_vec();
        for (li, (nin, nout, w, b)) in self.layers.iter().enumerate() {
            let last = li == self.layers.len() - 1;
            let mut z = vec![0.0f32; *nout];
            for o in 0..*nout {
                let mut s = b[o];
                let row = &w[o * *nin..(o + 1) * *nin];
                for i in 0..*nin {
                    s += row[i] * a[i];
                }
                z[o] = if last { s } else { s.max(0.0) };
            }
            a = z;
        }
        a
    }

    /// Predict in original units (inputs are raw, un-normalised features).
    pub fn predict(&self, x: &[f32]) -> Vec<f32> {
        if x.len() != self.x_mean.len() {
            return vec![f32::NAN; self.y_mean.len()];
        }
        let xn: Vec<f32> = x.iter()
            .enumerate()
            .map(|(i, v)| (v - self.x_mean[i]) / self.x_std[i])
            .collect();
        let p = self.forward(&xn);
        p.iter().enumerate().map(|(j, v)| v * self.y_std[j] + self.y_mean[j]).collect()
    }
}

#[derive(Default)]
pub struct NetBank {
    pub economy: Option<SavedNet>,
    pub agenda: Option<SavedNet>,
    pub opinion: Option<SavedNet>,
    pub dir: PathBuf,
}

impl NetBank {
    /// Load every checkpoint present in `dir` (missing ones are fine).
    pub fn load_dir(dir: &Path) -> NetBank {
        let mut bank = NetBank { dir: dir.to_path_buf(), ..Default::default() };
        for name in ["economy", "agenda", "opinion"] {
            if dir.join(format!("{}.v1.bin", name)).exists() {
                match SavedNet::load(dir, name) {
                    Ok(n) => match name {
                        "economy" => bank.economy = Some(n),
                        "agenda" => bank.agenda = Some(n),
                        "opinion" => bank.opinion = Some(n),
                        _ => {}
                    },
                    Err(e) => eprintln!("pretrained: skipping {} ({})", name, e),
                }
            }
        }
        bank
    }

    pub fn is_empty(&self) -> bool {
        self.economy.is_none() && self.agenda.is_none() && self.opinion.is_none()
    }

    pub fn hashes(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for n in [&self.economy, &self.agenda, &self.opinion].into_iter().flatten() {
            out.push((n.name.clone(), n.sha256.clone()));
        }
        out
    }
}

/// EconomyNet extras from its manifest: per-series shrink alpha, baseline mu and kappa.
pub fn economy_extras(net: &SavedNet) -> Option<(Vec<f32>, Vec<f32>, Vec<f32>)> {
    let m = net.manifest.get("metrics")?;
    let mu = arr_f32(m, "mu").ok()?;
    let kappa = arr_f32(m, "kappa").ok()?;
    let per = m.get("per_series")?.as_arr()?;
    let mut alpha = Vec::new();
    for r in per {
        alpha.push(r.num("alpha")? as f32);
    }
    if alpha.len() == 12 && mu.len() == 12 && kappa.len() == 12 {
        Some((alpha, mu, kappa))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_checkpoints_if_present() {
        let dir = Path::new("data/nl/models");
        if !dir.join("economy.v1.bin").exists() {
            return;
        }
        let bank = NetBank::load_dir(dir);
        let e = bank.economy.expect("economy checkpoint");
        assert_eq!(e.shape, vec![52, 128, 64, 12]);
        assert_eq!(e.params(), 15820);
        assert_eq!(e.x_mean.len(), 52);
        assert_eq!(e.y_mean.len(), 12);
        let (alpha, mu, kappa) = economy_extras(&e).expect("economy extras");
        assert_eq!(alpha.len(), 12);
        assert!(mu.iter().all(|v| v.is_finite()));
        assert!(kappa.iter().all(|v| *v >= 0.0));
        // deterministic forward pass in original units
        let x = vec![1.0f32; 52];
        let p1 = e.predict(&x);
        let p2 = e.predict(&x);
        assert_eq!(p1, p2);
        assert!(p1.iter().all(|v| v.is_finite()));
        if dir.join("agenda.v1.bin").exists() {
            let a = bank.agenda.expect("agenda checkpoint");
            assert_eq!(a.shape, vec![48, 96, 64, 32]);
            let p = a.predict(&vec![0.0f32; 48]);
            assert_eq!(p.len(), 32);
        }
    }
}
