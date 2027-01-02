#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Direct Upload deployer for Cloudflare Pages (pure Python + blake3).

Reads credentials from environment variables (`CF_API_TOKEN`, `CF_ACCOUNT_ID`) or
an optional `--config` JSON file. Never prints or persists secret values.
"""

import argparse
import base64
import json
import mimetypes
import os
import re
import sys
import time
import urllib.error
import urllib.request
import uuid
from pathlib import Path

API = "https://api.cloudflare.com/client/v4"

SKIP_DIRS = {
    ".git",
    ".deploy",
    "node_modules",
    "functions",
    ".wrangler",
    ".tools",
    "libs",
    "__pycache__",
}
SKIP_FILES = {"_worker.js", "_redirects", "_headers", "_routes.json"}
SKIP_SUFFIX = {".md", ".py", ".ps1", ".cmd", ".bat", ".toml", ".lock", ".log"}

MIME_OVERRIDES = {
    ".html": "text/html",
    ".css": "text/css",
    ".js": "text/javascript",
    ".json": "application/json; charset=utf-8",
    ".mp4": "video/mp4",
    ".ico": "image/x-icon",
    ".png": "image/png",
    ".jpg": "image/jpeg",
    ".jpeg": "image/jpeg",
    ".svg": "image/svg+xml",
    ".webp": "image/webp",
    ".woff2": "font/woff2",
    ".txt": "text/plain; charset=utf-8",
}

MAX_BATCH_FILES = 200
MAX_BATCH_BYTES = 20 * 1024 * 1024  # 20 MiB per /pages/assets/upload request


class CFError(Exception):
    def __init__(self, code, errors, status=None):
        self.code = code
        self.errors = errors
        self.status = status
        super().__init__(f"Cloudflare API error code={code} status={status} {errors}")


def _force_utf8():
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8")
        except Exception:
            pass


def log(msg: str):
    print(msg, flush=True)


def die(msg: str):
    print(f"\n[FAILED] {msg}", file=sys.stderr, flush=True)
    sys.exit(1)


def load_blake3():
    try:
        from blake3 import blake3  # type: ignore

        return blake3
    except ImportError:
        local_libs = Path(r"D:\AI Work\cf-publish\libs")
        if local_libs.is_dir():
            sys.path.insert(0, str(local_libs))
            try:
                from blake3 import blake3  # type: ignore

                return blake3
            except ImportError:
                pass
    die("Missing 'blake3' package. Install via: python -m pip install blake3")


def cf_hash(blake3_fn, data: bytes, rel_path: str) -> str:
    """Cloudflare Pages asset key: blake3(base64(bytes) + ext_no_dot)[:32]."""
    ext = Path(rel_path).suffix[1:]
    b64 = base64.b64encode(data)
    return blake3_fn(b64 + ext.encode("ascii")).hexdigest()[:32]


def collect_files(site: Path):
    if not site.is_dir():
        die(f"Site directory does not exist: {site}")
    out = []
    for p in sorted(site.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(site)
        parts = rel.parts
        if any(part in SKIP_DIRS for part in parts):
            continue
        if any(part.startswith(".") for part in parts):
            continue
        if rel.name in SKIP_FILES:
            continue
        if rel.suffix.lower() in SKIP_SUFFIX:
            continue
        out.append((rel.as_posix(), p))
    return out


def build_payload(site: Path, dry_run: bool = False):
    blake3_fn = load_blake3()
    files = collect_files(site)
    if not files:
        die(f"No deployable files found in {site}")

    others = [(rel, path) for rel, path in files if rel != "index.html"]
    fingerprint = ""
    if others:
        parts = [f"{rel}:{cf_hash(blake3_fn, path.read_bytes(), rel)}" for rel, path in sorted(others)]
        fingerprint = blake3_fn("|".join(parts).encode("utf-8")).hexdigest()[:10]

    manifest = {}
    blobs = {}
    contents = {}
    total = 0

    for rel, path in files:
        data = path.read_bytes()
        if rel == "index.html" and fingerprint:
            html_txt = data.decode("utf-8")
            new_html, n = re.subn(
                r'((?:src|href)="[^"]*?)\?v=[A-Za-z0-9._-]{1,32}',
                r"\1?v=" + fingerprint,
                html_txt,
            )
            if n and new_html != html_txt:
                data = new_html.encode("utf-8")
                log(f"  Cache-busting query synced: ?v={fingerprint} ({n} refs)")
                if not dry_run:
                    # Keep on-disk index.html unchanged to avoid dirtying git working tree.
                    pass
        contents[rel] = data
        total += len(data)
        h = cf_hash(blake3_fn, data, rel)
        manifest["/" + rel] = h
        if h not in blobs:
            ext = Path(rel).suffix.lower()
            ctype = MIME_OVERRIDES.get(ext) or mimetypes.guess_type(rel)[0] or "application/octet-stream"
            blobs[h] = {
                "key": h,
                "value": base64.b64encode(data).decode("ascii"),
                "metadata": {"contentType": ctype},
                "base64": True,
            }

    return manifest, blobs, files, total, contents


def api(url, token, data=None, content_type=None, method=None, timeout=180, allow_fail=False):
    headers = {
        "Authorization": "Bearer " + token,
        "User-Agent": "winatelier-pages-deploy/1.0",
        "Accept": "application/json",
    }
    body = None
    if data is not None:
        body = data if isinstance(data, (bytes, bytearray)) else json.dumps(data).encode("utf-8")
        headers["Content-Type"] = content_type or "application/json"

    req = urllib.request.Request(
        url, data=body, headers=headers, method=method or ("POST" if body is not None else "GET")
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            raw = resp.read()
    except urllib.error.HTTPError as e:
        detail = e.read().decode("utf-8", "replace")
        try:
            parsed = json.loads(detail)
        except ValueError:
            parsed = {}
        if allow_fail:
            raise CFError(parsed.get("code"), parsed.get("errors", detail[:500]), e.code)
        die(f"HTTP {e.code} from {url}\n{detail[:1500]}")
    except urllib.error.URLError as e:
        die(f"Network error: {e.reason} ({url})")

    try:
        payload = json.loads(raw.decode("utf-8"))
    except ValueError:
        die(f"Non-JSON response: {raw[:300]}")
    if not payload.get("success", False):
        err = payload.get("errors")
        if allow_fail:
            raise CFError(payload.get("code"), err)
        die(f"API returned failure: {json.dumps(err, ensure_ascii=False)}")
    return payload.get("result")


def multipart(fields: dict):
    boundary = "----winatelier" + uuid.uuid4().hex
    buf = []
    for name, value in fields.items():
        if value is None:
            continue
        buf.append(
            (f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"\r\n\r\n').encode("utf-8")
        )
        buf.append(str(value).encode("utf-8"))
        buf.append(b"\r\n")
    buf.append((f"--{boundary}--\r\n").encode("utf-8"))
    return b"".join(buf), "multipart/form-data; boundary=" + boundary


def chunk_blobs(blobs_list):
    batch = []
    batch_bytes = 2
    for item in blobs_list:
        est = len(item["value"]) + 160
        if batch and (len(batch) >= MAX_BATCH_FILES or batch_bytes + est > MAX_BATCH_BYTES):
            yield batch
            batch = []
            batch_bytes = 2
        batch.append(item)
        batch_bytes += est
    if batch:
        yield batch


def main():
    _force_utf8()
    ap = argparse.ArgumentParser(description="Deploy static site to Cloudflare Pages via Direct Upload")
    ap.add_argument("--site", required=True, help="Static site directory")
    ap.add_argument("--project", required=True, help="Cloudflare Pages project name")
    ap.add_argument("--branch", default="main", help="Production branch name")
    ap.add_argument("--config", default="", help="Optional JSON config file with api_token & account_id")
    ap.add_argument("--dry-run", action="store_true", help="List files and hashes without uploading")
    args = ap.parse_args()

    site = Path(args.site).resolve()
    project = args.project.strip()
    branch = args.branch.strip() or "main"

    token = os.environ.get("CF_API_TOKEN", "").strip()
    account = os.environ.get("CF_ACCOUNT_ID", "").strip()
    if args.config:
        cfg_path = Path(args.config)
        if not cfg_path.is_file():
            die(f"Config file not found: {cfg_path}")
        cfg = json.loads(cfg_path.read_text(encoding="utf-8"))
        token = token or str(cfg.get("api_token") or "").strip()
        account = account or str(cfg.get("account_id") or "").strip()

    log(f"=== Collecting files: {site} ===")
    manifest, blobs, files, total, contents = build_payload(site, dry_run=args.dry_run)
    for rel, _ in files:
        h = manifest["/" + rel]
        ctype = blobs[h]["metadata"]["contentType"]
        log(f"  {rel:<34} {len(contents[rel]):>9} B  {ctype:<28} {h}")
    log(f"  Total: {len(files)} files, {total / 1024.0:.1f} KB, {len(blobs)} unique assets")

    if args.dry_run:
        log("\n[dry-run] Complete. No network requests made.")
        return

    if not token:
        die("Missing CF_API_TOKEN (set env var or pass --config)")
    if not account:
        accounts = api(f"{API}/accounts", token)
        if not accounts or len(accounts) != 1:
            die("Missing CF_ACCOUNT_ID and unable to uniquely auto-detect account")
        account = accounts[0]["id"]

    # Ensure project exists
    try:
        proj = api(f"{API}/accounts/{account}/pages/projects/{project}", token, allow_fail=True)
        log(f"\nProject exists: {proj.get('name')} (subdomain={proj.get('subdomain')})")
    except CFError as e:
        if e.code == 8000007 or e.status == 404:
            log(f"\nCreating Pages project: {project}")
            proj = api(
                f"{API}/accounts/{account}/pages/projects",
                token,
                {"name": project, "production_branch": branch},
            )
            log(f"Project created: {proj.get('name')} (subdomain={proj.get('subdomain')})")
        else:
            die(f"Failed to query project: {e}")

    # 1. Exchange upload JWT
    jwt = api(f"{API}/accounts/{account}/pages/projects/{project}/upload-token", token)["jwt"]
    log("Acquired upload JWT")

    # 2. Check missing hashes
    hashes = list(blobs.keys())
    missing = api(f"{API}/pages/assets/check-missing", jwt, {"hashes": hashes})
    missing = [h for h in (missing or []) if h in blobs]
    log(f"Assets to upload: {len(missing)} / {len(hashes)} (rest cached)")

    # 3. Upload missing assets in size-capped chunks
    uploaded = 0
    for chunk in chunk_blobs([blobs[h] for h in missing]):
        api(f"{API}/pages/assets/upload", jwt, chunk, timeout=240)
        uploaded += len(chunk)
        log(f"  Uploaded {uploaded} / {len(missing)}")

    # 4. Upsert hashes
    api(f"{API}/pages/assets/upsert-hashes", jwt, {"hashes": hashes})
    log("Hashes confirmed")

    # 5. Create deployment
    body, ctype = multipart(
        {
            "manifest": json.dumps(manifest, separators=(",", ":"), ensure_ascii=False),
            "branch": branch,
            "commit_message": f"Deploy WinAtelier website ({len(files)} files)",
        }
    )
    dep = api(
        f"{API}/accounts/{account}/pages/projects/{project}/deployments",
        token,
        body,
        content_type=ctype,
    )
    dep_id = dep.get("id")
    log(f"Deployment created: {dep_id}")

    # Poll deployment status
    for attempt in range(12):
        time.sleep(min(2**attempt, 8))
        d = api(f"{API}/accounts/{account}/pages/projects/{project}/deployments/{dep_id}", token)
        stage = d.get("latest_stage") or {}
        name, status = stage.get("name"), stage.get("status")
        log(f"  Stage: {name} / {status}")
        if name == "deploy" and status in ("success", "failure"):
            if status == "failure":
                die(f"Cloudflare Pages deploy stage failed for deployment {dep_id}")
            break

    subdomain = (proj or {}).get("subdomain") or f"{project}.pages.dev"
    url = f"https://{subdomain}"
    log("\n" + "=" * 56)
    log(f"SUBDOMAIN={subdomain}")
    log(f"URL={url}")
    log(f"DEPLOY_URL={dep.get('url')}")
    log("=" * 56)


if __name__ == "__main__":
    main()
