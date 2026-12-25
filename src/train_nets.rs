//! Neural-net pretraining for civis-nl (P5): deterministic MLP + Adam, dataset builders
//! for EconomyNet, AgendaNet and OpinionNet, and checkpoint/manifest writers.
//! Zero dependencies; f32; called from `train.rs`.

use std::fs;
use std::path::Path;

use crate::sha256_hex;

// =====================================================================================
// Deterministic RNG, CSV reader
// =====================================================================================

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_add(0x9e3779b97f4a7c15))
    }
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }
    fn sym(&mut self) -> f32 {
        self.f32() * 2.0 - 1.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n.max(1) as u64) as usize
    }
    fn shuffle(&mut self, v: &mut [usize]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }
}

fn read_csv(path: &Path) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header_line = lines.next().ok_or_else(|| format!("{}: empty", path.display()))?;
    let header = split_csv_line(header_line);
    let mut rows = Vec::new();
    for l in lines {
        let r = split_csv_line(l);
        if r.len() == header.len() {
            rows.push(r);
        }
    }
    Ok((header, rows))
}

pub fn split_csv_line(l: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    let mut chars = l.chars().peekable();
    while let Some(c) = chars.next() {
        if q {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    q = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            q = true;
        } else if c == ',' {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    out.push(cur);
    out
}

// =====================================================================================
// MLP with Adam
// =====================================================================================

#[derive(Clone)]
struct Layer {
    nin: usize,
    nout: usize,
    w: Vec<f32>,
    b: Vec<f32>,
    mw: Vec<f32>,
    vw: Vec<f32>,
    mb: Vec<f32>,
    vb: Vec<f32>,
}

#[derive(Clone)]
pub struct Mlp {
    layers: Vec<Layer>,
    lr: f32,
    t: u32,
}

impl Mlp {
    pub fn new(sizes: &[usize], rng: &mut Rng, lr: f32) -> Self {
        let mut layers = Vec::new();
        for k in 1..sizes.len() {
            let nin = sizes[k - 1];
            let nout = sizes[k];
            let scale = (2.0 / nin as f32).sqrt();
            let mut w = Vec::with_capacity(nin * nout);
            for _ in 0..nin * nout {
                w.push(rng.sym() * scale);
            }
            layers.push(Layer {
                nin,
                nout,
                w,
                b: vec![0.0; nout],
                mw: vec![0.0; nin * nout],
                vw: vec![0.0; nin * nout],
                mb: vec![0.0; nout],
                vb: vec![0.0; nout],
            });
        }
        Mlp { layers, lr, t: 0 }
    }

    pub fn params(&self) -> usize {
        self.layers.iter().map(|l| l.w.len() + l.b.len()).sum()
    }

    fn forward(&self, x: &[f32], cache: &mut Vec<Vec<f32>>) -> Vec<f32> {
        cache.clear();
        let mut a = x.to_vec();
        cache.push(a.clone());
        for (li, l) in self.layers.iter().enumerate() {
            let last = li == self.layers.len() - 1;
            let mut z = vec![0.0f32; l.nout];
            for o in 0..l.nout {
                let mut s = l.b[o];
                let row = &l.w[o * l.nin..(o + 1) * l.nin];
                for i in 0..l.nin {
                    s += row[i] * a[i];
                }
                z[o] = if last { s } else { s.max(0.0) };
            }
            a = z;
            cache.push(a.clone());
        }
        a
    }

    pub fn predict(&self, x: &[f32]) -> Vec<f32> {
        let mut cache = Vec::new();
        self.forward(x, &mut cache)
    }

    pub fn step(&mut self, batch: &[(Vec<f32>, Vec<f32>)], wd: f32) -> f32 {
        let mut gw: Vec<Vec<f32>> = self.layers.iter().map(|l| vec![0.0; l.w.len()]).collect();
        let mut gb: Vec<Vec<f32>> = self.layers.iter().map(|l| vec![0.0; l.b.len()]).collect();
        let mut loss = 0.0f32;
        let n = batch.len().max(1) as f32;
        for (x, y) in batch {
            let mut cache = Vec::new();
            let out = self.forward(x, &mut cache);
            let mut delta: Vec<f32> = out.iter().zip(y).map(|(o, t)| o - t).collect();
            for o in &delta {
                loss += o * o;
            }
            for li in (0..self.layers.len()).rev() {
                let l = &self.layers[li];
                let a_prev = &cache[li];
                for o in 0..l.nout {
                    let d = delta[o];
                    gb[li][o] += d;
                    let row = &mut gw[li][o * l.nin..(o + 1) * l.nin];
                    for i in 0..l.nin {
                        row[i] += d * a_prev[i];
                    }
                }
                if li > 0 {
                    let mut prev = vec![0.0f32; l.nin];
                    for o in 0..l.nout {
                        let d = delta[o];
                        let row = &l.w[o * l.nin..(o + 1) * l.nin];
                        for i in 0..l.nin {
                            prev[i] += row[i] * d;
                        }
                    }
                    for i in 0..l.nin {
                        if a_prev[i] <= 0.0 {
                            prev[i] = 0.0;
                        }
                    }
                    delta = prev;
                }
            }
        }
        self.t += 1;
        let b1 = 0.9f32;
        let b2 = 0.999f32;
        let eps = 1e-8f32;
        let bc1 = 1.0 - b1.powi(self.t as i32);
        let bc2 = 1.0 - b2.powi(self.t as i32);
        for (li, l) in self.layers.iter_mut().enumerate() {
            for k in 0..l.w.len() {
                let g = gw[li][k] / n + wd * l.w[k];
                l.mw[k] = b1 * l.mw[k] + (1.0 - b1) * g;
                l.vw[k] = b2 * l.vw[k] + (1.0 - b2) * g * g;
                let mhat = l.mw[k] / bc1;
                let vhat = l.vw[k] / bc2;
                l.w[k] -= self.lr * mhat / (vhat.sqrt() + eps);
            }
            for k in 0..l.b.len() {
                let g = gb[li][k] / n;
                l.mb[k] = b1 * l.mb[k] + (1.0 - b1) * g;
                l.vb[k] = b2 * l.vb[k] + (1.0 - b2) * g * g;
                let mhat = l.mb[k] / bc1;
                let vhat = l.vb[k] / bc2;
                l.b[k] -= self.lr * mhat / (vhat.sqrt() + eps);
            }
        }
        loss / (n * batch[0].1.len().max(1) as f32)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        let mut buf: Vec<u8> = Vec::new();
        buf.extend_from_slice(b"CVNL");
        buf.extend_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(&(self.layers.len() as u32).to_le_bytes());
        for l in &self.layers {
            buf.extend_from_slice(&(l.nin as u32).to_le_bytes());
            buf.extend_from_slice(&(l.nout as u32).to_le_bytes());
            for w in &l.w {
                buf.extend_from_slice(&w.to_le_bytes());
            }
            for b in &l.b {
                buf.extend_from_slice(&b.to_le_bytes());
            }
        }
        fs::write(path, &buf).map_err(|e| format!("{}: {}", path.display(), e))
    }
}

// =====================================================================================
// Datasets, training, metrics
// =====================================================================================

#[derive(Clone)]
struct Sample {
    x: Vec<f32>,
    y: Vec<f32>,
    date: String,
    split: u8,
}

struct Dataset {
    samples: Vec<Sample>,
    n_in: usize,
    n_out: usize,
    x_names: Vec<String>,
    y_names: Vec<String>,
    inputs: Vec<(String, String)>,
}

struct Fit {
    mlp: Mlp,
    x_mean: Vec<f32>,
    x_std: Vec<f32>,
    y_mean: Vec<f32>,
    y_std: Vec<f32>,
    val_mse: f32,
    test_mse: f32,
    test_mae: f32,
    epochs_run: u32,
}

fn mean_std(cols: &[Vec<f32>]) -> (Vec<f32>, Vec<f32>) {
    let n = cols.first().map(|c| c.len()).unwrap_or(0).max(1) as f32;
    let mut mean = Vec::new();
    let mut std = Vec::new();
    for c in cols {
        let m = c.iter().sum::<f32>() / n;
        let v = c.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / n;
        mean.push(m);
        std.push(v.sqrt().max(1e-6));
    }
    (mean, std)
}

fn mse_of(m: &Mlp, set: &[(Vec<f32>, Vec<f32>)]) -> f32 {
    if set.is_empty() {
        return f32::NAN;
    }
    let mut s = 0.0f32;
    for (x, y) in set {
        let p = m.predict(x);
        for (a, b) in p.iter().zip(y) {
            s += (a - b) * (a - b);
        }
    }
    s / (set.len() * set[0].1.len().max(1)) as f32
}

fn mae_of(m: &Mlp, set: &[(Vec<f32>, Vec<f32>)]) -> f32 {
    if set.is_empty() {
        return f32::NAN;
    }
    let mut s = 0.0f32;
    for (x, y) in set {
        let p = m.predict(x);
        for (a, b) in p.iter().zip(y) {
            s += (a - b).abs();
        }
    }
    s / (set.len() * set[0].1.len().max(1)) as f32
}

fn predict_orig(
    m: &Mlp,
    x: &[f32],
    x_mean: &[f32],
    x_std: &[f32],
    y_mean: &[f32],
    y_std: &[f32],
) -> Vec<f32> {
    let xn: Vec<f32> = x.iter()
        .enumerate()
        .map(|(i, v)| (v - x_mean[i]) / x_std[i])
        .collect();
    let pn = m.predict(&xn);
    pn.iter().enumerate().map(|(j, v)| v * y_std[j] + y_mean[j]).collect()
}

fn rank(v: &[f32]) -> Vec<f32> {
    let mut idx: Vec<usize> = (0..v.len()).collect();
    idx.sort_by(|a, b| v[*a].total_cmp(&v[*b]));
    let mut r = vec![0.0f32; v.len()];
    for (pos, i) in idx.iter().enumerate() {
        r[*i] = pos as f32;
    }
    r
}

pub fn pearson(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len() as f32;
    if a.len() < 2 {
        return f32::NAN;
    }
    let ma = a.iter().sum::<f32>() / n;
    let mb = b.iter().sum::<f32>() / n;
    let mut num = 0.0;
    let mut da = 0.0;
    let mut db = 0.0;
    for i in 0..a.len() {
        num += (a[i] - ma) * (b[i] - mb);
        da += (a[i] - ma) * (a[i] - ma);
        db += (b[i] - mb) * (b[i] - mb);
    }
    num / (da.sqrt() * db.sqrt() + 1e-9)
}

pub fn spearman(a: &[f32], b: &[f32]) -> f32 {
    pearson(&rank(a), &rank(b))
}

fn split_for(date: &str) -> u8 {
    if date <= "2023-12-31" {
        0
    } else if date <= "2024-12-31" {
        1
    } else {
        2
    }
}

fn fit(ds: &Dataset, hidden: &[usize], lr: f32, epochs: u32, batch: usize, seed: u64) -> Fit {
    let train: Vec<&Sample> = ds.samples.iter().filter(|s| s.split == 0).collect();
    let val: Vec<&Sample> = ds.samples.iter().filter(|s| s.split == 1).collect();
    let test: Vec<&Sample> = ds.samples.iter().filter(|s| s.split == 2).collect();
    let mut xcols = vec![Vec::with_capacity(train.len()); ds.n_in];
    let mut ycols = vec![Vec::with_capacity(train.len()); ds.n_out];
    for s in &train {
        for i in 0..ds.n_in {
            xcols[i].push(s.x[i]);
        }
        for j in 0..ds.n_out {
            ycols[j].push(s.y[j]);
        }
    }
    let (x_mean, x_std) = mean_std(&xcols);
    let (y_mean, y_std) = mean_std(&ycols);
    let norm = |s: &Sample| -> (Vec<f32>, Vec<f32>) {
        let x = s.x.iter().enumerate().map(|(i, v)| (v - x_mean[i]) / x_std[i]).collect();
        let y = s.y.iter().enumerate().map(|(j, v)| (v - y_mean[j]) / y_std[j]).collect();
        (x, y)
    };
    let train_n: Vec<(Vec<f32>, Vec<f32>)> = train.iter().map(|s| norm(s)).collect();
    let val_n: Vec<(Vec<f32>, Vec<f32>)> = val.iter().map(|s| norm(s)).collect();
    let test_n: Vec<(Vec<f32>, Vec<f32>)> = test.iter().map(|s| norm(s)).collect();

    let mut sizes = vec![ds.n_in];
    sizes.extend_from_slice(hidden);
    sizes.push(ds.n_out);
    let mut rng = Rng::new(seed ^ 0xa5a5_1234);
    let mut mlp = Mlp::new(&sizes, &mut rng, lr);
    let mut best = mlp.clone();
    let mut best_val = f32::INFINITY;
    let mut epochs_run = 0;
    let mut idx: Vec<usize> = (0..train_n.len()).collect();
    for epoch in 0..epochs {
        rng.shuffle(&mut idx);
        let mut k = 0;
        while k < idx.len() {
            let end = (k + batch).min(idx.len());
            let b: Vec<(Vec<f32>, Vec<f32>)> =
                idx[k..end].iter().map(|&i| train_n[i].clone()).collect();
            mlp.step(&b, 1e-4);
            k = end;
        }
        epochs_run = epoch + 1;
        let v = mse_of(&mlp, &val_n);
        if v.is_finite() && v < best_val {
            best_val = v;
            best = mlp.clone();
        }
    }
    let test_mse = mse_of(&best, &test_n);
    let test_mae = mae_of(&best, &test_n);
    Fit {
        mlp: best,
        x_mean,
        x_std,
        y_mean,
        y_std,
        val_mse: best_val,
        test_mse,
        test_mae,
        epochs_run,
    }
}

fn run_seeds(ds: &Dataset, hidden: &[usize], lr: f32, epochs: u32, batch: usize, base_seed: u64) -> Fit {
    let mut fits: Vec<Fit> = (0..5)
        .map(|k| fit(ds, hidden, lr, epochs, batch, base_seed + k as u64 * 101))
        .collect();
    let mut order: Vec<usize> = (0..fits.len()).collect();
    order.sort_by(|a, b| fits[*a].val_mse.total_cmp(&fits[*b].val_mse));
    let median = order[2];
    fits.swap_remove(median)
}

fn eval_series(set: &[&Sample], pred: &dyn Fn(&Sample) -> f32, j: usize) -> (f32, f32) {
    let mut se = 0.0;
    let mut ae = 0.0;
    for s in set {
        let e = pred(s) - s.y[j];
        se += e * e;
        ae += e.abs();
    }
    let n = set.len().max(1) as f32;
    ((se / n).sqrt(), ae / n)
}

fn write_manifest(
    out: &Path,
    name: &str,
    shape: &[usize],
    seed: u64,
    lr: f32,
    _epochs: u32,
    fr: &Fit,
    ds: &Dataset,
    metrics: &str,
    extra: &str,
) -> Result<(), String> {
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let bin = out.join(format!("{}.v1.bin", name));
    fr.mlp.write(&bin)?;
    let bytes = fs::read(&bin).map_err(|e| e.to_string())?;
    let hash = sha256_hex(&bytes);
    let inputs: Vec<String> = ds
        .inputs
        .iter()
        .map(|(p, h)| format!("{{\"path\":\"{}\",\"sha256\":\"{}\"}}", p, h))
        .collect();
    let fnum = |v: &[f32]| v.iter().map(|x| format!("{:.6}", x)).collect::<Vec<_>>().join(", ");
    let jstr = |v: &[String]| v.iter().map(|s| format!("\"{}\"", s)).collect::<Vec<_>>().join(", ");
    let manifest = format!(
        "{{\n  \"name\": \"{}\",\n  \"version\": 1,\n  \"shape\": [{}],\n  \"params\": {},\n  \"seed\": {},\n  \"lr\": {},\n  \"epochs_run\": {},\n  \"val_mse_norm\": {:.6},\n  \"test_mse_norm\": {:.6},\n  \"test_mae_norm\": {:.6},\n  \"x_names\": [{}],\n  \"y_names\": [{}],\n  \"x_mean\": [{}],\n  \"x_std\": [{}],\n  \"y_mean\": [{}],\n  \"y_std\": [{}],\n  \"weights_file\": \"{}.v1.bin\",\n  \"weights_sha256\": \"{}\",\n  \"train\": \"<=2023-12-31\",\n  \"validation\": \"2024\",\n  \"test\": \">=2025\",\n  \"inputs\": [{}],\n  \"notes\": \"{}\",\n  \"metrics\": {}\n}}\n",
        name,
        shape.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "),
        fr.mlp.params(),
        seed,
        lr,
        fr.epochs_run,
        fr.val_mse,
        fr.test_mse,
        fr.test_mae,
        jstr(&ds.x_names),
        jstr(&ds.y_names),
        fnum(&fr.x_mean),
        fnum(&fr.x_std),
        fnum(&fr.y_mean),
        fnum(&fr.y_std),
        name,
        hash,
        inputs.join(", "),
        extra,
        metrics
    );
    fs::write(out.join(format!("{}.v1.json", name)), manifest).map_err(|e| e.to_string())
}

// =====================================================================================
// EconomyNet
// =====================================================================================

const ECON_FEATURES: [&str; 13] = [
    "qoq_gdp_growth",
    "yoy_gdp_growth",
    "cpi_yoy",
    "unemployment_rate",
    "long_term_rate",
    "consumer_confidence",
    "producer_confidence",
    "house_price_yoy",
    "house_sales",
    "gov_balance",
    "gov_debt_emu",
    "bankruptcies",
    "employed_k",
];

fn quarter_of(date: &str) -> String {
    let y = &date[..4];
    let m: u32 = date[5..7].parse().unwrap_or(1);
    let qm = match m {
        1..=3 => "01",
        4..=6 => "04",
        7..=9 => "07",
        _ => "10",
    };
    format!("{}-{}-01", y, qm)
}

pub fn train_economy(data: &Path, out: &Path, seed: u64) -> Result<String, String> {
    let pivot = data.join("panel/econ_monthly.csv");
    let bytes = fs::read(&pivot).map_err(|e| e.to_string())?;
    let (h, rows) = read_csv(&pivot)?;
    let col = |n: &str| h.iter().position(|x| x == n).unwrap();
    let (cd, cf, cs, cv) = (col("date"), col("freq"), col("series"), col("value"));
    let mut map: std::collections::HashMap<String, std::collections::HashMap<String, Vec<f32>>> =
        Default::default();
    for r in &rows {
        if r[cf] != "M" && r[cf] != "Q" {
            continue;
        }
        let v: f32 = match r[cv].parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let q = quarter_of(&r[cd]);
        map.entry(r[cs].clone()).or_default().entry(q).or_default().push(v);
    }
    let mut quarters: Vec<String> = Vec::new();
    for y in 2003..=2026 {
        for m in ["01", "04", "07", "10"] {
            let q = format!("{}-{}-01", y, m);
            if q.as_str() <= "2026-07-01" {
                quarters.push(q);
            }
        }
    }
    let ns = ECON_FEATURES.len();
    let mut mat = vec![vec![f32::NAN; ns]; quarters.len()];
    for (s, name) in ECON_FEATURES.iter().enumerate() {
        let qmap = match map.get(*name) {
            Some(m) => m,
            None => return Err(format!("economy: missing series {}", name)),
        };
        for (qi, q) in quarters.iter().enumerate() {
            if let Some(vals) = qmap.get(q) {
                mat[qi][s] = vals.iter().sum::<f32>() / vals.len() as f32;
            }
        }
    }
    let n_targets = 12;
    let mut samples = Vec::new();
    for t in 3..quarters.len().saturating_sub(4) {
        let mut x = Vec::with_capacity(52);
        let mut ok = true;
        for lag in 0..4 {
            for s in 0..ns {
                let v = mat[t - lag][s];
                if !v.is_finite() {
                    ok = false;
                }
                x.push(v);
            }
        }
        let mut y = Vec::with_capacity(n_targets);
        for j in 0..n_targets {
            let now = mat[t][j];
            let fut = mat[t + 4][j];
            if !now.is_finite() || !fut.is_finite() {
                ok = false;
            }
            y.push(fut - now);
        }
        if !ok {
            continue;
        }
        let date = quarters[t + 4].clone();
        let split = split_for(&date);
        samples.push(Sample { x, y, date, split });
    }
    let mut x_names = Vec::new();
    for lag in 0..4 {
        for s in ECON_FEATURES.iter() {
            x_names.push(format!("{}_lag{}", s, lag));
        }
    }
    let ds = Dataset {
        samples,
        n_in: 52,
        n_out: n_targets,
        x_names,
        y_names: ECON_FEATURES[..12].iter().map(|s| format!("d4_{}", s)).collect(),
        inputs: vec![("panel/econ_monthly.csv".into(), sha256_hex(&bytes))],
    };
    // Rules baseline: damped reversion of each level to its train mean,
    //   base_change_j = kappa_j * (mu_j - level_j(t)),
    // fitted on the training split; the net learns the residual correction on top
    // (matches PLAN-NL 5.2 "rules produce baseline path, net adds error correction").
    let mut mu = vec![0.0f32; n_targets];
    let mut kappa = vec![0.0f32; n_targets];
    for j in 0..n_targets {
        let tr: Vec<&Sample> = ds.samples.iter().filter(|s| s.split == 0).collect();
        let m = tr.iter().map(|s| s.x[j]).sum::<f32>() / tr.len().max(1) as f32;
        let mut num = 0.0;
        let mut den = 0.0;
        for s in &tr {
            let gap = m - s.x[j];
            num += s.y[j] * gap;
            den += gap * gap;
        }
        mu[j] = m;
        kappa[j] = if den > 1e-9 { (num / den).clamp(0.0, 0.5) } else { 0.0 };
    }
    let base_change = |s: &Sample, j: usize| -> f32 { kappa[j] * (mu[j] - s.x[j]) };
    // Train on residuals y - base.
    let mut ds = ds;
    for s in ds.samples.iter_mut() {
        for j in 0..n_targets {
            s.y[j] -= base_change(s, j);
        }
    }
    let counts = |sp: u8| ds.samples.iter().filter(|s| s.split == sp).count();
    let fr = run_seeds(&ds, &[128, 64], 1e-3, 400, 16, seed);
    let mut phi = vec![0.0f32; n_targets];
    for j in 0..n_targets {
        let mut num = 0.0;
        let mut den = 0.0;
        for s in ds.samples.iter().filter(|s| s.split == 0) {
            // AR(1) comparison baseline on total change: phi from raw levels is not
            // available once residuals are stored, so approximate with y_total_t - base.
            let past = s.x[j] - s.x[ns + j];
            num += (s.y[j] + base_change(s, j)) * past;
            den += past * past;
        }
        phi[j] = if den > 1e-9 { num / den } else { 0.0 };
    }
    let hold: Vec<&Sample> = ds.samples.iter().filter(|s| s.split >= 1).collect();
    let test: Vec<&Sample> = ds.samples.iter().filter(|s| s.split == 2).collect();
    let val: Vec<&Sample> = ds.samples.iter().filter(|s| s.split == 1).collect();
    // Per-series shrinkage alpha fitted on 2024 validation: alpha = argmin ||alpha*p - y||^2.
    let mut alpha = vec![1.0f32; n_targets];
    for j in 0..n_targets {
        let mut num = 0.0;
        let mut den = 0.0;
        let mut yy = 0.0;
        for s in &val {
            let p = predict_orig(&fr.mlp, &s.x, &fr.x_mean, &fr.x_std, &fr.y_mean, &fr.y_std);
            let r = p[j];
            num += r * s.y[j];
            den += r * r;
            yy += s.y[j] * s.y[j];
        }
        // ridge-shrunk toward persistence (alpha=0): the 2024 validation window is only
        // four quarters, so the unshrunk optimum overfits.
        alpha[j] = if den > 1e-9 { (num / (den + 0.25 * yy)).clamp(0.0, 1.25) } else { 0.0 };
    }
    let mut rep = String::new();
    let mut rows_json = Vec::new();
    for j in 0..n_targets {
        let net_pred = |s: &Sample| -> f32 {
            let p = predict_orig(&fr.mlp, &s.x, &fr.x_mean, &fr.x_std, &fr.y_mean, &fr.y_std);
            base_change(s, j) + alpha[j] * p[j]
        };
        // eval_series compares pred against s.y[j] which is now the residual; add base.
        let net_y = |s: &Sample| -> f32 { net_pred(s) };
        let (net_rmse, net_mae) = {
            let total: Vec<Sample> = Vec::new();
            let _ = total;
            let mut se = 0.0f32;
            let mut ae = 0.0f32;
            for s in &hold {
                let e = net_y(s) - (s.y[j] + base_change(s, j));
                se += e * e;
                ae += e.abs();
            }
            let n = hold.len().max(1) as f32;
            ((se / n).sqrt(), ae / n)
        };
        let (t_rmse, _t_mae) = {
            let mut se = 0.0f32;
            for s in &test {
                let e = net_y(s) - (s.y[j] + base_change(s, j));
                se += e * e;
            }
            ((se / test.len().max(1) as f32).sqrt(), 0.0f32)
        };
        let (pers, _) = {
            let mut se = 0.0f32;
            for s in &hold {
                let e = -(s.y[j] + base_change(s, j));
                se += e * e;
            }
            ((se / hold.len().max(1) as f32).sqrt(), 0.0f32)
        };
        let (ar1, _) = {
            let mut se = 0.0f32;
            for s in &hold {
                let pred = phi[j] * (s.x[j] - s.x[ns + j]);
                let e = pred - (s.y[j] + base_change(s, j));
                se += e * e;
            }
            ((se / hold.len().max(1) as f32).sqrt(), 0.0f32)
        };
        let (pers_test, _) = {
            let mut se = 0.0f32;
            for s in &test {
                let e = -(s.y[j] + base_change(s, j));
                se += e * e;
            }
            ((se / test.len().max(1) as f32).sqrt(), 0.0f32)
        };
        let improve = 100.0 * (1.0 - net_rmse / pers.max(1e-9));
        let improve_ar1 = 100.0 * (1.0 - net_rmse / ar1.max(1e-9));
        rep.push_str(&format!(
            "  {:20} hold24-26 RMSE net {:.3} pers {:.3} ar1 {:.3} | test25-26 net {:.3} pers {:.3} | MAE net {:.3} | vs pers {:+.0}% vs ar1 {:+.0}%\n",
            ds.y_names[j], net_rmse, pers, ar1, t_rmse, pers_test, net_mae, improve, improve_ar1
        ));
        rows_json.push(format!(
            "{{\"series\":\"{}\",\"alpha\":{:.3},\"hold_rmse\":{:.4},\"hold_rmse_persistence\":{:.4},\"hold_rmse_ar1\":{:.4},\"test_rmse\":{:.4},\"test_rmse_persistence\":{:.4},\"test_mae\":{:.4},\"improve_pct\":{:.1},\"improve_vs_ar1_pct\":{:.1}}}",
            ds.y_names[j], alpha[j], net_rmse, pers, ar1, t_rmse, pers_test, net_mae, improve, improve_ar1
        ));
    }
    let metrics = format!(
        "{{\"n_train\":{},\"n_val\":{},\"n_test\":{},\"holdout\":\"2024-2026\",\"baselines\":[\"persistence\",\"ar1\"],\"mu\":[{}],\"kappa\":[{}],\"per_series\":[{}]}}",
        counts(0),
        counts(1),
        counts(2),
        mu.iter().map(|x| format!("{:.4}", x)).collect::<Vec<_>>().join(", "),
        kappa.iter().map(|x| format!("{:.4}", x)).collect::<Vec<_>>().join(", "),
        rows_json.join(", ")
    );
    write_manifest(
        out,
        "economy",
        &[52, 128, 64, 12],
        seed,
        fr.mlp.lr,
        fr.epochs_run,
        &fr,
        &ds,
        &metrics,
        "net predicts residual after a damped mean-reversion baseline (kappa*(mu-level)); targets are 4-quarter-ahead changes; features = 13 quarterly series x 4 lags",
    )?;
    Ok(format!(
        "EconomyNet (52-128-64-12, {} params, {} epochs, val_mse {:.4}, test_mse {:.4})\n{}",
        fr.mlp.params(),
        fr.epochs_run,
        fr.val_mse,
        fr.test_mse,
        rep
    ))
}

// =====================================================================================
// AgendaNet
// =====================================================================================

const TOPICS: [&str; 16] = [
    "tax", "welfare", "healthcare", "education", "pensions", "housing", "immigration",
    "integration", "climate", "agriculture", "defence", "law", "liberties", "regions",
    "data", "infrastructure",
];

pub fn train_agenda(data: &Path, out: &Path, seed: u64) -> Result<String, String> {
    let path = data.join("panel/news_daily.csv");
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&bytes).to_string();
    let mut by_day: std::collections::BTreeMap<String, (Vec<f32>, Vec<f32>)> = Default::default();
    for (i, line) in text.lines().enumerate() {
        if i == 0 || line.trim().is_empty() {
            continue;
        }
        let f = split_csv_line(line);
        if f.len() < 5 {
            continue;
        }
        let date = f[0].clone();
        if date.as_str() > "2025-03-14" {
            continue;
        }
        let topic: usize = f[1].parse().unwrap_or(99);
        if topic >= 16 {
            continue;
        }
        let tone: f32 = f[3].parse().unwrap_or(0.0);
        let share: f32 = f[4].parse().unwrap_or(0.0);
        let e = by_day.entry(date).or_insert_with(|| (vec![0.0; 16], vec![0.0; 16]));
        e.0[topic] = share;
        e.1[topic] = tone;
    }
    let days: Vec<(String, Vec<f32>, Vec<f32>)> = by_day.into_iter().map(|(d, (s, t))| (d, s, t)).collect();
    if days.len() < 30 {
        return Err("agenda: not enough daily rows".into());
    }
    let mut samples = Vec::new();
    let mut t = 6usize;
    while t + 8 <= days.len() {
        let date = days[t + 7].0.clone();
        if date.as_str() > "2025-03-14" {
            break;
        }
        let mut x = Vec::with_capacity(48);
        for k in 0..16 {
            x.push(days[t].1[k]);
        }
        for k in 0..16 {
            x.push(days[t].2[k]);
        }
        for k in 0..16 {
            let m = (t + 1 - 7..=t).map(|i| days[i].1[k]).sum::<f32>() / 7.0;
            x.push(m);
        }
        let mut y = Vec::with_capacity(32);
        for k in 0..16 {
            let m = (t + 1..=t + 7).map(|i| days[i].1[k]).sum::<f32>() / 7.0;
            y.push(m);
        }
        for k in 0..16 {
            let m = (t + 1..=t + 7).map(|i| days[i].2[k]).sum::<f32>() / 7.0;
            y.push(m);
        }
        let split = split_for(&date);
        samples.push(Sample { x, y, date, split });
        t += 1;
    }
    let mut x_names = Vec::new();
    for k in TOPICS {
        x_names.push(format!("share_{}", k));
    }
    for k in TOPICS {
        x_names.push(format!("tone_{}", k));
    }
    for k in TOPICS {
        x_names.push(format!("share7_{}", k));
    }
    let mut y_names = Vec::new();
    for k in TOPICS {
        y_names.push(format!("next7_share_{}", k));
    }
    for k in TOPICS {
        y_names.push(format!("next7_tone_{}", k));
    }
    let ds = Dataset {
        samples,
        n_in: 48,
        n_out: 32,
        x_names,
        y_names,
        inputs: vec![("panel/news_daily.csv".into(), sha256_hex(&bytes))],
    };
    let counts = |sp: u8| ds.samples.iter().filter(|s| s.split == sp).count();
    let fr = run_seeds(&ds, &[96, 64], 1e-3, 300, 32, seed);
    let mut sp_net = Vec::new();
    let mut sp_pers = Vec::new();
    let mut tone_net = Vec::new();
    let mut tone_pers = Vec::new();
    for s in ds.samples.iter().filter(|s| s.split == 2) {
        let p = predict_orig(&fr.mlp, &s.x, &fr.x_mean, &fr.x_std, &fr.y_mean, &fr.y_std);
        sp_net.push(spearman(&p[..16], &s.y[..16]));
        sp_pers.push(spearman(&s.x[..16], &s.y[..16]));
        tone_net.push(pearson(&p[16..], &s.y[16..]));
        tone_pers.push(pearson(&s.x[16..32], &s.y[16..]));
    }
    let avg = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    let metrics = format!(
        "{{\"n_train\":{},\"n_val\":{},\"n_test\":{},\"salience_spearman_test\":{:.3},\"salience_spearman_persistence\":{:.3},\"tone_pearson_test\":{:.3},\"tone_pearson_persistence\":{:.3}}}",
        counts(0),
        counts(1),
        counts(2),
        avg(&sp_net),
        avg(&sp_pers),
        avg(&tone_net),
        avg(&tone_pers)
    );
    write_manifest(
        out,
        "agenda",
        &[48, 96, 64, 32],
        seed,
        fr.mlp.lr,
        fr.epochs_run,
        &fr,
        &ds,
        &metrics,
        "32 outputs = next-7-day salience(16) + next-7-day tone(16); 48 inputs = share(16)+tone(16)+7-day share mean(16)",
    )?;
    Ok(format!(
        "AgendaNet (48-96-64-32, {} params, {} epochs, val_mse {:.4}, test_mse {:.4})\n  test salience spearman net {:.3} vs persistence {:.3}; tone pearson net {:.3} vs persistence {:.3}",
        fr.mlp.params(),
        fr.epochs_run,
        fr.val_mse,
        fr.test_mse,
        avg(&sp_net),
        avg(&sp_pers),
        avg(&tone_net),
        avg(&tone_pers)
    ))
}

// =====================================================================================
// OpinionNet (national party support)
// =====================================================================================

const PARTIES: [&str; 15] = [
    "VVD", "PVV", "CDA", "D66", "PRO", "JA21", "FvD", "BBB", "CU", "DENK", "PvdD", "SGP", "SP",
    "50PLUS", "Volt",
];

pub fn train_opinion(data: &Path, out: &Path, seed: u64) -> Result<String, String> {
    let path = data.join("panel/polls.csv");
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&bytes).to_string();
    let mut polls: std::collections::BTreeMap<(String, String), Vec<f32>> = Default::default();
    for (i, line) in text.lines().enumerate() {
        if i == 0 || line.trim().is_empty() {
            continue;
        }
        let f = split_csv_line(line);
        if f.len() < 7 {
            continue;
        }
        let date = f[1].clone();
        if date.as_str() < "2012-09-01" {
            continue;
        }
        let pollster = f[2].clone();
        let party = f[5].clone();
        let seats: f32 = match f[6].parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let pi = match PARTIES.iter().position(|p| *p == party) {
            Some(p) => p,
            None => continue,
        };
        let e = polls
            .entry((date, pollster))
            .or_insert_with(|| vec![0.0; 15]);
        e[pi] = seats;
    }
    let mut seq: Vec<(String, Vec<f32>)> = polls.into_iter().map(|((d, _p), s)| (d, s)).collect();
    seq.sort_by(|a, b| a.0.cmp(&b.0));
    let mut samples = Vec::new();
    for i in 1..seq.len() {
        let prev = &seq[i - 1].1;
        let cur = &seq[i].1;
        let sum_prev: f32 = prev.iter().sum();
        let sum_cur: f32 = cur.iter().sum();
        if !(110.0..=180.0).contains(&sum_prev) || !(110.0..=180.0).contains(&sum_cur) {
            continue;
        }
        let mut x = Vec::with_capacity(16);
        for p in 0..15 {
            x.push(prev[p] / 150.0);
        }
        x.push(0.5);
        let mut y = Vec::with_capacity(15);
        for p in 0..15 {
            y.push((cur[p] - prev[p]) / 150.0);
        }
        let date = seq[i].0.clone();
        let split = split_for(&date);
        samples.push(Sample { x, y, date, split });
    }
    let mut x_names: Vec<String> = PARTIES.iter().map(|p| format!("prev_{}", p)).collect();
    x_names.push("bias".into());
    let y_names: Vec<String> = PARTIES.iter().map(|p| format!("delta_{}", p)).collect();
    let ds = Dataset {
        samples,
        n_in: 16,
        n_out: 15,
        x_names,
        y_names,
        inputs: vec![("panel/polls.csv".into(), sha256_hex(&bytes))],
    };
    let counts = |sp: u8| ds.samples.iter().filter(|s| s.split == sp).count();
    let fr = run_seeds(&ds, &[64, 32], 1e-3, 600, 32, seed);
    // Per-party shrinkage alpha on 2024 validation for the delta prediction.
    let val_set: Vec<&Sample> = ds.samples.iter().filter(|s| s.split == 1).collect();
    let mut alpha = vec![0.0f32; 15];
    for j in 0..15 {
        let mut num = 0.0;
        let mut den = 0.0;
        let mut yy = 0.0;
        for s in &val_set {
            let p = predict_orig(&fr.mlp, &s.x, &fr.x_mean, &fr.x_std, &fr.y_mean, &fr.y_std);
            num += p[j] * s.y[j];
            den += p[j] * p[j];
            yy += s.y[j] * s.y[j];
        }
        alpha[j] = if den > 1e-9 { (num / (den + 0.25 * yy)).clamp(0.0, 1.25) } else { 0.0 };
    }
    let eval = |set: &Vec<&Sample>, use_net: bool| -> (f32, f32) {
        let mut se = 0.0;
        let mut n = 0u32;
        let mut all = 0.0;
        let mut all_n = 0u32;
        for s in set {
            let delta = if use_net {
                predict_orig(&fr.mlp, &s.x, &fr.x_mean, &fr.x_std, &fr.y_mean, &fr.y_std)
            } else {
                vec![0.0f32; 15]
            };
            for j in 0..15 {
                let prev = s.x[j] * 150.0;
                let actual = prev + s.y[j] * 150.0;
                let pred = prev + alpha[j] * delta[j] * 150.0;
                let e = (pred - actual).abs();
                all += e;
                all_n += 1;
                if actual >= 4.0 {
                    se += e;
                    n += 1;
                }
            }
        }
        (se / n.max(1) as f32, all / all_n.max(1) as f32)
    };
    let test_set: Vec<&Sample> = ds.samples.iter().filter(|s| s.split == 2).collect();
    let (net_mae, net_all) = eval(&test_set, true);
    let (pers_mae, pers_all) = eval(&test_set, false);
    let (net_val_mae, _) = eval(&val_set, true);
    let metrics = format!(
        "{{\"n_train\":{},\"n_val\":{},\"n_test\":{},\"test_mae_seats_ge4\":{:.3},\"test_mae_seats_all\":{:.3},\"persistence_mae_ge4\":{:.3},\"persistence_mae_all\":{:.3},\"val_mae_ge4\":{:.3},\"alpha\":[{}]}}",
        counts(0),
        counts(1),
        counts(2),
        net_mae,
        net_all,
        pers_mae,
        pers_all,
        net_val_mae,
        alpha.iter().map(|a| format!("{:.3}", a)).collect::<Vec<_>>().join(", ")
    );
    write_manifest(
        out,
        "opinion",
        &[16, 64, 32, 15],
        seed,
        fr.mlp.lr,
        fr.epochs_run,
        &fr,
        &ds,
        &metrics,
        "predicts poll-to-poll seat delta with per-party shrink alpha fitted on 2024 val; 16 inputs = prev poll shares(15)+bias",
    )?;
    Ok(format!(
        "OpinionNet (16-64-32-15, {} params, {} epochs, val_mse {:.4}, test_mse {:.4})\n  test MAE seats (parties>=4) net {:.3} vs persistence {:.3}; all parties net {:.3} vs {:.3}; val MAE {:.3}",
        fr.mlp.params(),
        fr.epochs_run,
        fr.val_mse,
        fr.test_mse,
        net_mae,
        pers_mae,
        net_all,
        pers_all,
        net_val_mae
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mlp_learns_linear_function() {
        let mut rng = Rng::new(3);
        let mut m = Mlp::new(&[2, 8, 1], &mut rng, 0.01);
        let batch: Vec<(Vec<f32>, Vec<f32>)> = (0..16)
            .map(|k| {
                let a = k as f32 / 16.0;
                let b = 1.0 - a;
                (vec![a, b], vec![2.0 * a - 1.0])
            })
            .collect();
        let mut last = f32::INFINITY;
        for _ in 0..600 {
            last = m.step(&batch, 0.0);
        }
        assert!(last < 0.01, "linear fit loss {}", last);
        let p = m.predict(&[1.0, 0.0]);
        assert!((p[0] - 1.0).abs() < 0.2, "prediction {}", p[0]);
    }

    #[test]
    fn rank_and_correlation() {
        assert!((spearman(&[0.0, 1.0, 2.0], &[0.0, 2.0, 5.0]) - 1.0).abs() < 1e-5);
        assert!((pearson(&[1.0, 2.0, 3.0], &[3.0, 2.0, 1.0]) + 1.0).abs() < 1e-5);
        assert!(pearson(&[1.0, 2.0], &[1.0, 2.0]).is_finite());
    }

    #[test]
    fn csv_parsing_handles_quotes() {
        let row = split_csv_line("2027-01-01,tax,3,-0.2,0.1,\"Headline, with comma\"");
        assert_eq!(row.len(), 6);
        assert_eq!(row[5], "Headline, with comma");
    }
}
