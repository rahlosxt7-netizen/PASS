import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { transition } from './motion';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { mockAccounts, type Account } from './data';
import * as backend from './services/backend';
import { translate, type Lang } from './i18n';
import { AddAccount, Accounts, Home, Locked, type Filter } from './screens';
import { Icon, Segmented } from './ui';
import { VaultSettings } from './vault';

type Theme = 'glass' | 'dark' | 'light';
type Screen = 'home' | 'accounts' | 'add' | 'settings';
interface Prefs { theme: Theme; lang: Lang; reduce: boolean; compact: boolean; collapsed: boolean }
const defaults: Prefs = { theme: 'glass', lang: 'en', reduce: false, compact: false, collapsed: false };
const screens: Screen[] = ['home', 'accounts', 'add', 'settings'];
const noFilter: Filter = { q: '', category: 'all', company: '' };
const inTauri = '__TAURI_INTERNALS__' in window;
const load = (): Prefs => { try { return { ...defaults, ...JSON.parse(localStorage.getItem('pass.prefs') ?? '{}') }; } catch { return defaults; } };

export default function App() {
  const [prefs, setPrefs] = useState(load);
  const [locked, setLocked] = useState(true);
  const [initialized, setInitialized] = useState<boolean>();
  const [editing, setEditing] = useState<number>();
  const [screen, setScreen] = useState<Screen>('home');
  const [accounts, setAccounts] = useState<Account[]>(inTauri ? [] : mockAccounts);
  const [filter, setFilter] = useState(noFilter);
  const [detail, setDetail] = useState<number>();
  const [toast, setToast] = useState('');
  const [version, setVersion] = useState('');
  const t = translate(prefs.lang);

  const dialog = useRef<HTMLDialogElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const go = (apply: () => void) => transition('page', apply, prefs.reduce);
  useEffect(() => {
    const key = (e: KeyboardEvent) => { if ((e.ctrlKey || e.metaKey) && e.code === 'KeyK') { e.preventDefault(); search.current?.focus(); } };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, []);
  useEffect(() => {
    const root = document.documentElement;
    root.lang = prefs.lang; root.dir = prefs.lang === 'ar' ? 'rtl' : 'ltr';
    Object.assign(root.dataset, { theme: prefs.theme, reduce: String(prefs.reduce), compact: String(prefs.compact), collapsed: String(prefs.collapsed) });
    try { localStorage.setItem('pass.prefs', JSON.stringify(prefs)); } catch { /* preferences are optional */ }
  }, [prefs]);
  useEffect(() => {
    if (!inTauri) return;
    invoke<{ version: string }>('app_info').then(i => setVersion(i.version)).catch(console.error);
    backend.vaultStatus().then(async s => {
      setInitialized(s.initialized);
      if (s.unlocked) setAccounts(await backend.listAccounts());
    }).catch(e => setToast(backend.errorMessage(e)));
  }, []);
  useEffect(() => {
    if (!inTauri) return;
    let disposed = false;
    const sync = () => backend.vaultStatus().then(s => {
      if (disposed) return;
      setInitialized(s.initialized);
      if (!s.unlocked) {
        setLocked(true);
        setAccounts([]);
        setDetail(undefined);
        setEditing(undefined);
        setFilter(noFilter);
        setScreen('home');
      }
    }).catch(() => { /* backend unavailable */ });
    const unlistenPromise = listen('vault-locked', () => { void sync(); });
    const onVisible = () => { if (document.visibilityState === 'visible') void sync(); };
    window.addEventListener('focus', onVisible);
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      disposed = true;
      window.removeEventListener('focus', onVisible);
      document.removeEventListener('visibilitychange', onVisible);
      void unlistenPromise.then(u => u());
    };
  }, []);
  useEffect(() => {
    if (!inTauri || locked) return;
    let lastSent = performance.now() - 5000;
    const reportActivity = () => {
      const now = performance.now();
      // Keep IPC quiet while still tracking real interaction across every screen.
      if (now - lastSent < 5000) return;
      lastSent = now;
      void backend.touchActivity().catch(() => {});
    };
    const options: AddEventListenerOptions = { passive: true };
    window.addEventListener('pointerdown', reportActivity, options);
    window.addEventListener('keydown', reportActivity);
    window.addEventListener('wheel', reportActivity, options);
    window.addEventListener('touchstart', reportActivity, options);
    return () => {
      window.removeEventListener('pointerdown', reportActivity);
      window.removeEventListener('keydown', reportActivity);
      window.removeEventListener('wheel', reportActivity);
      window.removeEventListener('touchstart', reportActivity);
    };
  }, [locked]);
  useEffect(() => { if (!toast) return; const id = setTimeout(() => setToast(''), Math.max(1800, toast.length * 80)); return () => clearTimeout(id); }, [toast]);
  useEffect(() => {
    if (prefs.reduce) return;
    // Moves the specular highlight without re-rendering React.
    const move = (e: PointerEvent) => {
      const el = (e.target as Element).closest<HTMLElement>('.glass');
      if (!el) return;
      const r = el.getBoundingClientRect();
      el.style.setProperty('--mx', `${e.clientX - r.left}px`); el.style.setProperty('--my', `${e.clientY - r.top}px`);
    };
    window.addEventListener('pointermove', move, { passive: true });
    return () => window.removeEventListener('pointermove', move);
  }, [prefs.reduce]);

  const update = (p: Partial<Prefs>) => {
    const apply = () => setPrefs(old => ({ ...old, ...p }));
    transition('theme', apply, prefs.reduce);
  };
  const win = (action: 'minimize' | 'toggleMaximize' | 'close') => { if (inTauri) void getCurrentWindow()[action](); };
  const show = (to: Screen, f: Partial<Filter> = {}) => go(() => { setEditing(undefined); setScreen(to); setFilter({ ...noFilter, ...f }); setDetail(undefined); });
  const browse = (f: Partial<Filter>) => show('accounts', f);
  const open = (a: Account) => {
    // Shared-element transition: the clicked avatar morphs into the detail header.
    document.querySelector<HTMLElement>(`[data-id="${a.id}"] .avatar`)?.style.setProperty('view-transition-name', 'hero');
    go(() => { setScreen('accounts'); setFilter(noFilter); setDetail(a.id); });
  };
  const copy = (s: string) => navigator.clipboard.writeText(s).then(() => setToast(t('copied')), () => setToast(t('copyFail')));
  const unlock = (masterPassword: string) => {
    if (!inTauri) { go(() => setLocked(false)); return; }
    const action = initialized === false ? backend.vaultInitialize(masterPassword) : backend.vaultUnlock(masterPassword);
    action.then(async () => {
      const list = await backend.listAccounts();
      go(() => { setInitialized(true); setAccounts(list); setLocked(false); });
    }).catch(e => setToast(backend.errorMessage(e)));
  };

  return <>
    <div className="ambient"><i /><i /><i /></div>
    <header className="titlebar" data-tauri-drag-region>
      <span className="brand" data-tauri-drag-region><i className="mark" data-tauri-drag-region />PASS</span>
      <div><button aria-label={t('minimize')} onClick={() => win('minimize')}>─</button><button aria-label={t('maximize')} onClick={() => win('toggleMaximize')}>□</button><button className="close" aria-label={t('close')} onClick={() => win('close')}>✕</button></div>
    </header>
    {locked ? <Locked t={t} lang={prefs.lang} unlock={unlock} firstRun={inTauri && initialized === false} /> : <div className="shell">
      <nav className="glass" style={{ '--i': screens.indexOf(screen) } as CSSProperties}>
        <div className="brand"><i className="mark" /><b>PASS</b></div>
        <i className="indicator" />
        {screens.map(s => <button key={s} aria-current={s === screen} onClick={() => show(s)}><Icon n={s} /><span>{t(s)}</span>{s === 'accounts' && <em>{accounts.length}</em>}</button>)}
        <button className="collapse" aria-pressed={prefs.collapsed} aria-label={t('collapse')} onClick={() => update({ collapsed: !prefs.collapsed })}><Icon n="side" /><span>{t('collapse')}</span></button>
        <button className="lock" onClick={() => dialog.current?.showModal()}><Icon n="lock" /><span>{t('lock')}</span></button>
      </nav>
      <main>
        <div className="toolbar"><h1>{t(editing !== undefined && screen === 'add' ? 'editAccount' : screen)}</h1>
          <div className="search">
            <input ref={search} type="search" placeholder={t('search')} aria-label={t('search')} aria-keyshortcuts="Control+K" value={filter.q}
              onKeyDown={e => { if (e.key === 'Escape') setFilter({ ...filter, q: '' }); }}
              onChange={e => { const q = e.target.value; setFilter({ ...filter, q }); setDetail(undefined); if (screen !== 'accounts') go(() => setScreen('accounts')); }} />
            <kbd dir="ltr">Ctrl K</kbd>
          </div>
          <button className="primary" onClick={() => show('add')}>{t('add')}</button></div>
        <div className="page" key={screen}>
          {screen === 'home' && <Home t={t} accounts={accounts} open={open} browse={browse} />}
          {screen === 'accounts' && <Accounts t={t} accounts={accounts} filter={filter} setFilter={setFilter} detail={detail} open={open} back={() => go(() => setDetail(undefined))} copy={copy}
            edit={a => go(() => { setEditing(a.id); setScreen('add'); })}
            remove={id => {
              const done = () => go(() => { setAccounts(list => list.filter(a => a.id !== id)); setDetail(undefined); });
              if (!inTauri) done(); else backend.deleteAccount(id).then(done, e => setToast(backend.errorMessage(e)));
            }}
            toggleFav={id => {
              const current = accounts.find(a => a.id === id);
              if (!current) return;
              if (!inTauri) { setAccounts(list => list.map(a => a.id === id ? { ...a, fav: !a.fav } : a)); return; }
              backend.setFavorite(id, !current.fav)
                .then(updated => setAccounts(list => list.map(a => a.id === id ? updated : a)))
                .catch(e => setToast(backend.errorMessage(e)));
            }} />}
          {screen === 'add' && <AddAccount key={editing ?? 'new'} t={t} initial={accounts.find(a => a.id === editing)} add={data => {
            const old = accounts.find(a => a.id === editing);
            if (old) {
              const saved = (a: Account) => { setAccounts(list => list.map(x => x.id === a.id ? a : x)); setEditing(undefined); setToast(t('saved')); open(a); };
              if (!inTauri) saved({ ...old, ...data }); else backend.updateAccount(old.id, data).then(saved, e => setToast(backend.errorMessage(e)));
              return;
            }
            if (!inTauri) {
              const a = { ...data, id: Math.max(0, ...accounts.map(x => x.id)) + 1, fav: false };
              setAccounts([...accounts, a]); setToast(t('added')); open(a);
              return;
            }
            backend.createAccount(data).then(a => {
              setAccounts(list => [a, ...list]); setToast(t('added')); open(a);
            }).catch(e => setToast(backend.errorMessage(e)));
          }} />}
          {screen === 'settings' && <div className="glass settings">
            <div><span>{t('theme')}</span><Segmented value={prefs.theme} onChange={theme => update({ theme })} options={[['glass', t('glass')], ['dark', t('dark')], ['light', t('light')]]} /></div>
            <div><span>{t('language')}</span><Segmented value={prefs.lang} onChange={lang => update({ lang })} options={[['en', 'English'], ['ar', 'العربية']]} /></div>
            {(['reduce', 'compact'] as const).map(k => <label key={k}><span>{t(k)}</span><input type="checkbox" role="switch" checked={prefs[k]} onChange={e => update({ [k]: e.target.checked })} /></label>)}
            {inTauri && <VaultSettings t={t} notify={setToast} restored={async () => { setAccounts(await backend.listAccounts()); }} />}
            <div><span>{t('about')}</span><span className="brand"><i className="mark" /><bdi>PASS {version}</bdi></span></div>
          </div>}
        </div>
      </main>
    </div>}
    <dialog ref={dialog} className="glass" aria-labelledby="lock-title">
      <h2 id="lock-title">{t('lockAsk')}</h2><p>{t('lockBody')}</p>
      <form method="dialog"><button className="chip">{t('cancel')}</button>
        <button className="primary" onClick={() => {
          if (inTauri) void backend.vaultLock().catch(e => setToast(backend.errorMessage(e)));
          go(() => { setLocked(true); setAccounts(inTauri ? [] : mockAccounts); setScreen('home'); setFilter(noFilter); setDetail(undefined); });
        }}>{t('lock')}</button></form>
    </dialog>
    {toast && <div className="toast glass" role="status">{toast}</div>}
  </>;
}
