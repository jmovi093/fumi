import { CircleCheck, CircleX, Loader2, Pencil, Play, Plus, Square } from 'lucide-react';
import { Fragment, useEffect, useState } from 'react';
import { api } from '../api';
import { formatTime, plural, statusTone } from '../lib/format';
import { report, useStore, type Tab } from '../store';
import { DataEditor } from './DataEditor';
import { Checks } from './ResponsePane';
import { Picker } from './ui';

type RunTab = Extract<Tab, { kind: 'run' }>;

export function RunView({ tab }: { tab: RunTab }) {
  const { runFolder, cancel, openRequest, collection } = useStore();
  const [files, setFiles] = useState<string[]>([]);
  const [dataFile, setDataFile] = useState(tab.dataFile ?? '');
  const [editing, setEditing] = useState<string | null>(null);
  const refreshFiles = () => void api.dataFiles(collection).then(setFiles).catch(report);
  useEffect(refreshFiles, [collection]);
  const collectionName = useStore((s) => s.tree?.name);
  const results = tab.results ?? [];
  const passed = results.filter((r) => r.passed).length;
  const checks = results.flatMap((r) => [...r.assertions, ...r.tests]);
  const checksPassed = checks.filter((c) => c.passed).length;

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h2>{tab.id || collectionName}</h2>
          <p className="hint" role="status">
            {tab.running
              ? 'Ejecutando'
              : tab.results
                ? `${passed} de ${plural(results.length, 'petición', 'peticiones')} correctas, ${checksPassed} de ${plural(checks.length, 'comprobación', 'comprobaciones')}`
                : 'La ejecución no terminó'}
          </p>
        </div>
        {tab.running ? (
          <button type="button" className="btn" onClick={() => cancel(tab.key)}>
            <Square size={13} />
            Cancelar
          </button>
        ) : (
          <div className="run-controls">
            <Picker
              label="Datos para las iteraciones"
              value={dataFile}
              options={[{ value: '', label: 'Sin datos (una vez)' }, ...files.map((f) => ({ value: f, label: `datos/${f}.json` }))]}
              onChange={setDataFile}
            />
            {dataFile ? (
              <button type="button" className="icon-btn" aria-label="Editar los datos" onClick={() => setEditing(dataFile)}>
                <Pencil size={15} />
              </button>
            ) : null}
            <button type="button" className="icon-btn" aria-label="Crear un archivo de datos" onClick={() => setEditing('')}>
              <Plus size={15} />
            </button>
            <button type="button" className="btn btn-primary" onClick={() => void runFolder(tab.id, dataFile)}>
              <Play size={14} />
              {tab.results ? 'Ejecutar de nuevo' : 'Ejecutar'}
            </button>
          </div>
        )}
      </header>
      <DataEditor
        open={editing !== null}
        onClose={() => setEditing(null)}
        name={editing ?? ''}
        onSaved={(name) => (refreshFiles(), setDataFile(name))}
      />
      <div className="pane-body">
        {tab.running && (
          <p className="hint">
            <Loader2 size={14} className="spin" /> Las peticiones corren en orden.
          </p>
        )}
        <ul className="run-list">
          {results.map((r, i) => (
            <Fragment key={i}>
              {r.iteration !== undefined && r.iteration !== results[i - 1]?.iteration && (
                <li className="run-iteration" aria-hidden>
                  Iteración {r.iteration}
                </li>
              )}
            <li data-passed={r.passed}>
              <div className="run-row">
                {r.passed ? <CircleCheck size={16} aria-label="Correcta" /> : <CircleX size={16} aria-label="Fallida" />}
                <button type="button" className="link" onClick={() => void openRequest(r.id)}>
                  {r.name}
                </button>
                <span className="grow" />
                {r.response && (
                  <>
                    <span className="status" data-tone={statusTone(r.response.status)}>
                      {r.response.status}
                    </span>
                    <span className="time">{formatTime(r.response.total_ms)}</span>
                  </>
                )}
              </div>
              {!r.passed && (
                <div className="run-detail">
                  {[r.error, ...r.script_errors].filter(Boolean).map((e) => (
                    <p className="problem" key={e}>
                      {e}
                    </p>
                  ))}
                  <Checks title="No pasaron" items={[...r.assertions, ...r.tests].filter((c) => !c.passed)} />
                </div>
              )}
            </li>
            </Fragment>
          ))}
        </ul>
      </div>
    </div>
  );
}
