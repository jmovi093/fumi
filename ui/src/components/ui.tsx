// Piezas pequenas compartidas.
import { Dialog } from '@base-ui/react/dialog';
import { Menu } from '@base-ui/react/menu';
import { Select } from '@base-ui/react/select';
import { Tooltip } from '@base-ui/react/tooltip';
import clsx from 'clsx';
import { Check, ChevronDown, X } from 'lucide-react';
import { useEffect, useState, type ReactElement, type ReactNode } from 'react';
import { create } from 'zustand';

export function IconButton({ label, children, onClick, className, pressed }: { label: string; children: ReactNode; onClick?: () => void; className?: string; pressed?: boolean }) {
  return (
    <Tip label={label}>
      <button type="button" className={clsx('icon-btn', className)} aria-label={label} aria-pressed={pressed} onClick={onClick}>
        {children}
      </button>
    </Tip>
  );
}

export function Tip({ label, children }: { label: string; children: ReactElement<Record<string, unknown>> }) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger render={children} />
      <Tooltip.Portal>
        <Tooltip.Positioner sideOffset={6} className="layer">
          <Tooltip.Popup className="tooltip">{label}</Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

export interface Option {
  value: string;
  label: string;
}

export function Picker({ value, options, onChange, label, className }: { value: string; options: Option[]; onChange: (value: string) => void; label: string; className?: string }) {
  return (
    <Select.Root items={options} value={value} onValueChange={(v) => v !== null && onChange(v as string)}>
      <Select.Trigger className={clsx('picker', className)} aria-label={label}>
        <Select.Value />
        <ChevronDown size={13} aria-hidden />
      </Select.Trigger>
      <Select.Portal>
        <Select.Positioner sideOffset={4} alignItemWithTrigger={false} className="layer">
          <Select.Popup className="menu">
            {options.map((o) => (
              <Select.Item key={o.value} value={o.value} className="menu-item">
                <Select.ItemText>{o.label}</Select.ItemText>
                <Select.ItemIndicator>
                  <Check size={13} />
                </Select.ItemIndicator>
              </Select.Item>
            ))}
          </Select.Popup>
        </Select.Positioner>
      </Select.Portal>
    </Select.Root>
  );
}

export interface Action {
  label: string;
  icon: ReactNode;
  run: () => void;
  danger?: boolean;
}

export function ActionMenu({ actions, trigger }: { actions: Action[]; trigger: ReactElement<Record<string, unknown>> }) {
  return (
    <Menu.Root>
      <Menu.Trigger render={trigger} />
      <Menu.Portal>
        <Menu.Positioner sideOffset={4} align="start" className="layer">
          <Menu.Popup className="menu">
            {actions.map((a) => (
              <Menu.Item key={a.label} className={clsx('menu-item', a.danger && 'danger')} onClick={a.run}>
                {a.icon}
                <span>{a.label}</span>
              </Menu.Item>
            ))}
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}

export function Modal({ open, onClose, title, children, wide }: { open: boolean; onClose: () => void; title: string; children: ReactNode; wide?: boolean }) {
  return (
    <Dialog.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <Dialog.Portal>
        <Dialog.Backdrop className="backdrop" />
        <Dialog.Popup className={clsx('dialog', wide && 'dialog-wide')}>
          <header>
            <Dialog.Title className="dialog-title">{title}</Dialog.Title>
            <Dialog.Close className="icon-btn" aria-label="Cerrar">
              <X size={16} />
            </Dialog.Close>
          </header>
          {children}
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

// ---- preguntas: reemplazo propio de prompt() y confirm() ----

interface Question {
  title: string;
  message?: string;
  /** Con `initial` pide un texto; sin el, solo confirma. */
  initial?: string;
  confirm: string;
  danger?: boolean;
}

const useQuestion = create<{ question?: Question; resolve?: (answer: string | null) => void }>(() => ({}));

export function ask(question: Question): Promise<string | null> {
  useQuestion.getState().resolve?.(null);
  return new Promise((resolve) => useQuestion.setState({ question, resolve }));
}

export function QuestionHost() {
  const { question, resolve } = useQuestion();
  const [text, setText] = useState('');
  useEffect(() => setText(question?.initial ?? ''), [question]);
  const answer = (value: string | null) => {
    resolve?.(value);
    useQuestion.setState({ question: undefined, resolve: undefined });
  };
  const needsText = question?.initial !== undefined;

  return (
    <Modal open={!!question} onClose={() => answer(null)} title={question?.title ?? ''}>
      <form
        className="dialog-body"
        onSubmit={(e) => {
          e.preventDefault();
          answer(needsText ? text.trim() : '');
        }}
      >
        {question?.message && <p>{question.message}</p>}
        {needsText && <input className="field" autoFocus value={text} onChange={(e) => setText(e.target.value)} aria-label={question?.title} onFocus={(e) => e.target.select()} />}
        <footer>
          <button type="button" className="btn" onClick={() => answer(null)}>
            Cancelar
          </button>
          <button type="submit" className={clsx('btn', question?.danger ? 'btn-danger' : 'btn-primary')} disabled={needsText && !text.trim()} autoFocus={!needsText}>
            {question?.confirm}
          </button>
        </footer>
      </form>
    </Modal>
  );
}

export function Segments<T extends string>({ value, onChange, items, label }: { value: T; onChange: (value: T) => void; items: { value: T; label: string; count?: number; tone?: string }[]; label: string }) {
  return (
    <div className="segments" role="tablist" aria-label={label}>
      {items.map((item) => (
        <button key={item.value} type="button" role="tab" aria-selected={value === item.value} onClick={() => onChange(item.value)}>
          {item.label}
          {item.count ? <span className={clsx('count', item.tone)}>{item.count}</span> : null}
        </button>
      ))}
    </div>
  );
}

export const Method = ({ value }: { value?: string }) => {
  const method = (value || 'get').toLowerCase();
  const short: Record<string, string> = { delete: 'DEL', options: 'OPT', connect: 'CON' };
  return (
    <span className="method" data-method={method}>
      {short[method] ?? method.toUpperCase()}
    </span>
  );
};
