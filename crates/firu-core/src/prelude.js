'use strict';
// API compatible con los scripts de Bruno. Corre dentro de QuickJS.
(() => {
  const S = globalThis.__state;
  delete globalThis.__state;

  const out = { tests: [], assertions: [], logs: [], next_request: null, skip: false, stop: false, error: null };
  const env = S.env, runtime = S.runtime, collection = S.collection;

  const has = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
  const show = (v) => {
    if (typeof v === 'string') return JSON.stringify(v);
    if (typeof v === 'function') return 'function';
    if (v === undefined) return 'undefined';
    try { const s = JSON.stringify(v); return s.length > 120 ? s.slice(0, 117) + '...' : s; } catch { return String(v); }
  };
  const printable = (v) => (typeof v === 'string' ? v : v instanceof Error ? v.message : show(v));

  const log = (level) => (...args) => {
    if (out.logs.length < 500) out.logs.push({ level, text: args.map(printable).join(' ') });
  };
  globalThis.console = { log: log('log'), info: log('info'), warn: log('warn'), error: log('error'), debug: log('debug') };

  // ---- variables ----
  const get = (path, root) => path.split('.').reduce((o, p) => (o == null ? undefined : o[p]), root);
  const merged = () => ({
    ...collection, ...env, ...S.folder, ...S.request, ...runtime,
  });
  const interpolate = (text) => {
    if (typeof text !== 'string') return text;
    const all = merged();
    return text.replace(/\{\{([^{}]+)\}\}/g, (match, name) => {
      let value = name.startsWith('process.env.')
        ? S.process_env[name.slice(12)]
        : has(all, name) ? all[name] : get(name, all);
      if (value === undefined) return match;
      return typeof value === 'object' ? JSON.stringify(value) : String(value);
    });
  };
  const assign = (map) => (key, value) => {
    if (typeof key !== 'string' || !key) throw new Error('el nombre de la variable es obligatorio');
    map[key] = value;
  };
  const remove = (map) => (key) => { delete map[key]; };

  const bru = {
    setEnvVar: assign(env), getEnvVar: (k) => interpolate(env[k]), deleteEnvVar: remove(env),
    hasEnvVar: (k) => has(env, k), getAllEnvVars: () => ({ ...env }),
    setVar: assign(runtime), getVar: (k) => interpolate(runtime[k]), deleteVar: remove(runtime),
    hasVar: (k) => has(runtime, k), getAllVars: () => ({ ...runtime }),
    deleteAllVars: () => Object.keys(runtime).forEach((k) => delete runtime[k]),
    setCollectionVar: assign(collection), getCollectionVar: (k) => interpolate(collection[k]),
    deleteCollectionVar: remove(collection), hasCollectionVar: (k) => has(collection, k),
    // Firu no tiene entornos globales: se tratan como runtime para no romper scripts.
    setGlobalEnvVar: assign(runtime), getGlobalEnvVar: (k) => runtime[k],
    getFolderVar: (k) => interpolate(S.folder[k]), getRequestVar: (k) => interpolate(S.request[k]),
    getProcessEnv: (k) => S.process_env[k],
    getEnvName: () => S.env_name, getCollectionName: () => S.collection_name,
    interpolate,
    setNextRequest: (name) => { out.next_request = name; },
    sleep: async () => {},
    runner: {
      setNextRequest: (name) => { out.next_request = name; },
      skipRequest: () => { out.skip = true; },
      stopExecution: () => { out.stop = true; },
    },
    cwd: () => S.collection_path,
  };
  globalThis.bru = bru;

  // ---- req ----
  const headers = S.req.headers;
  const findHeader = (name) => headers.findIndex(([k]) => k.toLowerCase() === String(name).toLowerCase());
  let body = S.req.body;
  const req = {
    getUrl: () => S.req.url, setUrl: (u) => { S.req.url = String(u); },
    getMethod: () => S.req.method, setMethod: (m) => { S.req.method = String(m).toUpperCase(); },
    getName: () => S.request_name,
    getAuthMode: () => S.auth_mode,
    getHeader: (n) => { const i = findHeader(n); return i < 0 ? undefined : headers[i][1]; },
    setHeader: (n, v) => { const i = findHeader(n); if (i < 0) headers.push([String(n), String(v)]); else headers[i] = [String(n), String(v)]; },
    deleteHeader: (n) => { const i = findHeader(n); if (i >= 0) headers.splice(i, 1); },
    getHeaders: () => Object.fromEntries(headers),
    setHeaders: (h) => { headers.length = 0; for (const [k, v] of Object.entries(h)) headers.push([k, String(v)]); },
    getBody: () => { if (typeof body !== 'string') return body ?? undefined; try { return JSON.parse(body); } catch { return body; } },
    setBody: (b) => { body = typeof b === 'string' || b == null ? b : JSON.stringify(b); },
    getTimeout: () => undefined, setTimeout: () => {}, setMaxRedirects: () => {},
  };
  Object.defineProperties(req, {
    url: { get: req.getUrl, set: req.setUrl }, method: { get: req.getMethod, set: req.setMethod },
    headers: { get: req.getHeaders, set: req.setHeaders }, body: { get: req.getBody, set: req.setBody },
  });
  globalThis.req = req;

  // ---- res ----
  if (S.res) {
    const r = S.res;
    const res = (path) => get(String(path), r.body);
    Object.assign(res, {
      status: r.status, statusText: r.status_text, headers: r.headers, body: r.body,
      responseTime: r.response_time, url: r.url,
      getStatus: () => r.status, getStatusText: () => r.status_text,
      getHeader: (n) => r.headers[String(n).toLowerCase()], getHeaders: () => r.headers,
      getBody: () => res.body, setBody: (b) => { res.body = b; },
      getResponseTime: () => r.response_time, getUrl: () => r.url,
      getSize: () => ({ body: r.size, headers: 0, total: r.size }),
    });
    globalThis.res = res;
  }

  // ---- expect ----
  class AssertionError extends Error {
    constructor(message) { super(message); this.name = 'AssertionError'; }
  }
  const typeName = (v) => (v === null ? 'null' : Array.isArray(v) ? 'array' : typeof v);
  const deepEqual = (a, b) => {
    if (Object.is(a, b)) return true;
    if (typeof a !== 'object' || typeof b !== 'object' || !a || !b) return false;
    if (Array.isArray(a) !== Array.isArray(b)) return false;
    const keys = Object.keys(a);
    return keys.length === Object.keys(b).length && keys.every((k) => has(b, k) && deepEqual(a[k], b[k]));
  };
  const sizeOf = (v) => (typeof v === 'string' || Array.isArray(v) ? v.length
    : v instanceof Map || v instanceof Set ? v.size : v && typeof v === 'object' ? Object.keys(v).length : undefined);

  class Assertion {
    constructor(value, message) { this.value = value; this.message = message; this.negated = false; this.isDeep = false; }
    check(ok, text) {
      if (ok !== this.negated) return this;
      const not = this.negated ? 'not ' : '';
      throw new AssertionError((this.message ? this.message + ': ' : '') + `expected ${show(this.value)} ${not}${text}`);
    }
    get not() { this.negated = !this.negated; return this; }
    get deep() { this.isDeep = true; return this; }
    equal(x) { return this.check(this.isDeep ? deepEqual(this.value, x) : this.value === x, `to equal ${show(x)}`); }
    eql(x) { return this.check(deepEqual(this.value, x), `to deeply equal ${show(x)}`); }
    a(type) { return this.check(typeName(this.value) === String(type).toLowerCase(), `to be a ${type}`); }
    include(x) {
      const v = this.value;
      let ok = false;
      if (typeof v === 'string') ok = v.includes(x);
      else if (Array.isArray(v)) ok = v.some((i) => (this.isDeep ? deepEqual(i, x) : i === x));
      else if (v && typeof v === 'object') ok = Object.keys(x).every((k) => deepEqual(v[k], x[k]));
      return this.check(ok, `to include ${show(x)}`);
    }
    property(name, ...rest) {
      const ok = this.value != null && Object(this.value)[name] !== undefined;
      this.check(rest.length ? ok && this.value[name] === rest[0] : ok,
        `to have property ${show(name)}` + (rest.length ? ` of ${show(rest[0])}` : ''));
      if (ok && !this.negated) this.value = this.value[name];
      return this;
    }
    keys(...names) {
      const wanted = names.flat();
      const actual = Object.keys(this.value ?? {});
      return this.check(wanted.length === actual.length && wanted.every((k) => actual.includes(k)), `to have keys ${show(wanted)}`);
    }
    members(list) {
      const ok = Array.isArray(this.value) && this.value.length === list.length &&
        list.every((x) => this.value.some((y) => (this.isDeep ? deepEqual(x, y) : x === y)));
      return this.check(ok, `to have members ${show(list)}`);
    }
    lengthOf(n) { return this.check(sizeOf(this.value) === Number(n), `to have length ${n}`); }
    above(n) { return this.check(this.value > n, `to be above ${show(n)}`); }
    least(n) { return this.check(this.value >= n, `to be at least ${show(n)}`); }
    below(n) { return this.check(this.value < n, `to be below ${show(n)}`); }
    most(n) { return this.check(this.value <= n, `to be at most ${show(n)}`); }
    within(a, b) { return this.check(this.value >= a && this.value <= b, `to be within ${show(a)}..${show(b)}`); }
    match(re) { return this.check(re.test(this.value), `to match ${re}`); }
    oneOf(list) { return this.check(list.some((x) => deepEqual(x, this.value)), `to be one of ${show(list)}`); }
    startWith(s) { return this.check(typeof this.value === 'string' && this.value.startsWith(s), `to start with ${show(s)}`); }
    endWith(s) { return this.check(typeof this.value === 'string' && this.value.endsWith(s), `to end with ${show(s)}`); }
    status(code) { return this.check(this.value?.status === code, `to have status ${code}`); }
    get ok() { return this.check(Boolean(this.value), 'to be truthy'); }
    get true() { return this.check(this.value === true, 'to be true'); }
    get false() { return this.check(this.value === false, 'to be false'); }
    get null() { return this.check(this.value === null, 'to be null'); }
    get undefined() { return this.check(this.value === undefined, 'to be undefined'); }
    get exist() { return this.check(this.value != null, 'to exist'); }
    get empty() { return this.check(sizeOf(this.value) === 0, 'to be empty'); }
    get json() { const t = typeName(this.value); return this.check(t === 'object' || t === 'array', 'to be JSON'); }
  }
  const alias = (from, ...to) => to.forEach((n) => { Assertion.prototype[n] = Assertion.prototype[from]; });
  alias('equal', 'equals', 'eq');
  alias('a', 'an');
  alias('include', 'contain', 'includes', 'contains');
  alias('above', 'greaterThan', 'gt');
  alias('least', 'gte', 'greaterThanOrEqual');
  alias('below', 'lessThan', 'lt');
  alias('most', 'lte', 'lessThanOrEqual');
  alias('lengthOf', 'length');
  alias('match', 'matches');
  // Palabras de enlace que solo hacen legible la frase.
  for (const word of ['to', 'be', 'been', 'is', 'that', 'which', 'and', 'has', 'have', 'with', 'at', 'of', 'same', 'all']) {
    if (!has(Assertion.prototype, word)) Object.defineProperty(Assertion.prototype, word, { get() { return this; } });
  }
  globalThis.expect = (value, message) => new Assertion(value, message);

  // ---- test ----
  globalThis.test = async (name, fn) => {
    try {
      await fn();
      out.tests.push({ name: String(name), passed: true });
    } catch (e) {
      out.tests.push({ name: String(name), passed: false, error: e?.message ?? String(e) });
    }
  };

  globalThis.require = (name) => { throw new Error(`Firu no soporta require('${name}')`); };

  // ---- vars:post-response y assert ----
  const expose = () => {
    const reserved = ['req', 'res', 'bru', 'test', 'expect', 'console', 'require'];
    for (const [k, v] of Object.entries(merged())) {
      if (!reserved.includes(k) && /^[A-Za-z_$][\w$]*$/.test(k)) {
        try { globalThis[k] = v; } catch { /* nombre del sistema */ }
      }
    }
  };
  const evaluate = (expr) => (0, eval)(`(${expr}\n)`);

  globalThis.__postVars = (list) => {
    expose();
    for (const [name, expr] of list) {
      try { runtime[name] = evaluate(expr); }
      catch (e) { out.tests.push({ name: `vars:post-response ${name}`, passed: false, error: e.message }); }
    }
  };

  const literal = (text) => {
    const t = String(text).trim();
    if (t === 'true') return true;
    if (t === 'false') return false;
    if (t === 'null') return null;
    if (t === 'undefined') return undefined;
    if (t.length > 1 && (t[0] === '"' || t[0] === "'") && t.at(-1) === t[0]) return t.slice(1, -1);
    if (t !== '' && !Number.isNaN(Number(t))) return Number(t) > Number.MAX_SAFE_INTEGER ? t : Number(t);
    if (t.includes('${')) return evaluate('`' + t + '`');
    return t;
  };
  const list = (text) => text.split(',').map((v) => literal(interpolate(v.trim())));

  const UNARY = {
    isEmpty: (e) => e.to.be.empty, isNotEmpty: (e) => e.to.not.be.empty,
    isNull: (e) => e.to.be.null, isUndefined: (e) => e.to.be.undefined,
    isDefined: (e) => e.to.not.be.undefined, isTruthy: (e) => e.to.be.ok,
    isFalsy: (e) => e.to.not.be.ok, isJson: (e) => e.to.be.json,
    isNumber: (e) => e.to.be.a('number'), isString: (e) => e.to.be.a('string'),
    isBoolean: (e) => e.to.be.a('boolean'), isArray: (e) => e.to.be.an('array'),
  };
  const BINARY = {
    eq: (e, v) => e.to.equal(literal(interpolate(v))),
    neq: (e, v) => e.to.not.equal(literal(interpolate(v))),
    gt: (e, v) => e.to.be.above(literal(interpolate(v))),
    gte: (e, v) => e.to.be.at.least(literal(interpolate(v))),
    lt: (e, v) => e.to.be.below(literal(interpolate(v))),
    lte: (e, v) => e.to.be.at.most(literal(interpolate(v))),
    in: (e, v) => e.to.be.oneOf(list(v.replace(/^\[|\]$/g, ''))),
    notIn: (e, v) => e.to.not.be.oneOf(list(v.replace(/^\[|\]$/g, ''))),
    contains: (e, v) => e.to.include(literal(interpolate(v))),
    notContains: (e, v) => e.to.not.include(literal(interpolate(v))),
    length: (e, v) => e.to.have.lengthOf(literal(interpolate(v))),
    matches: (e, v) => e.to.match(new RegExp(interpolate(v.replace(/^\/|\/$/g, '')))),
    notMatches: (e, v) => e.to.not.match(new RegExp(interpolate(v.replace(/^\/|\/$/g, '')))),
    startsWith: (e, v) => e.to.startWith(literal(interpolate(v))),
    endsWith: (e, v) => e.to.endWith(literal(interpolate(v))),
    between: (e, v) => e.to.be.within(...list(v)),
  };

  globalThis.__assert = (rules) => {
    expose();
    for (const [expr, rule] of rules) {
      const name = `${expr}: ${rule}`;
      try {
        const [first, ...rest] = String(rule).trim().split(' ');
        const actual = new Assertion(evaluate(expr));
        if (has(UNARY, first)) UNARY[first](actual);
        else if (has(BINARY, first)) BINARY[first](actual, rest.join(' '));
        else BINARY.eq(actual, String(rule));
        out.assertions.push({ name, passed: true });
      } catch (e) {
        out.assertions.push({ name, passed: false, error: e.message });
      }
    }
  };

  const fail = (label, e) => {
    const text = `${label}: ${e?.name ? e.name + ': ' : ''}${e?.message ?? String(e)}`;
    out.error = out.error ? `${out.error}\n${text}` : text;
  };
  const AsyncFunction = (async () => {}).constructor;
  // Cada script se compila aparte: un error de sintaxis en uno no anula a los demas.
  globalThis.__scripts = async (label, sources) => {
    for (const source of sources) {
      try { await new AsyncFunction(source)(); }
      catch (e) { fail(label, e); }
    }
  };
  globalThis.__fail = (e) => fail('script', e);
  globalThis.__finish = () => JSON.stringify({
    ...out, env, runtime, collection,
    req: { method: S.req.method, url: S.req.url, headers, body: typeof body === 'string' ? body : null },
  });
})();
