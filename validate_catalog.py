#!/usr/bin/env python3
"""Validate catalog.conf before opening a pull request."""
import sys

COLOURS = {"cyan", "green", "yellow", "magenta", "orange", "white", "blue", "red"}
RESERVED = {"j", "k"}
names, errors = set(), []
for number, line in enumerate(open("catalog.conf"), 1):
    line = line.strip()
    if not line or line.startswith("#"):
        continue
    parts = [p.strip() for p in line.split("|")]
    if len(parts) not in (9, 10):
        errors.append(f"line {number}: expected 9 or 10 fields, got {len(parts)}")
        continue
    category, key, name, desc, run, install, icon, colour, pause = parts[:9]
    if len(key) != 1 or key.isupper():
        errors.append(f"line {number}: key must be one lowercase character")
    if key in RESERVED:
        errors.append(f"line {number}: key '{key}' is reserved for movement")
    if name.lower() in names:
        errors.append(f"line {number}: duplicate app name '{name}'")
    names.add(name.lower())
    if colour not in COLOURS:
        errors.append(f"line {number}: unknown colour '{colour}'")
    if pause not in ("true", "false"):
        errors.append(f"line {number}: pause must be true or false")
    try:
        int(icon, 16)
    except ValueError:
        errors.append(f"line {number}: icon must be hex, e.g. f11b")
    if len(parts) == 10 and parts[9] != "legend":
        if parts[9].startswith("community:"):
            author = parts[9][len("community:"):].strip()
            if not author or author.lower() in ("anonymous", "anon", "unknown"):
                errors.append(f"line {number}: community apps need a real author name, no anonymous")
        else:
            errors.append(f"line {number}: 10th field may only be 'legend' or 'community:AuthorName'")
if errors:
    print("\n".join(errors))
    sys.exit(1)
print(f"catalog.conf OK: {len(names)} apps")
