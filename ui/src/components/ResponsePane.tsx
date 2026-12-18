import { CircleAlert, CircleCheck, CircleX, Copy, Download, SendHorizontal } from 'lucide-react';
import { useMemo, useState } from 'react';
import { toast } from 'sonner';
import { toCurl } from '../lib/curl';
import { formatSize, formatTime, statusTone } from '../lib/format';
import type { Tab } from '../store';
import type { Check, RunResult } from '../types';
import { CodeEditor, type Language } from './CodeEditor';
import { HistoryView } from './HistoryView';
import { IconButton, Segments } from './ui';

type RequestTab = Extract<Tab, { kind: 'request' }>;
type View = 'body' | 'headers' | 'tests' | 'sent' | 'history';

export async function copy(text: string) {
  try {
    // El API moderno solo existe en https o localhost; por Tailscale en http se usa el metodo viejo.
    if (navigator.clipboard) await navigator.clipboard.writeText(text);
    else {
      const area = document.body.appendChild(document.createElement('textarea'));
      area.value = text;
      area.select();
      document.execCommand('copy');
      area.remove();
    }
    toast.success('Copiado');
  } catch {
    toast.error('No se pudo copiar');
  }
}

const header = (result: RunResult, name: string) => result.response?.headers.find(([k]) => k.toLowerCase() === name)?.[1] ?? '';

export function Checks({ items, title }: { items: Check[]; title: string }) {
  if (!items.length) return null;
  return (
    <>
      <h3>{title}</h3>
      <ul className="checks">
        {items.map((check, i) => (
          <li key={i} data-passed={check.passed}>
            {check.passed ? <CircleCheck size={15} aria-label="Correcta" /> : <CircleX size={15} aria-label="Fallida" />}
            <div>
              <span>{check.name}</span>
              {check.error && <code>{check.error}</code>}
            </div>
          </li>
        ))}
      </ul>
    </>
  );
}

function Problems({ result }: { result: RunResult }) {
  const problems = [...(result.error ? [result.error] : []), ...result.script_errors];
  if (result.missing.length) problems.push(`Variables sin definir: ${result.missing.join(', ')}`);
  return (
    <>
      {problems.map((text) => (
        <div className="problem" key={text} role="alert">
          <CircleAlert size={15} aria-hidden />
          <span>{text}</span>
        </div>
      ))}
    </>
  );
}

export function ResponsePane({ tab }: { tab: RequestTab }) {
  const [view, setView] = useState<View>('body');
  const [raw, setRaw] = useState(false);
  const result = tab.result;

  if (!result) {
    return (
      <section className="pane empty" aria-label="Respuesta">
        <SendHorizontal size={26} aria-hidden />
        <p>{tab.running ? 'Esperando la respuesta' : 'Envía la petición para ver la respuesta'}</p>
        {!tab.running && (
          <p className="hint">
            <kbd>Ctrl</kbd> <kbd>Enter</kbd>
          </p>
        )}
      </section>
    );
  }

  const checks = [...result.assertions, ...result.tests];
  const failed = checks.filter((c) => !c.passed).length;
  const response = result.response;

  return (
    <section className="pane response" aria-label="Respuesta" data-stale={tab.running ? true : undefined}>
      <div className="status-line" role="status">
        {response ? (
          <>
            <span className="status" data-tone={statusTone(response.status)}>
              {response.status} {response.status_text}
            </span>
            <span title={`Espera: ${formatTime(response.wait_ms)}`}>{formatTime(response.total_ms)}</span>
            <span>{formatSize(response.size)}</span>
          </>
        ) : (
          <span className="status" data-tone="bad">
            {result.skipped ? 'Omitida' : 'Sin respuesta'}
          </span>
        )}
        <span className="grow" />
        {result.request && (
          <IconButton label="Copiar como cURL" onClick={() => void copy(toCurl(result.request!))}>
            <Copy size={15} />
          </IconButton>
        )}
      </div>
      <Problems result={result} />
      <Segments
        label="Partes de la respuesta"
        value={view}
        onChange={setView}
        items={[
          { value: 'body', label: 'Body' },
          { value: 'headers', label: 'Headers', count: response?.headers.length },
          { value: 'tests', label: 'Pruebas', count: failed || checks.length, tone: failed ? 'bad' : 'ok' },
          { value: 'sent', label: 'Enviado' },
          { value: 'history', label: 'Historial' },
        ]}
      />
      <div className="pane-body" data-fill={view === 'body' || undefined}>
        {view === 'body' && response && <BodyView result={result} raw={raw} setRaw={setRaw} />}
        {view === 'body' && !response && <p className="hint">No hubo respuesta que mostrar.</p>}
        {view === 'headers' && <HeaderList headers={response?.headers ?? []} />}
        {view === 'tests' && (
          <>
            <Checks title="Aserciones" items={result.assertions} />
            <Checks title="Pruebas" items={result.tests} />
            {!checks.length && <p className="hint">Esta petición no tiene comprobaciones. Agrégalas en Assert o Tests.</p>}
          </>
        )}
        {view === 'history' && <HistoryView id={tab.id} current={result} />}
        {view === 'sent' && (
          <>
            {result.request ? (
              <>
                <p className="sent-url">
                  <strong>{result.request.method}</strong> {result.request.url}
                </p>
                <HeaderList headers={result.request.headers} />
                {result.request.body !== null && <pre className="code">{result.request.body}</pre>}
              </>
            ) : (
              <p className="hint">La petición no llegó a enviarse.</p>
            )}
            {result.logs.length > 0 && (
              <>
                <h3>Consola</h3>
                <ul className="logs">
                  {result.logs.map((log, i) => (
                    <li key={i} data-level={log.level}>
                      {log.text}
                    </li>
                  ))}
                </ul>
              </>
            )}
          </>
        )}
      </div>
    </section>
  );
}

