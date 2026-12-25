//! Neural layer: MLPs with Adam, policy-gradient party nets, supervised forecast nets.

use crate::parties::Party;
use crate::rng::Rng;
use crate::world::{CHAMBER_SEATS, NPARTIES, NISSUES};

pub const PARTY_FEATURES: usize = 24;

#[derive(Clone)]
pub struct Layer {
    pub inp: usize,
    pub out: usize,
    pub w: Vec<f32>,
    pub b: Vec<f32>,
    pub mw: Vec<f32>,
    pub vw: Vec<f32>,
    pub mb: Vec<f32>,
    pub vb: Vec<f32>,
}

impl Layer {
    fn new(inp: usize, out: usize, rng: &mut Rng) -> Self {
        let scale = (2.0 / inp as f32).sqrt();
        let w = (0..out * inp).map(|_| rng.gauss() * scale).collect();
        Self {
            inp,
            out,
            w,
            b: vec![0.0; out],
            mw: vec![0.0; out * inp],
            vw: vec![0.0; out * inp],
            mb: vec![0.0; out],
            vb: vec![0.0; out],
        }
    }
}

#[derive(Clone)]
pub struct Mlp {
    pub layers: Vec<Layer>,
    pub t: u32,
    pub lr: f32,
}

impl Mlp {
    pub fn new(sizes: &[usize], rng: &mut Rng, lr: f32) -> Self {
        let mut layers = Vec::new();
        for i in 1..sizes.len() {
            layers.push(Layer::new(sizes[i - 1], sizes[i], rng));
        }
        Self { layers, t: 0, lr }
    }

    /// Forward pass; returns activations (including input) and pre-activations.
    pub fn forward(&self, x: &[f32]) -> (Vec<Vec<f32>>, Vec<Vec<f32>>) {
        let mut acts = vec![x.to_vec()];
        let mut zs = Vec::new();
        let mut cur = x.to_vec();
        for (li, layer) in self.layers.iter().enumerate() {
            let mut z = vec![0.0f32; layer.out];
            for o in 0..layer.out {
                let mut sum = layer.b[o];
                let base = o * layer.inp;
                for i in 0..layer.inp {
                    sum += layer.w[base + i] * cur[i];
                }
                z[o] = sum;
            }
            let is_last = li + 1 == self.layers.len();
            let a: Vec<f32> = z
                .iter()
                .map(|v| if is_last { *v } else { v.max(0.0) })
                .collect();
            zs.push(z);
            acts.push(a.clone());
            cur = a;
        }
        (acts, zs)
    }

    pub fn predict(&self, x: &[f32]) -> Vec<f32> {
        self.forward(x).0.last().cloned().unwrap_or_default()
    }

    /// Analytic gradients for MSE-style loss given d_loss/d_output.
    pub fn gradients(&self, x: &[f32], d_out: &[f32]) -> (Vec<Vec<f32>>, Vec<Vec<f32>>) {
        let (acts, zs) = self.forward(x);
        let mut dws = Vec::with_capacity(self.layers.len());
        let mut dbs = Vec::with_capacity(self.layers.len());
        let mut delta = d_out.to_vec();
        for l in (0..self.layers.len()).rev() {
            let layer = &self.layers[l];
            let a_prev = &acts[l];
            let mut dw = vec![0.0f32; layer.out * layer.inp];
            let mut db = vec![0.0f32; layer.out];
            for o in 0..layer.out {
                db[o] = delta[o];
                let base = o * layer.inp;
                for i in 0..layer.inp {
                    dw[base + i] = delta[o] * a_prev[i];
                }
            }
            if l > 0 {
                let mut dprev = vec![0.0f32; layer.inp];
                for o in 0..layer.out {
                    let base = o * layer.inp;
                    for i in 0..layer.inp {
                        dprev[i] += layer.w[base + i] * delta[o];
                    }
                }
                let z_prev = &zs[l - 1];
                for i in 0..dprev.len() {
                    if z_prev[i] <= 0.0 {
                        dprev[i] = 0.0;
                    }
                }
                delta = dprev;
            }
            dws.push(dw);
            dbs.push(db);
        }
        dws.reverse();
        dbs.reverse();
        (dws, dbs)
    }

