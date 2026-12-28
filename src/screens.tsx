import { useEffect, useState, type FormEvent } from 'react';
import { categories, type Account, type Category } from './data';
import { Menu, PasswordInput, Rows, Segmented, type MenuState, type T } from './ui';

export interface Filter { q: string; category: Category | 'all'; company: string }
const companiesOf = (list: Account[]) => [...new Set(list.map(a => a.company))];

export function Locked({ t, lang, unlock, firstRun }: { t: T; lang: string; firstRun: boolean; unlock: (masterPassword: string) => void }) {
  const [value, setValue] = useState('');
  const [again, setAgain] = useState('');
  const ready = firstRun ? value.length >= 8 && value === again : !!value;
  return <div className="lockscreen"><Clock lang={lang} /><form className="locked glass" onSubmit={e => { e.preventDefault(); if (ready) unlock(value); }}>
    <i className="mark logo" /><h1>PASS</h1>
    <PasswordInput t={t} value={value} onChange={e => setValue(e.target.value)} placeholder={t(firstRun ? 'newMaster' : 'master')} aria-label={t(firstRun ? 'newMaster' : 'master')} autoFocus />
    {firstRun && <PasswordInput t={t} value={again} onChange={e => setAgain(e.target.value)} placeholder={t('confirmMaster')} aria-label={t('confirmMaster')} />}
    <button className="primary" disabled={!ready}>{t(firstRun ? 'createVault' : 'unlock')}</button>
    <small>{t(firstRun ? 'masterHint' : 'preview')}</small>
  </form></div>;
}

export function Home({ t, accounts, open, browse }: { t: T; accounts: Account[]; open: (a: Account) => void; browse: (f: Partial<Filter>) => void }) {
  return <div className="grid">
    <section className="glass stats wide">{([['accounts', accounts.length], ['favorites', accounts.filter(a => a.fav).length], ['companies', companiesOf(accounts).length]] as const).map(([k, n]) =>
      <div key={k}><b>{n}</b><small>{t(k)}</small></div>)}</section>
    <section className="glass"><h2>{t('favorites')}</h2>{accounts.some(a => a.fav) ? <Rows items={accounts.filter(a => a.fav)} onOpen={open} /> : <small>{t('noFav')}</small>}</section>
    <section className="glass"><h2>{t('recent')}</h2><Rows items={accounts.slice(0, 3)} onOpen={open} /></section>
    <section className="glass"><h2>{t('categories')}</h2><div className="chips">{categories.map(c =>
      <button key={c} className="chip" onClick={() => browse({ category: c })}>{t(c)} {accounts.filter(a => a.category === c).length}</button>)}</div></section>
    <section className="glass"><h2>{t('companies')}</h2><div className="chips">{companiesOf(accounts).map(c =>
      <button key={c} className="chip" onClick={() => browse({ company: c })}><bdi>{c}</bdi></button>)}</div></section>
  </div>;
}

export function Accounts({ t, accounts, filter, setFilter, detail, open, back, toggleFav, copy, edit, remove }: {
  edit: (a: Account) => void; remove: (id: number) => void;
  t: T; accounts: Account[]; filter: Filter; setFilter: (f: Filter) => void; detail?: number;
  open: (a: Account) => void; back: () => void; toggleFav: (id: number) => void; copy: (s: string) => void }) {
  const [menu, setMenu] = useState<MenuState>();
  const current = accounts.find(a => a.id === detail);
  if (current) return <Detail key={current.id} t={t} a={current} back={back} toggleFav={toggleFav} copy={copy} edit={edit} remove={remove} />;
  const q = filter.q.trim().toLowerCase();
  const list = accounts.filter(a => (filter.category === 'all' || a.category === filter.category)
    && (!filter.company || a.company === filter.company) && `${a.company} ${a.name} ${a.user}`.toLowerCase().includes(q));
  const onMenu = (a: Account, x: number, y: number) => setMenu({ x, y, items: [
    [t('open'), () => open(a)], [t('copyUser'), () => copy(a.user)], [t('copyPass'), () => copy(a.password)], [`★ ${t('favorite')}`, () => toggleFav(a.id)]] });
  return <>
    <div className="chips">{(['all', ...categories] as const).map(c =>
      <button key={c} className="chip" aria-pressed={filter.category === c} onClick={() => setFilter({ ...filter, category: c })}>{t(c)}</button>)}
      {filter.company && <button className="chip" aria-pressed onClick={() => setFilter({ ...filter, company: '' })}><bdi>{filter.company}</bdi> ✕</button>}</div>
    {!list.length ? <div className="glass empty"><p>{t('empty')}</p><button className="primary" onClick={() => setFilter({ q: '', category: 'all', company: '' })}>{t('clear')}</button></div>
      : <div className="grid">{companiesOf(list).map(c => <section className="glass" key={c}><h2><bdi>{c}</bdi></h2>
        <Rows items={list.filter(a => a.company === c)} onOpen={open} onMenu={onMenu} /></section>)}</div>}
    {menu && <Menu menu={menu} close={() => setMenu(undefined)} />}
  </>;
}

