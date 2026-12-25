//! Tiny std-only HTTP server and the web front end for a running Civis world.

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

pub fn spawn(run_dir: PathBuf, bind: String, port: u16) -> std::io::Result<()> {
    let listener = TcpListener::bind((bind.as_str(), port))?;
    thread::spawn(move || {
        for stream in listener.incoming() {
            if let Ok(mut s) = stream {
                let dir = run_dir.clone();
                thread::spawn(move || {
                    let _ = handle(&mut s, &dir);
                });
            }
        }
    });
    Ok(())
}

pub fn serve_forever(run_dir: PathBuf, bind: String, port: u16) -> std::io::Result<()> {
    let listener = TcpListener::bind((bind.as_str(), port))?;
    eprintln!("Serving Civis at http://{}:{} (run dir {})", bind, port, run_dir.display());
    for stream in listener.incoming() {
        if let Ok(mut s) = stream {
            let dir = run_dir.clone();
            let _ = handle(&mut s, &dir);
        }
    }
    Ok(())
}

fn read_file(path: &PathBuf) -> Option<String> {
    fs::read_to_string(path).ok()
}

fn handle(stream: &mut TcpStream, run_dir: &PathBuf) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf)?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let first = req.lines().next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path_raw = parts.next().unwrap_or("/");
    let path = path_raw.split('?').next().unwrap_or("/");
    if method != "GET" && method != "HEAD" {
        return respond(stream, 405, "text/plain", "method not allowed");
    }
    let (status, ctype, body): (u16, &str, String) = match path {
        "/" | "/index.html" => (200, "text/html; charset=utf-8", INDEX_HTML.to_string()),
        "/health" => (200, "text/plain", "ok".to_string()),
        "/api/state" => match read_file(&run_dir.join("web/state.json")) {
            Some(s) => (200, "application/json", s),
            None => (200, "application/json", "{\"starting\":true}".to_string()),
        },
        "/api/edition" => match read_file(&run_dir.join("web/edition.html")) {
            Some(s) => (200, "text/html; charset=utf-8", s),
            None => (200, "text/html; charset=utf-8", "<p>The first edition is being prepared.</p>".to_string()),
        },
        "/api/opinion" => match read_file(&run_dir.join("opinion.jsonl")) {
            Some(s) => (200, "application/x-ndjson", s),
            None => (404, "text/plain", "no data yet".to_string()),
        },
        "/api/politics" => match read_file(&run_dir.join("politics.jsonl")) {
            Some(body) => (200, "application/json", body),
            None => (404, "text/plain", "politics log not written yet".to_string()),
        },
        "/api/economy" => match read_file(&run_dir.join("economy.jsonl")) {
            Some(body) => (200, "application/json", body),
            None => (404, "text/plain", "economy log not written yet".to_string()),
        },
        "/api/regions-history" => match read_file(&run_dir.join("regions.jsonl")) {
            Some(body) => (200, "application/json", body),
            None => (404, "text/plain", "regional log not written yet".to_string()),
        },
        "/api/events" => match read_file(&run_dir.join("events.jsonl")) {
            Some(s) => (200, "application/x-ndjson", s),
            None => (404, "text/plain", "no data yet".to_string()),
        },
        "/api/elections" => match read_file(&run_dir.join("elections.jsonl")) {
            Some(s) => (200, "application/x-ndjson", s),
            None => (404, "text/plain", "no data yet".to_string()),
        },
        "/api/journal" => match read_file(&run_dir.join("journal.md")) {
            Some(s) => (200, "text/plain; charset=utf-8", s),
            None => (404, "text/plain", "no journal yet".to_string()),
        },
        "/api/edition.md" => match read_file(&run_dir.join("journal.md")) {
            _ => match read_file(&run_dir.join("web/edition.md")) {
                Some(s) => (200, "text/plain; charset=utf-8", s),
                None => (404, "text/plain", "no edition yet".to_string()),
            },
        },
        _ => (404, "text/plain", "not found".to_string()),
    };
    respond(stream, status, ctype, &body)
}

fn respond(stream: &mut TcpStream, status: u16, ctype: &str, body: &str) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        status,
        reason,
        ctype,
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()
}

/// A small markdown renderer for the Gazette editions (headings, bold, hr, quotes, paragraphs).
pub fn markdown_to_html(md: &str) -> String {
    let mut out = String::new();
    let mut in_para = false;
    let mut in_list = false;
    for line in md.lines() {
        let l = line.trim_end();
        if l.starts_with("# ") {
            if in_para { out.push_str("</p>\n"); in_para = false; }
            out.push_str(&format!("<h1>{}</h1>\n", inline(&l[2..])));
        } else if l.starts_with("## ") {
            if in_para { out.push_str("</p>\n"); in_para = false; }
            out.push_str(&format!("<h2>{}</h2>\n", inline(&l[3..])));
        } else if l.starts_with("### ") {
            if in_para { out.push_str("</p>\n"); in_para = false; }
            out.push_str(&format!("<h3>{}</h3>\n", inline(&l[4..])));
        } else if l.trim() == "---" {
            if in_para { out.push_str("</p>\n"); in_para = false; }
            if in_list { out.push_str("</ul>\n"); in_list = false; }
            out.push_str("<hr>\n");
        } else if l.starts_with("> ") {
            if in_para { out.push_str("</p>\n"); in_para = false; }
            out.push_str(&format!("<blockquote>{}</blockquote>\n", inline(&l[2..])));
        } else if l.starts_with("- ") {
            if in_para { out.push_str("</p>\n"); in_para = false; }
            if !in_list { out.push_str("<ul>\n"); in_list = true; }
            out.push_str(&format!("<li>{}</li>\n", inline(&l[2..])));
        } else if l.trim().is_empty() {
            if in_para { out.push_str("</p>\n"); in_para = false; }
            if in_list { out.push_str("</ul>\n"); in_list = false; }
        } else {
            if in_list { out.push_str("</ul>\n"); in_list = false; }
            if !in_para { out.push_str("<p>"); in_para = true; } else { out.push(' '); }
            out.push_str(&inline(l));
        }
    }
    if in_para { out.push_str("</p>\n"); }
    if in_list { out.push_str("</ul>\n"); }
    out
}

