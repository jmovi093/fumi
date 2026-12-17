import type { Entry, RequestDoc } from '../types';
import { withUrl } from './url';

/** Divide una linea de shell respetando comillas, `$'...'` y continuaciones con `\`. */
function tokenize(input: string): string[] {
  const tokens: string[] = [];
  let current = '';
  let started = false;
  let quote = '';
  let ansi = false;
  for (let i = 0; i < input.length; i++) {
    const c = input[i]!;
    if (quote) {
      if (c === quote) quote = '';
      else if (c === '\\' && (quote === '"' || ansi)) {
        const next = input[++i] ?? '';
        current += ansi && next === 'n' ? '\n' : ansi && next === 't' ? '\t' : next;
      } else current += c;
    } else if (c === '"' || c === "'") {
      ansi = c === "'" && current.endsWith('$');
      if (ansi) current = current.slice(0, -1);
      quote = c;
      started = true;
    } else if (c === '\\') {
      const next = input[++i] ?? '';
      if (next !== '\n' && next !== '\r') current += next;
    } else if (/\s/.test(c)) {
      if (started || current) tokens.push(current);
      current = '';
      started = false;
    } else current += c;
  }
  if (started || current) tokens.push(current);
  return tokens;
}

export const looksLikeCurl = (text: string) => /^\s*curl\s/.test(text);

export function fromCurl(text: string, doc: RequestDoc): RequestDoc {
  const tokens = tokenize(text.trim()).slice(1);
  const headers: Entry[] = [];
  const data: string[] = [];
  const multipart: Entry[] = [];
  let method = '';
  let url = '';
  let basic = '';
  let asQuery = false;
  const entry = (key: string, value: string): Entry => ({ key, value, enabled: true });

  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i]!;
    const next = () => tokens[++i] ?? '';
    if (token === '-X' || token === '--request') method = next().toLowerCase();
    else if (token === '-H' || token === '--header') {
      const header = next();
      const at = header.indexOf(':');
      if (at > 0) headers.push(entry(header.slice(0, at).trim(), header.slice(at + 1).trim()));
    } else if (/^(-d|--data|--data-raw|--data-binary|--data-urlencode|--json)$/.test(token)) {
      data.push(next());
      if (token === '--json') headers.push(entry('content-type', 'application/json'));
    } else if (token === '-F' || token === '--form') {
      const field = next();
      const at = field.indexOf('=');
      const value = field.slice(at + 1);
      multipart.push(entry(field.slice(0, at), value.startsWith('@') ? `@file(${value.slice(1)})` : value));
    } else if (token === '-u' || token === '--user') basic = next();
    else if (token === '-b' || token === '--cookie') headers.push(entry('cookie', next()));
    else if (token === '-A' || token === '--user-agent') headers.push(entry('user-agent', next()));
    else if (token === '-G' || token === '--get') asQuery = true;
    else if (token === '-I' || token === '--head') method = 'head';
    else if (token === '--url') url = next();
    else if (/^(-o|--output|-m|--max-time|--connect-timeout|-x|--proxy|-w|--write-out)$/.test(token)) i++;
    else if (!token.startsWith('-')) url = token;
  }

  const next: RequestDoc = { ...doc, headers, body: { ...doc.body }, auth: { ...doc.auth } };
  let body = data.join('&');
  if (asQuery && body) {
    url += (url.includes('?') ? '&' : '?') + body;
    body = '';
  }
  next.method = method || (body || multipart.length ? 'post' : 'get');
  next.body_mode = 'none';
  const contentType = headers.find((h) => h.key.toLowerCase() === 'content-type')?.value ?? '';
  if (multipart.length) {
    next.body_mode = 'multipartForm';
    next.body.multipart = multipart;
  } else if (body) {
    if (contentType.includes('json') || /^\s*[[{]/.test(body)) {
      next.body_mode = 'json';
      try {
        next.body.json = JSON.stringify(JSON.parse(body), null, 2);
      } catch {
        next.body.json = body;
      }
    } else if (contentType.includes('xml')) {
      next.body_mode = 'xml';
      next.body.xml = body;
    } else if (!contentType || contentType.includes('x-www-form-urlencoded')) {
      next.body_mode = 'formUrlEncoded';
      next.body.form_urlencoded = body.split('&').map((pair) => {
        const at = pair.indexOf('=');
        const decode = (v: string) => {
          try {
            return decodeURIComponent(v.replace(/\+/g, ' '));
          } catch {
            return v;
          }
        };
        return at < 0 ? entry(decode(pair), '') : entry(decode(pair.slice(0, at)), decode(pair.slice(at + 1)));
      });
    } else {
      next.body_mode = 'text';
      next.body.text = body;
    }
  }
  if (basic) {
    const at = basic.indexOf(':');
    next.auth_mode = 'basic';
    next.auth.basic = [entry('username', at < 0 ? basic : basic.slice(0, at)), entry('password', at < 0 ? '' : basic.slice(at + 1))];
  }
  return withUrl({ ...next, query: [] }, url);
}

const quote = (text: string) => `'${text.replace(/'/g, `'\\''`)}'`;

/** A partir de lo que realmente se envio, con las variables ya resueltas. */
export function toCurl(sent: { method: string; url: string; headers: [string, string][]; body: string | null }): string {
  const lines = [`curl -X ${sent.method} ${quote(sent.url)}`];
  for (const [name, value] of sent.headers) lines.push(`-H ${quote(`${name}: ${value}`)}`);
  if (sent.body !== null) lines.push(`--data-raw ${quote(sent.body)}`);
  return lines.join(' \\\n  ');
}
