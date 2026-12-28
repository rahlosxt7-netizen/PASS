import { useEffect, useRef, useState, type CSSProperties, type InputHTMLAttributes } from 'react';
import type { Account } from './data';
import type { Key } from './i18n';

export type T = (k: Key) => string;
const paths = {
  home: 'M3 11 12 3l9 8v10h-6v-6H9v6H3z', accounts: 'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zm-8 9c1-8 15-8 16 0',
  side: 'M4 4h16v16H4zM9 4v16',
  add: 'M12 5v14M5 12h14', settings: 'M4 7h9m4 0h3M4 17h3m4 0h9M15 5v4M9 15v4', lock: 'M5 11h14v10H5zM8 11V7a4 4 0 0 1 8 0v4',
};
export type IconName = keyof typeof paths;
export const Icon = ({ n }: { n: IconName }) => <svg className="icon" viewBox="0 0 24 24" aria-hidden="true"><path d={paths[n]} /></svg>;

export function Segmented<V extends string>({ value, options, onChange }: { value: V; options: [V, string][]; onChange: (v: V) => void }) {
  const style = { '--n': options.length, '--i': options.findIndex(o => o[0] === value) } as CSSProperties;
  return <div className="seg" style={style}><i />{options.map(([v, label]) =>
    <button type="button" key={v} aria-pressed={v === value} onClick={() => onChange(v)}>{label}</button>)}</div>;
}

export function PasswordInput({ t, ...props }: InputHTMLAttributes<HTMLInputElement> & { t: T }) {
  const [show, setShow] = useState(false);
  return <span className="pw"><input {...props} type={show ? 'text' : 'password'} dir="ltr" autoComplete="off" />
    <button type="button" className="text" onClick={() => setShow(!show)}>{t(show ? 'hide' : 'show')}</button></span>;
}

export const Rows = ({ items, onOpen, onMenu }: { items: Account[]; onOpen: (a: Account) => void; onMenu?: (a: Account, x: number, y: number) => void }) =>
  <ul className="rows">{items.map(a => <li key={a.id}><button className="row" data-id={a.id} onClick={() => onOpen(a)}
    onContextMenu={onMenu && (e => { e.preventDefault(); onMenu(a, e.clientX, e.clientY); })}>
    <span className={`avatar ${a.category}`}>{a.company[0]}</span>
    <span><b><bdi>{a.name}</bdi></b><small><bdi>{a.user}</bdi></small></span>
    <span className="end">{a.fav && <i className="star">★</i>}›</span>
  </button></li>)}</ul>;

export interface MenuState { x: number; y: number; items: [string, () => void][] }
/** Context menu on the native popover, which handles Escape and outside clicks. */
export function Menu({ menu, close }: { menu: MenuState; close: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = ref.current!;
    el.popover = 'auto'; el.showPopover();
    const x = document.documentElement.dir === 'rtl' ? menu.x - el.offsetWidth : menu.x;
    el.style.left = `${Math.max(8, Math.min(x, innerWidth - el.offsetWidth - 8))}px`;
    el.style.top = `${Math.min(menu.y, innerHeight - el.offsetHeight - 8)}px`;
    el.querySelector('button')?.focus();
    const toggle = (e: Event) => { if ((e as ToggleEvent).newState === 'closed') close(); };
    el.addEventListener('toggle', toggle);
    return () => el.removeEventListener('toggle', toggle);
  }, [menu]);
  return <div ref={ref} className="menu glass">{menu.items.map(([label, run]) => <button key={label} onClick={() => { close(); run(); }}>{label}</button>)}</div>;
}