fn inline(s: &str) -> String {
    let esc = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut out = String::new();
    let mut bold = false;
    let mut italic = false;
    let bytes: Vec<char> = esc.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == '*' && i + 1 < bytes.len() && bytes[i + 1] == '*' {
            bold = !bold;
            out.push_str(if bold { "<strong>" } else { "</strong>" });
            i += 2;
            continue;
        }
        if bytes[i] == '*' {
            italic = !italic;
            out.push_str(if italic { "<em>" } else { "</em>" });
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    if bold { out.push_str("</strong>"); }
    if italic { out.push_str("</em>"); }
    out
}

pub const INDEX_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>De Civis Gazette — live</title>
<style>
:root{--paper:#f5f0e6;--ink:#191712;--muted:#6b6255;--rule:#cbbfa9;--red:#9b1c1c;}
*{box-sizing:border-box}
body{margin:0;background:var(--paper);color:var(--ink);font-family:Georgia,'Times New Roman',serif;line-height:1.5}
.wrap{max-width:1100px;margin:0 auto;padding:18px 20px 60px}
header{border-bottom:3px double var(--ink);text-align:center;padding:10px 0 12px}
.mast{font-size:52px;letter-spacing:1px;font-weight:700;line-height:1.02;margin:0}
.sub{font-family:system-ui,sans-serif;font-size:12px;color:var(--muted);margin-top:6px;letter-spacing:.12em;text-transform:uppercase}
nav.tabs{display:flex;justify-content:center;gap:6px;margin:14px 0 4px;flex-wrap:wrap;font-family:system-ui,sans-serif}
nav.tabs a{text-decoration:none;color:var(--muted);font-size:12px;letter-spacing:.12em;text-transform:uppercase;padding:8px 14px;border-bottom:3px solid transparent}
nav.tabs a.active{color:var(--ink);border-bottom-color:var(--red);font-weight:700}
nav.tabs a:hover{color:var(--ink)}
section.tab[hidden]{display:none}
.kicker{font-family:system-ui,sans-serif;font-size:12px;letter-spacing:.14em;text-transform:uppercase;color:var(--red);margin:16px 0 4px}
.grid{display:grid;grid-template-columns:2fr 1fr;gap:28px;margin-top:18px}
@media(max-width:820px){.grid{grid-template-columns:1fr}.mast{font-size:36px}}
h1.lead{font-size:38px;line-height:1.08;margin:4px 0 8px}
@media(max-width:820px){h1.lead{font-size:28px}}
.dek{font-size:19px;color:#2b261d;margin:0 0 14px}
.body{font-size:17px;white-space:pre-wrap}
.pill{display:inline-block;font-family:system-ui,sans-serif;font-size:11px;letter-spacing:.06em;text-transform:uppercase;border:1px solid var(--rule);padding:2px 8px;border-radius:99px;color:var(--muted);margin-right:6px}
.card{border-top:2px solid var(--ink);padding-top:10px;margin-bottom:22px}
.card h2{font-family:system-ui,sans-serif;font-size:12px;letter-spacing:.14em;text-transform:uppercase;margin:0 0 10px;color:var(--muted)}
.card h3{font-family:system-ui,sans-serif;font-size:11px;letter-spacing:.1em;text-transform:uppercase;margin:0 0 6px;color:var(--muted)}
.stats{display:grid;grid-template-columns:1fr 1fr;gap:10px;font-family:system-ui,sans-serif}
.stat{border:1px solid var(--rule);padding:8px 10px;background:rgba(255,255,255,.35)}
.stat b{display:block;font-size:22px;font-family:Georgia,serif;font-weight:600}
.stat span{font-size:11px;text-transform:uppercase;letter-spacing:.08em;color:var(--muted)}
.stat.mini b{font-size:18px}
.bar{display:flex;align-items:center;gap:8px;margin:5px 0;font-family:system-ui,sans-serif;font-size:12px}
.bar .nm{width:42px;font-weight:600;flex:none}
.bar .nm.wide{width:108px;font-weight:500;color:#3a342a}
.bar .track{flex:1;height:12px;background:#e6ddcd}
.bar .fill{height:12px;display:block}
.bar .pc{width:46px;text-align:right;color:var(--muted);flex:none}
.info-btn{flex:none;border:1px solid var(--rule);background:transparent;color:var(--muted);width:20px;height:20px;padding:0;border-radius:50%;cursor:pointer;display:inline-flex;align-items:center;justify-content:center;line-height:1}
.info-btn:hover,.info-btn:focus-visible{color:var(--red);border-color:var(--red);outline:none}
.info-btn svg{width:14px;height:14px;display:block}
.modal{position:fixed;inset:0;background:rgba(25,23,18,.55);display:flex;align-items:center;justify-content:center;padding:16px;z-index:50}
.modal[hidden]{display:none}
.sheet{background:var(--paper);border:2px solid var(--ink);max-width:500px;width:100%;padding:20px 18px 16px;position:relative;max-height:92vh;overflow:auto}
.sheet h3{margin:0 0 2px;font-size:24px;line-height:1.15}
.sheet .leader{font-family:system-ui,sans-serif;font-size:12px;color:var(--muted);margin-bottom:6px}
.modal-close{position:absolute;top:8px;right:10px;border:0;background:transparent;font-size:26px;line-height:1;color:var(--muted);cursor:pointer;padding:2px 6px}
.modal-close:hover{color:var(--ink)}
.compass{width:100%;max-width:380px;display:block;margin:10px auto 6px}
.spec-line{font-family:system-ui,sans-serif;font-size:13px;margin:6px 0}
.spec-line b{font-weight:600}
.spec-hint{font-family:system-ui,sans-serif;font-size:11px;color:var(--muted);margin-top:8px}
.party-pill{display:inline-block;font-family:system-ui,sans-serif;font-size:11px;font-weight:700;color:#fff;padding:2px 8px;border-radius:99px;margin-right:6px;vertical-align:middle}
.small{font-family:system-ui,sans-serif;font-size:12px;color:var(--muted)}
.news li{margin:0 0 10px;padding-bottom:10px;border-bottom:1px dotted var(--rule)}
.news{list-style:none;padding:0;margin:0}
.news b{font-size:16px}
.news p{margin:2px 0 0;font-family:system-ui,sans-serif;font-size:13px;color:#3a342a}
svg{display:block}
.spark{width:100%;height:78px;background:rgba(255,255,255,.35);border:1px solid var(--rule);margin:4px 0}
.spark.small{height:56px}
.edition{border-top:3px double var(--ink);margin-top:28px;padding-top:16px}
.edition h1{font-size:42px;text-align:center;letter-spacing:1px;margin:0 0 4px}
.edition h2{text-align:center;font-family:system-ui,sans-serif;font-size:12px;letter-spacing:.14em;text-transform:uppercase;color:var(--muted);margin:0 0 16px}
.edition h3{font-size:26px;margin:18px 0 6px}
.edition blockquote{border-left:3px solid var(--red);margin:12px 0;padding:6px 14px;background:rgba(155,28,28,.05)}
.edition p{margin:10px 0}
.edition hr{border:0;border-top:1px solid var(--rule);margin:18px 0}
.blank{border:2px dashed var(--red);padding:14px;text-align:center;font-family:system-ui,sans-serif;font-size:13px;color:var(--red);margin:14px 0}
.kpi-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(210px,1fr));gap:12px}
.kpi{border:1px solid var(--rule);padding:10px 12px;background:rgba(255,255,255,.35);font-family:system-ui,sans-serif}
.kpi-label{font-size:11px;text-transform:uppercase;letter-spacing:.08em;color:var(--muted)}
.kpi-val{font-family:Georgia,serif;font-size:26px;font-weight:600;line-height:1.15;margin:2px 0}
.kpi-val.huge{font-size:44px}
.kpi-delta{font-size:12px;margin-bottom:4px}
.up{color:#2e7d32}.down{color:#9b1c1c}.flat{color:var(--muted)}
.big-row{display:flex;gap:20px;align-items:flex-start;justify-content:space-between;flex-wrap:wrap;margin-bottom:8px}
.big-row .grow{flex:1;min-width:220px}
.poll-row{display:grid;grid-template-columns:48px 1fr 56px 62px 62px 44px;gap:6px;align-items:center;font-family:system-ui,sans-serif;font-size:12px;padding:5px 0;border-bottom:1px dotted var(--rule)}
.poll-row.poll-head{font-size:10px;text-transform:uppercase;letter-spacing:.06em;color:var(--muted);border-bottom:1px solid var(--rule)}
.poll-row .party{font-weight:700;display:flex;align-items:center;gap:5px}
.swatch{width:9px;height:9px;display:inline-block;border-radius:2px;flex:none}
.poll-bar{display:flex;align-items:center;gap:8px;min-width:0}
.poll-bar .track{flex:1;height:11px;background:#e6ddcd;display:block}
.poll-bar .fill{height:11px;display:block}
.poll-bar .pp{width:42px;text-align:right;color:var(--ink);flex:none}
.poll-row .col{text-align:right;font-variant-numeric:tabular-nums}
.poll-row .col-note{font-size:10px;color:var(--muted);text-align:right}
@media(max-width:640px){.poll-row{grid-template-columns:40px 1fr 46px 48px 48px 32px;font-size:11px;gap:4px}.poll-bar .pp{width:36px}}
.reg-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(310px,1fr));gap:18px}
.reg-card{border-top:2px solid var(--ink);padding-top:10px}
.reg-card h3{font-family:Georgia,serif;font-size:22px;text-transform:none;letter-spacing:0;color:var(--ink);margin:0 0 2px}
.reg-kpis{display:grid;grid-template-columns:1fr 1fr 1fr;gap:7px;font-family:system-ui,sans-serif;margin:10px 0}
.reg-kpis .stat{padding:6px 8px}
.reg-kpis .stat b{font-size:18px}
.reg-kpis .stat span{font-size:9px}
.cmp-group{margin-bottom:12px}
.cmp-group .bar .track{height:10px}
.cmp-group .bar .fill{height:10px}
.footer{font-family:system-ui,sans-serif;font-size:11px;color:var(--muted);margin-top:30px;text-align:center}
</style>
</head>
<body>
<div class="wrap">
<header>
  <div class="mast">De Civis Gazette</div>
  <div class="sub" id="sub">Live from the Republic of Civis</div>
</header>
<nav class="tabs" id="tabs">
  <a href="#gazette" data-tab="gazette">Gazette</a>
  <a href="#dashboard" data-tab="dashboard">Dashboard</a>
  <a href="#regions" data-tab="regions">Regions</a>
</nav>
<section class="tab" id="tab-gazette">
  <div id="app">
    <div class="kicker">Loading the latest edition…</div>
  </div>
  <div class="edition" id="edition" style="display:none">
    <div id="edition-body"></div>
  </div>
</section>
<section class="tab" id="tab-dashboard" hidden>
  <div id="dashboard-content"><div class="kicker">Loading the national dashboard…</div></div>
</section>
<section class="tab" id="tab-regions" hidden>
  <div id="regions-content"><div class="kicker">Loading the regional view…</div></div>
</section>
<div class="footer">De Civis Gazette is a simulation. Every citizen, party, headline and crisis is generated by the Civis model in Rust (Netherlands scenario). Truth Desk is not shown.</div>
</div>
<div id="spectrum-modal" class="modal" hidden>
  <div class="sheet" role="dialog" aria-modal="true" aria-labelledby="spectrum-title">
    <button class="modal-close" id="modal-close" aria-label="Close">&times;</button>
    <div id="spectrum-content"></div>
  </div>
</div>
<script>
const COLORS={CDU:'#1f4e79',SDP:'#b22222',FL:'#2e7d8f',GA:'#2e7d32',PPR:'#6a1b9a',RA:'#b8860b',WF:'#c62828'};
const esc=s=>String(s??'').replace(/[&<>]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;'}[c]));
async function getState(){const r=await fetch('/api/state',{cache:'no-store'});return r.json();}
async function getLines(u){try{const r=await fetch(u,{cache:'no-store'});if(!r.ok)return [];const t=await r.text();return t.split('\n').filter(Boolean).map(l=>{try{return JSON.parse(l)}catch(e){return null}}).filter(Boolean)}catch(e){return []}}
function fmt(n,dec){return Number(n).toLocaleString(undefined,{minimumFractionDigits:dec||0,maximumFractionDigits:dec||0});}
function sparkVals(vals,color,small){
  const data=vals.filter(v=>typeof v==='number'&&isFinite(v));
  if(data.length===0)return '<div class="small">No history yet.</div>';
  const d=data.slice(-365),W=320,H=small?60:80;
  const mn=Math.min(...d),mx=Math.max(...d),span=(mx-mn)||1;
  const pts=d.map((v,i)=>`${(i/Math.max(1,d.length-1)*W).toFixed(1)},${(H-6-((v-mn)/span)*(H-12)).toFixed(1)}`).join(' ');
  return `<svg class="spark${small?' small':''}" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img"><polyline fill="none" stroke="${color}" stroke-width="2" points="${pts}"/></svg>`;
}
function deltaHtml(v,fmtFn){if(!isFinite(v))return '<span class="flat">—</span>';const cls=v>0.05?'up':(v<-0.05?'down':'flat');const s=v>0?'▲ +':(v<0?'▼ ':'')+'';return `<span class="${cls}">${v>0?'▲ +':v<0?'▼ ':'— '}${fmtFn(Math.abs(v))}</span>`;}
function bars(parties){let out='';for(const p of parties){const pct=(p.poll*100);out+=`<div class="bar"><span class="nm">${esc(p.abbr)}</span><button class="info-btn" data-party="${esc(p.abbr)}" title="Where ${esc(p.abbr)} stands on the political spectrum" aria-label="Where ${esc(p.abbr)} stands on the political spectrum"><svg viewBox="0 0 24 24" aria-hidden="true"><path fill="currentColor" d="M11 7h2v2h-2zm0 4h2v6h-2zm1-9C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm0 18c-4.41 0-8-3.59-8-8s3.59-8 8-8 8 3.59 8 8-3.59 8-8 8z"/></svg></button><span class="track"><span class="fill" style="width:${Math.min(100,pct*2.5)}%;background:${COLORS[p.abbr]||'#555'}"></span></span><span class="pc">${pct.toFixed(1)}%</span></div>`;}return out;}
function activateTab(){
  let name=(location.hash||'#gazette').replace('#','');
  if(!['gazette','dashboard','regions'].includes(name))name='gazette';
  document.querySelectorAll('nav.tabs a').forEach(a=>a.classList.toggle('active',a.dataset.tab===name));
  document.querySelectorAll('section.tab').forEach(sec=>{sec.hidden=sec.id!=='tab-'+name;});
}
function renderGazette(s,politics,events){
  if(s.starting){document.getElementById('app').innerHTML='<div class="kicker">The first day is beginning in Den Haag…</div>';return;}
  const gov=s.gov?`<b>${esc(s.gov.coalition.join('–'))}</b><div class="small">Prime Minister ${esc(s.gov.pm)} · ${s.gov.days} days in office · approval ${s.approval.toFixed(1)}%</div>`:`<b>Caretaker government</b><div class="small">No coalition; next election day ${s.next_election_day}</div>`;
  const headlines=(s.headlines||[]).map(h=>`<li><b>${esc(h.headline)}</b><p>${esc(h.section)} — ${esc(h.summary||'')}</p></li>`).join('');
  const cens=s.censored_today>0?`<div class="blank">A story was withheld from this edition.${s.blank?' A column is blank.':''}</div>`:'';
  document.getElementById('app').innerHTML=`
  <div class="kicker">${esc(s.edition_kicker||'Latest news')} · day ${s.day}</div>
  <h1 class="lead">${esc(s.lead?.headline||'No lead story')}</h1>
  <p class="dek">${esc(s.lead?.body||'')}</p>
  ${cens}
  <div class="grid">
    <div>
      <div class="card"><h2>In this edition</h2><ul class="news">${headlines}</ul></div>
      <div class="card"><h2>Approval trend</h2>${sparkVals(politics.map(r=>r.approval),'#9b1c1c',false)}<div class="small">Government approval, last ${Math.min(365,politics.length)} days${politics.length?` · range ${Math.min(...politics.map(r=>r.approval)).toFixed(0)}–${Math.max(...politics.map(r=>r.approval)).toFixed(0)}%`:''}</div></div>
      <div class="card"><h2>Recent wire</h2><ul class="news" id="feed"></ul></div>
    </div>
    <aside>
      <div class="card"><h2>Who governs</h2>${gov}</div>
      <div class="card"><h2>Poll watch</h2>${bars(s.parties)}<div class="small">Seats: ${s.parties.map(p=>p.abbr+' '+p.seats).join(' · ')} · tap an info icon for the party's place on the political spectrum</div></div>
      <div class="card"><h2>Economy</h2><div class="stats">
        <div class="stat"><b>${(s.economy.growth*100).toFixed(1)}%</b><span>Growth</span></div>
        <div class="stat"><b>${(s.economy.inflation*100).toFixed(1)}%</b><span>Inflation</span></div>
        <div class="stat"><b>${(s.economy.unemployment*100).toFixed(1)}%</b><span>Unemployment</span></div>
        <div class="stat"><b>${(s.economy.debt*100).toFixed(0)}%</b><span>Debt / GDP</span></div>
      </div></div>
      <div class="card"><h2>Democracy & press</h2><div class="stats">
        <div class="stat"><b>${s.democracy.toFixed(0)}</b><span>Democracy Index</span></div>
        <div class="stat"><b>${s.press_freedom.toFixed(0)}</b><span>Press Freedom</span></div>
      </div><div class="small">Gazette subscribers ${Math.round(s.press.subscribers).toLocaleString()} · trust ${s.press.trust.toFixed(2)} · censored ${s.press.censored_total}</div></div>
      <div class="card"><h2>Next election</h2><div class="small">Day ${s.next_election_day} · ${s.next_election_day>s.day?`${s.next_election_day-s.day} days to go`:'polling day'}</div></div>
    </aside>
  </div>`;
  const feed=document.getElementById('feed');
  if(feed)feed.innerHTML=events.slice(-10).reverse().map(e=>`<li><b>Day ${e.day} — ${esc(e.date)}</b><p>${esc(e.lead)}</p></li>`).join('');
}
function renderDashboard(s,politics,economy,elections,events){
  if(s.starting)return;
  const gov=s.gov?`<b>${esc(s.gov.coalition.join('–'))}</b> · PM ${esc(s.gov.pm)} · ${s.gov.days} days in office`:'Caretaker government — no coalition';
  const apprVals=politics.map(r=>r.approval);
  const lastApproval=apprVals.length?apprVals[apprVals.length-1]:s.approval;
  const prevApproval=apprVals.length>1?apprVals[apprVals.length-2]:lastApproval;
  const dp=lastApproval-prevApproval;
  const appg=apprVals.length?`range ${Math.min(...apprVals.slice(-365)).toFixed(0)}–${Math.max(...apprVals.slice(-365)).toFixed(0)}% over last ${Math.min(365,apprVals.length)} days`:'history begins with the first day';
  let html=`<div class="kicker">National dashboard · day ${s.day} · ${esc(s.date)}</div>
  <div class="card"><h2>Government approval</h2>
    <div class="big-row"><div class="grow"><div class="kpi-val huge">${s.approval.toFixed(1)}%</div><div class="small">${gov}</div></div>
      <div class="stats" style="max-width:330px;flex:1">
        <div class="stat mini"><b>${s.democracy.toFixed(0)}</b><span>Democracy</span></div>
        <div class="stat mini"><b>${s.press_freedom.toFixed(0)}</b><span>Press freedom</span></div>
        <div class="stat mini"><b>${(s.unrest*100).toFixed(0)}%</b><span>Unrest</span></div>
        <div class="stat mini"><b>${s.press.trust.toFixed(2)}</b><span>Press trust</span></div>
      </div>
    </div>
    ${sparkVals(apprVals,'#9b1c1c',false)}
    <div class="small">Change vs previous day: ${deltaHtml(dp,v=>v.toFixed(1)+' pp')} · ${appg}</div>
  </div>`;
  const defs=[
    {key:'growth',label:'Growth',suffix:'%',color:'#2e7d32',dec:1,unit:'pp'},
    {key:'inflation',label:'Inflation',suffix:'%',color:'#9b1c1c',dec:1,unit:'pp'},
    {key:'unemployment',label:'Unemployment',suffix:'%',color:'#9b1c1c',dec:1,unit:'pp'},
    {key:'debt',label:'Public debt',suffix:'% of GDP',color:'#6b6255',dec:0,unit:'pp'},
    {key:'confidence',label:'Economic confidence',suffix:'',color:'#1f4e79',dec:0,unit:'pts'},
    {key:'gdp_pc',label:'GDP per capita',suffix:' euros',color:'#b8860b',dec:0,unit:'euros'}
  ];
  let ecoHtml='';
  for(const d of defs){
    const vals=economy.map(r=>r[d.key]).filter(v=>typeof v==='number');
    let cur=vals.length?vals[vals.length-1]:null, prev=vals.length>1?vals[vals.length-2]:cur;
    if(cur===null){const e=s.economy; if(d.key==='growth')cur=e.growth*100; else if(d.key==='inflation')cur=e.inflation*100; else if(d.key==='unemployment')cur=e.unemployment*100; else if(d.key==='debt')cur=e.debt*100; else if(d.key==='confidence')cur=e.confidence*100; else cur=e.gdp_pc; prev=cur;}
    const dv=(cur-prev);
    const valTxt=fmt(cur,d.dec)+d.suffix;
    const dTxt=d.unit==='euros'?fmt(dv,0)+'':fmt(Math.abs(dv),1)+' '+d.unit;
    const dHtml=dv>0.05?`<span class="up">▲ +${dTxt}</span>`:dv<-0.05?`<span class="down">▼ ${dTxt}</span>`:'<span class="flat">—</span>';
    const range=vals.length?`range ${fmt(Math.min(...vals),d.dec)}–${fmt(Math.max(...vals),d.dec)}${d.suffix} over ${Math.min(365,vals.length)} days`:'history begins with the first day';
    ecoHtml+=`<div class="kpi"><div class="kpi-label">${d.label}</div><div class="kpi-val">${valTxt}</div><div class="kpi-delta">${dHtml} <span class="small">vs previous day</span></div>${sparkVals(vals,d.color,true)}<div class="small">${range}</div></div>`;
  }
  html+=`<div class="card"><h2>Economic KPIs</h2><div class="kpi-grid">${ecoHtml}</div>
    <div class="small" style="margin-top:8px">Daily values. Growth, inflation and unemployment are annualised rates; debt is % of GDP; confidence is a 0–100 index; GDP per capita is in euros per person per year (18.1 million residents).</div></div>`;
  const sorted=[...s.parties].sort((a,b)=>b.poll-a.poll);
  const lastEl=[...elections].reverse().find(e=>Array.isArray(e.votes)&&e.votes.length);
  let polls=`<div class="small" style="margin-bottom:8px">${lastEl?`Comparison base: last national election on day ${lastEl.day} (turnout ${(lastEl.turnout*100).toFixed(1)}%)`:'No national election yet — election column shows the initial standing'}</div>`;
  polls+=`<div class="poll-row poll-head"><span>Party</span><span>Poll</span><span class="col">Δ poll</span><span class="col">Election</span><span class="col">Δ elec</span><span class="col">Seats</span></div>`;
  for(const p of sorted){
    const poll=p.poll*100,prev=p.last_poll*100,el=p.election_share;
    const dpoll=poll-prev, delec=poll-el;
    const dcls=v=>v>0.05?'up':(v<-0.05?'down':'flat');
    polls+=`<div class="poll-row"><span class="party"><span class="swatch" style="background:${COLORS[p.abbr]||'#555'}"></span>${esc(p.abbr)}</span>
      <span class="poll-bar"><span class="track"><span class="fill" style="width:${Math.min(100,poll*2.5)}%;background:${COLORS[p.abbr]||'#555'}"></span></span><span class="pp">${poll.toFixed(1)}%</span></span>
      <span class="col ${dcls(dpoll)}">${dpoll>0?'+':''}${dpoll.toFixed(1)}</span>
      <span class="col">${el.toFixed(1)}%</span>
      <span class="col ${dcls(delec)}">${delec>0?'+':''}${delec.toFixed(1)}</span>
      <span class="col">${p.seats}</span></div>`;
  }
  polls+=`<div class="small" style="margin-top:8px">Δ poll is the change in percentage points since the previous weekly poll. Δ elec is the current poll minus the party's vote share at the last national election. Seats are the current Chamber seats.</div>`;
  html+=`<div class="card" id="dash-polls"><h2>Polling results</h2>${polls}</div>`;
  const feed=events.slice(-5).reverse().map(e=>`<li><b>Day ${e.day} — ${esc(e.date)}</b><p>${esc(e.lead)}</p></li>`).join('');
  html+=`<div class="card"><h2>Latest front pages</h2><ul class="news">${feed}</ul></div>`;
  document.getElementById('dashboard-content').innerHTML=html;
}
function renderRegions(s,hist){
  if(s.starting)return;
  const regs=s.regions||[];
  if(!regs.length){document.getElementById('regions-content').innerHTML='<div class="kicker">No regional data yet.</div>';return;}
  const metrics=[['approval','Approval','#9b1c1c'],['econ','Economic confidence','#1f4e79'],['press','Press trust','#2e7d8f'],['turnout','Turnout','#b8860b']];
  let cmp='';
  for(const [key,label,color] of metrics){
    cmp+=`<div class="cmp-group"><h3>${label}</h3>`;
    for(const r of regs){
      cmp+=`<div class="bar"><span class="nm wide">${esc(r.name)}</span><span class="track"><span class="fill" style="width:${Math.max(0,Math.min(100,r[key]))}%;background:${color}"></span></span><span class="pc">${r[key].toFixed(1)}%</span></div>`;
    }
    cmp+='</div>';
  }
  let cards='';
  regs.forEach((r,i)=>{
    const apprVals=hist.map(h=>h.approval?.[i]).filter(v=>typeof v==='number');
    const econVals=hist.map(h=>h.econ?.[i]).filter(v=>typeof v==='number');
    const total=(r.council||[]).reduce((a,b)=>a+b,0)||1;
    let council='';
    (r.council||[]).forEach((seats,pi)=>{
      const p=s.parties.find(q=>q.id===pi)||s.parties[pi];
      const abbr=p?p.abbr:('P'+pi);
      if(seats>0)council+=`<div class="bar"><span class="nm">${esc(abbr)}</span><span class="track"><span class="fill" style="width:${(seats/total*100).toFixed(1)}%;background:${COLORS[abbr]||'#555'}"></span></span><span class="pc">${seats}</span></div>`;
    });
    cards+=`<div class="reg-card"><h3>${esc(r.name)}</h3>
      <div class="small">Population ${Math.round(r.population).toLocaleString()} · Top concern: <b>${esc(r.top_issue)}</b></div>
      <div class="reg-kpis">
        <div class="stat"><b>${r.approval.toFixed(1)}%</b><span>Approval</span></div>
        <div class="stat"><b>${r.econ.toFixed(1)}%</b><span>Econ confidence</span></div>
        <div class="stat"><b>${r.press.toFixed(1)}%</b><span>Press trust</span></div>
        <div class="stat"><b>${r.anger.toFixed(1)}%</b><span>Anger</span></div>
        <div class="stat"><b>${r.turnout.toFixed(1)}%</b><span>Turnout intent</span></div>
        <div class="stat"><b>${r.cens.toFixed(1)}%</b><span>Censorship aware</span></div>
      </div>
      <div class="small">Approval trend</div>${sparkVals(apprVals,'#9b1c1c',true)}
      <div class="small">Economic confidence trend</div>${sparkVals(econVals,'#1f4e79',true)}
      <div class="small" style="margin-top:8px">Regional council seats</div>${council}
    </div>`;
  });
  document.getElementById('regions-content').innerHTML=`
    <div class="kicker">Regional view · day ${s.day} · ${esc(s.date)}</div>
    <div class="card"><h2>Regional comparison</h2>${cmp}
      <div class="small">All figures are citizen-weighted averages from the regional population; turnout intent is the share expecting to vote; council seats come from the last regional election and determine the Senate.</div>
    </div>
    <div class="reg-grid">${cards}</div>`;
}
async function render(){
  const s=await getState();
  window.__civisState=s;
  if(s.starting){renderGazette(s,[],[]);return;}
  document.getElementById('sub').textContent=`${s.date} · edition no. ${s.edition_no} · Republic of Civis`;
  const [politics,economy,events,elections,regHist]=await Promise.all([
    getLines('/api/politics'),getLines('/api/economy'),getLines('/api/events'),getLines('/api/elections'),getLines('/api/regions-history')
  ]);
  renderGazette(s,politics,events);
  renderDashboard(s,politics,economy,elections,events);
  renderRegions(s,regHist);
  try{const r=await fetch('/api/edition',{cache:'no-store'});if(r.ok){const html=await r.text();document.getElementById('edition-body').innerHTML=html;document.getElementById('edition').style.display='block';}}catch(e){}
}
function econWords(v){if(v<-0.35)return 'Left';if(v<-0.12)return 'Centre-left';if(v<=0.12)return 'Centre';if(v<=0.35)return 'Centre-right';return 'Right';}
function socialWords(v){if(v>=0.4)return 'Progressive';if(v>=0.12)return 'Libertarian-leaning';if(v>-0.12)return 'Mixed';if(v>-0.4)return 'Traditional';return 'National-conservative';}
function openSpectrum(abbr){
  const s=window.__civisState;if(!s||!s.parties)return;
  const p=s.parties.find(q=>q.abbr===abbr);if(!p||!p.spectrum)return;
  const W=380,H=380,cx=W/2,cy=H/2,R=140;
  const X=v=>cx+v*R, Y=v=>cy-v*R;
  let grid='';
  [-0.5,0,0.5].forEach(v=>{grid+=`<line x1="${X(v)}" y1="${Y(1)}" x2="${X(v)}" y2="${Y(-1)}" stroke="#ded5c4" stroke-width="1"/><line x1="${X(-1)}" y1="${Y(v)}" x2="${X(1)}" y2="${Y(v)}" stroke="#ded5c4" stroke-width="1"/>`;});
  let dots='';
  for(const q of s.parties){
    if(!q.spectrum)continue;
    const qx=X(q.spectrum.econ),qy=Y(q.spectrum.social),sel=q.abbr===abbr;
    const col=COLORS[q.abbr]||'#555';
    const lx=qx+(q.spectrum.econ>=0?11:-11), anchor=q.spectrum.econ>=0?'start':'end';
    dots+=`${sel?`<circle cx="${qx}" cy="${qy}" r="12" fill="none" stroke="${col}" stroke-opacity=".35" stroke-width="6"/>`:''}<circle cx="${qx}" cy="${qy}" r="${sel?8:6}" fill="${col}" stroke="${sel?'#191712':'#f5f0e6'}" stroke-width="${sel?2:1}"/><text x="${lx}" y="${qy+4}" text-anchor="${anchor}" font-family="system-ui,sans-serif" font-size="11" font-weight="${sel?700:600}" fill="${col}">${esc(q.abbr)}</text>`;
  }
  const svg=`<svg class="compass" viewBox="0 0 ${W} ${H}" role="img" aria-label="Political spectrum of Civis parties. ${esc(p.abbr)}: economic ${econWords(p.spectrum.econ)}, social ${socialWords(p.spectrum.social)}.">
    <rect x="${X(-1)}" y="${Y(1)}" width="${2*R}" height="${2*R}" fill="#fbf7ee" stroke="#cbbfa9"/>
    <rect x="${cx}" y="${Y(1)}" width="${R}" height="${R}" fill="rgba(31,78,121,.05)"/>
    <rect x="${X(-1)}" y="${cy}" width="${R}" height="${R}" fill="rgba(46,125,50,.05)"/>
    ${grid}
    <line x1="${X(-1)}" y1="${cy}" x2="${X(1)}" y2="${cy}" stroke="#8d8170" stroke-width="1.4"/>
    <line x1="${cx}" y1="${Y(-1)}" x2="${cx}" y2="${Y(1)}" stroke="#8d8170" stroke-width="1.4"/>
    <text x="${cx}" y="${Y(1)-10}" text-anchor="middle" font-family="system-ui,sans-serif" font-size="11" fill="#6b6255">Progressive / liberal</text>
    <text x="${cx}" y="${Y(-1)+18}" text-anchor="middle" font-family="system-ui,sans-serif" font-size="11" fill="#6b6255">Traditional / conservative</text>
    <text x="${X(-1)-4}" y="${cy-8}" text-anchor="start" font-family="system-ui,sans-serif" font-size="11" fill="#6b6255">Economic left</text>
    <text x="${X(1)+4}" y="${cy-8}" text-anchor="end" font-family="system-ui,sans-serif" font-size="11" fill="#6b6255">Economic right</text>
    ${dots}
  </svg>`;
  const col=COLORS[p.abbr]||'#555';
  document.getElementById('spectrum-content').innerHTML=`
    <h3 id="spectrum-title"><span class="party-pill" style="background:${col}">${esc(p.abbr)}</span>${esc(p.name)}</h3>
    <div class="leader">Leader: ${esc(p.leader||'')}</div>
    ${svg}
    <div class="spec-line"><b>Economic axis:</b> ${econWords(p.spectrum.econ)} <span class="small">(${p.spectrum.econ>0?'+':''}${p.spectrum.econ.toFixed(2)} toward the right)</span></div>
    <div class="spec-line"><b>Social axis:</b> ${socialWords(p.spectrum.social)} <span class="small">(${p.spectrum.social>0?'+':''}${p.spectrum.social.toFixed(2)} toward the progressive end)</span></div>
    <div class="spec-hint">Derived from the party's 16 issue positions: the economic axis averages tax, welfare, health, education, pensions, housing and infrastructure; the social axis combines immigration, integration and civil liberties against law and order.</div>`;
  document.getElementById('spectrum-modal').hidden=false;
  document.getElementById('modal-close').focus();
}
function closeSpectrum(){const m=document.getElementById('spectrum-modal');if(m)m.hidden=true;}
document.addEventListener('click',e=>{
  const info=e.target.closest('.info-btn');
  if(info){openSpectrum(info.dataset.party);return;}
  if(e.target.closest('#modal-close')||e.target.id==='spectrum-modal'){closeSpectrum();}
});
document.addEventListener('keydown',e=>{if(e.key==='Escape')closeSpectrum();});
window.addEventListener('hashchange',activateTab);
activateTab();
render();setInterval(render,8000);
</script>
</body>
</html>
"##;
