#!/usr/bin/env python3
"""Convert the Peilingwijzer replication file (louwerse/peilingwijzer sourcedata.RData)
into a tidy CSV of historical Dutch polls (2012-2017, six pollsters).
Needs the `rdata` pip package (pip install --break-system-packages rdata).
Usage: python3 scripts/nl/convert_louwerse_rdata.py
"""
import csv
import datetime as dt
import os
import sys

import rdata

SRC = "data/nl/raw/louwerse/sourcedata.RData"
OUT = "data/nl/raw/louwerse/polls_history_2012_2017.csv"

if not os.path.exists(SRC):
    os.makedirs(os.path.dirname(SRC), exist_ok=True)
    import urllib.request

    url = "https://raw.githubusercontent.com/louwerse/peilingwijzer/master/sourcedata.RData"
    urllib.request.urlretrieve(url, SRC)

parsed = rdata.parser.parse_file(SRC)
conv = rdata.conversion.convert(parsed, default_encoding="latin1")
sd = conv["sourcedata"]


def r_date(serial):
    try:
        v = float(serial)
    except (TypeError, ValueError):
        return None
    if v != v:  # NaN
        return None
    return (dt.date(1970, 1, 1) + dt.timedelta(days=int(v))).isoformat()


rows = []
for party_key, obj in sd.items():
    df = obj["dat"]
    cols = list(df.columns)
    for _, rec in df.iterrows():
        bedrijf = rec.get("bedrijf")
        date = r_date(rec.get("date"))
        pct = rec.get("percentage")
        seats = rec.get("seats")
        rows.append(
            {
                "party": str(rec.get("party")),
                "date": date,
                "pollster": str(bedrijf),
                "percentage": None if pct != pct else round(float(pct) * 100, 2),
                "seats": None if seats != seats else round(float(seats), 1),
                "sample": None if rec.get("sample") != rec.get("sample") else int(rec.get("sample")),
                "fieldstart": r_date(rec.get("fieldstart")),
                "fieldend": r_date(rec.get("fieldend")),
                "publicationdate": r_date(rec.get("publicationdate")),
                "houseperiod": rec.get("houseperiod"),
            }
        )

rows.sort(key=lambda r: (r["date"] or "", r["pollster"], r["party"]))
os.makedirs(os.path.dirname(OUT), exist_ok=True)
with open(OUT, "w", newline="") as fh:
    w = csv.DictWriter(fh, fieldnames=list(rows[0].keys()))
    w.writeheader()
    w.writerows(rows)

print(f"wrote {len(rows)} party-poll rows to {OUT} ({len({(r['date'], r['pollster']) for r in rows})} polls)")
