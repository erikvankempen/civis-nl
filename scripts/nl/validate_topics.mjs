// Re-score the 200-headline validation sample with the current topic lexicon.
// Usage: node scripts/nl/validate_topics.mjs
import fs from "node:fs";
import { classifyTopic, TOPICS } from "./topics.mjs";

const P = "data/nl/panel/topic_validation_200.json";
const sample = JSON.parse(fs.readFileSync(P, "utf8"));
if (sample.some((x) => x.label_topic === null || x.label_topic === undefined))
  throw new Error("labels missing in " + P);

let correct = 0;
const perClass = {};
for (const x of sample) {
  x.predicted_topic = classifyTopic(x.title);
  if (x.label_topic === null) continue;
  const ok = x.predicted_topic === x.label_topic;
  if (ok) correct++;
  const k = x.label_topic;
  perClass[k] ||= { n: 0, correct: 0 };
  perClass[k].n++;
  if (ok) perClass[k].correct++;
}
const acc = correct / sample.length;
const summary = {
  n: sample.length,
  accuracy: +acc.toFixed(3),
  correct,
  per_label: Object.fromEntries(
    Object.entries(perClass).map(([k, v]) => [
      k === "-1" ? "none" : TOPICS[Number(k)]?.slug || k,
      { n: v.n, correct: v.correct },
    ]),
  ),
  errors: sample
    .filter((x) => x.predicted_topic !== x.label_topic)
    .map((x) => ({ id: x.id, pred: x.predicted_topic, label: x.label_topic, title: x.title })),
};
fs.writeFileSync("data/nl/panel/topic_validation.json", JSON.stringify(summary, null, 2));
fs.writeFileSync(P, JSON.stringify(sample, null, 1));
console.log(`accuracy ${(acc * 100).toFixed(1)}% (${correct}/${sample.length})`);
console.log("errors:", summary.errors.length, summary.errors.map((e) => `${e.id}:${e.pred}->${e.label}`).join(", "));
if (acc < 0.85) process.exitCode = 1;
