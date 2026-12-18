import type { CollectionInfo, DataRow, HistoryEntry, HistoryMeta, EnvView, RequestDoc, RunResult, Settings, Tree, UpdateInfo, VarMap, Workspace } from './types';

const TOKEN_KEY = 'fumi.token';

/** El enlace que imprime `fumi serve` trae el token en el fragmento, que no viaja al servidor. */
function readToken(): string {
  const match = location.hash.match(/token=([^&]+)/);
  if (match) {
    localStorage.setItem(TOKEN_KEY, match[1]!);
    history.replaceState(null, '', location.pathname + location.search);
  }
  return localStorage.getItem(TOKEN_KEY) ?? '';
}

let token = readToken();

export function setToken(value: string) {
  token = value;
  localStorage.setItem(TOKEN_KEY, value);
}

export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

async function call<T>(method: string, path: string, params: Record<string, string> = {}, body?: unknown, signal?: AbortSignal): Promise<T> {
  const query = new URLSearchParams(params).toString();
  let response: Response;
  try {
    response = await fetch(`/api${path}${query ? `?${query}` : ''}`, {
      method,
      signal,
      headers: {
        authorization: `Bearer ${token}`,
        ...(body !== undefined && { 'content-type': 'application/json' }),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch (error) {
    if ((error as Error).name === 'AbortError') throw error;
    throw new ApiError(0, 'No hay conexión con Fumi. Revisa que `fumi serve` siga corriendo.');
  }
  const text = await response.text();
  if (!response.ok) {
    let message = text;
    try {
      message = JSON.parse(text).error ?? text;
    } catch {
      /* el error venia en texto plano */
    }
    throw new ApiError(response.status, message || response.statusText);
  }
  return JSON.parse(text) as T;
}

export interface RunInput {
  environment: string | null;
  draft?: RequestDoc;
  insecure?: boolean;
  data_file?: string;
  lang?: string;
}

export const api = {
  update: () => call<UpdateInfo>('GET', '/update'),
  workspace: () => call<Workspace>('GET', '/workspace'),
  createCollection: (name: string) => call<CollectionInfo>('POST', '/collections', {}, { name }),
  tree: (c: string) => call<Tree>('GET', '/tree', { c }),
  request: (c: string, id: string) => call<RequestDoc>('GET', '/request', { c, id }),
  saveRequest: (c: string, id: string, doc: RequestDoc) => call<RequestDoc>('PUT', '/request', { c, id }, doc),
  settings: (c: string, id: string) => call<Settings>('GET', '/settings', { c, id }),
  saveSettings: (c: string, id: string, doc: Settings) => call<Settings>('PUT', '/settings', { c, id }, doc),
  create: (c: string, item: { folder: boolean; parent: string; name: string; url?: string }) =>
    call<{ id: string }>('POST', '/items', { c }, item),
  rename: (c: string, id: string, name: string) => call<{ id: string }>('PATCH', '/items', { c, id }, { name }),
  duplicate: (c: string, id: string) => call<{ id: string }>('POST', '/items/duplicate', { c, id }),
  remove: (c: string, id: string) => call('DELETE', '/items', { c, id }),
  env: (c: string, name: string) => call<EnvView>('GET', '/env', { c, name }),
  saveEnv: (c: string, name: string, env: Omit<EnvView, 'overrides'>) => call('PUT', '/env', { c, name }, env),
  removeEnv: (c: string, name: string) => call('DELETE', '/env', { c, name }),
  vars: (c: string, id: string, env: string) => call<VarMap>('GET', '/vars', { c, id, env }),
  resetSession: (c: string) => call('DELETE', '/session', { c }),
  run: (c: string, id: string, input: RunInput, signal: AbortSignal) => call<RunResult>('POST', '/run', { c, id }, input, signal),
  runFolder: (c: string, id: string, input: RunInput, signal: AbortSignal) =>
    call<RunResult[]>('POST', '/run-folder', { c, id }, input, signal),
  languages: () => call<{ id: string; name: string }[]>('GET', '/codegen/languages'),
  codegen: (c: string, id: string, input: RunInput) => call<{ code: string; missing: string[] }>('POST', '/codegen', { c, id }, input),
  dataFiles: (c: string) => call<string[]>('GET', '/data', { c }),
  readData: (c: string, name: string) => call<DataRow[]>('GET', '/data/file', { c, name }),
  saveData: (c: string, name: string, rows: DataRow[]) => call('PUT', '/data/file', { c, name }, rows),
  removeData: (c: string, name: string) => call('DELETE', '/data/file', { c, name }),
  history: (c: string, id: string) => call<HistoryMeta[]>('GET', '/history', { c, id }),
  historyEntry: (c: string, id: string, at: number) => call<HistoryEntry>('GET', '/history/entry', { c, id, at: String(at) }),
  clearHistory: (c: string, id: string) => call('DELETE', '/history', { c, id }),
  events: () => new EventSource(`/api/events?token=${encodeURIComponent(token)}`),
};
