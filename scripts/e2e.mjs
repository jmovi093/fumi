// Recorrido de punta a punta en un navegador real, sobre una copia de la coleccion demo.
// Uso: node scripts/e2e.mjs [carpeta-de-capturas]
// Requiere: `cargo build` y `npm run build` en ui/. PLAYWRIGHT_FROM=ruta/package.json si no es local.
import { spawn } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import assert from 'node:assert/strict';

const root = join(import.meta.dirname, '..');
const require = createRequire(process.env.PLAYWRIGHT_FROM ?? join(root, 'ui/package.json'));
const { chromium } = require('playwright');

const shots = process.argv[2] ?? join(tmpdir(), 'firu-shots');
mkdirSync(shots, { recursive: true });
const work = mkdtempSync(join(tmpdir(), 'firu-e2e-'));
const demo = join(work, 'Tienda demo');
cpSync(join(root, 'examples/demo'), demo, { recursive: true });
const envFile = join(demo, 'environments/local.bru');
writeFileSync(envFile, readFileSync(envFile, 'utf8').replace('4477', '4491'));

const bin = join(process.env.CARGO_TARGET_DIR ?? join(root, 'target'), 'debug/firu');
const token = 'e2e-0123456789abcdef';
const env = { ...process.env, FIRU_CONFIG_DIR: join(work, 'config') };
const processes = [
  spawn(bin, ['demo', '--port', '4491'], { env, stdio: 'ignore' }),
  spawn(bin, ['serve', work, '--port', '4691', '--token', token], { env, stdio: 'ignore' }),
];
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

let browser;
let page;
const errors = [];
let step = '';
const log = (name) => {
  step = name;
  console.log(`- ${name}`);
};

