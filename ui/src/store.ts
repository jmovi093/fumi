import { toast } from 'sonner';
import { create } from 'zustand';
import { api, ApiError } from './api';
import { ask } from './components/ui';
import type { RequestDoc, RunResult, Settings, Tree, TreeNode, VarMap, Workspace } from './types';

export type Tab =
  | { key: string; kind: 'request'; id: string; doc: RequestDoc; saved: RequestDoc; stale?: RequestDoc; result?: RunResult; running?: AbortController }
  | { key: string; kind: 'settings'; id: string; doc: Settings; saved: Settings; stale?: Settings }
  | { key: string; kind: 'run'; id: string; dataFile?: string; results?: RunResult[]; running?: AbortController };

export type DocTab = Extract<Tab, { kind: 'request' | 'settings' }>;

export const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
export const isDirty = (tab: Tab) => tab.kind !== 'run' && !same(tab.doc, tab.saved);

const remember = (key: string, value: string) => localStorage.setItem(`firu.${key}`, value);
const recall = (key: string) => localStorage.getItem(`firu.${key}`);

interface State {
  status: 'loading' | 'ready' | 'locked' | 'offline';
  workspace?: Workspace;
  collection: string;
  tree?: Tree;
  environment: string;
  tabs: Tab[];
  active: string;
  vars: VarMap;
  insecure: boolean;

  boot(): Promise<void>;
  selectCollection(path: string): Promise<void>;
  refreshTree(): Promise<void>;
  selectEnvironment(name: string): void;
  openRequest(id: string): Promise<void>;
  openSettings(id: string): Promise<void>;
  activate(key: string): void;
  close(key: string): Promise<void>;
  edit(key: string, doc: RequestDoc | Settings): void;
  save(key: string): Promise<void>;
  resolveStale(key: string, useDisk: boolean): void;
  send(key: string): Promise<void>;
  runFolder(id: string, dataFile?: string): Promise<void>;
  cancel(key: string): void;
  refreshVars(): Promise<void>;
  syncFromDisk(): Promise<void>;
  refreshWorkspace(): Promise<void>;
  renamed(oldId: string, newId: string): Promise<void>;
  removed(id: string): void;
  setInsecure(value: boolean): void;
}

export function report(error: unknown) {
  if ((error as Error).name !== 'AbortError') toast.error((error as Error).message);
}

const inside = (id: string, folder: string) => id === folder || id.startsWith(`${folder}/`);

export function flatten(nodes: TreeNode[], out: TreeNode[] = []): TreeNode[] {
  for (const node of nodes) {
    out.push(node);
    if (node.children) flatten(node.children, out);
  }
  return out;
}

