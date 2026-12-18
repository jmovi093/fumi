import { Download, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api } from '../api';
import { isDesktop, windowControls } from '../desktop';
import type { UpdateInfo } from '../types';

const KEY = 'fumi.update-dismissed';

/** Aviso discreto de version nueva: una vez por version, descartable. */
export function UpdateBanner() {
  const [info, setInfo] = useState<UpdateInfo>();

  useEffect(() => {
    let alive = true;
    const check = () =>
      api
        .update()
        .then((next) => alive && next.available && next.latest !== localStorage.getItem(KEY) && setInfo(next))
        // Sin red o sin releases: no se muestra nada, nunca "estas al dia" falso.
        .catch(() => {});
    void check();
    const timer = window.setInterval(() => void check(), 24 * 3600 * 1000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, []);

  if (!info?.available || !info.url) return null;
  const url = info.url;
  const dismiss = () => {
    localStorage.setItem(KEY, info.latest ?? '');
    setInfo(undefined);
  };

  return (
    <div className="update-banner" role="status">
      <Download size={14} aria-hidden />
      <span>
        Fumi {info.latest} está disponible (tienes {info.current}).
      </span>
      <a
        href={url}
        target="_blank"
        rel="noopener noreferrer"
        onClick={(event) => {
          if (isDesktop()) {
            event.preventDefault();
            windowControls.openRelease(url);
          }
        }}
      >
        Ver novedades y actualizar
      </a>
      <button type="button" className="icon-btn" aria-label="Más tarde" onClick={dismiss}>
        <X size={14} />
      </button>
    </div>
  );
}
