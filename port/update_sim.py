#!/usr/bin/env python3
"""Executable port of senqua's self-update decision logic (src/update.rs).

Mirrors: parse_version, is_newer, pick_asset, and the asset-mode choice
(deb vs raw binary) that src/update.rs::apply makes.
Run:  python3 port/update_sim.py
"""

import os
from typing import Optional


def parse_version(tag: str) -> Optional[tuple]:
    """`v0.10.3` / `0.10.3` -> (0, 10, 3)."""
    t = tag.strip().lstrip("v")
    parts = t.split(".")
    if len(parts) < 3:
        return None
    try:
        return (int(parts[0].strip()), int(parts[1].strip()), int(parts[2].strip()))
    except ValueError:
        return None


def is_newer(current: str, remote: str) -> bool:
    c = parse_version(current)
    r = parse_version(remote)
    if c is None or r is None:
        return False
    return r > c


def pick_asset(assets, name: str) -> Optional[tuple]:
    """Find an asset by exact file name -> (name, url) or None."""
    for n, u in assets:
        if n == name:
            return (n, u)
    return None


def deb_install(exe_path: str) -> bool:
    """True when the running exe lives where a .deb would have put it."""
    return exe_path.startswith("/usr/bin") or exe_path.startswith("/usr/local/bin")


def pick_download(rel_version: str, assets, exe_path: str) -> tuple:
    """The asset senqua downloads + verifies (and whether it is a deb)."""
    if deb_install(exe_path):
        name = f"senqua_{rel_version}_amd64.deb"
        return pick_asset(assets, name), True
    return pick_asset(assets, "senqua-linux-x86_64"), False


# --- version comparison -----------------------------------------------------
assert parse_version("v1.2.3") == (1, 2, 3)
assert parse_version("0.4.0") == (0, 4, 0)
assert parse_version("not-a-version") is None
assert parse_version("v1.2") is None

assert is_newer("0.4.0", "0.5.0") is True
assert is_newer("0.4.0", "0.4.1") is True
assert is_newer("0.9.9", "1.0.0") is True
assert is_newer("0.4.0", "0.4.0") is False      # equal -> no nag
assert is_newer("0.4.1", "0.4.0") is False
assert is_newer("1.0.0", "0.9.9") is False
assert is_newer("0.4.0", "garbage") is False    # unparseable -> never update

# --- asset picking ----------------------------------------------------------
ASSETS = [
    ("senqua-linux-x86_64", "https://x/senqua-linux-x86_64"),
    ("senqua_0.4.1_amd64.deb", "https://x/senqua_0.4.1_amd64.deb"),
    ("SHA256SUMS.txt", "https://x/SHA256SUMS.txt"),
]
R = ("0.4.1", ASSETS)

assert pick_asset(ASSETS, "senqua_0.4.1_amd64.deb") == ASSETS[1]
assert pick_asset(ASSETS, "SHA256SUMS.txt") == ASSETS[2]
assert pick_asset(ASSETS, "senqua_9.9.9_amd64.deb") is None

# .deb-installed app: downloads the matching deb
a, is_deb = pick_download(R[0], ASSETS, "/usr/bin/senqua")
assert a == ASSETS[1] and is_deb is True
# raw binary: downloads the raw binary
a, is_deb = pick_download(R[0], ASSETS, "/home/adonay/Downloads/senqua")
assert a == ASSETS[0] and is_deb is False
# /usr/local/bin counts as a deb-style install too
a, is_deb = pick_download(R[0], ASSETS, "/usr/local/bin/senqua")
assert is_deb is True

print("all update port checks passed")
