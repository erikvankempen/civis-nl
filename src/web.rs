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
            Some(s) => (200, "application/x-ndjson", s),
            None => (404, "text/plain", "no data yet".to_string()),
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
<title>The Civis Gazette — live</title>
<style>
:root{--paper:#f5f0e6;--ink:#191712;--muted:#6b6255;--rule:#cbbfa9;--red:#9b1c1c;}
*{box-sizing:border-box}
body{margin:0;background:var(--paper);color:var(--ink);font-family:Georgia,'Times New Roman',serif;line-height:1.5}
.wrap{max-width:1100px;margin:0 auto;padding:18px 20px 60px}
header{border-bottom:3px double var(--ink);text-align:center;padding:10px 0 12px}
.mast{font-size:52px;letter-spacing:1px;font-weight:700;line-height:1.02;margin:0}
.sub{font-family:system-ui,sans-serif;font-size:12px;color:var(--muted);margin-top:6px;letter-spacing:.12em;text-transform:uppercase}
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
.stats{display:grid;grid-template-columns:1fr 1fr;gap:10px;font-family:system-ui,sans-serif}
.stat{border:1px solid var(--rule);padding:8px 10px;background:rgba(255,255,255,.35)}
.stat b{display:block;font-size:22px;font-family:Georgia,serif;font-weight:600}
.stat span{font-size:11px;text-transform:uppercase;letter-spacing:.08em;color:var(--muted)}
.bar{display:flex;align-items:center;gap:8px;margin:5px 0;font-family:system-ui,sans-serif;font-size:12px}
.bar .nm{width:42px;font-weight:600}
.bar .track{flex:1;height:12px;background:#e6ddcd}
.bar .fill{height:12px}
.bar .pc{width:46px;text-align:right;color:var(--muted)}
.small{font-family:system-ui,sans-serif;font-size:12px;color:var(--muted)}
.news li{margin:0 0 10px;padding-bottom:10px;border-bottom:1px dotted var(--rule)}
.news{list-style:none;padding:0;margin:0}
.news b{font-size:16px}
.news p{margin:2px 0 0;font-family:system-ui,sans-serif;font-size:13px;color:#3a342a}
svg{width:100%;height:150px;display:block;background:rgba(255,255,255,.35);border:1px solid var(--rule)}
.edition{border-top:3px double var(--ink);margin-top:28px;padding-top:16px}
.edition h1{font-size:42px;text-align:center;letter-spacing:1px;margin:0 0 4px}
.edition h2{text-align:center;font-family:system-ui,sans-serif;font-size:12px;letter-spacing:.14em;text-transform:uppercase;color:var(--muted);margin:0 0 16px}
.edition h3{font-size:26px;margin:18px 0 6px}
.edition blockquote{border-left:3px solid var(--red);margin:12px 0;padding:6px 14px;background:rgba(155,28,28,.05)}
.edition p{margin:10px 0}
.edition hr{border:0;border-top:1px solid var(--rule);margin:18px 0}
.blank{border:2px dashed var(--red);padding:14px;text-align:center;font-family:system-ui,sans-serif;font-size:13px;color:var(--red);margin:14px 0}
.footer{font-family:system-ui,sans-serif;font-size:11px;color:var(--muted);margin-top:30px;text-align:center}
</style>
</head>
<body>
<div class="wrap">
<header>
  <div class="mast">The Civis Gazette</div>
  <div class="sub" id="sub">Live from the Republic of Civis</div>
</header>
<div id="app">
  <div class="kicker">Loading the latest edition…</div>
</div>
<div class="edition" id="edition" style="display:none">
  <div id="edition-body"></div>
</div>
<div class="footer">The Civis Gazette is simulated. Every citizen, party, headline and crisis is generated by the Civis model in Rust. Truth Desk is not shown.</div>
</div>
<script>
const COLORS={CDU:'#1f4e79',SDP:'#b22222',FL:'#2e7d8f',GA:'#2e7d32',PPR:'#6a1b9a',RA:'#b8860b',WF:'#c62828'};
const esc=s=>String(s??'').replace(/[&<>]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;'}[c]));
async function getState(){const r=await fetch('/api/state',{cache:'no-store'});return r.json();}
async function getLines(u){try{const r=await fetch(u,{cache:'no-store'});if(!r.ok)return [];const t=await r.text();return t.split('\n').filter(Boolean).map(l=>{try{return JSON.parse(l)}catch(e){return null}}).filter(Boolean)}catch(e){return []}}
function bars(parties){let out='';for(const p of parties){const pct=(p.poll*100);out+=`<div class="bar"><span class="nm">${esc(p.abbr)}</span><span class="track"><span class="fill" style="width:${Math.min(100,pct*2.5)}%;background:${COLORS[p.abbr]||'#555'}"></span></span><span class="pc">${pct.toFixed(1)}%</span></div>`;}return out;}
function chart(rows,key,color,label){if(!rows.length)return '';const data=rows.slice(-120);const max=Math.max(...data.map(r=>r[key]),1),min=Math.min(...data.map(r=>r[key]),0);const w=600,h=150;const pts=data.map((r,i)=>`${(i/(Math.max(1,data.length-1))*w).toFixed(1)},${(h-((r[key]-min)/(max-min||1))*(h-16)-8).toFixed(1)}`).join(' ');return `<svg viewBox="0 0 ${w} ${h}" preserveAspectRatio="none"><polyline fill="none" stroke="${color}" stroke-width="2" points="${pts}"/></svg><div class="small">${esc(label)} — range ${(min*100).toFixed(0)}–${(max*100).toFixed(0)}%</div>`;}
async function render(){
  const s=await getState();
  if(s.starting){document.getElementById('app').innerHTML='<div class="kicker">The first day is beginning in Crownburg…</div>';return;}
  document.getElementById('sub').textContent=`${s.date} · edition no. ${s.edition_no} · Republic of Civis`;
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
      <div class="card"><h2>Mood of the country</h2><div id="approval-chart"></div></div>
      <div class="card"><h2>Recent wire</h2><ul class="news" id="feed"></ul></div>
    </div>
    <aside>
      <div class="card"><h2>Who governs</h2>${gov}</div>
      <div class="card"><h2>Poll watch</h2>${bars(s.parties)}<div class="small">Seats: ${s.parties.map(p=>p.abbr+' '+p.seats).join(' · ')}</div></div>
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
  const op=await getLines('/api/opinion');
  const chartEl=document.getElementById('approval-chart');
  if(chartEl)chartEl.innerHTML=chart(op.map(r=>({day:r.day,approval:r.trust_gov})),'approval','#9b1c1c','Government trust');
  const ev=await getLines('/api/events');
  const feed=document.getElementById('feed');
  if(feed)feed.innerHTML=ev.slice(-10).reverse().map(e=>`<li><b>Day ${e.day} — ${esc(e.date)}</b><p>${esc(e.lead)}</p></li>`).join('');
  try{const r=await fetch('/api/edition',{cache:'no-store'});if(r.ok){const html=await r.text();document.getElementById('edition-body').innerHTML=html;document.getElementById('edition').style.display='block';}}catch(e){}
}
render();setInterval(render,30000);
</script>
</body>
</html>"##;
