import { ContextMenu } from '@base-ui/react/context-menu';
import clsx from 'clsx';
import { ChevronRight, Copy, Ellipsis, FilePlus2, Folder, FolderPlus, Pencil, Play, Search, Settings2, Trash2 } from 'lucide-react';
import { memo, useState } from 'react';
import { create } from 'zustand';
import { api } from '../api';
import { flatten, report, useStore } from '../store';
import type { TreeNode } from '../types';
import { ActionMenu, ask, IconButton, Method, type Action } from './ui';

const useOpenFolders = create<{ open: Record<string, boolean> }>(() => ({
  open: JSON.parse(localStorage.getItem('fumi.folders') ?? '{}') as Record<string, boolean>,
}));

function toggle(key: string, value: boolean) {
  const open = { ...useOpenFolders.getState().open, [key]: value };
  useOpenFolders.setState({ open });
  localStorage.setItem('fumi.folders', JSON.stringify(open));
}

export async function newItem(parent: string, folder: boolean) {
  const { collection, refreshTree, openRequest } = useStore.getState();
  const name = await ask({ title: folder ? 'Nueva carpeta' : 'Nueva petición', initial: '', confirm: 'Crear' });
  if (!name) return;
  try {
    const { id } = await api.create(collection, { folder, parent, name, url: folder ? '' : '{{baseUrl}}/' });
    if (parent) toggle(`${collection}:${parent}`, true);
    await refreshTree();
    if (!folder) await openRequest(id);
  } catch (error) {
    report(error);
  }
}

async function rename(node: TreeNode) {
  const { collection, renamed } = useStore.getState();
  const name = await ask({ title: 'Renombrar', initial: node.name, confirm: 'Renombrar' });
  if (!name || name === node.name) return;
  try {
    const { id } = await api.rename(collection, node.id, name);
    await renamed(node.id, id);
  } catch (error) {
    report(error);
  }
}

async function duplicate(node: TreeNode) {
  const { collection, refreshTree, openRequest } = useStore.getState();
  try {
    const { id } = await api.duplicate(collection, node.id);
    await refreshTree();
    await openRequest(id);
  } catch (error) {
    report(error);
  }
}

async function remove(node: TreeNode) {
  const { collection, removed } = useStore.getState();
  const count = node.children ? flatten(node.children).filter((n) => n.kind === 'request').length : 0;
  const yes = await ask({
    title: `Borrar ${node.name}`,
    message: node.kind === 'folder' ? `Se borrará la carpeta del disco con ${count} peticiones dentro.` : 'Se borrará el archivo del disco.',
    confirm: 'Borrar',
    danger: true,
  });
  if (yes === null) return;
  try {
    await api.remove(collection, node.id);
    removed(node.id);
  } catch (error) {
    report(error);
  }
}

function actionsFor(node: TreeNode): Action[] {
  const { openSettings, runFolder } = useStore.getState();
  const danger = { label: 'Borrar', icon: <Trash2 size={14} />, run: () => void remove(node), danger: true };
  const renaming = { label: 'Renombrar', icon: <Pencil size={14} />, run: () => void rename(node) };
  if (node.kind === 'request') {
    return [renaming, { label: 'Duplicar', icon: <Copy size={14} />, run: () => void duplicate(node) }, danger];
  }
  return [
    { label: 'Nueva petición', icon: <FilePlus2 size={14} />, run: () => void newItem(node.id, false) },
    { label: 'Nueva carpeta', icon: <FolderPlus size={14} />, run: () => void newItem(node.id, true) },
    { label: 'Ejecutar carpeta', icon: <Play size={14} />, run: () => void runFolder(node.id) },
    { label: 'Ajustes de carpeta', icon: <Settings2 size={14} />, run: () => void openSettings(node.id) },
    renaming,
    danger,
  ];
}

