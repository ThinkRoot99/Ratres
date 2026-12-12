#!/usr/bin/env python3
"""Strânge în Contents/Frameworks bibliotecile din MacPorts sau Homebrew (RATRES_PREFIX) de care au nevoie programul și modulele lui, cu căile schimbate
spre @executable_path/../Frameworks. Fără întrebări (dylibbundler se oprește și așteaptă un răspuns de la tastatură
când nu găsește o bibliotecă).
Folosire: strange-biblioteci.py <Frameworks> <program> [module...]"""
import os, shutil, subprocess, sys

FW, files = sys.argv[1], sys.argv[2:]
PREFIX = "@executable_path/../Frameworks/"
BREW = os.environ.get("RATRES_PREFIX") or subprocess.run(["brew", "--prefix"], capture_output=True, text=True).stdout.strip()
os.makedirs(FW, exist_ok=True)


def out(*a):
    return subprocess.run(a, capture_output=True, text=True, check=True).stdout


def deps(f):
    lines = out("otool", "-L", f).splitlines()[1:]
    return [l.strip().split(" (")[0] for l in lines]


def rpaths(f):
    r, lines = [], out("otool", "-l", f).splitlines()
    for i, l in enumerate(lines):
        if l.strip() == "cmd LC_RPATH":
            r.append(lines[i + 2].strip().split()[1])
    return [p.replace("@loader_path", os.path.dirname(f)).replace("@executable_path", os.path.dirname(files[0])) for p in r]


def resolve(dep, f, origin):
    """origin = fișierul original (din Homebrew), ca @loader_path și rpath-urile să ducă unde trebuie."""
    if dep.startswith("@rpath/"):
        rest = dep[len("@rpath/"):]
        for d in rpaths(origin) + [os.path.join(BREW, "lib")]:
            p = os.path.join(d, rest)
            if os.path.exists(p):
                return os.path.realpath(p)
    elif dep.startswith("@loader_path/"):
        p = os.path.join(os.path.dirname(origin), dep[len("@loader_path/"):])
        if os.path.exists(p):
            return os.path.realpath(p)
    elif os.path.exists(dep):
        return os.path.realpath(dep)
    p = os.path.join(BREW, "lib", os.path.basename(dep))
    if os.path.exists(p):
        return os.path.realpath(p)
    sys.exit(f"nu găsesc {dep} (cerută de {f})")


copied = {}  # calea reală din Homebrew -> numele din Frameworks
queue = [(f, os.path.realpath(f)) for f in files]
done = set()
while queue:
    f, origin = queue.pop()
    if f in done:
        continue
    done.add(f)
    os.chmod(f, 0o755)
    for dep in deps(f):
        if dep.startswith(("/usr/lib/", "/System/")) or dep.startswith(PREFIX):
            continue
        real = resolve(dep, f, origin)
        name = copied.get(real)
        if name is None:
            name = os.path.basename(dep)
            dest = os.path.join(FW, name)
            if not os.path.exists(dest):
                shutil.copy2(real, dest)
                os.chmod(dest, 0o755)
                subprocess.run(["install_name_tool", "-id", PREFIX + name, dest], check=True, capture_output=True)
            copied[real] = name
            queue.append((dest, real))
        r = subprocess.run(["install_name_tool", "-change", dep, PREFIX + name, f], capture_output=True, text=True)
        if r.returncode != 0:
            sys.exit(f"install_name_tool nu poate schimba {dep} în {f}:\n{r.stderr}")
print(f"{len(copied)} biblioteci în {FW}")
