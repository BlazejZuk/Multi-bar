#!/usr/bin/env python3
"""Compares the texts in src/ with the Polish table in src/lang.rs: prints texts without an entry, entries nobody uses,
and mistakes such as another number of choices. Texts that people never read are left out below; add new ones there."""
import glob, os, re, sys
os.chdir(os.path.dirname(os.path.abspath(__file__)) + "/../src")
LIT = r'"((?:[^"\\]|\\.)*)"'
def whole(s):   # a literal, or several in concat!()
    return re.sub(r"\\(?:u\{(\w+)\}|x(\w\w))", lambda m: chr(int(m.group(1) or m.group(2), 16)), "".join(re.findall(LIT, s)))
def plain(s):   # without comments, letters like '"', and line ends inside of texts
    s = re.sub(r"""(?s)("(?:[^"\\]|\\.)*")|//[^\n]*|/\*.*?\*/|'(?:[^'\\\n]|\\[^'\n]+|\\')'""", lambda m: m.group(1) or "", s)
    return re.sub(r"\\\n\s*", "", s)
text = plain(open("lang.rs", encoding="utf-8").read())
G = r'\s*("(?:[^"\\]|\\.)*"|concat!\((?:\s*"(?:[^"\\]|\\.)*"\s*,?)+\s*\))'
table = [(whole(a), whole(b)) for a, b in re.findall(r"\(" + G + r"\s*," + G + r"\s*,?\s*\)\s*,", text)]
keys, bad = {}, 0
for a, b in table:
    if a in keys: print("twice:", a); bad += 1
    keys[a] = b
for a, b in table:
    counted = a.startswith("%1 ") or a.startswith("An animation with")
    if "%1" not in a and "|" in a and "{" not in a and a.count("|") != b.count("|"): print("other number of choices:", a, "=", b); bad += 1
    if "%1" in a and "|" in a and "{" not in a and b.count("|") != 2: print("needs three forms:", a); bad += 1
    if set(re.findall("%[12]", a)) != set(re.findall("%[12]", b)): print("other places for %1, %2:", a); bad += 1
    if b in keys and keys[b] != b: print("the Polish text is an English one as well:", b); bad += 1
code = "".join(plain(open(f, encoding="utf-8").read()) for f in sorted(glob.glob("**/*.rs", recursive=True)) if f != "lang.rs")
code = "\n".join(l for l in code.split("\n") if not re.search(r'logf!\(|LoadLibrary|className|lpszClassName|#define|RegisterWindowMessage|RegGetValue|GetEnvironment', l))
used = {whole(m.group(0)) for m in re.finditer(G, code)}
used |= {p for u in used if "\\0" in u for p in u.split("\\0")}
for a, _ in table:
    if a not in used: print("not in the program:", a); bad += 1
if "-v" in sys.argv:
    for u in sorted(used):
        if u not in keys and re.search("[A-Za-z]{2}", u): print("no Polish:", u)
sys.exit(bad > 0)
