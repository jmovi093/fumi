// Secciones que comparten peticiones, carpetas y coleccion.
import { useState } from 'react';
import type { Common, Entry, VarMap } from '../types';
import { CodeEditor } from './CodeEditor';
import { KVTable } from './KVTable';
import { Picker, Segments } from './ui';

interface Props {
  value: Common;
  onChange: (change: Partial<Common>) => void;
  vars?: VarMap;
}

const AUTH_FIELDS: Record<string, { key: string; label: string }[]> = {
  basic: [
    { key: 'username', label: 'Usuario' },
    { key: 'password', label: 'Contraseña' },
  ],
  bearer: [{ key: 'token', label: 'Token' }],
  apikey: [
    { key: 'key', label: 'Nombre' },
    { key: 'value', label: 'Valor' },
  ],
};

export function AuthEditor({ value, onChange, vars, inheritable }: Props & { inheritable?: boolean }) {
  const mode = value.auth_mode || 'none';
  const params = value.auth[mode] ?? [];
  const get = (key: string) => params.find((p) => p.key === key)?.value ?? '';
  const set = (key: string, text: string) => {
    const next: Entry[] = params.some((p) => p.key === key)
      ? params.map((p) => (p.key === key ? { ...p, value: text } : p))
      : [...params, { key, value: text, enabled: true }];
    onChange({ auth: { ...value.auth, [mode]: next } });
  };
  const options = [
    ...(inheritable ? [{ value: 'inherit', label: 'Heredar de la carpeta' }] : []),
    { value: 'none', label: 'Sin autenticación' },
    { value: 'bearer', label: 'Bearer token' },
    { value: 'basic', label: 'Basic' },
    { value: 'apikey', label: 'API key' },
  ];
  if (!options.some((o) => o.value === mode)) options.push({ value: mode, label: `${mode} (aún no soportado)` });

  return (
    <>
      <div className="toolbar">
        <Picker label="Tipo de autenticación" value={mode} options={options} onChange={(auth_mode) => onChange({ auth_mode })} />
      </div>
      {AUTH_FIELDS[mode]?.map((field) => (
        <label className="form-row" key={`${mode}.${field.key}`}>
          <span>{field.label}</span>
          <CodeEditor singleLine label={field.label} vars={vars} value={get(field.key)} onChange={(text) => set(field.key, text)} />
        </label>
      ))}
      {mode === 'apikey' && (
        <div className="form-row">
          <span>Enviar en</span>
          <Picker
            label="Dónde enviar la API key"
            value={get('placement') || 'header'}
            options={[
              { value: 'header', label: 'Header' },
              { value: 'queryparams', label: 'Parámetro de consulta' },
            ]}
            onChange={(placement) => set('placement', placement)}
          />
        </div>
      )}
      {mode === 'inherit' && <p className="hint">Usa la autenticación de la carpeta más cercana que tenga una, o la de la colección.</p>}
    </>
  );
}

export function VarsEditor({ value, onChange, vars }: Props) {
  return (
    <>
      <h3>Antes de enviar</h3>
      <KVTable entries={value.vars_pre} vars={vars} onChange={(vars_pre) => onChange({ vars_pre })} />
      <h3>Después de la respuesta</h3>
      <KVTable valueLabel="Expresión" entries={value.vars_post} onChange={(vars_post) => onChange({ vars_post })} />
      <p className="hint">Después de la respuesta, el valor es una expresión de JavaScript, por ejemplo `res.body.token`.</p>
    </>
  );
}

export function ScriptEditor({ value, onChange }: Props) {
  const [when, setWhen] = useState<'pre' | 'post'>(value.script_post && !value.script_pre ? 'post' : 'pre');
  return (
    <div className="stack">
      <Segments
        label="Momento del script"
        value={when}
        onChange={setWhen}
        items={[
          { value: 'pre', label: 'Antes', count: value.script_pre ? 1 : 0, tone: 'dot' },
          { value: 'post', label: 'Después', count: value.script_post ? 1 : 0, tone: 'dot' },
        ]}
      />
      {when === 'pre' ? (
        <CodeEditor key="pre" language="javascript" label="Script antes de enviar" value={value.script_pre} onChange={(script_pre) => onChange({ script_pre })} placeholder={'bru.setVar("momento", Date.now());'} />
      ) : (
        <CodeEditor key="post" language="javascript" label="Script después de la respuesta" value={value.script_post} onChange={(script_post) => onChange({ script_post })} placeholder={'bru.setEnvVar("token", res.body.token);'} />
      )}
    </div>
  );
}

export function DocsEditor({ value, onChange }: { value: string; onChange: (value: string) => void }) {
  return <CodeEditor language="markdown" wrap label="Documentación" value={value} onChange={onChange} placeholder="Notas en Markdown sobre esta petición." />;
}
