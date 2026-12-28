export const categories = ['work', 'personal', 'finance', 'social'] as const;
export type Category = (typeof categories)[number];
export interface Account { id: number; company: string; name: string; user: string; password: string; number: string; category: Category; notes: string; fav: boolean }
const a = (id: number, company: string, name: string, user: string, category: Category, fav = false): Account =>
  ({ id, company, name, user, category, fav, password: `Demo-${id}x!Qm7`, number: `00${id}-4821`, notes: '' });
export const mockAccounts: Account[] = [
  a(1, 'Northwind Bank', 'Savings', 'lina.k@example.com', 'finance', true),
  a(2, 'Northwind Bank', 'Business card', 'accounts@example.com', 'finance'),
  a(3, 'Contoso', 'Work email', 'lina@contoso.example', 'work', true),
  a(4, 'Contoso', 'VPN', 'lkarim', 'work'),
  a(5, 'Aurora Mail', 'Personal mail', 'lina.k@aurora.example', 'personal'),
  a(6, 'Orbit', 'Social profile', '@linak', 'social'),
];
