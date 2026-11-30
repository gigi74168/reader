"""Régénère src/gui/ui/icons.js à partir du paquet npm @getpapillon/papicons (MIT).
Usage : npm pack @getpapillon/papicons && tar xzf getpapillon-papicons-*.tgz
        python3 scripts/papicons.py package/lib/module/icons-web"""
import json, os, re, sys

NAMES = {
    "play": "Play", "pause": "Pause", "check": "Check", "chevron-right": "ChevronRight",
    "chevron-down": "ChevronDown", "folder": "Folder", "paper": "Paper", "volume": "Volume",
    "clock": "Clock", "globe": "Globe", "sparkles": "Sparkles", "sunrise": "Sunrise",
    "text": "TextBubble", "alert": "AlertTriangle", "user": "User", "gears": "Gears",
    "info": "Info", "accessibility": "Accessibility", "pen": "Pen",
}

src = sys.argv[1]
icons = {}
for key, name in NAMES.items():
    js = open(os.path.join(src, name + ".js"), encoding="utf-8").read()
    paths = []
    for m in re.finditer(r'_jsx\("path", \{(.*?)\}\)', js, re.S):
        d = re.search(r'd: "([^"]+)"', m.group(1)).group(1)
        rule = re.search(r'fillRule: "(\w+)"', m.group(1))
        paths.append([d, rule.group(1) if rule else None])
    icons[key] = paths
out = os.path.join(os.path.dirname(__file__), "..", "src", "gui", "ui", "icons.js")
with open(out, "w", encoding="utf-8") as f:
    f.write("// Icônes Papicons (MIT, Association Papillon) : tracés extraits de @getpapillon/papicons.\n")
    f.write("// Généré par scripts/papicons.py, ne pas modifier à la main.\n\"use strict\";\n")
    f.write("window.PAPICONS = " + json.dumps(icons, separators=(",", ":")) + ";\n")