function Detail({ t, a, back, toggleFav, copy, edit, remove }: { edit: (a: Account) => void; remove: (id: number) => void; t: T; a: Account; back: () => void; toggleFav: (id: number) => void; copy: (s: string) => void }) {
  const [shown, setShown] = useState(false);
  const [armed, setArmed] = useState(false);
  return <article className="detail-view">
    <button className="chip back" onClick={back}>‹ {t('accounts')}</button>
    <header><span className={`avatar big hero ${a.category}`}>{a.company[0]}</span><h2><bdi>{a.name}</bdi></h2>
      <small><bdi>{a.company}</bdi> ({t(a.category)})</small>
      <button className="chip" aria-pressed={a.fav} onClick={() => toggleFav(a.id)}>★ {t('favorite')}</button></header>
    <div className="glass">{(['user', 'password', 'number'] as const).map(k => <div className="field" key={k}><small>{t(k)}</small>
      <bdi dir="ltr">{k === 'password' && !shown ? '••••••••••' : a[k] || '-'}</bdi>
      {k === 'password' && <button className="text" onClick={() => setShown(!shown)}>{t(shown ? 'hide' : 'show')}</button>}
      <button className="chip" disabled={!a[k]} onClick={() => copy(a[k])}>{t('copy')}</button></div>)}</div>
    {a.notes && <div className="glass"><small>{t('notes')}</small><p><bdi>{a.notes}</bdi></p></div>}
    <div className="actions"><button className="primary" onClick={() => edit(a)}>{t('edit')}</button>
      <button className="chip danger" onClick={() => armed ? remove(a.id) : setArmed(true)}>{t(armed ? 'confirmDelete' : 'delete')}</button>
      {armed && <button className="chip" onClick={() => setArmed(false)}>{t('cancel')}</button>}</div>
  </article>;
}

export function AddAccount({ t, add, initial }: { t: T; initial?: Account; add: (a: Omit<Account, 'id' | 'fav'>) => void }) {
  const [draft, setDraft] = useState({ company: initial?.company ?? '', name: initial?.name ?? '', category: initial?.category ?? ('work' as Category) });
  const submit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const d = new FormData(e.currentTarget);
    const get = (k: string) => String(d.get(k) ?? '').trim();
    add({ company: get('company'), name: get('name'), user: get('user'), password: get('password'), number: get('number'), category: draft.category, notes: get('notes') });
  };
  const field = (k: 'company' | 'name' | 'user') => <label key={k}>{t(k)}<input name={k} defaultValue={initial?.[k]} required pattern=".*\S.*" autoComplete="off" /><em>{t('required')}</em></label>;
  return <form className="add" onSubmit={submit} onChange={e => {
    const el = e.target as HTMLInputElement;
    if (el.name === 'company' || el.name === 'name') setDraft({ ...draft, [el.name]: el.value });
  }}>
    <div className="glass preview"><span className={`avatar big ${draft.category}`}>{draft.company.trim()[0] ?? '+'}</span>
      <div><h2><bdi>{draft.name || t('name')}</bdi></h2><small><bdi>{draft.company || t('company')}</bdi></small></div></div>
    <fieldset className="glass">{field('company')}{field('name')}</fieldset>
    <fieldset className="glass">{field('user')}
      <label>{t('password')}<PasswordInput t={t} name="password" defaultValue={initial?.password} required /><em>{t('required')}</em></label>
      <label>{t('number')}<input name="number" dir="ltr" defaultValue={initial?.number} /></label></fieldset>
    <fieldset className="glass"><div className="wide"><Segmented value={draft.category} options={categories.map(c => [c, t(c)])} onChange={category => setDraft({ ...draft, category })} /></div>
      <label className="wide">{t('notes')}<textarea name="notes" rows={3} defaultValue={initial?.notes} /></label></fieldset>
    <small>{t('session')}</small>
    <button className="primary">{t('save')}</button>
  </form>;
}

function Clock({ lang }: { lang: string }) {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => { const id = setTimeout(() => setNow(new Date()), 60000 - Date.now() % 60000); return () => clearTimeout(id); }, [now]);
  const f = (o: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(lang, o).format(now);
  return <div className="clock"><div>{f({ weekday: 'long', day: 'numeric', month: 'long' })}</div><time>{f({ hour: 'numeric', minute: '2-digit' })}</time></div>;
}
