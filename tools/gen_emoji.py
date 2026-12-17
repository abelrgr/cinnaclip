#!/usr/bin/env python3
"""Genera data/emoji.tsv desde emojibase-data (es + en + shortcodes github).
Uso: python3 tools/gen_emoji.py <ruta a package de emojibase-data> data/emoji.tsv
Columnas: grupo, versión, emoji, tonos de piel (separados por espacio), etiqueta es, términos de búsqueda,
etiqueta en (al final: los datos viejos, sin ella, siguen sirviendo)"""
import json, sys, os
pkg, out = sys.argv[1], sys.argv[2]
es = {e['hexcode']: e for e in json.load(open(os.path.join(pkg, 'es/data.json')))}
en = json.load(open(os.path.join(pkg, 'en/data.json')))
gh = json.load(open(os.path.join(pkg, 'en/shortcodes/github.json')))
rows = []
for e in en:
    g = e.get('group')
    if g is None or g == 2:  # sin grupo o "componentes"
        continue
    s = es.get(e['hexcode'], {})
    sc = gh.get(e['hexcode'], [])
    if isinstance(sc, str): sc = [sc]
    terms = [s.get('label', '')] + s.get('tags', []) + [e['label']] + e.get('tags', []) + sc
    skins = ' '.join(k['emoji'] for k in e.get('skins', []) if k.get('tone') is not None and not isinstance(k.get('tone'), list))
    clean = lambda t: t.replace('\t', ' ').replace('\n', ' ')
    rows.append((e['order'], g, e.get('version', 0), e['emoji'], skins, clean(s.get('label', e['label'])), clean(' '.join(terms).lower()), clean(e['label'])))
rows.sort()
with open(out, 'w') as f:
    for r in rows:
        f.write('\t'.join(str(x) for x in r[1:]) + '\n')
print(len(rows), 'emojis')