export const useStore = create<State>((set, get) => {
  const patch = (key: string, change: (tab: Tab) => Tab) =>
    set((s) => ({ tabs: s.tabs.map((t) => (t.key === key ? change(t) : t)) }));

  const persistTabs = () => {
    const { tabs, active, collection } = get();
    remember(`tabs.${collection}`, JSON.stringify({ active, tabs: tabs.map(({ kind, id }) => ({ kind, id })) }));
  };

  const add = (tab: Tab) => {
    set((s) => ({ tabs: s.tabs.some((t) => t.key === tab.key) ? s.tabs : [...s.tabs, tab], active: tab.key }));
    persistTabs();
  };

  return {
    status: 'loading',
    collection: '',
    environment: '',
    tabs: [],
    active: '',
    vars: {},
    insecure: false,

    async boot() {
      try {
        const workspace = await api.workspace();
        set({ workspace, status: 'ready' });
        const last = recall('collection');
        const first = workspace.collections.find((c) => c.path === last) ?? workspace.collections[0];
        if (first) await get().selectCollection(first.path);
      } catch (error) {
        set({ status: error instanceof ApiError && error.status === 401 ? 'locked' : 'offline' });
      }
    },

    async selectCollection(path) {
      const previous = get();
      if (previous.tabs.some(isDirty)) {
        const discard = await ask({ title: 'Cambios sin guardar', message: 'Se perderán al cambiar de colección.', confirm: 'Descartar', danger: true });
        if (discard === null) return;
      }
      set({ collection: path, tabs: [], active: '', tree: undefined, vars: {} });
      remember('collection', path);
      try {
        const tree = await api.tree(path);
        const stored = recall(`env.${path}`);
        const environment = stored !== null && (stored === '' || tree.environments.includes(stored)) ? stored : (tree.environments[0] ?? '');
        set({ tree, environment });
        const session = JSON.parse(recall(`tabs.${path}`) ?? 'null') as { active: string; tabs: { kind: string; id: string }[] } | null;
        const known = new Set(flatten(tree.tree).map((n) => n.id));
        for (const tab of session?.tabs ?? []) {
          if (tab.kind === 'request' && known.has(tab.id)) await get().openRequest(tab.id);
          if (tab.kind === 'settings' && (tab.id === '' || known.has(tab.id))) await get().openSettings(tab.id);
        }
        if (session && get().tabs.some((t) => t.key === session.active)) get().activate(session.active);
      } catch (error) {
        report(error);
      }
    },

    async refreshTree() {
      const { collection } = get();
      try {
        const tree = await api.tree(collection);
        const environment = tree.environments.includes(get().environment) ? get().environment : (get().environment && tree.environments[0]) || '';
        set({ tree, environment });
      } catch (error) {
        report(error);
      }
    },

    selectEnvironment(name) {
      set({ environment: name });
      remember(`env.${get().collection}`, name);
      void get().refreshVars();
    },

    async openRequest(id) {
      const key = `request:${id}`;
      if (get().tabs.some((t) => t.key === key)) return get().activate(key);
      try {
        const doc = await api.request(get().collection, id);
        add({ key, kind: 'request', id, doc, saved: doc });
        void get().refreshVars();
      } catch (error) {
        report(error);
      }
    },

    async openSettings(id) {
      const key = `settings:${id}`;
      if (get().tabs.some((t) => t.key === key)) return get().activate(key);
      try {
        const doc = await api.settings(get().collection, id);
        add({ key, kind: 'settings', id, doc, saved: doc });
        void get().refreshVars();
      } catch (error) {
        report(error);
      }
    },

    activate(key) {
      set({ active: key });
      persistTabs();
      void get().refreshVars();
    },

    async close(key) {
      const found = get().tabs.find((t) => t.key === key);
      if (!found) return;
      if (isDirty(found)) {
        const discard = await ask({ title: 'Cerrar sin guardar', message: 'Los cambios de esta pestaña se perderán.', confirm: 'Cerrar', danger: true });
        if (discard === null) return;
      }
      const { tabs, active } = get();
      const index = tabs.findIndex((t) => t.key === key);
      const tab = tabs[index];
      if (!tab) return;
      if (tab.kind !== 'settings') tab.running?.abort();
      const rest = tabs.filter((t) => t.key !== key);
      set({ tabs: rest, active: active === key ? (rest[Math.min(index, rest.length - 1)]?.key ?? '') : active });
      persistTabs();
    },

    edit(key, doc) {
      patch(key, (tab) => ({ ...tab, doc }) as Tab);
    },

    async save(key) {
      const tab = get().tabs.find((t) => t.key === key);
      if (!tab || tab.kind === 'run' || !isDirty(tab)) return;
      const { collection } = get();
      try {
        const sent = tab.doc;
        const saved =
          tab.kind === 'request'
            ? await api.saveRequest(collection, tab.id, tab.doc)
            : await api.saveSettings(collection, tab.id, tab.doc);
        // Si se siguio escribiendo mientras guardaba, no pisar lo nuevo.
        patch(key, (t) => (t.kind === 'run' ? t : ({ ...t, saved, doc: t.doc === sent ? saved : t.doc, stale: undefined } as Tab)));
        await get().refreshTree();
        void get().refreshVars();
      } catch (error) {
        report(error);
      }
    },

    resolveStale(key, useDisk) {
      patch(key, (tab) => {
        if (tab.kind === 'run' || !tab.stale) return tab;
        return { ...tab, saved: tab.stale, doc: useDisk ? tab.stale : tab.doc, stale: undefined } as Tab;
      });
    },

    async send(key) {
      const tab = get().tabs.find((t) => t.key === key);
      if (!tab || tab.kind !== 'request' || tab.running) return;
      const { collection, environment, insecure } = get();
      const running = new AbortController();
      patch(key, (t) => ({ ...t, running }) as Tab);
      try {
        const result = await api.run(collection, tab.id, { environment: environment || null, draft: tab.doc, insecure }, running.signal);
        patch(key, (t) => ({ ...t, result, running: undefined }) as Tab);
        void get().refreshVars();
      } catch (error) {
        patch(key, (t) => ({ ...t, running: undefined }) as Tab);
        report(error);
      }
    },

    async runFolder(id, dataFile = '') {
      const key = `run:${id}`;
      const existing = get().tabs.find((t) => t.key === key);
      if (existing?.kind === 'run' && existing.running) return get().activate(key);
      const { collection, environment, insecure } = get();
      const running = new AbortController();
      add({ key, kind: 'run', id, dataFile, running });
      patch(key, () => ({ key, kind: 'run', id, dataFile, running }));
      try {
        const results = await api.runFolder(collection, id, { environment: environment || null, insecure, data_file: dataFile || undefined }, running.signal);
        patch(key, () => ({ key, kind: 'run', id, dataFile, results }));
        void get().refreshVars();
      } catch (error) {
        patch(key, () => ({ key, kind: 'run', id, dataFile }));
        report(error);
      }
    },

    cancel(key) {
      const tab = get().tabs.find((t) => t.key === key);
      if (tab && tab.kind !== 'settings') tab.running?.abort();
    },

    async refreshVars() {
      const { collection, environment, tabs, active, tree } = get();
      if (!tree) return;
      const tab = tabs.find((t) => t.key === active);
      const id = tab?.kind === 'request' ? tab.id : tab?.kind === 'settings' && tab.id ? `${tab.id}/folder.bru` : '';
      try {
        const vars = await api.vars(collection, id, environment);
        if (get().active === active) set({ vars });
      } catch {
        // Sin variables solo se pierde el resaltado.
        set({ vars: {} });
      }
    },

    async refreshWorkspace() {
      const workspace = await api.workspace();
      set({ workspace });
      const first = workspace.collections[0];
      if (first && !workspace.collections.some((c) => c.path === get().collection)) await get().selectCollection(first.path);
    },

    async syncFromDisk() {
      await get().refreshTree();
      const { collection, tabs } = get();
      for (const tab of tabs) {
        if (tab.kind === 'run') continue;
        try {
          const disk = tab.kind === 'request' ? await api.request(collection, tab.id) : await api.settings(collection, tab.id);
          patch(tab.key, (t) => {
            if (t.kind === 'run' || same(disk, t.saved)) return t;
            // Sin cambios locales se toma el disco; con cambios, decide la persona.
            return (isDirty(t) && !same(disk, t.doc) ? { ...t, stale: disk } : { ...t, doc: disk, saved: disk, stale: undefined }) as Tab;
          });
        } catch (error) {
          if (error instanceof ApiError && error.status === 404 && !isDirty(tab)) await get().close(tab.key);
        }
      }
      void get().refreshVars();
    },

    async renamed(oldId, newId) {
      const moved = get().tabs.filter((t) => t.kind !== 'run' && inside(t.id, oldId));
      const wasActive = get().active;
      set((s) => ({ tabs: s.tabs.filter((t) => !moved.includes(t)) }));
      await get().refreshTree();
      let next = wasActive;
      for (const tab of moved) {
        const id = newId + tab.id.slice(oldId.length);
        if (tab.kind === 'request') await get().openRequest(id);
        if (tab.kind === 'settings') await get().openSettings(id);
        if (tab.key === wasActive) next = `${tab.kind}:${id}`;
      }
      if (get().tabs.some((t) => t.key === next)) get().activate(next);
    },

    removed(id) {
      set((s) => {
        const tabs = s.tabs.filter((t) => !inside(t.id, id));
        return { tabs, active: tabs.some((t) => t.key === s.active) ? s.active : (tabs.at(-1)?.key ?? '') };
      });
      persistTabs();
      void get().refreshTree();
    },

    setInsecure(value) {
      set({ insecure: value });
    },
  };
});
