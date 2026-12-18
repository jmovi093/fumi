// Compara Fumi con el parser oficial de Bruno en los dos sentidos.
// Uso: npm test   (opcional: BRU_DIRS=/ruta:/otra para revisar colecciones reales, solo lectura)
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, basename, dirname } from 'node:path';
import { isDeepStrictEqual } from 'node:util';

const require = createRequire(import.meta.url);
const bru = require('@usebruno/lang');
const root = join(import.meta.dirname, '../..');

execFileSync('cargo', ['build', '-q', '-p', 'fumi-lang', '--example', 'bru_tool'], { cwd: root, stdio: 'inherit' });
const target = process.env.CARGO_TARGET_DIR || join(root, 'target');
const tool = join(target, 'debug/examples/bru_tool');
const run = (mode, kind, input) => execFileSync(tool, [mode, kind], { input, encoding: 'utf8' });

// Reduce ambos modelos a la misma forma.
const kv = (list = []) => list.map((e) => [e.key ?? e.name, String(e.value ?? ''), e.enabled !== false]);
const trimText = (s) => (s ?? '').replace(/\s+$/, '');

function fromOfficial(j) {
  const body = j.body ?? {};
  const multipart = (body.multipartForm ?? []).map((p) => {
    let v = p.type === 'file' ? `@file(${p.value.join('|')})` : p.value;
    if (p.contentType) v += ` @contentType(${p.contentType})`;
    return [p.name, v, p.enabled];
  });
  return {
    name: j.meta?.name ?? '',
    method: j.http?.method ?? '',
    url: j.http?.url ?? '',
    headers: kv(j.headers),
    query: kv((j.params ?? []).filter((p) => p.type === 'query')),
    path: kv((j.params ?? []).filter((p) => p.type === 'path')),
    json: trimText(body.json),
    text: trimText(body.text),
    xml: trimText(body.xml),
    form: kv(body.formUrlEncoded),
    multipart,
    varsPre: kv(j.vars?.req),
    varsPost: kv(j.vars?.res),
    assertions: kv(j.assertions),
    pre: trimText(j.script?.req),
    post: trimText(j.script?.res),
    tests: trimText(j.tests),
    docs: trimText(j.docs),
  };
}

function fromFumi(j) {
  return {
    name: j.name,
    method: j.method,
    url: j.url,
    headers: kv(j.headers),
    query: kv(j.query),
    path: kv(j.path_params),
    json: trimText(j.body.json),
    text: trimText(j.body.text),
    xml: trimText(j.body.xml),
    form: kv(j.body.form_urlencoded),
    multipart: kv(j.body.multipart),
    varsPre: kv(j.vars_pre),
    varsPost: kv(j.vars_post),
    assertions: kv(j.assertions),
    pre: trimText(j.script_pre),
    post: trimText(j.script_post),
    tests: trimText(j.tests),
    docs: trimText(j.docs),
  };
}

let checked = 0;
let failed = 0;
function same(label, expected, actual) {
  checked++;
  if (isDeepStrictEqual(expected, actual)) return;
  failed++;
  console.error(`\nFALLA: ${label}`);
  for (const key of Object.keys(expected)) {
    if (!isDeepStrictEqual(expected[key], actual[key])) {
      console.error(`  ${key}\n    bruno: ${JSON.stringify(expected[key])}\n    fumi : ${JSON.stringify(actual[key])}`);
    }
  }
}

// Casos dificiles generados con el escritor oficial.
const hostile = {
  meta: { name: 'Caso dificil: {llaves} y "comillas"', type: 'http', seq: '3' },
  http: { method: 'post', url: 'https://x.dev/a/:id?q={{q}}&n=1', body: 'json', auth: 'bearer' },
  headers: [
    { name: 'content-type', value: 'application/json', enabled: true },
    { name: 'x-off', value: 'no', enabled: false },
    { name: 'clave con espacio', value: 'a: b: c', enabled: true },
    { name: 'multi', value: 'linea uno\n  linea dos\n}\nlinea tres', enabled: true },
    { name: 'vacio', value: '', enabled: true },
    { name: 'unicode', value: 'ñandú — 漢字', enabled: true },
  ],
  params: [
    { name: 'q', value: '{{q}}', type: 'query', enabled: true },
    { name: 'id', value: '42', type: 'path', enabled: true },
  ],
  auth: { bearer: { token: '{{token}}' } },
  body: {
    json: '{\n  "a": "}",\n\n  "b": {\n    "c": [1, 2]\n  }\n}',
    formUrlEncoded: [{ name: 'usuario', value: 'josue', enabled: true }],
    multipartForm: [
      { name: 'archivo', value: ['./a.png'], type: 'file', contentType: 'image/png', enabled: true },
      { name: 'nota', value: 'hola', type: 'text', contentType: '', enabled: true },
    ],
  },
  vars: { req: [{ name: 'q', value: 'uno', enabled: true }], res: [{ name: 'token', value: 'res.body.token', enabled: true }] },
  assertions: [
    { name: 'res.status', value: 'eq 200', enabled: true },
    { name: 'res.body["a b"]', value: 'isString', enabled: false },
  ],
  script: { req: 'const a = {\n  b: 1\n};\nbru.setVar("a", a);', res: 'if (true) {\n\n}' },
  tests: 'test("ok", function () {\n  expect(res.getStatus()).to.equal(200);\n});',
  docs: '# Titulo\n\n```json\n{\n}\n```',
};

const hostileBru = bru.jsonToBruV2(structuredClone(hostile));
same('Fumi lee lo que escribe Bruno', fromOfficial(bru.bruToJsonV2(hostileBru)), fromFumi(JSON.parse(run('read', 'request', hostileBru))));

const model = JSON.parse(run('read', 'request', hostileBru));
const rewritten = run('write', 'request', JSON.stringify(model));
same('Bruno lee lo que escribe Fumi', fromOfficial(bru.bruToJsonV2(hostileBru)), fromOfficial(bru.bruToJsonV2(rewritten)));

const envBru = bru.envJsonToBruV2({
  variables: [
    { name: 'baseUrl', value: 'http://localhost:3000', enabled: true, secret: false },
    { name: 'off', value: 'x', enabled: false, secret: false },
    { name: 'pem', value: 'a\nb', enabled: true, secret: false },
    { name: 'token', value: '', enabled: true, secret: true },
  ],
});
const fumiEnv = JSON.parse(run('read', 'env', envBru));
const officialEnv = bru.bruToEnvJsonV2(envBru).variables;
same(
  'entorno',
  { vars: kv(officialEnv.filter((v) => !v.secret)), secrets: officialEnv.filter((v) => v.secret).map((v) => v.name) },
  { vars: kv(fumiEnv.vars), secrets: fumiEnv.secrets.map((v) => v.key) },
);

// Colecciones reales, si se indican.
function walk(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (name === 'node_modules' || name.startsWith('.')) return [];
    return statSync(path).isDirectory() ? walk(path) : path.endsWith('.bru') ? [path] : [];
  });
}
for (const dir of (process.env.BRU_DIRS ?? join(root, 'examples')).split(':').filter(Boolean)) {
  for (const path of walk(dir)) {
    if (basename(dirname(path)) === 'environments' || ['folder.bru', 'collection.bru'].includes(basename(path))) continue;
    const src = readFileSync(path, 'utf8');
    same(path, fromOfficial(bru.bruToJsonV2(src)), fromFumi(JSON.parse(run('read', 'request', src))));
  }
}

console.log(`compat: ${checked - failed}/${checked} iguales`);
process.exit(failed ? 1 : 0);
