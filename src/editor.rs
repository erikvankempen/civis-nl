//! A small self-trained editor model: it scores candidate stories and learns online
//! from how many citizens actually read the stories it picked.

use crate::neural::Mlp;
use crate::rng::Rng;

pub const EDITOR_FEATURES: usize = 10;

#[derive(Clone)]
pub struct Selection {
    pub xs: Vec<[f32; EDITOR_FEATURES]>,
    pub probs: Vec<f32>,
    pub chosen: usize,
    pub chosen_global: usize,
}

pub struct EditorNet {
    pub net: Mlp,
    pub baseline: f32,
    pub updates: u32,
    pub picks: u32,
    pub total_reward: f32,
}

impl EditorNet {
    pub fn new(rng: &mut Rng) -> Self {
        Self {
            net: Mlp::new(&[EDITOR_FEATURES, 32, 16, 1], rng, 0.0015),
            baseline: 0.0,
            updates: 0,
            picks: 0,
            total_reward: 0.0,
        }
    }

    pub fn score(&self, x: &[f32; EDITOR_FEATURES]) -> f32 {
        self.net.predict(x).get(0).copied().unwrap_or(0.0)
    }

    /// Choose `k` distinct candidates, sequentially from a softmax over scores.
    pub fn select(
        &mut self,
        candidates: &[[f32; EDITOR_FEATURES]],
        k: usize,
        rng: &mut Rng,
    ) -> (Vec<usize>, Vec<Selection>) {
        let mut remaining: Vec<usize> = (0..candidates.len()).collect();
        let mut chosen_global = Vec::new();
        let mut selections = Vec::new();
        for _ in 0..k.min(remaining.len()) {
            let scores: Vec<f32> = remaining
                .iter()
                .map(|i| self.score(&candidates[*i]) / 1.0)
                .collect();
            let max = scores.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
            let exps: Vec<f32> = scores.iter().map(|s| (s - max).exp()).collect();
            let sum: f32 = exps.iter().sum::<f32>().max(1e-9);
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
            let xs: Vec<[f32; EDITOR_FEATURES]> = remaining
                .iter()
                .map(|i| candidates[*i])
                .collect();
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

    /// Online policy-gradient update from the attention a picked story received.
    pub fn reinforce(&mut self, sel: &Selection, reward: f32) {
        let adv = (reward - self.baseline).clamp(-5.0, 5.0);
        self.baseline = 0.98 * self.baseline + 0.02 * reward;
        self.total_reward += reward;
        // Sum gradients across the softmax candidates. Each backward_step applies Adam; we
        // scale by 1/n so the aggregate step stays modest.
        let n = sel.xs.len().max(1) as f32;
        for (j, x) in sel.xs.iter().enumerate() {
            let onehot = if j == sel.chosen { 1.0 } else { 0.0 };
            let d = (sel.probs[j] - onehot) * adv / n;
            self.net.backward_step(x, &[d]);
        }
        self.updates += 1;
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
        assert!(picked.len() < cands.len());
        let mut uniq = picked.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), 3);
        // Reward the chosen candidates strongly and update.
        for s in &sels {
            ed.reinforce(s, 1.0);
        }
        assert!(ed.updates == 3);
    }
}
