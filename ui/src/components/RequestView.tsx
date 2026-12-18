import { Braces, Code2, Loader2, Save, Send, Square } from 'lucide-react';
import { useState } from 'react';
import { toast } from 'sonner';
import { fromCurl, looksLikeCurl } from '../lib/curl';
import { withQuery, withUrl } from '../lib/url';
import { isDirty, useStore, type Tab } from '../store';
import type { Common, RequestDoc } from '../types';
import { CodeDialog } from './CodeDialog';
import { CodeEditor } from './CodeEditor';
import { AuthEditor, DocsEditor, ScriptEditor, VarsEditor } from './Fields';
import { KVTable } from './KVTable';
import { ResponsePane } from './ResponsePane';
import { Split } from './Split';
import { IconButton, Picker, Segments } from './ui';
import { useNarrow } from './useNarrow';

type RequestTab = Extract<Tab, { kind: 'request' }>;
type Section = 'params' | 'body' | 'headers' | 'auth' | 'vars' | 'script' | 'assert' | 'tests' | 'docs';

const METHODS = ['get', 'post', 'put', 'patch', 'delete', 'head', 'options'];
const BODY_MODES = [
  { value: 'none', label: 'Sin cuerpo' },
  { value: 'json', label: 'JSON' },
  { value: 'text', label: 'Texto' },
  { value: 'xml', label: 'XML' },
  { value: 'formUrlEncoded', label: 'Formulario (urlencoded)' },
  { value: 'multipartForm', label: 'Multipart' },
  { value: 'graphql', label: 'GraphQL' },
];

const active = (entries: { enabled: boolean }[]) => entries.filter((e) => e.enabled).length;

export function RequestView({ tab }: { tab: RequestTab }) {
  const { edit, save, send, cancel, vars } = useStore();
  const [section, setSection] = useState<Section>(() => (tab.doc.body_mode !== 'none' ? 'body' : 'params'));
  const [codeOpen, setCodeOpen] = useState(false);
  const narrow = useNarrow(1100);
  const doc = tab.doc;
  const set = (change: Partial<RequestDoc>) => edit(tab.key, { ...doc, ...change });
  const setCommon = (change: Partial<Common>) => set(change);
  const methods = METHODS.includes(doc.method) ? METHODS : [...METHODS, doc.method];

  const paste = (text: string) => {
    if (!looksLikeCurl(text)) return false;
    edit(tab.key, fromCurl(text, doc));
    toast.success('cURL importado');
    return true;
  };

  const marker = (on: unknown) => (on ? 1 : 0);
  const sections = [
    { value: 'params' as const, label: 'Params', count: active(doc.query) + doc.path_params.length },
    { value: 'body' as const, label: 'Body', count: marker(doc.body_mode !== 'none'), tone: 'dot' },
    { value: 'headers' as const, label: 'Headers', count: active(doc.headers) },
    { value: 'auth' as const, label: 'Auth', count: marker(!['none', ''].includes(doc.auth_mode)), tone: 'dot' },
    { value: 'vars' as const, label: 'Vars', count: active(doc.vars_pre) + active(doc.vars_post) },
    { value: 'script' as const, label: 'Script', count: marker(doc.script_pre || doc.script_post), tone: 'dot' },
    { value: 'assert' as const, label: 'Assert', count: active(doc.assertions) },
    { value: 'tests' as const, label: 'Tests', count: marker(doc.tests), tone: 'dot' },
    { value: 'docs' as const, label: 'Docs', count: marker(doc.docs), tone: 'dot' },
  ];

  const editor = (
    <section className="pane" aria-label="Petición">
      <Segments label="Partes de la petición" value={section} onChange={setSection} items={sections} />
      <div className="pane-body" data-fill={['body', 'tests', 'docs'].includes(section) || undefined}>
        {section === 'params' && (
          <>
            <h3>Consulta</h3>
            <KVTable entries={doc.query} vars={vars} onChange={(query) => edit(tab.key, withQuery(doc, query))} />
            {doc.path_params.length > 0 && (
              <>
                <h3>Ruta</h3>
                <KVTable fixedKeys entries={doc.path_params} vars={vars} onChange={(path_params) => set({ path_params })} />
              </>
            )}
            <p className="hint">Escribe <code>:nombre</code> en la ruta de la URL para crear un parámetro de ruta.</p>
          </>
        )}
        {section === 'headers' && <KVTable keyLabel="Header" entries={doc.headers} vars={vars} onChange={(headers) => set({ headers })} />}
        {section === 'body' && <BodyEditor doc={doc} set={set} />}
        {section === 'auth' && <AuthEditor value={doc} onChange={setCommon} vars={vars} inheritable />}
        {section === 'vars' && <VarsEditor value={doc} onChange={setCommon} vars={vars} />}
        {section === 'script' && <ScriptEditor value={doc} onChange={setCommon} />}
        {section === 'assert' && (
          <>
            <KVTable keyLabel="Expresión" valueLabel="Operador y valor" entries={doc.assertions} onChange={(assertions) => set({ assertions })} />
            <p className="hint">
              Por ejemplo <code>res.status</code> con <code>eq 200</code>. Operadores: eq, neq, gt, gte, lt, lte, contains, startsWith, endsWith, matches, between, in, length, isString, isNumber, isArray, isDefined, isEmpty.
            </p>
          </>
        )}
        {section === 'tests' && (
          <CodeEditor language="javascript" label="Pruebas" value={doc.tests} onChange={(tests) => set({ tests })} placeholder={'test("responde 200", () => {\n  expect(res.status).to.equal(200);\n});'} />
        )}
        {section === 'docs' && <DocsEditor value={doc.docs} onChange={(docs) => set({ docs })} />}
      </div>
    </section>
  );

  return (
    <div className="request">
      {tab.stale && <StaleBanner tabKey={tab.key} />}
      <form
        className="urlbar"
        onSubmit={(e) => {
          e.preventDefault();
          void send(tab.key);
        }}
      >
        <div className="urlbar-field">
          <Picker
            label="Método"
            className="method-picker"
            value={doc.method || 'get'}
            options={methods.map((m) => ({ value: m, label: m.toUpperCase() }))}
            onChange={(method) => set({ method })}
          />
          <CodeEditor
            singleLine
            label="URL"
            value={doc.url}
            vars={vars}
            placeholder="https://api.ejemplo.com/recurso  (o pega un comando cURL)"
            onChange={(url) => edit(tab.key, withUrl(doc, url))}
            onEnter={() => void send(tab.key)}
            onPaste={paste}
          />
        </div>
        {tab.running ? (
          <button type="button" className="btn btn-send" onClick={() => cancel(tab.key)}>
            <Square size={13} />
            <span>Cancelar</span>
          </button>
        ) : (
          <button type="submit" className="btn btn-primary btn-send">
            <Send size={14} />
            <span>Enviar</span>
          </button>
        )}
        <IconButton label="Generar código" onClick={() => setCodeOpen(true)}>
          <Code2 size={16} />
        </IconButton>
        <IconButton label="Guardar (Ctrl S)" className={isDirty(tab) ? 'save dirty' : 'save'} onClick={() => void save(tab.key)}>
          <Save size={16} />
        </IconButton>
      </form>
      <CodeDialog open={codeOpen} onClose={() => setCodeOpen(false)} id={tab.id} doc={doc} />
      {tab.running && (
        <div className="progress" role="status">
          <Loader2 size={12} className="spin" />
          <span className="sr-only">Enviando</span>
        </div>
      )}
      <Split key={narrow ? 'v' : 'h'} storage={narrow ? 'split.v' : 'split.h'} initial={0.5} vertical={narrow} first={editor} second={<ResponsePane tab={tab} />} />
    </div>
  );
}