    /// Backprop d_loss/d_output and apply one Adam step.
    pub fn backward_step(&mut self, x: &[f32], d_out: &[f32]) {
        let (dws, dbs) = self.gradients(x, d_out);
        // Validate the gradient orientation: apply the Adam step.
        self.t += 1;
        let t = self.t as f32;
        let beta1 = 0.9f32;
        let beta2 = 0.999f32;
        let eps = 1e-8f32;
        let b1c = 1.0 - beta1.powf(t);
        let b2c = 1.0 - beta2.powf(t);
        let lr = self.lr;
        for (l, layer) in self.layers.iter_mut().enumerate() {
            let dw = &dws[l];
            let db = &dbs[l];
            for i in 0..layer.w.len() {
                layer.mw[i] = beta1 * layer.mw[i] + (1.0 - beta1) * dw[i];
                layer.vw[i] = beta2 * layer.vw[i] + (1.0 - beta2) * dw[i] * dw[i];
                let mh = layer.mw[i] / b1c;
                let vh = layer.vw[i] / b2c;
                layer.w[i] -= lr * mh / (vh.sqrt() + eps);
            }
            for i in 0..layer.b.len() {
                layer.mb[i] = beta1 * layer.mb[i] + (1.0 - beta1) * db[i];
                layer.vb[i] = beta2 * layer.vb[i] + (1.0 - beta2) * db[i] * db[i];
                let mh = layer.mb[i] / b1c;
                let vh = layer.vb[i] / b2c;
                layer.b[i] -= lr * mh / (vh.sqrt() + eps);
            }
        }
    }

    /// Supervised step for a single-output regression net; returns squared error.
    pub fn learn_regression(&mut self, x: &[f32], target: f32) -> f32 {
        let pred = self.predict(x)[0];
        let err = pred - target;
        self.backward_step(x, &[2.0 * err]);
        err * err
    }
}

pub fn softmax(logits: &[f32]) -> Vec<f32> {
    let max = logits.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = logits.iter().map(|l| (l - max).exp()).collect();
    let sum: f32 = exps.iter().sum::<f32>().max(1e-9);
    exps.into_iter().map(|e| e / sum).collect()
}

pub fn sample_categorical(probs: &[f32], rng: &mut Rng) -> usize {
    let mut x = rng.f32();
    for (i, p) in probs.iter().enumerate() {
        x -= *p;
        if x <= 0.0 {
            return i;
        }
    }
    probs.len().saturating_sub(1)
}

#[derive(Clone)]
pub struct PolicyNet {
    pub net: Mlp,
}

impl PolicyNet {
    pub fn new(hidden: &[usize], actions: usize, rng: &mut Rng, lr: f32) -> Self {
        let mut sizes = vec![PARTY_FEATURES];
        sizes.extend_from_slice(hidden);
        sizes.push(actions);
        Self {
            net: Mlp::new(&sizes, rng, lr),
        }
    }

    pub fn decide(&self, x: &[f32], rng: &mut Rng) -> (usize, f32) {
        let logits = self.net.predict(x);
        let probs = softmax(&logits);
        let action = sample_categorical(&probs, rng);
        (action, probs[action].max(1e-9).ln())
    }

    pub fn reinforce(&mut self, x: &[f32], action: usize, advantage: f32) {
        let logits = self.net.predict(x);
        let probs = softmax(&logits);
        let adv = advantage.clamp(-5.0, 5.0);
        let d_out: Vec<f32> = probs
            .iter()
            .enumerate()
            .map(|(i, p)| (p - if i == action { 1.0 } else { 0.0 }) * adv)
            .collect();
        self.net.backward_step(x, &d_out);
    }
}

#[derive(Clone)]
pub struct PartyNets {
    pub focus: PolicyNet,
    pub tone: PolicyNet,
    pub baseline: f32,
    pub updates: u32,
    pub last_focus: usize,
    pub last_tone: usize,
    pub last_x: Vec<f32>,
}

impl PartyNets {
    pub fn new(rng: &mut Rng, lr: f32) -> Self {
        Self {
            focus: PolicyNet::new(&[96, 64], NISSUES, rng, lr),
            tone: PolicyNet::new(&[96, 64], 5, rng, lr),
            baseline: 0.0,
            updates: 0,
            last_focus: 0,
            last_tone: 0,
            last_x: vec![0.0; PARTY_FEATURES],
        }
    }

    pub fn decide(&mut self, x: &[f32], rng: &mut Rng) -> (usize, usize, f32, f32) {
        let (f, lf) = self.focus.decide(x, rng);
        let (t, lt) = self.tone.decide(x, rng);
        self.last_focus = f;
        self.last_tone = t;
        self.last_x = x.to_vec();
        (f, t, lf, lt)
    }

    pub fn learn(&mut self, reward: f32) {
        let adv = reward - self.baseline;
        self.baseline = 0.98 * self.baseline + 0.02 * reward;
        let x = self.last_x.clone();
        self.focus.reinforce(&x, self.last_focus, adv);
        self.tone.reinforce(&x, self.last_tone, adv * 0.6);
        self.updates += 1;
    }
}

