import { Trash2 } from 'lucide-react';
import type { Entry, VarMap } from '../types';
import { CodeEditor } from './CodeEditor';

interface Props {
  entries: Entry[];
  onChange: (entries: Entry[]) => void;
  vars?: VarMap;
  keyLabel?: string;
  valueLabel?: string;
  /** Las claves vienen de la URL (parametros de ruta): no se agregan ni se quitan. */
  fixedKeys?: boolean;
  secret?: boolean;
}

const blank = (): Entry => ({ key: '', value: '', enabled: true });

/** Tabla editable. La ultima fila vacia se convierte en real al escribir en ella. */
export function KVTable({ entries, onChange, vars, keyLabel = 'Nombre', valueLabel = 'Valor', fixedKeys }: Props) {
  const rows = fixedKeys ? entries : [...entries, blank()];
  const update = (index: number, change: Partial<Entry>) => {
    const next = [...entries];
    next[index] = { ...(next[index] ?? blank()), ...change };
    onChange(next);
  };

  return (
    <div className="kv" role="table">
      <div className="kv-row kv-head" role="row">
        <span />
        <span role="columnheader">{keyLabel}</span>
        <span role="columnheader">{valueLabel}</span>
        <span />
      </div>
      {rows.map((entry, i) => {
        const placeholder = i >= entries.length;
        return (
          <div className="kv-row" role="row" key={i} data-off={!entry.enabled || undefined}>
            {placeholder || fixedKeys ? (
              <span />
            ) : (
              <input type="checkbox" checked={entry.enabled} onChange={(e) => update(i, { enabled: e.target.checked })} aria-label={`Activar ${entry.key}`} />
            )}
            <input
              className="kv-key"
              value={entry.key}
              readOnly={fixedKeys}
              placeholder={placeholder ? keyLabel : ''}
              aria-label={keyLabel}
              spellCheck={false}
              autoCapitalize="off"
              onChange={(e) => update(i, { key: e.target.value })}
            />
            <CodeEditor
              singleLine={!entry.value.includes('\n')}
              wrap
              value={entry.value}
              vars={vars}
              label={`${valueLabel} de ${entry.key || 'fila nueva'}`}
              placeholder={placeholder ? valueLabel : undefined}
              onChange={(value) => update(i, { value })}
            />
            {placeholder || fixedKeys ? (
              <span />
            ) : (
              <button type="button" className="icon-btn kv-delete" aria-label={`Quitar ${entry.key}`} onClick={() => onChange(entries.filter((_, j) => j !== i))}>
                <Trash2 size={14} />
              </button>
            )}
          </div>
        );
      })}
    </div>
  );
}
