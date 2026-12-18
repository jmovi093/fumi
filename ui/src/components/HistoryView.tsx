import { GitCompare, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api } from '../api';
import { diffLines, prettyBody } from '../lib/diff';
import { formatSize, formatTime, statusTone } from '../lib/format';
import { report, useStore } from '../store';
import type { HistoryEntry, HistoryMeta, RunResult } from '../types';
import { IconButton } from './ui';

const when = (at: number) => new Date(at).toLocaleString(undefined, { day: '2-digit', month: 'short', hour: '2-digit', minute: '2-digit', second: '2-digit' });

/** Las ultimas respuestas de esta peticion: se pueden abrir y comparar con la actual. */
export function HistoryView({ id, current }: { id: string; current?: RunResult }) {
  const collection = useStore((s) => s.collection);
  const [items, setItems] = useState<HistoryMeta[]>([]);
  const [open, setOpen] = useState<HistoryEntry>();
  const [compare, setCompare] = useState(false);

  useEffect(() => {
    let alive = true;
    api
      .history(collection, id)
      .then((list) => alive && setItems(list))
      .catch(report);
    return () => {
      alive = false;
    };
  }, [collection, id, current]);

  const show = async (at: number) => {
    try {
      setOpen(await api.historyEntry(collection, id, at));
      setCompare(false);
    } catch (error) {
      report(error);
    }
  };

  if (!items.length) return <p className="hint">Aún no hay respuestas guardadas. Cada vez que envías la petición se guarda la respuesta (las últimas 20, solo en este equipo).</p>;

  const before = open?.body ? prettyBody(open.body) : '';
  const now = current?.body && !current.body_base64 ? prettyBody(current.body) : '';

  return (
    <div className="history">
      <div className="history-actions">
        <IconButton
          label="Borrar el historial de esta petición"
          onClick={() =>
            void api
              .clearHistory(collection, id)
              .then(() => (setItems([]), setOpen(undefined)))
              .catch(report)
          }
        >
          <Trash2 size={15} />
        </IconButton>
      </div>
      <ul className="history-list">
        {items.map((item) => (
          <li key={item.at}>
            <button type="button" className="history-item" aria-current={open?.at === item.at} onClick={() => void show(item.at)}>
              <span className="status" data-tone={statusTone(item.status)}>
                {item.status}
              </span>
              <span>{when(item.at)}</span>
              <span className="grow" />
              <span className="time">{formatTime(item.total_ms)}</span>
              <span className="time">{formatSize(item.size)}</span>
            </button>
          </li>
        ))}
      </ul>
      {open && (
        <div className="history-detail">
          <p className="sent-url">
            <strong>{open.method}</strong> {open.url} {open.environment && <span className="hint">({open.environment})</span>}
          </p>
          {current && (
            <button type="button" className="btn" aria-pressed={compare} onClick={() => setCompare(!compare)}>
              <GitCompare size={14} />
              {compare ? 'Ver la respuesta guardada' : 'Comparar con la actual'}
            </button>
          )}
          {compare ? (
            <pre className="code diff" aria-label="Diferencias: guardada contra actual">
              {before === now && <div>Sin diferencias con la respuesta actual.</div>}
              {diffLines(before, now).map((line, i) => (
                <div key={i} data-kind={line.kind}>
                  <span aria-hidden>{line.kind === 'add' ? '+' : line.kind === 'del' ? '-' : ' '}</span>
                  {line.text}
                </div>
              ))}
            </pre>
          ) : open.body === null ? (
            <p className="hint">La respuesta era binaria; no se guardó el cuerpo.</p>
          ) : (
            <pre className="code">
              {before}
              {open.truncated ? '\n...(recortado)' : ''}
            </pre>
          )}
        </div>
      )}
    </div>
  );
}
