"""Cross-check the dedicated synthetic Nature §4 examples and their reports."""
import csv
import json
from pathlib import Path
import sys


def check(root):
    for i, ids in enumerate((
        {
            'units': 'met', 'submission': 'met', 'delivery': 'document',
            'p1-age': 'met', 'p1-50-00-0': 'met', 'p1-lab': 'document',
            'p2-age': 'failed', 'p2-tvoc': 'met', 'p2-50-00-0': 'met',
            'p3-75-07-0': 'met', 'p3-declaration': 'document',
            'p3-route': 'review', 'u1-complete': 'review',
        },
        {
            'units': 'met', 'u1-selection': 'review', 'u1-agency': 'document',
            'u1-r1-71-43-2': 'met', 'u1-r1-50-00-0': 'met',
            'u1-r1-75-07-0': 'failed', 'u1-r2-71-43-2': 'review',
            'u1-r2-50-00-0': 'failed', 'u1-r2-75-07-0': 'missing',
            'u1-report': 'document',
        },
    ), 1):
        variant = root / f'V{i:02}'
        result = json.loads((variant/'Statik.json').read_bytes())
        checks = result['review']['checks']
        data = {x['id']: x for x in checks}
        assert len(data) == len(checks)
        assert not any(key.startswith('nature-vent') for key in data), list(data)
        for key, status in ids.items():
            item = data['nature-air-' + key]
            assert item['outcome'] == status, (key, status, item)
            assert item['source'] == '1367' and item['section'].startswith('4.')
        if i == 2:
            assert data['nature-air-u1-r1-71-43-2']['value'].startswith('<1 ')
            assert data['nature-air-u1-r2-71-43-2']['value'].startswith('<2 ')
        else:
            assert 'nature-air-p3-71-43-2' not in data
        csvfiles = [p for p in variant.glob('*.csv') if 'nature-air-u1' in p.read_text('utf-8-sig')]
        assert csvfiles
        with csvfiles[0].open(encoding='utf-8-sig', newline='') as f:
            rows = {r[0]:r for r in csv.reader(f, delimiter=';') if r}
        for key in ids:
            assert 'nature-air-'+key in rows, key
        print(variant.name, len(ids), 'indoor air checks verified,', len(data), 'unique rules')


if __name__ == '__main__':
    check(Path(sys.argv[1]))