pub const TONES: [&str; 5] = ["hopeful", "serious", "angry", "fearful", "competent"];

/// Features for a party's campaign strategy decision.
#[allow(clippy::too_many_arguments)]
pub fn party_features(
    parties: &[Party],
    idx: usize,
    approval: f32,
    growth: f32,
    inflation: f32,
    unemployment: f32,
    press_freedom: f32,
    democracy: f32,
    days_to_election: f32,
    in_campaign: bool,
    senate_share: f32,
) -> Vec<f32> {
    let mut x = vec![0.0f32; PARTY_FEATURES];
    for p in 0..NPARTIES {
        x[p] = parties[p].poll;
    }
    let p = &parties[idx];
    x[7] = p.seats as f32 / CHAMBER_SEATS as f32;
    x[8] = if p.in_government { 1.0 } else { 0.0 };
    x[9] = if p.is_pm { 1.0 } else { 0.0 };
    x[10] = approval / 100.0;
    x[11] = growth * 10.0;
    x[12] = inflation * 10.0;
    x[13] = unemployment * 10.0;
    x[14] = press_freedom / 100.0;
    x[15] = democracy / 100.0;
    x[16] = p.trait_charisma;
    x[17] = p.trait_competence;
    x[18] = p.trait_integrity;
    x[19] = p.trait_authority;
    x[20] = p.trait_energy;
    x[21] = (days_to_election / 1460.0).clamp(0.0, 1.0);
    x[22] = if in_campaign { 1.0 } else { 0.0 };
    x[23] = senate_share.clamp(0.0, 1.0);
    x
}

/// A small supervised regional forecast net: predicts change in government trust.
#[derive(Clone)]
pub struct ForecastNet {
    pub net: Mlp,
    pub last_prediction: f32,
    pub updates: u32,
    pub last_mse: f32,
}

impl ForecastNet {
    pub fn new(rng: &mut Rng) -> Self {
        Self {
            net: Mlp::new(&[10, 24, 1], rng, 0.002),
            last_prediction: 0.0,
            updates: 0,
            last_mse: 0.0,
        }
    }

    pub fn predict(&self, x: &[f32]) -> f32 {
        self.net.predict(x).get(0).copied().unwrap_or(0.0)
    }

    pub fn learn(&mut self, x: &[f32], target: f32) -> f32 {
        self.updates += 1;
        self.last_mse = self.net.learn_regression(x, target);
        self.last_mse
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_matches_finite_difference() {
        let mut rng = Rng::new(3);
        let net = Mlp::new(&[3, 4, 2], &mut rng, 0.01);
        let x = [0.4f32, -0.3, 0.8];
        let target = [0.2f32, -0.5];
        let pred = net.predict(&x);
        let d_out = [pred[0] - target[0], pred[1] - target[1]];
        let (dws, _) = net.gradients(&x, &d_out);
        let eps = 1e-3f32;
        for layer_i in 0..net.layers.len() {
            for widx in 0..net.layers[layer_i].w.len().min(8) {
                let mut plus = net.clone();
                let mut minus = net.clone();
                plus.layers[layer_i].w[widx] += eps;
                minus.layers[layer_i].w[widx] -= eps;
                let loss = |n: &Mlp| {
                    let p = n.predict(&x);
                    0.5 * ((p[0] - target[0]).powi(2) + (p[1] - target[1]).powi(2))
                };
                let num = (loss(&plus) - loss(&minus)) / (2.0 * eps);
                let ana = dws[layer_i][widx];
                assert!((num - ana).abs() < 2e-3, "grad mismatch {} vs {}", num, ana);
            }
        }
    }

    #[test]
    fn supervised_learning_reduces_error() {
        let mut rng = Rng::new(9);
        let mut net = Mlp::new(&[2, 8, 1], &mut rng, 0.01);
        let x = [0.5f32, 0.2];
        let mut first = 0.0;
        let mut last = 0.0;
        for i in 0..200 {
            let e = net.learn_regression(&x, 1.0);
            if i == 0 {
                first = e;
            }
            last = e;
        }
        assert!(last < first, "error should fall: {} -> {}", first, last);
    }

    #[test]
    fn policy_reinforce_moves_action_probability() {
        let mut rng = Rng::new(5);
        let mut p = PolicyNet::new(&[8], 4, &mut rng, 0.05);
        let x = vec![0.3f32; PARTY_FEATURES];
        let before = softmax(&p.net.predict(&x))[2];
        for _ in 0..30 {
            p.reinforce(&x, 2, 1.0);
        }
        let after = softmax(&p.net.predict(&x))[2];
        assert!(after > before, "chosen action probability should rise");
    }
}
