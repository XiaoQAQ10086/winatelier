#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Zero-API version sync for the WinAtelier official website.

Reads GitHub's public Atom feed (`releases.atom`) and `expanded_assets/<tag>`
HTML (NO `api.github.com` calls, avoiding anonymous IP rate limits), mirrors
`crates/wa-app/src/update.rs` SemVer precedence, writes `website/data/version.json`,
and keeps static fallback placeholders in `website/index.html` synchronized.
"""

import argparse
import json
import os
import pathlib
import re
import sys
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
from datetime import datetime, timedelta, timezone

REPO_SLUG = "XiaoQAQ10086/winatelier"
ATOM_URL = f"https://github.com/{REPO_SLUG}/releases.atom"
EXPANDED_ASSETS_URL = f"https://github.com/{REPO_SLUG}/releases/expanded_assets/"
DOWNLOAD_BASE_URL = f"https://github.com/{REPO_SLUG}/releases/download/"
TAG_BASE_URL = f"https://github.com/{REPO_SLUG}/releases/tag/"

HEADERS = {
    "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) WinAtelierSiteSync/1.0",
    "Accept": "application/atom+xml, text/html, application/json;q=0.9, */*;q=0.8",
}
TZ_CN = timezone(timedelta(hours=8))
ATOM_NS = {"atom": "http://www.w3.org/2005/Atom"}


def _force_utf8():
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8")
        except Exception:
            pass


def http_get(url: str, timeout: int = 25) -> bytes:
    req = urllib.request.Request(url, headers=HEADERS)
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return resp.read()


def http_head_content_length(url: str, timeout: int = 25) -> int:
    req = urllib.request.Request(url, headers=HEADERS, method="HEAD")
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        cl = resp.headers.get("Content-Length")
        return int(cl) if cl and cl.isdigit() else 0


def parse_semver(raw: str, extra_hint: str = ""):
    """Mirror `crates/wa-app/src/update.rs::parse_semver` strictly."""
    if not raw:
        return None
    s = raw.strip()
    if s.startswith(("v", "V")):
        s = s[1:].lstrip()
    if not s:
        return None
    parts_ws = s.split(None, 1)
    core_token = parts_ws[0]
    trailing = parts_ws[1].strip() if len(parts_ws) > 1 else ""
    if "-" in core_token:
        num_part, dash_suffix = core_token.split("-", 1)
    else:
        num_part, dash_suffix = core_token, ""
    nums = num_part.split(".")
    if len(nums) != 3 or not all(p.isdigit() for p in nums):
        return None
    major, minor, patch = int(nums[0]), int(nums[1]), int(nums[2])
    hint_combined = f"{trailing} {extra_hint}".lower()
    prerelease = bool(dash_suffix) or any(
        tok in hint_combined for tok in ("preview", "beta", "alpha", "rc")
    ) or any(tok in f"{trailing} {extra_hint}" for tok in ("预览", "测试"))
    return (major, minor, patch, prerelease)


def format_date_cn(iso_str: str) -> str:
    if not iso_str:
        return datetime.now(TZ_CN).strftime("%Y-%m-%d")
    try:
        dt = datetime.fromisoformat(iso_str.replace("Z", "+00:00")).astimezone(TZ_CN)
        return dt.strftime("%Y-%m-%d")
    except Exception:
        return iso_str[:10]


def fetch_atom_candidates():
    xml_bytes = http_get(ATOM_URL)
    root = ET.fromstring(xml_bytes)
    candidates = []
    for entry in root.findall("atom:entry", ATOM_NS):
        title = (entry.findtext("atom:title", default="", namespaces=ATOM_NS) or "").strip()
        updated = (entry.findtext("atom:updated", default="", namespaces=ATOM_NS) or "").strip()
        href = ""
        for link in entry.findall("atom:link", ATOM_NS):
            h = (link.attrib.get("href") or "").strip()
            if h:
                href = h
                break
        m_tag = re.search(r"/releases/tag/([^/?#]+)", href)
        if not m_tag:
            continue
        tag = urllib.parse.unquote(m_tag.group(1)).strip()
        sv = parse_semver(tag, extra_hint=title) or parse_semver(title)
        if sv is None:
            continue
        major, minor, patch, prerelease = sv
        candidates.append(
            {
                "tag": tag,
                "title": title,
                "updated": updated,
                "major": major,
                "minor": minor,
                "patch": patch,
                "prerelease": prerelease,
                "sort_key": (major, minor, patch, 0 if prerelease else 1),
            }
        )
    candidates.sort(key=lambda c: c["sort_key"], reverse=True)
    return candidates


def inspect_release_zip_asset(tag: str):
    url = EXPANDED_ASSETS_URL + urllib.parse.quote(tag, safe="")
    exp_html = http_get(url).decode("utf-8", "replace")
    rows = re.findall(r"<li\b[^>]*>.*?</li>", exp_html, flags=re.S | re.I)
    for row in rows:
        m_zip = re.search(
            rf'href="[^"]*/{re.escape(REPO_SLUG)}/releases/download/[^"\']+/([^"\']+\.zip)"',
            row,
            flags=re.I,
        )
        if not m_zip:
            continue
        file_name = urllib.parse.unquote(m_zip.group(1))
        m_sha = re.search(r"sha256:([0-9a-fA-F]{64})", row)
        sha256 = m_sha.group(1).upper() if m_sha else ""
        size_mb = ""
        m_mb = re.search(r">\s*([\d.]+)\s*MB\s*<", row, flags=re.I)
        if m_mb:
            size_mb = f"{float(m_mb.group(1)):.2f}"
        if not size_mb:
            try:
                dl_url = (
                    DOWNLOAD_BASE_URL
                    + urllib.parse.quote(tag, safe="")
                    + "/"
                    + urllib.parse.quote(file_name, safe="")
                )
                nbytes = http_head_content_length(dl_url)
                if nbytes > 0:
                    size_mb = f"{nbytes / (1024 * 1024):.2f}"
            except Exception:
                pass
        return {"fileName": file_name, "sizeMB": size_mb, "sha256": sha256}
    return None


def update_index_html(index_path: pathlib.Path, meta: dict):
    html_text = index_path.read_text(encoding="utf-8")
    ver_short = meta["versionShort"]
    ver_full = meta["versionFull"]
    ver_zh = meta["versionZh"]
    size_mb = meta["sizeMB"]
    sha = meta["sha256"]

    html_text = re.sub(
        r'(<span class="brand-ver" data-wa-ver-short>)[^<]*(</span>)',
        lambda m: m.group(1) + ver_short + m.group(2),
        html_text,
    )
    html_text = re.sub(
        r'(<div class="dl-pop-title" id="dl-pop-title" data-i18n="dl\.choose">)[^<]*(</div>)',
        lambda m: m.group(1) + f"选择网盘下载（{ver_zh}）" + m.group(2),
        html_text,
    )
    quark_sub = f"国内高速直连 · {size_mb} MB" if size_mb else "国内高速直连"
    html_text = re.sub(
        r'(<small id="dl-quark-sub" data-i18n="dl\.quark_sub">)[^<]*(</small>)',
        lambda m: m.group(1) + quark_sub + m.group(2),
        html_text,
    )
    html_text = re.sub(
        r'(<span id="hero-ver-full" data-wa-ver-full>)[^<]*(</span>)',
        lambda m: m.group(1) + ver_full + m.group(2),
        html_text,
    )
    hero_size = f"{size_mb} MB 便携包" if size_mb else "绿色便携包"
    html_text = re.sub(
        r'(<span id="hero-meta-size" data-i18n="hero\.meta_size">)[^<]*(</span>)',
        lambda m: m.group(1) + hero_size + m.group(2),
        html_text,
    )
    dlsec_size = f" · {size_mb} MB 绿色便携包" if size_mb else ""
    html_text = re.sub(
        r'(<p id="dlsec-sub" data-i18n="dlsec\.sub">)[^<]*(</p>)',
        lambda m: m.group(1)
        + f"当前版本 {ver_full} · 适用 Windows 10 22H2 / Windows 11 (x64){dlsec_size}"
        + m.group(2),
        html_text,
    )
    if sha and len(sha) >= 16:
        html_text = re.sub(
            r'(id="sha-copy-btn"\s+data-copy=")[^"]*(")',
            lambda m: m.group(1) + sha + m.group(2),
            html_text,
        )
        short_sha = f"{sha[:8]}…{sha[-8:]}"
        html_text = re.sub(
            r'(<code id="sha-short-code">)[^<]*(</code>)',
            lambda m: m.group(1) + short_sha + m.group(2),
            html_text,
        )
    index_path.write_text(html_text, encoding="utf-8")


def write_github_output(changed: bool, tag: str, version_full: str):
    out_path = os.environ.get("GITHUB_OUTPUT")
    if not out_path:
        return
    with open(out_path, "a", encoding="utf-8") as f:
        f.write(f"changed={'true' if changed else 'false'}\n")
        f.write(f"tag={tag}\n")
        f.write(f"version_full={version_full}\n")


def main():
    _force_utf8()
    ap = argparse.ArgumentParser(description="Sync latest WinAtelier GitHub Release to website")
    ap.add_argument("--site-dir", default="website", help="Static website directory")
    ap.add_argument(
        "--check-live-url",
        default="",
        help="Optional live version.json URL to compare against for change detection",
    )
    args = ap.parse_args()

    site_dir = pathlib.Path(args.site_dir).resolve()
    index_path = site_dir / "index.html"
    if not index_path.is_file():
        raise RuntimeError(f"index.html not found in {site_dir}")

    candidates = fetch_atom_candidates()
    if not candidates:
        raise RuntimeError("No valid SemVer releases found in releases.atom")

    chosen = None
    asset = None
    for cand in candidates:
        found = inspect_release_zip_asset(cand["tag"])
        if found:
            chosen = cand
            asset = found
            break
        print(f"[SKIP] {cand['tag']} has no .zip asset yet, checking next release...")

    if not chosen or not asset:
        raise RuntimeError("No release with a .zip asset found in releases.atom")

    maj, mn, pat = chosen["major"], chosen["minor"], chosen["patch"]
    pre = chosen["prerelease"]
    meta = {
        "tag": chosen["tag"],
        "versionShort": f"V {maj}.{mn}.{pat}",
        "versionFull": f"V {maj}.{mn}.{pat} Preview" if pre else f"V {maj}.{mn}.{pat}",
        "versionZh": f"V {maj}.{mn}.{pat} 预览版" if pre else f"V {maj}.{mn}.{pat} 正式版",
        "prerelease": pre,
        "publishedAt": format_date_cn(chosen["updated"]),
        "fileName": asset["fileName"],
        "sizeMB": asset["sizeMB"],
        "sha256": asset["sha256"],
        "releaseUrl": TAG_BASE_URL + urllib.parse.quote(chosen["tag"], safe=""),
    }

    data_path = site_dir / "data" / "version.json"
    data_path.parent.mkdir(parents=True, exist_ok=True)
    data_path.write_text(json.dumps(meta, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    update_index_html(index_path, meta)

    changed = True
    if args.check_live_url:
        try:
            live_raw = http_get(args.check_live_url, timeout=15)
            live = json.loads(live_raw.decode("utf-8"))
            keys = ("tag", "versionShort", "versionFull", "versionZh", "sizeMB", "sha256", "fileName")
            if all(str(live.get(k, "")) == str(meta.get(k, "")) for k in keys):
                changed = False
        except Exception as e:
            print(f"[INFO] Live version check unavailable ({e}); treating as changed.")
            changed = True

    write_github_output(changed, meta["tag"], meta["versionFull"])
    status = "CHANGED" if changed else "UNCHANGED"
    print(
        f"[{status}] {meta['versionFull']} ({meta['tag']}) | "
        f"{meta['fileName']} | {meta['sizeMB']} MB | sha256={meta['sha256'][:16]}..."
    )


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print(f"[ERROR] {exc}", file=sys.stderr)
        sys.exit(1)
