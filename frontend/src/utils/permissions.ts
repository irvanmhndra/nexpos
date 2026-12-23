/** What a role may do, as the API names it. The API enforces it; the app only hides the rest. */
export type Permission =
  | 'branches.manage'
  | 'customers.delete'
  | 'customers.manage'
  | 'expenses.manage'
  | 'inventory.adjust'
  | 'inventory.view'
  | 'orders.create'
  | 'orders.discount'
  | 'orders.refund'
  | 'orders.view'
  | 'orders.void'
  | 'products.create'
  | 'products.delete'
  | 'products.update'
  | 'products.view'
  | 'promotions.manage'
  | 'purchasing.manage'
  | 'reports.view'
  | 'settings.update'
  | 'settlements.manage'
  | 'shifts.manage'
  | 'users.create'
  | 'users.delete'
  | 'users.update'
  | 'users.view';

/** The built-in roles, in the app's language. A company's own role shows its own name. */
const ROLES: Record<string, { label: string; description: string }> = {
  owner: { label: 'Pemilik', description: 'Semua akses, termasuk pengaturan bisnis dan menghapus pengguna.' },
  admin: { label: 'Admin', description: 'Semua akses, kecuali pengaturan bisnis dan menghapus pengguna.' },
  staff: {
    label: 'Staf',
    description: 'Berjualan, mengelola shift sendiri, mendaftarkan pelanggan, dan melihat stok.',
  },
};

export function roleLabel(code: string, name?: string): string {
  return ROLES[code]?.label ?? name ?? code;
}

export function roleDescription(code: string): string | undefined {
  return ROLES[code]?.description;
}
