import { Plus, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api } from '../api';
import { report, useStore } from '../store';
import type { DataRow } from '../types';
import { Modal, Segments } from './ui';

type Mode = 'table' | 'json';

/** Lo escrito en una celda: numeros y booleanos se guardan como tales, el resto como texto. */
function parseCell(text: string): DataRow[string] {
  if (/^-?(0|[1-9]\d*)(\.\d+)?$/.test(text)) return Number(text);
  if (text === 'true') return true;
  if (text === 'false') return false;
  return text;
}

const show = (value: DataRow[string] | undefined) => (value === undefined || value === null ? '' : String(value));

/** Edita un archivo de `datos/`: una fila por iteracion, las columnas son variables. */
export function DataEditor({ open, onClose, name, onSaved }: { open: boolean; onClose: () => void; name: string; onSaved: (name: string) => void }) {
  const collection = useStore((s) => s.collection);
  const [fileName, setFileName] = useState(name);
  const [columns, setColumns] = useState<string[]>([]);
  const [rows, setRows] = useState<string[][]>([]);
  const [mode, setMode] = useState<Mode>('table');
  const [json, setJson] = useState('');
  const [problem, setProblem] = useState('');

  const load = (data: DataRow[]) => {
    const keys = [...new Set(data.flatMap((r) => Object.keys(r)))];
    setColumns(keys.length ? keys : ['usuario']);
    setRows(data.length ? data.map((r) => keys.map((k) => show(r[k]))) : [[''] ]);
  };

  useEffect(() => {
    if (!open) return;
    setFileName(name);
    setProblem('');
    setMode('table');
    if (!name) return load([]);
    api
      .readData(collection, name)
      .then(load)
      .catch((e: Error) => (report(e), load([])));
  }, [open, name, collection]);

  const asRows = (): DataRow[] =>
    rows
      .filter((cells) => cells.some((c) => c !== ''))
      .map((cells) => Object.fromEntries(columns.map((c, i) => [c, parseCell(cells[i] ?? '')]).filter(([c]) => c)));

  const switchTo = (next: Mode) => {
    if (next === 'json') setJson(JSON.stringify(asRows(), null, 2));
    else {
      try {
        const parsed: unknown = JSON.parse(json);
        if (!Array.isArray(parsed) || parsed.some((r) => typeof r !== 'object' || r === null || Array.isArray(r))) throw new Error('Debe ser una lista de objetos.');
        load(parsed as DataRow[]);
      } catch (error) {
        setProblem((error as Error).message);
        return;
      }
    }
    setProblem('');
    setMode(next);
  };

  const save = async () => {
    const clean = fileName.trim().replace(/\.json$/, '');
    if (!clean) return setProblem('Ponle un nombre al archivo.');
    let data: DataRow[];
    if (mode === 'json') {
      try {
        data = JSON.parse(json) as DataRow[];
      } catch (error) {
        return setProblem(`JSON inválido: ${(error as Error).message}`);
      }
    } else data = asRows();
    if (!data.length) return setProblem('Agrega al menos una fila con datos.');
    try {
      await api.saveData(collection, clean, data);
      onSaved(clean);
      onClose();
    } catch (error) {
      setProblem((error as Error).message);
    }
  };

  const setCell = (r: number, c: number, value: string) => setRows(rows.map((row, i) => (i === r ? row.map((cell, j) => (j === c ? value : cell)) : row)));

  return (
    <Modal open={open} onClose={onClose} title="Datos para las iteraciones" wide>
      <div className="data-editor">
        <label className="data-name">
          <span>Archivo</span>
          <input className="field" value={fileName} onChange={(e) => setFileName(e.target.value)} placeholder="usuarios" disabled={!!name} />
          <code>datos/{fileName || '...'}.json</code>
        </label>
        <Segments
          label="Forma de editar"
          value={mode}
          onChange={switchTo}
          items={[
            { value: 'table', label: 'Tabla' },
            { value: 'json', label: 'JSON' },
          ]}
        />
        {mode === 'table' ? (
          <div className="data-scroll">
            <table className="data-grid">
              <thead>
                <tr>
                  <th aria-label="Fila" />
                  {columns.map((col, c) => (
                    <th key={c}>
                      <input
                        className="field"
                        aria-label={`Nombre de la columna ${c + 1}`}
                        value={col}
                        onChange={(e) => setColumns(columns.map((x, i) => (i === c ? e.target.value : x)))}
                      />
                    </th>
                  ))}
                  <th>
                    <button type="button" className="icon-btn" aria-label="Agregar columna" onClick={() => (setColumns([...columns, `campo${columns.length + 1}`]), setRows(rows.map((r) => [...r, ''])))}>
                      <Plus size={15} />
                    </button>
                  </th>
                </tr>
              </thead>
              <tbody>
                {rows.map((row, r) => (
                  <tr key={r}>
                    <td className="row-n">{r + 1}</td>
                    {columns.map((_, c) => (
                      <td key={c}>
                        <input className="field" aria-label={`Fila ${r + 1}, ${columns[c]}`} value={row[c] ?? ''} onChange={(e) => setCell(r, c, e.target.value)} />
                      </td>
                    ))}
                    <td>
                      <button type="button" className="icon-btn" aria-label={`Quitar la fila ${r + 1}`} onClick={() => setRows(rows.filter((_, i) => i !== r))}>
                        <Trash2 size={14} />
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            <button type="button" className="btn btn-ghost" onClick={() => setRows([...rows, columns.map(() => '')])}>
              <Plus size={14} />
              Agregar fila
            </button>
          </div>
        ) : (
          <textarea className="field data-json" aria-label="Datos en JSON" spellCheck={false} value={json} onChange={(e) => setJson(e.target.value)} />
        )}
        {problem && <p className="problem">{problem}</p>}
        <p className="hint">
          Cada fila es una iteración y cada columna una variable: úsala como <code>{'{{usuario}}'}</code>. También existe <code>{'{{iteracion}}'}</code> (1, 2, 3...). Es un archivo JSON normal: una lista de objetos que puedes editar a mano o pedirle a un agente.
        </p>
        <footer className="dialog-actions">
          <button type="button" className="btn" onClick={onClose}>
            Cancelar
          </button>
          <button type="button" className="btn btn-primary" onClick={() => void save()}>
            Guardar
          </button>
        </footer>
      </div>
    </Modal>
  );
}
