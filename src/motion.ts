import { flushSync } from 'react-dom';

let latest: ReturnType<Document['startViewTransition']> | undefined;

/** Animates the old and new UI with the View Transitions API, when motion is allowed. */
export function transition(kind: 'page' | 'theme', apply: () => void, reduce: boolean) {
  if (reduce || matchMedia('(prefers-reduced-motion: reduce)').matches || !('startViewTransition' in document)) return apply();
  const root = document.documentElement;
  root.dataset.vt = kind;
  const current = document.startViewTransition(() => flushSync(apply));
  latest = current;
  current.ready.catch(() => {}); // rejected when a newer transition replaces this one
  void current.finished.finally(() => { if (latest === current) delete root.dataset.vt; });
}
