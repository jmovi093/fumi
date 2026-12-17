// Colecciones .bru identicas para los dos programas.
import { mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
for (const n of [10, 100, 1000]) {
  const dir = `/mnt/data/dev/bench/col/c${n}`;
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(join(dir, 'environments'), { recursive: true });
  writeFileSync(join(dir, 'bruno.json'), JSON.stringify({ version: '1', name: `bench${n}`, type: 'collection' }));
  writeFileSync(join(dir, 'environments/local.bru'), 'vars {\n  baseUrl: http://127.0.0.1:4499\n}\n');
  for (let i = 0; i < n; i++) {
    const folder = join(dir, `Grupo ${String(Math.floor(i / 50)).padStart(2, '0')}`);
    mkdirSync(folder, { recursive: true });
    const id = String(i).padStart(4, '0');
    writeFileSync(join(folder, `Req ${id}.bru`), `meta {\n  name: Req ${id}\n  type: http\n  seq: ${(i % 50) + 1}\n}\n\nget {\n  url: {{baseUrl}}/echo?i=${i}\n  body: none\n  auth: none\n}\n\nassert {\n  res.status: eq 200\n}\n\ntests {\n  test("responde", function() {\n    expect(res.body.method).to.equal("GET");\n  });\n}\n`);
  }
}