// Con memo, abrir una peticion solo vuelve a dibujar las filas que cambian y no las mil.
const Row = memo(function Row({ node, depth, filtering, onPick }: { node: TreeNode; depth: number; filtering: boolean; onPick: () => void }) {
  const collection = useStore((s) => s.collection);
  const selected = useStore((s) => s.active === `request:${node.id}`);
  const stored = useOpenFolders((s) => s.open[`${collection}:${node.id}`]);
  const folder = node.kind === 'folder';
  const open = filtering || (stored ?? true);
  const actions = actionsFor(node);

  return (
    <li role="none">
      <ContextMenu.Root>
        <ContextMenu.Trigger className={clsx('row', selected && 'selected')}>
          <button
            type="button"
            role="treeitem"
            aria-expanded={folder ? open : undefined}
            aria-selected={selected}
            className="row-main"
            style={{ paddingLeft: 8 + depth * 14 }}
            title={node.name}
            onClick={() => {
              if (folder) return toggle(`${collection}:${node.id}`, !open);
              void useStore.getState().openRequest(node.id);
              onPick();
            }}
          >
            {folder ? (
              <>
                <ChevronRight size={14} className={clsx('chevron', open && 'open')} aria-hidden />
                <Folder size={14} className="folder-icon" aria-hidden />
              </>
            ) : (
              <Method value={node.method} />
            )}
            <span className="row-name">{node.name}</span>
          </button>
          <ActionMenu
            actions={actions}
            trigger={
              <button type="button" className="icon-btn row-more" aria-label={`Acciones de ${node.name}`}>
                <Ellipsis size={14} />
              </button>
            }
          />
        </ContextMenu.Trigger>
        <ContextMenu.Portal>
          <ContextMenu.Positioner className="layer">
            <ContextMenu.Popup className="menu">
              {actions.map((a) => (
                <ContextMenu.Item key={a.label} className={clsx('menu-item', a.danger && 'danger')} onClick={a.run}>
                  {a.icon}
                  <span>{a.label}</span>
                </ContextMenu.Item>
              ))}
            </ContextMenu.Popup>
          </ContextMenu.Positioner>
        </ContextMenu.Portal>
      </ContextMenu.Root>
      {folder && open && !!node.children?.length && (
        <ul role="group">
          {node.children.map((child) => (
            <Row key={child.id} node={child} depth={depth + 1} filtering={filtering} onPick={onPick} />
          ))}
        </ul>
      )}
    </li>
  );
});

function filter(nodes: TreeNode[], text: string): TreeNode[] {
  return nodes.flatMap((node) => {
    if (node.name.toLowerCase().includes(text)) return [node];
    const children = filter(node.children ?? [], text);
    return children.length ? [{ ...node, children }] : [];
  });
}

export function Sidebar({ onPick }: { onPick: () => void }) {
  const tree = useStore((state) => state.tree);
  const openSettings = useStore((state) => state.openSettings);
  const runFolder = useStore((state) => state.runFolder);
  const [query, setQuery] = useState('');
  const text = query.trim().toLowerCase();
  const nodes = tree ? (text ? filter(tree.tree, text) : tree.tree) : [];

  return (
    <nav className="sidebar" aria-label="Colección">
      <div className="sidebar-head">
        <label className="search">
          <Search size={13} aria-hidden />
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Filtrar" aria-label="Filtrar peticiones" />
        </label>
        <IconButton label="Nueva petición" onClick={() => void newItem('', false)}>
          <FilePlus2 size={15} />
        </IconButton>
        <IconButton label="Nueva carpeta" onClick={() => void newItem('', true)}>
          <FolderPlus size={15} />
        </IconButton>
      </div>
      {nodes.length > 0 && (
        <ul role="tree" className="tree">
          {nodes.map((node) => (
            <Row key={node.id} node={node} depth={0} filtering={!!text} onPick={onPick} />
          ))}
        </ul>
      )}
      {tree && !tree.tree.length && (
        <div className="sidebar-empty">
          <p>Esta colección está vacía.</p>
          <button type="button" className="btn" onClick={() => void newItem('', false)}>
            <FilePlus2 size={14} />
            Crear la primera petición
          </button>
        </div>
      )}
      {text && !nodes.length && <p className="sidebar-empty">Nada coincide con "{query}".</p>}
      <div className="sidebar-foot">
        <button
          type="button"
          className="btn btn-ghost"
          onClick={() => {
            void openSettings('');
            onPick();
          }}
        >
          <Settings2 size={14} />
          Ajustes
        </button>
        <button type="button" className="btn btn-ghost" onClick={() => void runFolder('')}>
          <Play size={14} />
          Ejecutar todo
        </button>
      </div>
    </nav>
  );
}