function HeaderList({ headers }: { headers: [string, string][] }) {
  return (
    <dl className="headers">
      {headers.map(([name, value], i) => (
        <div key={i}>
          <dt>{name}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

function bytesOf(result: RunResult): BlobPart {
  if (!result.body_base64) return result.body ?? '';
  return Uint8Array.from(atob(result.body ?? ''), (c) => c.charCodeAt(0));
}

function download(result: RunResult) {
  const type = header(result, 'content-type');
  const extension = /json/.test(type) ? 'json' : /html/.test(type) ? 'html' : /xml/.test(type) ? 'xml' : /pdf/.test(type) ? 'pdf' : /png/.test(type) ? 'png' : 'txt';
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([bytesOf(result)], { type: type || 'application/octet-stream' }));
  link.download = `${result.name}.${extension}`;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

/** Por encima de esto ordenar y colorear traba el navegador. */
const PRETTY_LIMIT = 1_500_000;

function BodyView({ result, raw, setRaw }: { result: RunResult; raw: boolean; setRaw: (raw: boolean) => void }) {
  const type = header(result, 'content-type');
  const text = result.body ?? '';
  const [pretty, language] = useMemo((): [string, Language] => {
    if (text.length > PRETTY_LIMIT) return [text, 'text'];
    try {
      if (/json/.test(type) || /^\s*[[{]/.test(text)) return [JSON.stringify(JSON.parse(text), null, 2), 'json'];
    } catch {
      /* no era JSON */
    }
    return [text, /html|xml/.test(type) ? 'xml' : 'text'];
  }, [text, type]);

  const image = type.startsWith('image/');

  return (
    <>
      <div className="toolbar">
        {!result.body_base64 && (
          <Segments
            label="Formato"
            value={raw ? 'raw' : 'pretty'}
            onChange={(v) => setRaw(v === 'raw')}
            items={[
              { value: 'pretty', label: 'Ordenado' },
              { value: 'raw', label: 'Sin formato' },
            ]}
          />
        )}
        <span className="grow" />
        {!result.body_base64 && (
          <IconButton label="Copiar cuerpo" onClick={() => void copy(raw ? text : pretty)}>
            <Copy size={15} />
          </IconButton>
        )}
        <IconButton label="Descargar" onClick={() => download(result)}>
          <Download size={15} />
        </IconButton>
      </div>
      {result.truncated && <p className="hint">La respuesta es muy grande; se muestran los primeros 4 MB.</p>}
      {result.body_base64 ? (
        image ? (
          <img className="preview" alt="Respuesta" src={`data:${type};base64,${text}`} />
        ) : (
          <p className="hint">Respuesta binaria ({type || 'tipo desconocido'}). Usa Descargar para guardarla.</p>
        )
      ) : text === '' ? (
        <p className="hint">La respuesta no tiene cuerpo.</p>
      ) : (
        <CodeEditor key={raw ? 'raw' : 'pretty'} readOnly wrap label="Cuerpo de la respuesta" language={raw ? 'text' : language} value={raw ? text : pretty} />
      )}
    </>
  );
}
