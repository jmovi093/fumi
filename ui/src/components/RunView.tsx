import { CircleCheck, CircleX, Loader2, Play, Square } from 'lucide-react';
import { formatTime, plural, statusTone } from '../lib/format';
import { useStore, type Tab } from '../store';
import { Checks } from './ResponsePane';

type RunTab = Extract<Tab, { kind: 'run' }>;

export function RunView({ tab }: { tab: RunTab }) {
  const { runFolder, cancel, openRequest } = useStore();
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
          <button type="button" className="btn btn-primary" onClick={() => void runFolder(tab.id)}>
            <Play size={14} />
            Ejecutar de nuevo
          </button>
        )}
      </header>
      <div className="pane-body">
        {tab.running && (
          <p className="hint">
            <Loader2 size={14} className="spin" /> Las peticiones corren en orden.
          </p>
        )}
        <ul className="run-list">
          {results.map((r, i) => (
            <li key={i} data-passed={r.passed}>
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
          ))}
        </ul>
      </div>
    </div>
  );
}
