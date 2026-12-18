import { Copy } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api } from '../api';
import { useStore } from '../store';
import type { RequestDoc } from '../types';
import { copy } from './ResponsePane';
import { Modal, Picker } from './ui';

const KEY = 'fumi.codeLanguage';

/** Codigo que hace la misma peticion en otro lenguaje, con las variables ya resueltas. */
export function CodeDialog({ open, onClose, id, doc }: { open: boolean; onClose: () => void; id: string; doc: RequestDoc }) {
  const { collection, environment, insecure } = useStore();
  const [languages, setLanguages] = useState<{ id: string; name: string }[]>([]);
  const [language, setLanguage] = useState(() => localStorage.getItem(KEY) ?? 'curl');
  const [code, setCode] = useState('');
  const [missing, setMissing] = useState<string[]>([]);
  const [error, setError] = useState('');

  useEffect(() => {
    if (open && !languages.length) void api.languages().then(setLanguages);
  }, [open, languages.length]);

  useEffect(() => {
    if (!open) return;
    let current = true;
    api
      .codegen(collection, id, { environment: environment || null, draft: doc, insecure, lang: language })
      .then((r) => {
        if (!current) return;
        setCode(r.code);
        setMissing(r.missing);
        setError('');
      })
      .catch((e: Error) => current && (setCode(''), setError(e.message)));
    return () => {
      current = false;
    };
  }, [open, collection, id, environment, insecure, language, doc]);

  return (
    <Modal open={open} onClose={onClose} title="Generar código" wide>
      <div className="code-dialog">
        <div className="code-head">
          <Picker
            label="Lenguaje"
            value={language}
            options={languages.map((l) => ({ value: l.id, label: l.name }))}
            onChange={(value) => {
              setLanguage(value);
              localStorage.setItem(KEY, value);
            }}
          />
          <span className="grow" />
          <button type="button" className="btn" disabled={!code} onClick={() => void copy(code)}>
            <Copy size={14} />
            Copiar
          </button>
        </div>
        {error ? <p className="problem">{error}</p> : <pre className="code code-out">{code}</pre>}
        {missing.length > 0 && <p className="hint">Variables sin definir en el entorno elegido: {missing.join(', ')}</p>}
        <p className="hint">Usa el entorno activo y los cambios sin guardar. Los scripts no se ejecutan.</p>
      </div>
    </Modal>
  );
}
