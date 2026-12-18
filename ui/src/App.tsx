import clsx from 'clsx';
import { Command as CommandIcon, FolderOpen, FolderPlus, KeyRound, Layers, Minus, PanelLeft, ShieldCheck, ShieldOff, Square, SunMoon, Unplug, X, Copy } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { api, setToken } from './api';
import { EnvDialog } from './components/EnvDialog';
import { Palette } from './components/Palette';
import { RequestView } from './components/RequestView';
import { RunView } from './components/RunView';
import { SettingsView } from './components/SettingsView';
import { Sidebar } from './components/Sidebar';
import { Split } from './components/Split';
import { UpdateBanner } from './components/UpdateBanner';
import { ask, IconButton, Method, Picker, QuestionHost } from './components/ui';
import { useNarrow } from './components/useNarrow';
import { isDirty, report, useStore, type Tab } from './store';
import { isDesktop, windowControls } from './desktop';
import { toggleTheme } from './theme';

/** La F de Fumi con la esquina doblada (brand/fumi-glyph.svg). */
const Logo = () => (
  <svg viewBox="0 0 28 40" height={20} aria-hidden>
    <g transform="translate(0 -14)">
      <path d="M0 54V24l10-10h18v10H10v7h10v10H10v13z" fill="currentColor" />
      <path d="M0 24l10-10v10z" fill="var(--accent)" />
    </g>
  </svg>
);

// En pantalla ancha no hay nada que cerrar. Fuera del componente para no cambiar en cada dibujo.
const stayOpen = () => {};

export function App() {
  const status = useStore((s) => s.status);
  const boot = useStore((s) => s.boot);

  useEffect(() => void boot(), [boot]);

  if (status === 'loading') return null;
  if (status === 'locked') return <Locked />;
  if (status === 'offline') {
    return (
      <div className="gate">
        <Unplug size={28} aria-hidden />
        <h1>Sin conexión con Fumi</h1>
        <p>Comprueba que `fumi serve` siga corriendo en el equipo.</p>
        <button type="button" className="btn btn-primary" onClick={() => void boot()}>
          Reintentar
        </button>
      </div>
    );
  }
  return <Shell />;
}

function Locked() {
  const [value, setValue] = useState('');
  return (
    <form
      className="gate"
      onSubmit={(e) => {
        e.preventDefault();
        setToken(value.trim().replace(/^.*token=/, ''));
        void useStore.getState().boot();
      }}
    >
      <KeyRound size={28} aria-hidden />
      <h1>Falta el token</h1>
      <p>Pega el enlace completo que imprimió `fumi serve`, o solo el token.</p>
      <input className="field" value={value} onChange={(e) => setValue(e.target.value)} aria-label="Token" autoFocus />
      <button type="submit" className="btn btn-primary" disabled={!value.trim()}>
        Entrar
      </button>
    </form>
  );
}

async function newCollection() {
  const name = await ask({ title: 'Nueva colección', initial: '', confirm: 'Crear' });
  if (!name) return;
  try {
    const created = await api.createCollection(name);
    useStore.setState({ workspace: await api.workspace() });
    await useStore.getState().selectCollection(created.path);
  } catch (error) {
    report(error);
  }
}

function useShortcuts(openPalette: () => void) {
  useEffect(() => {
    const handle = (e: KeyboardEvent) => {
      const state = useStore.getState();
      const command = e.ctrlKey || e.metaKey;
      const run = (action: () => void) => {
        e.preventDefault();
        e.stopPropagation();
        action();
      };
      if (command && e.key.toLowerCase() === 'k') run(openPalette);
      else if (command && e.key.toLowerCase() === 'o' && isDesktop()) run(windowControls.openFolder);
      // Con un dialogo abierto, los atajos de la peticion de atras no aplican.
      else if (document.querySelector('[role="dialog"]')) return;
      else if (command && e.key === 'Enter') run(() => void state.send(state.active));
      else if (command && e.key.toLowerCase() === 's') run(() => void state.save(state.active));
      else if (e.altKey && e.key.toLowerCase() === 'w') run(() => state.close(state.active));
    };
    const warn = (e: BeforeUnloadEvent) => {
      if (useStore.getState().tabs.some(isDirty)) e.preventDefault();
    };
    window.addEventListener('keydown', handle, true);
    window.addEventListener('beforeunload', warn);
    return () => {
      window.removeEventListener('keydown', handle, true);
      window.removeEventListener('beforeunload', warn);
    };
  }, [openPalette]);
}

