import { useRef, useState, type ReactNode } from 'react';

interface Props {
  storage: string;
  initial: number;
  min?: number;
  max?: number;
  first: ReactNode;
  second: ReactNode;
  className?: string;
  vertical?: boolean;
}

/** Dos paneles con separador arrastrable. El tamano se recuerda. */
export function Split({ storage, initial, min = 0.2, max = 0.8, first, second, className = '', vertical }: Props) {
  const clamp = (v: number) => Math.min(max, Math.max(min, v));
  const [ratio, setRatio] = useState(() => clamp(Number(localStorage.getItem(`fumi.${storage}`)) || initial));
  const box = useRef<HTMLDivElement>(null);
  const set = (next: number) => {
    setRatio(clamp(next));
    localStorage.setItem(`fumi.${storage}`, String(clamp(next)));
  };

  return (
    <div ref={box} className={`split ${vertical ? 'split-v' : 'split-h'} ${className}`} style={{ ['--ratio' as string]: ratio }}>
      <div className="split-first">{first}</div>
      <div
        className="split-bar"
        role="separator"
        tabIndex={0}
        aria-orientation={vertical ? 'horizontal' : 'vertical'}
        aria-valuenow={Math.round(ratio * 100)}
        aria-label="Cambiar tamaño de los paneles"
        onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
        onPointerMove={(e) => {
          if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
          const rect = box.current!.getBoundingClientRect();
          set(vertical ? (e.clientY - rect.top) / rect.height : (e.clientX - rect.left) / rect.width);
        }}
        onDoubleClick={() => set(initial)}
        onKeyDown={(e) => {
          if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') set(ratio - 0.03);
          if (e.key === 'ArrowRight' || e.key === 'ArrowDown') set(ratio + 0.03);
        }}
      />
      <div className="split-second">{second}</div>
    </div>
  );
}
