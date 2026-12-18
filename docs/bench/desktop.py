"""Arranque hasta pantalla estable y memoria, igual para las dos apps.

Se captura la pantalla virtual sin parar; "lista" es el primer instante a partir
del cual la imagen ya no difiere (mas de 0.3 %) de la imagen final.
Uso, dentro de xvfb-run + dbus-run-session:  desktop.py bruno|fumi N CORRIDAS
"""
import json, os, pathlib, signal, statistics, subprocess, sys, time
from profile import make

app, n, runs = sys.argv[1], sys.argv[2], int(sys.argv[3])
col = f'/mnt/data/dev/bench/col/c{n}'
BRUNO = '/mnt/data/dev/bench/app/opt/Bruno/bruno'
FUMI = '/mnt/data/dev/target/fumi-desktop/release/fumi-desktop'
WINDOW = 25  # segundos observados

def grab():
    raw = subprocess.run(['xwd', '-root', '-silent'], capture_output=True, check=True).stdout
    return raw[4000::401]

def tree(root):
    kids = {}
    for p in pathlib.Path('/proc').glob('[0-9]*'):
        try:
            ppid = int((p / 'stat').read_text().rsplit(')', 1)[1].split()[1])
        except OSError:
            continue
        kids.setdefault(ppid, []).append(int(p.name))
    out, stack = [], [root]
    while stack:
        pid = stack.pop()
        out.append(pid)
        stack += kids.get(pid, [])
    return out

def measure(pids):
    pss = ticks = 0
    for pid in pids:
        try:
            for line in open(f'/proc/{pid}/smaps_rollup'):
                if line.startswith('Pss:'):
                    pss += int(line.split()[1])
            f = open(f'/proc/{pid}/stat').read().rsplit(')', 1)[1].split()
            ticks += int(f[11]) + int(f[12])
        except OSError:
            pass
    return pss / 1024, ticks / os.sysconf('SC_CLK_TCK')

results = []
for i in range(runs + 1):  # la primera calienta la cache y se descarta
    home = f'/tmp/bench-home-{app}'
    env = dict(os.environ, GTK_USE_PORTAL='0', NO_AT_BRIDGE='1', WEBKIT_DISABLE_COMPOSITING_MODE='1',
               WEBKIT_DISABLE_DMABUF_RENDERER='1', HOME=home, XDG_CONFIG_HOME=f'{home}/.config',
               FUMI_CONFIG_DIR=f'{home}/fumi')
    if app == 'bruno':
        make(home, col)
        cmd = [BRUNO, '--no-sandbox']
    else:
        pathlib.Path(home, '.config').mkdir(parents=True, exist_ok=True)
        cmd = [FUMI, col]
    blank = grab()
    start = time.monotonic()
    proc = subprocess.Popen(cmd, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    frames = []
    while time.monotonic() - start < WINDOW:
        shot = grab()
        frames.append((time.monotonic() - start, shot))
        time.sleep(0.03)
    final = frames[-1][1]
    def near(a, b):
        return sum(x != y for x, y in zip(a, b)) <= len(a) * 0.003
    ready = None
    for t, shot in reversed(frames):
        if not near(shot, final):
            break
        ready = t
    first = next((t for t, s in frames if not near(s, blank)), None)
    if i == 1:
        subprocess.run(['import', '-window', 'root', f'/mnt/data/dev/shots/bench-{app}-{n}.png'])
    pids = tree(proc.pid)
    _, cpu0 = measure(pids)
    time.sleep(10)
    pss, cpu1 = measure(tree(proc.pid))
    os.killpg(proc.pid, signal.SIGKILL)
    proc.wait()
    time.sleep(2)
    if i:
        results.append({'primer_pintado_s': first, 'listo_s': ready, 'memoria_mb': pss,
                        'cpu_reposo_pct': (cpu1 - cpu0) * 10, 'procesos': len(pids)})
        print(app, n, i, results[-1], flush=True)

med = {k: round(statistics.median(r[k] for r in results), 2) for k in results[0]}
print('MEDIANA', app, n, med)
json.dump({'app': app, 'n': n, 'mediana': med, 'corridas': results}, open(f'res-desktop-{app}-{n}.json', 'w'), indent=1)
