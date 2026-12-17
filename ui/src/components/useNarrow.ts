import { useSyncExternalStore } from 'react';

export function useNarrow(width: number): boolean {
  const query = window.matchMedia(`(max-width: ${width}px)`);
  return useSyncExternalStore(
    (notify) => {
      query.addEventListener('change', notify);
      return () => query.removeEventListener('change', notify);
    },
    () => query.matches,
  );
}
