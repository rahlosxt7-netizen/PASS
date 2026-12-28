import { invoke } from '@tauri-apps/api/core';
import type { Account, Category } from '../data';

export interface VaultStatus {
  initialized: boolean;
  unlocked: boolean;
  auto_lock_minutes: number;
  auto_backup: boolean;
}

interface BackendAccount {
  id: string;
  company_id: string;
  company: string;
  name: string;
  user: string;
  password: string;
  number: string;
  category: string;
  notes: string;
  fav: boolean;
  created_at: string;
  updated_at: string;
}

export interface BackendError {
  code: string;
  message: string;
}

/** Stable numeric IDs for the existing UI; backend uses UUIDs. */
const toUi = new Map<string, number>();
const toBackend = new Map<number, string>();
let nextId = 1;

function idFor(uuid: string): number {
  let n = toUi.get(uuid);
  if (n === undefined) {
    n = nextId++;
    toUi.set(uuid, n);
    toBackend.set(n, uuid);
  }
  return n;
}

function mapAccount(b: BackendAccount): Account {
  const id = idFor(b.id);
  return {
    id,
    company: b.company,
    name: b.name,
    user: b.user,
    password: b.password,
    number: b.number,
    category: b.category as Category,
    notes: b.notes,
    fav: b.fav,
  };
}

function uuidFor(id: number): string {
  const uuid = toBackend.get(id);
  if (!uuid) throw new Error('Unknown account id');
  return uuid;
}

export async function vaultStatus(): Promise<VaultStatus> {
  return invoke<VaultStatus>('vault_status');
}
export async function vaultInitialize(masterPassword: string): Promise<VaultStatus> {
  return invoke<VaultStatus>('vault_initialize', { masterPassword });
}
export async function vaultUnlock(masterPassword: string): Promise<VaultStatus> {
  return invoke<VaultStatus>('vault_unlock', { masterPassword });
}
export async function vaultLock(): Promise<void> {
  await invoke<void>('vault_lock');
}
export async function touchActivity(): Promise<void> {
  await invoke<void>('touch_activity');
}

export async function listAccounts(): Promise<Account[]> {
  const rows = await invoke<BackendAccount[]>('list_accounts');
  return rows.map(mapAccount);
}
export async function createAccount(data: Omit<Account, 'id' | 'fav'>): Promise<Account> {
  const row = await invoke<BackendAccount>('create_account', {
    input: {
      company: data.company,
      name: data.name,
      user: data.user,
      password: data.password,
      number: data.number,
      category: data.category,
      notes: data.notes,
    },
  });
  return mapAccount(row);
}
export async function setFavorite(id: number, fav: boolean): Promise<Account> {
  const row = await invoke<BackendAccount>('set_favorite', { id: uuidFor(id), fav });
  return mapAccount(row);
}
export async function updateAccount(id: number, data: Omit<Account, 'id' | 'fav'>): Promise<Account> {
  const row = await invoke<BackendAccount>('update_account', {
    input: {
      id: uuidFor(id),
      company: data.company,
      name: data.name,
      user: data.user,
      password: data.password,
      number: data.number,
      category: data.category,
      notes: data.notes,
    },
  });
  return mapAccount(row);
}
export async function deleteAccount(id: number): Promise<void> {
  await invoke<void>('delete_account', { id: uuidFor(id) });
}
export async function searchAccounts(query: string): Promise<Account[]> {
  const rows = await invoke<BackendAccount[]>('search_accounts', { query });
  return rows.map(mapAccount);
}

export async function createBackup(): Promise<string> {
  return invoke<string>('create_backup');
}
export async function listBackups(): Promise<string[]> {
  return invoke<string[]>('list_backups');
}
export async function restoreBackup(masterPassword: string, backupPath: string): Promise<void> {
  await invoke<void>('restore_backup', { masterPassword, backupPath });
}
export async function setAutoLockMinutes(minutes: number): Promise<void> {
  await invoke<void>('set_auto_lock_minutes', { minutes });
}
export async function setAutoBackup(enabled: boolean): Promise<void> {
  await invoke<void>('set_auto_backup', { enabled });
}

export function errorMessage(err: unknown): string {
  if (err && typeof err === 'object' && 'message' in err && typeof (err as BackendError).message === 'string') {
    return (err as BackendError).message;
  }
  return String(err);
}