export function StaleBanner({ tabKey }: { tabKey: string }) {
  const resolve = useStore((s) => s.resolveStale);
  return (
    <div className="banner" role="alert">
      <span>El archivo cambió en disco mientras lo editabas.</span>
      <button type="button" className="btn" onClick={() => resolve(tabKey, true)}>
        Cargar el del disco
      </button>
      <button type="button" className="btn" onClick={() => resolve(tabKey, false)}>
        Conservar el mío
      </button>
    </div>
  );
}

function formatJson(text: string): string | null {
  // Las variables sin comillas ({{n}}) no son JSON valido: se protegen mientras se ordena.
  const held: string[] = [];
  const safe = text.replace(/(:\s*|\[\s*|,\s*)(\{\{[^{}]+\}\})/g, (_, before: string, variable: string) => `${before}"__fumi${held.push(variable) - 1}__"`);
  try {
    return JSON.stringify(JSON.parse(safe), null, 2).replace(/"__fumi(\d+)__"/g, (_, i: string) => held[Number(i)]!);
  } catch {
    return null;
  }
}

function BodyEditor({ doc, set }: { doc: RequestDoc; set: (change: Partial<RequestDoc>) => void }) {
  const vars = useStore((s) => s.vars);
  const body = doc.body;
  const update = (change: Partial<RequestDoc['body']>) => set({ body: { ...body, ...change } });
  const mode = doc.body_mode || 'none';

  return (
    <>
      <div className="toolbar">
        <Picker label="Tipo de cuerpo" value={mode} options={BODY_MODES} onChange={(body_mode) => set({ body_mode })} />
        {mode === 'json' && (
          <button
            type="button"
            className="btn btn-ghost"
            onClick={() => {
              const formatted = formatJson(body.json);
              if (formatted === null) toast.error('El JSON tiene un error o comentarios; no se pudo ordenar.');
              else update({ json: formatted });
            }}
          >
            <Braces size={13} />
            Ordenar
          </button>
        )}
      </div>
      {mode === 'none' && <p className="hint">Esta petición se envía sin cuerpo.</p>}
      {mode === 'json' && <CodeEditor language="json" label="Cuerpo JSON" vars={vars} value={body.json} onChange={(json) => update({ json })} />}
      {mode === 'text' && <CodeEditor label="Cuerpo de texto" wrap vars={vars} value={body.text} onChange={(text) => update({ text })} />}
      {mode === 'xml' && <CodeEditor language="xml" label="Cuerpo XML" vars={vars} value={body.xml} onChange={(xml) => update({ xml })} />}
      {mode === 'formUrlEncoded' && <KVTable entries={body.form_urlencoded} vars={vars} onChange={(form_urlencoded) => update({ form_urlencoded })} />}
      {mode === 'multipartForm' && (
        <>
          <KVTable entries={body.multipart} vars={vars} onChange={(multipart) => update({ multipart })} />
          <p className="hint">Para adjuntar un archivo usa `@file(ruta/relativa)` como valor.</p>
        </>
      )}
      {mode === 'graphql' && (
        <>
          <CodeEditor label="Consulta GraphQL" vars={vars} value={body.graphql} onChange={(graphql) => update({ graphql })} />
          <h3>Variables</h3>
          <CodeEditor language="json" label="Variables GraphQL" vars={vars} value={body.graphql_vars} onChange={(graphql_vars) => update({ graphql_vars })} />
        </>
      )}
    </>
  );
}
