import json, io

out = []

def find_nr(x):
    if isinstance(x, dict):
        if 'fields' in x and 'methods' in x:
            return x
        for v in x.values():
            r = find_nr(v)
            if r is not None:
                return r
    return None

for name in ['Environment', 'Food', 'Gene', 'Link']:
    d = json.load(io.open(f'us002-{name}-class.json', encoding='utf-8-sig'))
    nr = find_nr(d)
    if not nr:
        out.append(f'=== {name} === NO RESULT')
        continue
    out.append(f'=== {name} ===')
    out.append(
        'fields: '
        + ', '.join(f"{f.get('name')}:{f.get('reported_type')}" for f in nr.get('fields', []))
    )
    out.append(
        'methods: ' + ', '.join(m.get('reported_signature', '?') for m in nr.get('methods', []))
    )

io.open('us002-entity-summary.txt', 'w', encoding='utf-8').write('\n'.join(out))
print('\n'.join(out)[:2000])