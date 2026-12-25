#!/usr/bin/env python3
"""Convert the NOS newsarticles parquet (HuggingFace krytonguard/dutch_newsarticles_nos.nl)
into a gzipped JSONL of dated headlines: data/nl/raw/nos/nos_articles.jsonl.gz.

Needs duckdb (pip install --break-system-packages duckdb).
Source parquet (175 MB) is not committed; download it to /tmp/nlnews/nos.parquet first:
  curl -sL -o /tmp/nlnews/nos.parquet https://huggingface.co/datasets/krytonguard/dutch_newsarticles_nos.nl/resolve/main/data/newsarticles.parquet
Usage: python3 scripts/nl/convert_nos.py [--parquet /tmp/nlnews/nos.parquet]
"""
import argparse
import gzip
import json
import os
import sys

import duckdb

ap = argparse.ArgumentParser()
ap.add_argument("--parquet", default="/tmp/nlnews/nos.parquet")
ap.add_argument("--out", default="data/nl/raw/nos/nos_articles.jsonl.gz")
args = ap.parse_args()

if not os.path.exists(args.parquet):
    sys.exit(f"parquet not found: {args.parquet} (download from the HF URL in the docstring)")

con = duckdb.connect()
rows = con.execute(
    """
    select
      substr(coalesce(json_extract_string(json,'$.datePublished'), json_extract_string(json,'$.dateCreated')), 1, 10) as date,
      json_extract_string(json,'$.headline') as title,
      json_extract_string(json,'$.description') as description,
      json_extract_string(json,'$.articleSection') as section,
      json_extract_string(json,'$.keywords') as keywords,
      json_extract_string(json,'$.url') as url
    from read_parquet(?)
    where coalesce(json_extract_string(json,'$.datePublished'), json_extract_string(json,'$.dateCreated')) is not null
    """,
    [args.parquet],
).fetchall()

os.makedirs(os.path.dirname(args.out), exist_ok=True)
n = 0
with gzip.open(args.out, "wt", encoding="utf-8") as fh:
    for date, title, description, section, keywords, url in rows:
        if not date or len(date) != 10 or not title:
            continue
        if date < "2014-01-01":
            continue
        fh.write(
            json.dumps(
                {
                    "date": date,
                    "title": title,
                    "description": (description or "")[:140],
                    "section": (section or "").strip("[]'\" "),
                    "keywords": (keywords or "").strip("[]'\" "),
                    "url": url or "",
                },
                ensure_ascii=False,
            )
            + "\n"
        )
        n += 1
print(f"wrote {n} NOS articles to {args.out}")
