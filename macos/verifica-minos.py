#!/usr/bin/env python3
"""Verifică dacă toate fișierele Mach-O din pachet merg pe macOS-ul cerut (LC_BUILD_VERSION / LC_VERSION_MIN_MACOSX).
Scrie fișierele care cer un macOS mai nou și se oprește cu eroare dacă există vreunul.
Folosire: verifica-minos.py <Ratres.app> <13.0>"""
import os, subprocess, sys

app, tinta = sys.argv[1], tuple(int(x) for x in sys.argv[2].split("."))


def minos(f):
    r = subprocess.run(["otool", "-l", f], capture_output=True, text=True)
    if r.returncode != 0:
        return None
    lines, valori = r.stdout.splitlines(), []
    for i, l in enumerate(lines):
        l = l.strip()
        if l == "cmd LC_BUILD_VERSION":
            for m in lines[i + 1:i + 6]:
                if m.strip().startswith("minos "):
                    valori.append(m.split()[1])
        elif l == "cmd LC_VERSION_MIN_MACOSX":
            for m in lines[i + 1:i + 4]:
                if m.strip().startswith("version "):
                    valori.append(m.split()[1])
    return max((tuple(int(x) for x in v.split(".")) for v in valori), default=None)


prea_noi, total = [], 0
for d, _, fs in os.walk(app):
    for n in fs:
        f = os.path.join(d, n)
        if os.path.islink(f):
            continue
        with open(f, "rb") as h:
            magic = h.read(4)
        if magic not in (b"\xcf\xfa\xed\xfe", b"\xce\xfa\xed\xfe", b"\xca\xfe\xba\xbe"):
            continue
        v = minos(f)
        total += 1
        if v and v > tinta:
            prea_noi.append(f"{os.path.relpath(f, app)}: macOS {'.'.join(map(str, v))}")
print(f"verificate: {total} fișiere Mach-O, ținta macOS {sys.argv[2]}")
if prea_noi:
    print("cer un macOS mai nou:\n  " + "\n  ".join(prea_noi))
    sys.exit(1)
