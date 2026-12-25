//! A small self-trained editor model: a 10→32→16→1 MLP that scores candidate stories
//! and learns online from how much readers actually engage with the stories it picked.
//! The hot path is allocation-free (stack activations, one Adam step per edition) so
//! the simulation runs several times faster.

use crate::rng::Rng;

pub const EDITOR_FEATURES: usize = 10;
const H1: usize = 32;
const H2: usize = 16;

#[derive(Clone)]
pub struct Selection {
    pub xs: Vec<[f32; EDITOR_FEATURES]>,
    pub probs: Vec<f32>,
    pub chosen: usize,
    pub chosen_global: usize,
}

pub struct EditorNet {
    w1: Vec<f32>,
    b1: Vec<f32>,
    w2: Vec<f32>,
    b2: Vec<f32>,
    w3: Vec<f32>,
    b3: f32,
    mw1: Vec<f32>,
    vw1: Vec<f32>,
    mb1: Vec<f32>,
    vb1: Vec<f32>,
    mw2: Vec<f32>,
    vw2: Vec<f32>,
    mb2: Vec<f32>,
    vb2: Vec<f32>,
    mw3: Vec<f32>,
    vw3: Vec<f32>,
    mb3: f32,
    vb3: f32,
    t: u32,
    lr: f32,
    pub baseline: f32,
    pub updates: u32,
    pub picks: u32,
    pub total_reward: f32,
}

fn adam_vec(w: &mut [f32], g: &[f32], m: &mut [f32], v: &mut [f32], lr: f32, b1c: f32, b2c: f32) {
    for i in 0..w.len() {
        m[i] = 0.9 * m[i] + 0.1 * g[i];
        v[i] = 0.999 * v[i] + 0.001 * g[i] * g[i];
        let mh = m[i] / b1c;
        let vh = v[i] / b2c;
        w[i] -= lr * mh / (vh.sqrt() + 1e-8);
    }
}

impl EditorNet {
    pub fn new(rng: &mut Rng) -> Self {
        let scale1 = (2.0 / EDITOR_FEATURES as f32).sqrt();
        let scale2 = (2.0 / H1 as f32).sqrt();
        let scale3 = (2.0 / H2 as f32).sqrt();
        let w1 = (0..H1 * EDITOR_FEATURES).map(|_| rng.gauss() * scale1).collect();
        let w2 = (0..H2 * H1).map(|_| rng.gauss() * scale2).collect();
        let w3 = (0..H2).map(|_| rng.gauss() * scale3 * 0.5).collect();
        Self {
            w1,
            b1: vec![0.0; H1],
            w2,
            b2: vec![0.0; H2],
            w3,
            b3: 0.0,
            mw1: vec![0.0; H1 * EDITOR_FEATURES],
            vw1: vec![0.0; H1 * EDITOR_FEATURES],
            mb1: vec![0.0; H1],
            vb1: vec![0.0; H1],
            mw2: vec![0.0; H2 * H1],
            vw2: vec![0.0; H2 * H1],
            mb2: vec![0.0; H2],
            vb2: vec![0.0; H2],
            mw3: vec![0.0; H2],
            vw3: vec![0.0; H2],
            mb3: 0.0,
            vb3: 0.0,
            t: 0,
            lr: 0.0015,
            baseline: 0.0,
            updates: 0,
            picks: 0,
            total_reward: 0.0,
        }
    }

    #[inline]
    fn hidden(&self, x: &[f32; EDITOR_FEATURES]) -> ([f32; H1], [f32; H2], f32) {
        let mut h1 = [0.0f32; H1];
        for o in 0..H1 {
            let mut s = self.b1[o];
            let base = o * EDITOR_FEATURES;
            for i in 0..EDITOR_FEATURES {
                s += self.w1[base + i] * x[i];
            }
            h1[o] = s.max(0.0);
        }
        let mut h2 = [0.0f32; H2];
        for o in 0..H2 {
            let mut s = self.b2[o];
            let base = o * H1;
            for i in 0..H1 {
                s += self.w2[base + i] * h1[i];
            }
            h2[o] = s.max(0.0);
        }
        let mut logit = self.b3;
        for i in 0..H2 {
            logit += self.w3[i] * h2[i];
        }
        (h1, h2, logit)
    }

    pub fn score(&self, x: &[f32; EDITOR_FEATURES]) -> f32 {
        self.hidden(x).2
    }

    /// Choose `k` distinct candidates, sequentially from a softmax over cached scores.
    pub fn select(
        &mut self,
        candidates: &[[f32; EDITOR_FEATURES]],
        k: usize,
        rng: &mut Rng,
    ) -> (Vec<usize>, Vec<Selection>) {
        let scores: Vec<f32> = candidates.iter().map(|x| self.score(x)).collect();
        let mut remaining: Vec<usize> = (0..candidates.len()).collect();
        let mut chosen_global = Vec::new();
        let mut selections = Vec::new();
        for _ in 0..k.min(remaining.len()) {
            let mut max = f32::NEG_INFINITY;
            for &gi in &remaining {
                if scores[gi] > max {
                    max = scores[gi];
                }
            }
            let mut exps = Vec::with_capacity(remaining.len());
            let mut sum = 0.0f32;
            for &gi in &remaining {
                let e = (scores[gi] - max).exp();
                exps.push(e);
                sum += e;
            }
            let sum = sum.max(1e-9);
            let probs: Vec<f32> = exps.iter().map(|e| e / sum).collect();
            let mut x = rng.f32();
            let mut local = probs.len() - 1;
            for (j, p) in probs.iter().enumerate() {
                x -= *p;
                if x <= 0.0 {
                    local = j;
                    break;
                }
            }
            let g = remaining[local];
            let xs: Vec<[f32; EDITOR_FEATURES]> =
                remaining.iter().map(|i| candidates[*i]).collect();
            selections.push(Selection {
                xs,
                probs,
                chosen: local,
                chosen_global: g,
            });
            chosen_global.push(g);
            remaining.remove(local);
        }
        self.picks += chosen_global.len() as u32;
        (chosen_global, selections)
    }

