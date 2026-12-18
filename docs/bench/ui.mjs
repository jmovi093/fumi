// Tiempos de interfaz: clic hasta ver el resultado. Uso: ui.mjs bruno|fumi N CORRIDAS
import { spawn, execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { rmSync, mkdirSync, symlinkSync, writeFileSync } from 'node:fs';
const require = createRequire('/home/jmovi/tools/app-recon/package.json');
const { chromium } = require('playwright');
const [app, n, runs] = process.argv.slice(2);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const urlShows = (page, i) =>
  page.waitForFunction((needle) => [...document.querySelectorAll('.CodeMirror-line, .cm-line')].some((e) => e.offsetParent && e.textContent.endsWith(needle)), `/echo?i=${i}`, { polling: 'raf', timeout: 60000 });
const timed = async (action, ready) => { const t = performance.now(); await action(); await ready(); return Math.round(performance.now() - t); };
const results = [];
for (let run = 0; run < Number(runs); run++) {
  let proc, browser, page;
  const r = {};
  if (app === 'bruno') {
    const home = '/tmp/bench-home-bruno';
    execFileSync('python3', ['-c', `from profile import make; make('${home}','/mnt/data/dev/bench/col/c${n}')`]);
    proc = spawn('/mnt/data/dev/bench/app/opt/Bruno/bruno', ['--no-sandbox', '--remote-debugging-port=9333'], { detached: true, stdio: 'ignore', env: { ...process.env, HOME: home, XDG_CONFIG_HOME: `${home}/.config` } });
    for (let i = 0; i < 100 && !browser; i++) { await sleep(200); browser = await chromium.connectOverCDP('http://127.0.0.1:9333').catch(() => null); }
    for (let i = 0; i < 100 && !browser.contexts()[0].pages().length; i++) await sleep(200);
    page = browser.contexts()[0].pages()[0];
    const name = page.getByText(`bench${n}`, { exact: true }).first();
    await name.waitFor();
    await sleep(3000);
    r.abrir_coleccion_ms = await timed(() => name.click(), () => page.getByText('Grupo 00', { exact: true }).first().waitFor({ timeout: 60000 }).then(() => page.getByText(`${n} requests in collection`).waitFor({ timeout: 60000 })));
    await sleep(3000);
    r.abrir_carpeta_ms = await timed(() => page.getByText('Grupo 00', { exact: true }).first().click(), () => page.getByText('Req 0000', { exact: true }).first().waitFor());
  } else {
    const ws = '/tmp/bench-ws';
    rmSync(ws, { recursive: true, force: true });
    mkdirSync(`${ws}/cfg`, { recursive: true });
    execFileSync('cp', ['-r', '/mnt/data/dev/bench/col/c10', `${ws}/a`]);
    execFileSync('cp', ['-r', `/mnt/data/dev/bench/col/c${n}`, `${ws}/b`]);
    proc = spawn('/mnt/data/dev/bench/fumi-new', ['serve', ws, '--port', '4695', '--token', 'bench-0123456789abcdef'], { detached: true, stdio: 'ignore', env: { ...process.env, FUMI_CONFIG_DIR: `${ws}/cfg` } });
    await sleep(500);
    browser = await chromium.launch({ headless: false });
    page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    await page.goto('http://127.0.0.1:4695/#token=bench-0123456789abcdef');
    await page.getByRole('combobox', { name: 'Colección' }).waitFor();
    await sleep(2000);
    await page.getByRole('combobox', { name: 'Colección' }).click();
    const option = page.getByRole('option', { name: `bench${n}`, exact: true });
    await option.waitFor();
    await sleep(300);
    const last = `Req ${String(n - 1).padStart(4, '0')}`;
    r.abrir_coleccion_ms = await timed(() => option.click(), () => page.getByText(last, { exact: true }).waitFor({ state: 'attached', timeout: 60000 }));
    await sleep(2000);
  }
  r.abrir_peticion_ms = await timed(() => page.getByText('Req 0000', { exact: true }).first().click(), () => urlShows(page, 0));
  await sleep(1500);
  r.abrir_otra_peticion_ms = await timed(() => page.getByText('Req 0001', { exact: true }).first().click(), () => urlShows(page, 1));
  results.push(r);
  console.log(app, n, run, JSON.stringify(r));
  await browser.close().catch(() => {});
  try { process.kill(-proc.pid, 'SIGKILL'); } catch {}
  await sleep(2000);
}
const med = Object.fromEntries(Object.keys(results[0]).map((k) => [k, results.map((r) => r[k]).sort((a, b) => a - b)[Math.floor(results.length / 2)]]));
console.log('MEDIANA', app, n, JSON.stringify(med));
writeFileSync(`res-ui-${app}-${n}.json`, JSON.stringify({ app, n, mediana: med, corridas: results }, null, 1));
