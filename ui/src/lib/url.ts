// La URL manda (es lo que se envia); la tabla de parametros la refleja.
import type { Entry, RequestDoc } from '../types';

export function splitUrl(url: string): [base: string, query: string, hash: string] {
  const hashAt = url.indexOf('#');
  const hash = hashAt >= 0 ? url.slice(hashAt) : '';
  const rest = hashAt >= 0 ? url.slice(0, hashAt) : url;
  const queryAt = rest.indexOf('?');
  return queryAt >= 0 ? [rest.slice(0, queryAt), rest.slice(queryAt + 1), hash] : [rest, '', hash];
}

function queryFromUrl(url: string): Entry[] {
  const [, query] = splitUrl(url);
  return query
    .split('&')
    .filter(Boolean)
    .map((pair) => {
      const at = pair.indexOf('=');
      return at < 0
        ? { key: pair, value: '', enabled: true }
        : { key: pair.slice(0, at), value: pair.slice(at + 1), enabled: true };
    });
}

/** Al editar la URL: rehace los parametros activos y conserva los desactivados en su sitio. */
function mergeQuery(url: string, previous: Entry[]): Entry[] {
  const fresh = queryFromUrl(url);
  const result: Entry[] = [];
  let next = 0;
  for (const old of previous) {
    if (!old.enabled) result.push(old);
    else if (next < fresh.length) result.push({ ...old, ...fresh[next++]! });
  }
  return [...result, ...fresh.slice(next)];
}

function pathNames(url: string): string[] {
  const [base] = splitUrl(url);
  const path = base.replace(/^[a-z][a-z0-9+.-]*:\/\//i, '');
  return [...new Set(path.split('/').slice(1).filter((s) => /^:[A-Za-z_][\w-]*$/.test(s)).map((s) => s.slice(1)))];
}

export function withUrl(doc: RequestDoc, url: string): RequestDoc {
  const names = pathNames(url);
  return {
    ...doc,
    url,
    query: mergeQuery(url, doc.query),
    path_params: names.map((key) => doc.path_params.find((p) => p.key === key) ?? { key, value: '', enabled: true }),
  };
}

/** Al editar la tabla: rehace la consulta de la URL. */
export function withQuery(doc: RequestDoc, query: Entry[]): RequestDoc {
  const [base, , hash] = splitUrl(doc.url);
  const text = query
    .filter((e) => e.enabled && (e.key || e.value))
    .map((e) => (e.value === '' ? e.key : `${e.key}=${e.value}`))
    .join('&');
  return { ...doc, query, url: base + (text ? `?${text}` : '') + hash };
}