    /// One policy-gradient update for a whole edition: accumulate gradients across all
    /// slots and candidates, then apply a single Adam step.
    pub fn reinforce_batch(&mut self, sels: &[Selection], rewards: &[f32]) {
        self.t += 1;
        let t = self.t as f32;
        let b1c = 1.0 - 0.9f32.powf(t);
        let b2c = 1.0 - 0.999f32.powf(t);
        let mut gw1 = vec![0.0f32; self.w1.len()];
        let mut gb1 = vec![0.0f32; H1];
        let mut gw2 = vec![0.0f32; self.w2.len()];
        let mut gb2 = vec![0.0f32; H2];
        let mut gw3 = vec![0.0f32; H2];
        let mut gb3 = 0.0f32;
        for (si, sel) in sels.iter().enumerate() {
            let reward = rewards.get(si).copied().unwrap_or(0.0);
            let adv = (reward - self.baseline).clamp(-5.0, 5.0);
            self.baseline = 0.98 * self.baseline + 0.02 * reward;
            self.total_reward += reward;
            let nxs = sel.xs.len().max(1);
            let n = nxs as f32;
            // Gradients are dominated by the top candidates in the softmax; keeping the
            // chosen item plus the top 12 makes each daily update several times cheaper.
            let mut order: Vec<usize> = (0..nxs).collect();
            order.sort_by(|&a, &b| sel.probs[b].total_cmp(&sel.probs[a]));
            order.truncate(12);
            if !order.contains(&sel.chosen) {
                order.push(sel.chosen);
            }
            for &j in &order {
                let x = &sel.xs[j];
                let onehot = if j == sel.chosen { 1.0 } else { 0.0 };
                let dlogit = (sel.probs[j] - onehot) * adv / n;
                if dlogit.abs() < 1e-9 {
                    continue;
                }
                let (h1, h2, _) = self.hidden(x);
                gb3 += dlogit;
                for i in 0..H2 {
                    gw3[i] += dlogit * h2[i];
                }
                let mut dh1 = [0.0f32; H1];
                for o in 0..H2 {
                    if h2[o] <= 0.0 {
                        continue;
                    }
                    let d2 = dlogit * self.w3[o];
                    gb2[o] += d2;
                    let base2 = o * H1;
                    for k in 0..H1 {
                        gw2[base2 + k] += d2 * h1[k];
                        dh1[k] += d2 * self.w2[base2 + k];
                    }
                }
                for k in 0..H1 {
                    if h1[k] <= 0.0 {
                        continue;
                    }
                    let d1 = dh1[k];
                    gb1[k] += d1;
                    let base1 = k * EDITOR_FEATURES;
                    for i in 0..EDITOR_FEATURES {
                        gw1[base1 + i] += d1 * x[i];
                    }
                }
            }
            self.updates += 1;
        }
        let lr = self.lr;
        adam_vec(&mut self.w1, &gw1, &mut self.mw1, &mut self.vw1, lr, b1c, b2c);
        adam_vec(&mut self.b1, &gb1, &mut self.mb1, &mut self.vb1, lr, b1c, b2c);
        adam_vec(&mut self.w2, &gw2, &mut self.mw2, &mut self.vw2, lr, b1c, b2c);
        adam_vec(&mut self.b2, &gb2, &mut self.mb2, &mut self.vb2, lr, b1c, b2c);
        adam_vec(&mut self.w3, &gw3, &mut self.mw3, &mut self.vw3, lr, b1c, b2c);
        let g = gb3;
        self.mb3 = 0.9 * self.mb3 + 0.1 * g;
        self.vb3 = 0.999 * self.vb3 + 0.001 * g * g;
        self.b3 -= lr * (self.mb3 / b1c) / ((self.vb3 / b2c).sqrt() + 1e-8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_selects_distinct_and_learns() {
        let mut rng = Rng::new(77);
        let mut ed = EditorNet::new(&mut rng);
        let cands: Vec<[f32; 10]> = (0..10)
            .map(|i| {
                let mut x = [0.0f32; 10];
                x[0] = i as f32 / 10.0;
                x[1] = (i % 3) as f32;
                x
            })
            .collect();
        let (picked, sels) = ed.select(&cands, 3, &mut rng);
        assert_eq!(picked.len(), 3);
        let mut uniq = picked.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), 3);
        ed.reinforce_batch(&sels, &[1.0, 1.0, 1.0]);
        assert_eq!(ed.updates, 3);
    }

    #[test]
    fn editor_learning_prefers_rewarded_region() {
        let mut rng = Rng::new(91);
        let mut ed = EditorNet::new(&mut rng);
        let cands: Vec<[f32; 10]> = (0..10)
            .map(|i| {
                let mut x = [0.0f32; 10];
                x[0] = i as f32 / 10.0;
                x
            })
            .collect();
        for _ in 0..150 {
            let (picked, sels) = ed.select(&cands, 1, &mut rng);
            let rewards: Vec<f32> = picked
                .iter()
                .map(|&i| if cands[i][0] > 0.75 { 1.0 } else { -1.0 })
                .collect();
            ed.reinforce_batch(&sels, &rewards);
        }
        let scores: Vec<f32> = cands.iter().map(|x| ed.score(x)).collect();
        assert!(
            scores[9] > scores[0] + 0.5,
            "high features should score higher: {} vs {}",
            scores[9],
            scores[0]
        );
    }
}
