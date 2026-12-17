import clsx from 'clsx';
import { Plus, Save, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { toast } from 'sonner';
import { api } from '../api';
import { report, same, useStore } from '../store';
import type { Entry, EnvView } from '../types';
import { KVTable } from './KVTable';
import { ask, Modal } from './ui';

export function EnvDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { collection, tree, environment, selectEnvironment, refreshTree, refreshVars } = useStore();
  const names = tree?.environments ?? [];
  const [name, setName] = useState('');
  const [loaded, setLoaded] = useState<EnvView>();
  const [draft, setDraft] = useState<EnvView>();
  const dirty = !!draft && !same(loaded, draft);

  useEffect(() => {
    if (open) setName(environment || names[0] || '');
    // Solo al abrir.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  useEffect(() => {
    setLoaded(undefined);
    setDraft(undefined);
    if (!open || !name) return;
    api.env(collection, name).then((view) => {
      setLoaded(view);
      setDraft(view);
    }, report);
  }, [open, name, collection]);

  const discard = async () =>
    !dirty || (await ask({ title: 'Cambios sin guardar', message: `Se perderán los cambios de ${name}.`, confirm: 'Descartar', danger: true })) !== null;

  const save = async () => {
    if (!draft) return;
    try {
      const { overrides: _, ...body } = draft;
      await api.saveEnv(collection, name, body);
      const fresh = await api.env(collection, name);
      setLoaded(fresh);
      setDraft(fresh);
      void refreshVars();
      toast.success('Entorno guardado');
    } catch (error) {
      report(error);
    }
  };

  const create = async () => {
    if (!(await discard())) return;
    const fresh = await ask({ title: 'Nuevo entorno', initial: '', confirm: 'Crear' });
    if (!fresh) return;
    if (names.includes(fresh)) return void toast.error('Ya existe un entorno con ese nombre');
    try {
      await api.saveEnv(collection, fresh, { vars: [{ key: 'baseUrl', value: '', enabled: true }], secrets: [], secret_values: {} });
      await refreshTree();
      selectEnvironment(fresh);
      setName(fresh);
    } catch (error) {
      report(error);
    }
  };

  const remove = async () => {
    const yes = await ask({ title: `Borrar entorno ${name}`, message: 'Se borrará el archivo del disco.', confirm: 'Borrar', danger: true });
    if (yes === null) return;
    try {
      await api.removeEnv(collection, name);
      await refreshTree();
      setName(names.find((n) => n !== name) ?? '');
    } catch (error) {
      report(error);
    }
  };

  // Las secretas se editan como tabla, pero su valor se guarda fuera de la coleccion.
  const secretRows: Entry[] = draft?.secrets.map((s) => ({ ...s, value: draft.secret_values[s.key] ?? '' })) ?? [];
  const setSecrets = (rows: Entry[]) =>
    setDraft((d) => d && { ...d, secrets: rows.map((r) => ({ ...r, value: '' })), secret_values: Object.fromEntries(rows.map((r) => [r.key, r.value])) });

  const overrides = Object.entries(draft?.overrides ?? {});
  const applyOverrides = () =>
    setDraft((d) => {
      if (!d) return d;
      const vars = [...d.vars];
      const secret_values = { ...d.secret_values };
      for (const [key, value] of overrides) {
        const text = typeof value === 'string' ? value : JSON.stringify(value);
        const at = vars.findIndex((v) => v.key === key);
        if (d.secrets.some((s) => s.key === key)) secret_values[key] = text;
        else if (value === null) {
          if (at >= 0) vars.splice(at, 1);
        } else if (at >= 0) vars[at] = { ...vars[at]!, value: text };
        else vars.push({ key, value: text, enabled: true });
      }
      return { ...d, vars, secret_values, overrides: {} };
    });

  return (
    <Modal open={open} wide title="Entornos" onClose={async () => (await discard()) && onClose()}>
      <div className="env">
        <div className="env-list">
          {names.map((n) => (
            <button key={n} type="button" className={clsx('env-item', n === name && 'selected')} onClick={async () => n !== name && (await discard()) && setName(n)}>
              {n}
            </button>
          ))}
          <button type="button" className="btn btn-ghost" onClick={() => void create()}>
            <Plus size={14} />
            Nuevo
          </button>
        </div>
        <div className="env-body">
          {!name && <p className="hint">Crea un entorno para tener variables distintas para local, pruebas y producción.</p>}
          {draft && (
            <>
              {overrides.length > 0 && (
                <div className="banner">
                  <span>Los scripts cambiaron: {overrides.map(([k]) => k).join(', ')}. Todavía no está en el archivo.</span>
                  <button type="button" className="btn" onClick={applyOverrides}>
                    Pasar a la tabla
                  </button>
                </div>
              )}
              <h3>Variables</h3>
              <KVTable entries={draft.vars} onChange={(vars) => setDraft({ ...draft, vars })} />
              <h3>Secretas</h3>
              <KVTable entries={secretRows} onChange={setSecrets} />
              <p className="hint">Los valores secretos se guardan en tu equipo, fuera de la colección, y no llegan a git.</p>
              <footer>
                <button type="button" className="btn btn-ghost danger" onClick={() => void remove()}>
                  <Trash2 size={14} />
                  Borrar entorno
                </button>
                <span className="grow" />
                <button type="button" className="btn btn-primary" disabled={!dirty} onClick={() => void save()}>
                  <Save size={14} />
                  Guardar
                </button>
              </footer>
            </>
          )}
        </div>
      </div>
    </Modal>
  );
}