/** Cuando un archivo cambia por fuera (editor, git, un agente), la interfaz se pone al dia. */
function useDiskChanges() {
  const collection = useStore((s) => s.collection);
  useEffect(() => {
    const events = api.events();
    let timer = 0;
    let listTimer = 0;
    events.onmessage = (message) => {
      const { path } = JSON.parse(message.data as string) as { path: string };
      const outside = !!collection && path !== collection && !path.startsWith(`${collection}/`);
      // Puede haber aparecido o desaparecido una coleccion: se vuelve a leer la lista.
      // La espera da tiempo a que termine de copiarse una carpeta entera.
      const listed = useStore.getState().workspace?.collections.length;
      if (!listed || outside || path.endsWith('bruno.json')) {
        clearTimeout(listTimer);
        listTimer = window.setTimeout(() => void useStore.getState().refreshWorkspace().catch(report), 500);
      }
      if (!listed || (path && outside)) return;
      // Un guardado produce varios avisos seguidos; se atienden juntos.
      clearTimeout(timer);
      timer = window.setTimeout(() => void useStore.getState().syncFromDisk(), 150);
    };
    return () => {
      clearTimeout(timer);
      clearTimeout(listTimer);
      events.close();
    };
  }, [collection]);
}

function Shell() {
  const { workspace, collection, selectCollection, tree, environment, selectEnvironment, insecure, setInsecure } = useStore();
  const [palette, setPalette] = useState(false);
  const [environments, setEnvironments] = useState(false);
  const [drawer, setDrawer] = useState(false);
  const narrow = useNarrow(760);
  const desktop = isDesktop();
  const [openPalette] = useState(() => () => setPalette((open) => !open));
  useShortcuts(openPalette);
  useDiskChanges();

  const closeDrawer = useCallback(() => setDrawer(false), []);

  const workarea = (
    <main className="workarea">
      <TabBar />
      <Content />
    </main>
  );

  return (
    <div className={clsx('app', desktop && 'desktop')}>
      <header className="topbar" data-tauri-drag-region>
        {narrow && (
          <IconButton label="Mostrar colección" pressed={drawer} onClick={() => setDrawer(!drawer)}>
            <PanelLeft size={17} />
          </IconButton>
        )}
        <span className="brand" data-tauri-drag-region>
          <Logo />
          <strong>Fumi</strong>
        </span>
        {!!workspace?.collections.length && (
          <Picker label="Colección" className="collection-picker" value={collection} options={workspace.collections.map((c) => ({ value: c.path, label: c.name }))} onChange={(path) => void selectCollection(path)} />
        )}
        <IconButton label="Nueva colección" onClick={() => void newCollection()}>
          <FolderPlus size={15} />
        </IconButton>
        {desktop && (
          <IconButton label="Abrir carpeta (Ctrl O)" onClick={windowControls.openFolder}>
            <FolderOpen size={15} />
          </IconButton>
        )}
        <span className="grow" data-tauri-drag-region />
        <button type="button" className="search-button" onClick={openPalette}>
          <CommandIcon size={13} aria-hidden />
          <span>Buscar</span>
          <kbd>Ctrl K</kbd>
        </button>
        {tree && (
          <div className="env-switch">
            <Picker
              label="Entorno activo"
              value={environment}
              options={[{ value: '', label: 'Sin entorno' }, ...tree.environments.map((e) => ({ value: e, label: e }))]}
              onChange={selectEnvironment}
            />
            <IconButton label="Editar entornos" onClick={() => setEnvironments(true)}>
              <Layers size={15} />
            </IconButton>
          </div>
        )}
        <IconButton
          label={insecure ? 'Verificación TLS desactivada: se aceptan certificados autofirmados' : 'Verificando certificados TLS'}
          className={insecure ? 'tls-off' : undefined}
          pressed={insecure}
          onClick={() => setInsecure(!insecure)}
        >
          {insecure ? <ShieldOff size={15} /> : <ShieldCheck size={15} />}
        </IconButton>
        <IconButton label="Cambiar tema" onClick={toggleTheme}>
          <SunMoon size={16} />
        </IconButton>
        {desktop && <WindowControls />}
      </header>
      <UpdateBanner />

      {!workspace?.collections.length ? (
        <div className="gate">
          <Logo />
          <h1>No hay colecciones aquí todavía</h1>
          <p>
            Fumi busca carpetas con <code>bruno.json</code> dentro de <code>{workspace?.root}</code>.
          </p>
          <button type="button" className="btn btn-primary" onClick={() => void newCollection()}>
            <FolderPlus size={14} />
            Crear colección
          </button>
        </div>
      ) : narrow ? (
        <div className="body">
          <div className={clsx('drawer', drawer && 'open')} inert={!drawer}>
            <Sidebar onPick={closeDrawer} />
          </div>
          {drawer && <button type="button" className="drawer-scrim" aria-label="Cerrar colección" onClick={() => setDrawer(false)} />}
          {workarea}
        </div>
      ) : (
        <Split className="body" storage="split.sidebar" initial={0.2} min={0.12} max={0.4} first={<Sidebar onPick={stayOpen} />} second={workarea} />
      )}

      <Palette open={palette} onClose={() => setPalette(false)} onEnvironments={() => setEnvironments(true)} />
      <EnvDialog open={environments} onClose={() => setEnvironments(false)} />
      <QuestionHost />
    </div>
  );
}

