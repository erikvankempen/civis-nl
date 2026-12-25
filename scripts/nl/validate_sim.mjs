// Validation harness for P6: run the NL simulation across seeds (365 days) with and
// without pretrained checkpoints, and report the simulation gates.
// Usage: node scripts/nl/validate_sim.mjs [--days 365] [--pop 1000] [--seeds 1,2,3,4,5]
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((acc, a, i, arr) => {
    if (a.startsWith("--")) acc.push([a.slice(2), arr[i + 1]]);
    return acc;
  }, []),
);
const days = Number(args.days || 365);
const pop = Number(args.pop || 1000);
const seeds = String(args.seeds || "1,2,3,4,5").split(",").map(Number);
const outRoot = "runs/validate";
fs.mkdirSync(outRoot, { recursive: true });

function run(seed, pretrained) {
  const out = path.join(outRoot, `${pretrained ? "pt" : "base"}-s${seed}`);
  const cli = ["./target/release/civis", "--seed", String(seed), "--days", String(days), "--population", String(pop), "--quiet", "--out", out, "--corpus", "data/nl/corpus/headlines_nl.tsv"];
  if (!pretrained) cli.push("--no-pretrained");
  execFileSync(cli[0], cli.slice(1), { stdio: "ignore" });
  const lines = (f) => fs.readFileSync(path.join(out, f), "utf8").trim().split("\n").filter(Boolean).map((l) => JSON.parse(l));
  const pol = lines("politics.jsonl");
  const op = lines("opinion.jsonl");
  const approvals = pol.map((r) => r.approval);
  const last = op[op.length - 1];
  const s = last.support;
  // effective number of parties (seat-weighted approximation from support shares)
  const enp = 1 / s.reduce((a, x) => a + x * x, 0);
  const minShare = Math.min(...s);
  const maxShare = Math.max(...s);
  const lastPol = pol[pol.length - 1];
  return {
    seed,
    pretrained,
    days,
    approval_min: +Math.min(...approvals).toFixed(1),
    approval_max: +Math.max(...approvals).toFixed(1),
    approval_last: +approvals[approvals.length - 1].toFixed(1),
    enp: +enp.toFixed(2),
    min_share: +minShare.toFixed(3),
    max_share: +maxShare.toFixed(3),
    turnout: +(last.turnout * 100).toFixed(1),
    govt_alive: lastPol.govt === 1,
    bills_passed: lastPol.bills_passed,
    bills_failed: lastPol.bills_failed,
  };
}

const rows = [];
for (const seed of seeds) {
  rows.push(run(seed, true));
  rows.push(run(seed, false));
}
const summary = { generated_at: new Date().toISOString(), days, population: pop, runs: rows };
fs.writeFileSync(path.join(outRoot, "sim_validation.json"), JSON.stringify(summary, null, 2));
const pt = rows.filter((r) => r.pretrained);
const base = rows.filter((r) => !r.pretrained);
const agg = (rs, k) => rs.reduce((a, r) => a + r[k], 0) / rs.length;
for (const [name, rs] of [["pretrained", pt], ["baseline", base]]) {
  console.log(
    `${name}: approval ${Math.min(...rs.map((r) => r.approval_min))}–${Math.max(...rs.map((r) => r.approval_max))} ` +
      `(mean last ${agg(rs, "approval_last").toFixed(1)}), ENP ${agg(rs, "enp").toFixed(2)}, ` +
      `turnout ${agg(rs, "turnout").toFixed(1)}%, max share ${Math.max(...rs.map((r) => r.max_share)).toFixed(2)}, ` +
      `govt alive ${rs.filter((r) => r.govt_alive).length}/${rs.length}, bills ${agg(rs, "bills_passed").toFixed(0)}/${agg(rs, "bills_failed").toFixed(0)}`,
  );
}
console.log(JSON.stringify(rows, null, 1));
