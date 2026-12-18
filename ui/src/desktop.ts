// La app de escritorio abre la ventana sin marco del sistema y esta interfaz
// dibuja la barra de titulo. En el navegador nada de esto existe.
type Internals = { invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>; metadata?: { currentWindow?: { label: string } } };

const internals = (): Internals | undefined => (window as unknown as { __TAURI_INTERNALS__?: Internals }).__TAURI_INTERNALS__;

export const isDesktop = (): boolean => !!(window as unknown as { __FUMI_DESKTOP__?: boolean }).__FUMI_DESKTOP__ && !!internals();

const label = () => internals()?.metadata?.currentWindow?.label ?? 'main';
const call = (cmd: string, args: Record<string, unknown> = {}) => void internals()?.invoke(cmd, args).catch(() => {});

export const windowControls = {
  minimize: () => call('plugin:window|minimize', { label: label() }),
  toggleMaximize: () => call('plugin:window|toggle_maximize', { label: label() }),
  close: () => call('plugin:window|close', { label: label() }),
  openFolder: () => call('open_folder'),
  openRelease: (url: string) => call('open_release', { url }),
  isMaximized: async (): Promise<boolean> => Boolean(await internals()?.invoke('plugin:window|is_maximized', { label: label() }).catch(() => false)),
};