function WindowControls() {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    const sync = () => void windowControls.isMaximized().then(setMaximized);
    sync();
    window.addEventListener('resize', sync);
    return () => window.removeEventListener('resize', sync);
  }, []);
  return (
    <div className="window-controls">
      <button type="button" aria-label="Minimizar" onClick={windowControls.minimize}>
        <Minus size={15} />
      </button>
      <button type="button" aria-label={maximized ? 'Restaurar' : 'Maximizar'} onClick={windowControls.toggleMaximize}>
        {maximized ? <Copy size={13} /> : <Square size={12} />}
      </button>
      <button type="button" className="close" aria-label="Cerrar" onClick={windowControls.close}>
        <X size={16} />
      </button>
    </div>
  );
}

function tabTitle(tab: Tab, collectionName = '') {
  if (tab.kind === 'request') return tab.doc.name || tab.id;
  if (tab.kind === 'settings') return tab.id ? tab.doc.name || tab.id : collectionName;
  return `Ejecución: ${tab.id || collectionName}`;
}

function TabBar() {
  const { tabs, active, activate, close, tree } = useStore();
  if (!tabs.length) return null;
  return (
    <div className="tabbar" role="tablist" aria-label="Peticiones abiertas">
      {tabs.map((tab) => {
        const title = tabTitle(tab, tree?.name);
        return (
          <div key={tab.key} className={clsx('tab', tab.key === active && 'selected')} onAuxClick={(e) => e.button === 1 && close(tab.key)}>
            <button type="button" role="tab" aria-selected={tab.key === active} onClick={() => activate(tab.key)} title={title}>
              {tab.kind === 'request' && <Method value={tab.doc.method} />}
              <span>{title}</span>
            </button>
            <button type="button" className={clsx('tab-close', isDirty(tab) && 'dirty')} aria-label={`Cerrar ${title}`} onClick={() => close(tab.key)}>
              <X size={13} />
            </button>
          </div>
        );
      })}
    </div>
  );
}

function Content() {
  const tab = useStore((s) => s.tabs.find((t) => t.key === s.active));
  if (!tab) {
    return (
      <div className="empty grow">
        <Logo />
        <p>Elige una petición de la izquierda</p>
        <p className="hint">
          <kbd>Ctrl</kbd> <kbd>K</kbd> para buscar
        </p>
      </div>
    );
  }
  // `key` reinicia el estado local (pestana interna, editores) al cambiar de peticion.
  if (tab.kind === 'request') return <RequestView key={tab.key} tab={tab} />;
  if (tab.kind === 'settings') return <SettingsView key={tab.key} tab={tab} />;
  return <RunView key={tab.key} tab={tab} />;
}
