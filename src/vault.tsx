import { useEffect, useState } from 'react';
import * as backend from './services/backend';
import { PasswordInput, Segmented, type T } from './ui';

/** Auto-lock and encrypted backup controls (desktop app only). */
export function VaultSettings({ t, notify, restored }: { t: T; notify: (s: string) => void; restored: () => Promise<void> }) {
  const [status, setStatus] = useState<backend.VaultStatus>();
  const [files, setFiles] = useState<string[]>([]);
  const [file, setFile] = useState('');
  const [password, setPassword] = useState('');
  const fail = (e: unknown) => notify(backend.errorMessage(e));
  const refresh = () => Promise.all([
    backend.vaultStatus().then(setStatus),
    backend.listBackups().then(list => setFiles([...list].sort().reverse())),
  ]).then(() => {}, fail);
  useEffect(() => { void refresh(); }, []);
  if (!status) return null;
  return <>
    <div><span>{t('autoLock')}</span><Segmented value={String(status.auto_lock_minutes)} options={[['1', '1'], ['5', '5'], ['15', '15'], ['0', t('never')]]}
      onChange={v => void backend.setAutoLockMinutes(Number(v)).then(refresh, fail)} /></div>
    <label><span>{t('autoBackup')}</span><input type="checkbox" role="switch" checked={status.auto_backup} onChange={e => void backend.setAutoBackup(e.target.checked).then(refresh, fail)} /></label>
    <div><span>{t('backups')}</span><button className="primary" onClick={() => void backend.createBackup().then(() => { notify(t('backupDone')); return refresh(); }, fail)}>{t('backupNow')}</button></div>
    {files.length > 0 && <form onSubmit={e => {
      e.preventDefault();
      backend.restoreBackup(password, file || files[0]).then(restored).then(() => { setPassword(''); notify(t('restored')); }, fail);
    }}>
      <select aria-label={t('backups')} value={file || files[0]} onChange={e => setFile(e.target.value)}>{files.map(f => <option key={f} value={f}>{f.split(/[\\/]/).pop()}</option>)}</select>
      <PasswordInput t={t} value={password} onChange={e => setPassword(e.target.value)} placeholder={t('backupPass')} aria-label={t('backupPass')} required />
      <small>{t('restoreWarn')}</small><button className="chip danger">{t('restore')}</button>
    </form>}
  </>;
}
