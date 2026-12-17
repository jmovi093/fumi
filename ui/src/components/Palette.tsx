import { Command } from 'cmdk';
import { FilePlus2, FolderPlus, Layers, Play, Settings2, SunMoon } from 'lucide-react';
import { flatten, useStore } from '../store';
import { toggleTheme } from '../theme';
import { newItem } from './Sidebar';
import { Method } from './ui';

/** Sin animacion a proposito: se abre con teclado muchas veces al dia. */
export function Palette({ open, onClose, onEnvironments }: { open: boolean; onClose: () => void; onEnvironments: () => void }) {
  const { tree, openRequest, selectEnvironment, openSettings, runFolder } = useStore();
  const requests = tree ? flatten(tree.tree).filter((n) => n.kind === 'request') : [];
  const pick = (action: () => unknown) => () => {
    onClose();
    void action();
  };

  return (
    <Command.Dialog open={open} onOpenChange={(next) => !next && onClose()} label="Buscar peticiones y acciones" overlayClassName="backdrop static" contentClassName="palette">
      <Command.Input placeholder="Buscar petición o acción" />
      <Command.List>
        <Command.Empty>Sin resultados.</Command.Empty>
        <Command.Group heading="Peticiones">
          {requests.map((r) => (
            <Command.Item key={r.id} value={r.id} keywords={[r.name, r.method ?? '']} onSelect={pick(() => openRequest(r.id))}>
              <Method value={r.method} />
              <span>{r.name}</span>
              <small>{r.id.split('/').slice(0, -1).join(' / ')}</small>
            </Command.Item>
          ))}
        </Command.Group>
        <Command.Group heading="Entorno">
          {tree?.environments.map((name) => (
            <Command.Item key={name} value={`entorno ${name}`} onSelect={pick(() => selectEnvironment(name))}>
              <Layers size={14} />
              <span>Usar {name}</span>
            </Command.Item>
          ))}
          <Command.Item onSelect={pick(onEnvironments)}>
            <Layers size={14} />
            <span>Editar entornos</span>
          </Command.Item>
        </Command.Group>
        <Command.Group heading="Acciones">
          <Command.Item onSelect={pick(() => newItem('', false))}>
            <FilePlus2 size={14} />
            <span>Nueva petición</span>
          </Command.Item>
          <Command.Item onSelect={pick(() => newItem('', true))}>
            <FolderPlus size={14} />
            <span>Nueva carpeta</span>
          </Command.Item>
          <Command.Item onSelect={pick(() => runFolder(''))}>
            <Play size={14} />
            <span>Ejecutar toda la colección</span>
          </Command.Item>
          <Command.Item onSelect={pick(() => openSettings(''))}>
            <Settings2 size={14} />
            <span>Ajustes de la colección</span>
          </Command.Item>
          <Command.Item onSelect={pick(toggleTheme)}>
            <SunMoon size={14} />
            <span>Cambiar tema</span>
          </Command.Item>
        </Command.Group>
      </Command.List>
    </Command.Dialog>
  );
}