try {
  await wait(700);
  browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width: 1360, height: 820 }, colorScheme: 'dark' });
  page = await context.newPage();
  page.setDefaultTimeout(8000);
  page.on('pageerror', (e) => errors.push(`[${step}] ${e.message}`));
  page.on('console', (m) => m.type() === 'error' && errors.push(`[${step}] ${m.text()}`));
  const shot = (name) => page.screenshot({ path: join(shots, `${name}.png`) });
  const tree = page.getByRole('tree');
  const open = async (name) => {
    await tree.getByRole('treeitem', { name: new RegExp(name) }).click();
    await page.getByRole('tab', { name: new RegExp(name), selected: true }).waitFor();
  };
  const status = page.locator('.status-line .status');
  const editor = (label) => page.getByRole('textbox', { name: label, exact: true });
  const send = () => page.getByRole('button', { name: 'Enviar' }).click();
  const saved = () => page.waitForFunction(() => !document.querySelector('.tab-close.dirty'));

  log('cargar');
  await page.goto(`http://127.0.0.1:4691/#token=${token}`);
  await tree.getByRole('treeitem', { name: /Iniciar sesion/ }).waitFor();
  assert.equal(new URL(page.url()).hash, '', 'el token no debe quedar en la barra');
  await shot('01-inicio');

  log('iniciar sesion y listar con el token heredado');
  await open('Iniciar sesion');
  await send();
  await status.filter({ hasText: '200' }).waitFor();
  await shot('02-login');
  await open('Listar productos');
  await page.keyboard.press('Control+Enter');
  await status.filter({ hasText: '200' }).waitFor();
  await page.getByRole('tab', { name: /Pruebas/ }).click();
  assert.equal(await page.locator('.checks li[data-passed="false"]').count(), 0);
  assert.ok((await page.locator('.checks li').count()) >= 4);
  await shot('03-pruebas');
  await page.getByRole('tab', { name: 'Body' }).last().click();
  await shot('04-respuesta');

  log('script pre-request');
  await open('Eco');
  await send();
  await status.filter({ hasText: '200' }).waitFor();
  await page.getByRole('tab', { name: /Pruebas/ }).click();
  assert.equal(await page.locator('.checks li[data-passed="false"]').count(), 0);

  log('variable sin definir se marca');
  const url = editor('URL');
  await url.click();
  await page.keyboard.press('Control+a');
  await page.keyboard.type('{{baseUrl}}/echo?x={{noExiste}}');
  await page.locator('.urlbar .cm-var-missing').waitFor();
  assert.equal(await url.textContent(), '{{baseUrl}}/echo?x={{noExiste}}', 'el autocierre no debe duplicar llaves');
  await page.getByRole('tab', { name: /Params/ }).click();
  assert.equal(await page.locator('.kv-key').first().inputValue(), 'x', 'la tabla se rehace desde la url');
  await shot('05-variables');

  log('guardar solo cambia lo editado');
  const eco = join(demo, 'Utilidades/Eco.bru');
  const before = readFileSync(eco, 'utf8');
  await page.keyboard.press('Control+s');
  await saved();
  const after = readFileSync(eco, 'utf8');
  assert.ok(after.includes('url: {{baseUrl}}/echo?x={{noExiste}}'));
  for (const block of ['script:pre-request {', 'tests {', 'body:form-urlencoded {', '~x-apagado']) assert.ok(after.includes(block), block);
  assert.equal(before.slice(before.indexOf('headers {')), after.slice(after.indexOf('headers {')), 'lo demas intacto');

  log('cambio externo en disco');
  writeFileSync(eco, after.replace('name: Eco', 'name: Eco editado por fuera'));
  await tree.getByRole('treeitem', { name: /Eco editado por fuera/ }).waitFor();

  log('ejecutar toda la coleccion');
  writeFileSync(eco, before);
  await page.getByRole('button', { name: 'Ejecutar todo' }).click();
  await page.getByText('8 de 8 peticiones correctas').waitFor({ timeout: 15000 });
  await shot('06-ejecucion');

  log('nueva peticion desde cURL');
  await page.getByRole('button', { name: 'Nueva petición' }).first().click();
  await page.getByRole('dialog').getByRole('textbox').fill('Importada');
  await page.getByRole('button', { name: 'Crear' }).click();
  await page.getByRole('tab', { name: /Importada/ }).waitFor();
  await editor('URL').click();
  await page.keyboard.press('Control+a');
  await page.evaluate(() => {
    const data = new DataTransfer();
    data.setData('text/plain', `curl 'http://127.0.0.1:4491/echo?a=1' -H 'x-uno: 2' -d '{"k":"v"}' -H 'content-type: application/json'`);
    document.activeElement.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
  });
  await send();
  await status.filter({ hasText: '200' }).waitFor();
  await page.keyboard.press('Control+s');
  await saved();
  const imported = readFileSync(join(demo, 'Importada.bru'), 'utf8');
  for (const text of ['post {', 'body: json', 'x-uno: 2', 'body:json {', '"k": "v"', 'a: 1']) assert.ok(imported.includes(text), `${text}\n${imported}`);
  await shot('07-curl');

  log('paleta y entornos');
  await page.keyboard.press('Control+k');
  await page.getByPlaceholder('Buscar petición o acción').fill('crear prod');
  await shot('08-paleta');
  await page.keyboard.press('Enter');
  await page.getByRole('tab', { name: /Crear producto/ }).waitFor();
  await page.getByRole('button', { name: 'Editar entornos' }).click();
  await page.getByRole('dialog').getByText('Variables', { exact: true }).waitFor();
  await wait(300);
  await shot('09-entornos');
  await page.keyboard.press('Escape');
  await page.getByRole('dialog').waitFor({ state: 'detached' });

  log('menu contextual, renombrar y borrar');
  await tree.getByRole('treeitem', { name: /Importada/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Renombrar' }).click();
  await page.getByRole('dialog').getByRole('textbox').fill('Renombrada');
  await page.getByRole('button', { name: 'Renombrar' }).click();
  await page.getByRole('tab', { name: /Renombrada/ }).waitFor();
  await tree.getByRole('treeitem', { name: /Renombrada/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Borrar' }).click();
  await page.getByRole('button', { name: 'Borrar' }).click();
  await tree.getByRole('treeitem', { name: /Renombrada/ }).waitFor({ state: 'detached' });

  log('coleccion creada por fuera, partiendo de una carpeta vacia');
  const empty = join(work, '..', `${work.split('/').pop()}-vacia`);
  mkdirSync(empty);
  processes.push(spawn(bin, ['serve', empty, '--port', '4692', '--token', token], { env, stdio: 'ignore' }));
  await wait(700);
  const second = await context.newPage();
  await second.goto(`http://127.0.0.1:4692/#token=${token}`);
  await second.getByRole('button', { name: 'Crear colección' }).waitFor();
  cpSync(join(root, 'examples/demo'), join(empty, 'copiada'), { recursive: true });
  await second.getByRole('treeitem', { name: /Iniciar sesion/ }).waitFor();
  await second.close();
  rmSync(empty, { recursive: true, force: true });

  log('tema claro');
  await open('Listar productos');
  await page.getByRole('button', { name: 'Cambiar tema' }).click();
  await send();
  await status.filter({ hasText: '200' }).waitFor();
  await wait(200);
  await shot('10-claro');

  log('celular');
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true, colorScheme: 'dark' });
  const mobile = await phone.newPage();
  mobile.setDefaultTimeout(8000);
  mobile.on('pageerror', (e) => errors.push(`[movil] ${e.message}`));
  await mobile.goto(`http://127.0.0.1:4691/#token=${token}`);
  await mobile.getByRole('button', { name: 'Mostrar colección' }).click();
  await wait(300);
  await mobile.screenshot({ path: join(shots, '11-movil-arbol.png') });
  await mobile.getByRole('treeitem', { name: /Listar productos/ }).click();
  await mobile.getByRole('button', { name: 'Enviar' }).click();
  await mobile.locator('.status-line .status').waitFor();
  await wait(300);
  await mobile.screenshot({ path: join(shots, '12-movil-respuesta.png') });
  const overflow = await mobile.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  assert.ok(overflow <= 0, `la pagina se desborda ${overflow}px en celular`);

  assert.deepEqual(errors, [], 'errores en la consola del navegador');
  console.log(`\nrecorrido correcto. Capturas en ${shots}`);
} catch (error) {
  console.error(`\nFALLO en "${step}":`, error.message.slice(0, 1500));
  if (errors.length) console.error(errors.slice(0, 10).join('\n'));
  await page?.screenshot({ path: join(shots, 'fallo.png') }).catch(() => {});
  process.exitCode = 1;
} finally {
  await browser?.close();
  processes.forEach((p) => p.kill());
  rmSync(work, { recursive: true, force: true });
}
