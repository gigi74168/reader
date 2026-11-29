"""Régénère la section « Bibliothèques Rust » de THIRD_PARTY_LICENSES.md.
Usage : cargo metadata --format-version 1 | python3 scripts/third-party.py > /tmp/crates.md"""
import json, sys
from collections import defaultdict

meta = json.load(sys.stdin)
by_license = defaultdict(list)
for p in meta["packages"]:
    if p["name"] == "reader":
        continue
    by_license[p.get("license") or "voir le dépôt"].append(f'{p["name"]} {p["version"]}')
for lic in sorted(by_license, key=lambda l: (-len(by_license[l]), l)):
    print(f"- **{lic}** : " + ", ".join(sorted(by_license[lic])))
