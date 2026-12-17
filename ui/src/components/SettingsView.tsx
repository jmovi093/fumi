import { Save } from 'lucide-react';
import { useState } from 'react';
import { isDirty, useStore, type Tab } from '../store';
import type { Common, Settings } from '../types';
import { CodeEditor } from './CodeEditor';
import { AuthEditor, DocsEditor, ScriptEditor, VarsEditor } from './Fields';
import { KVTable } from './KVTable';
import { StaleBanner } from './RequestView';
import { Segments } from './ui';

type SettingsTab = Extract<Tab, { kind: 'settings' }>;
type Section = 'headers' | 'auth' | 'vars' | 'script' | 'tests' | 'docs';

export function SettingsView({ tab }: { tab: SettingsTab }) {
  const { edit, save, vars } = useStore();
  const name = useStore((s) => (tab.id ? tab.doc.name || tab.id : s.tree?.name));
  const [section, setSection] = useState<Section>('headers');
  const doc: Settings = tab.doc;
  const set = (change: Partial<Common>) => edit(tab.key, { ...doc, ...change });

  return (
    <div className="page">
      {tab.stale && <StaleBanner tabKey={tab.key} />}
      <header className="page-head">
        <div>
          <h2>{name}</h2>
          <p className="hint">{tab.id ? 'Se aplica a todas las peticiones de esta carpeta.' : 'Se aplica a todas las peticiones de la colección.'}</p>
        </div>
        <button type="button" className="btn btn-primary" disabled={!isDirty(tab)} onClick={() => void save(tab.key)}>
          <Save size={14} />
          Guardar
        </button>
      </header>
      <Segments
        label="Ajustes"
        value={section}
        onChange={setSection}
        items={[
          { value: 'headers', label: 'Headers', count: doc.headers.filter((h) => h.enabled).length },
          { value: 'auth', label: 'Auth' },
          { value: 'vars', label: 'Vars', count: doc.vars_pre.length + doc.vars_post.length },
          { value: 'script', label: 'Script' },
          { value: 'tests', label: 'Tests' },
          { value: 'docs', label: 'Docs' },
        ]}
      />
      <div className="pane-body" data-fill={['tests', 'docs'].includes(section) || undefined}>
        {section === 'headers' && <KVTable keyLabel="Header" entries={doc.headers} vars={vars} onChange={(headers) => set({ headers })} />}
        {section === 'auth' && <AuthEditor value={doc} onChange={set} vars={vars} inheritable={!!tab.id} />}
        {section === 'vars' && <VarsEditor value={doc} onChange={set} vars={vars} />}
        {section === 'script' && <ScriptEditor value={doc} onChange={set} />}
        {section === 'tests' && <CodeEditor language="javascript" label="Pruebas" value={doc.tests} onChange={(tests) => set({ tests })} />}
        {section === 'docs' && <DocsEditor value={doc.docs} onChange={(docs) => set({ docs })} />}
      </div>
    </div>
  );
}
