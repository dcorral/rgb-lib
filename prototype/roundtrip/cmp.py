#!/usr/bin/env python3
"""Compares two facts files value by value. Usage: cmp.py <a.json> <b.json>"""
import json, sys
def flat(x, p=''):
    if isinstance(x, dict): return {k2: v2 for k, v in x.items() for k2, v2 in flat(v, f'{p}/{k}').items()}
    if isinstance(x, list): return {k2: v2 for i, v in enumerate(x) for k2, v2 in flat(v, f'{p}[{i}]').items()} or {p: []}
    return {p: x}
a, b = (flat(json.load(open(f))) for f in sys.argv[1:3])
d = [k for k in sorted(set(a) | set(b)) if a.get(k, '<none>') != b.get(k, '<none>')]
print(f'{sys.argv[1]} vs {sys.argv[2]}: {len(a)} values, {len(d)} differ')
for k in d[:25]: print(f'  {k}: {a.get(k, "<none>")} -> {b.get(k, "<none>")}')
