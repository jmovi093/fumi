"""Crea un HOME temporal de Bruno con una coleccion ya registrada."""
import json, pathlib, shutil

TEMPLATE = pathlib.Path('/mnt/data/dev/bench/bruno-home')

def make(dest, collection):
    shutil.rmtree(dest, ignore_errors=True)
    shutil.copytree(TEMPLATE, dest, symlinks=True, ignore=shutil.ignore_patterns('Cache*', 'Code Cache', 'GPUCache', 'Singleton*', 'tmp', 'transient'))
    for f in pathlib.Path(dest).rglob('*'):
        if f.is_file() and f.suffix in ('.json', '.yml'):
            f.write_text(f.read_text().replace('/tmp/bh', str(dest)))
    ws = pathlib.Path(dest, '.config/bruno/default-workspace/workspace.yml')
    ws.write_text(f'opencollection: 1.0.0\ninfo:\n  name: "My Workspace"\n  type: workspace\n\ncollections:\n  - name: "bench"\n    path: "{collection}"\n\nspecs:\n\ndocs: \'\'\n')
    snap = pathlib.Path(dest, '.config/bruno/ui-state-snapshot.json')
    data = json.loads(snap.read_text())
    for w in data.get('workspaces', []):
        w['collections'] = [collection]
    data['collections'] = []
    data['tabs'] = []
    snap.write_text(json.dumps(data))
