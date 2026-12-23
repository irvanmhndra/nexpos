import type { Permission } from '@/utils/permissions';

interface NavItem {
  label: string;
  icon: string;
  path: string;
  /** Needed for this page and the ones below it. Without it the page is for everyone. */
  permission?: Permission;
}

interface NavGroup {
  title: string;
  items: NavItem[];
}

export const navGroups: NavGroup[] = [
  {
    title: '',
    items: [
      { label: 'Dashboard', icon: 'dashboard', path: '/', permission: 'reports.view' },
      { label: 'Kasir', icon: 'point_of_sale', path: '/pos', permission: 'orders.create' },
      { label: 'Pesanan', icon: 'receipt_long', path: '/orders', permission: 'orders.view' },
    ],
  },
  {
    title: 'Katalog',
    items: [
      { label: 'Produk', icon: 'inventory_2', path: '/products', permission: 'products.update' },
      { label: 'Kategori', icon: 'category', path: '/categories', permission: 'products.update' },
      { label: 'Inventaris', icon: 'warehouse', path: '/inventory', permission: 'inventory.view' },
      { label: 'Stock Opname', icon: 'fact_check', path: '/stock-opnames', permission: 'inventory.adjust' },
    ],
  },
  {
    title: 'Pelanggan',
    items: [
      { label: 'Pelanggan', icon: 'group', path: '/customers', permission: 'customers.manage' },
      { label: 'Promo', icon: 'local_offer', path: '/promotions', permission: 'promotions.manage' },
    ],
  },
  {
    title: 'Pembelian',
    items: [
      { label: 'Supplier', icon: 'local_shipping', path: '/suppliers', permission: 'purchasing.manage' },
      { label: 'Purchase Order', icon: 'shopping_bag', path: '/purchase-orders', permission: 'purchasing.manage' },
    ],
  },
  {
    title: 'Keuangan',
    items: [
      { label: 'Shift', icon: 'schedule', path: '/shifts' },
      { label: 'Rekap Harian', icon: 'account_balance', path: '/daily-settlements', permission: 'settlements.manage' },
      { label: 'Pengeluaran', icon: 'receipt', path: '/expenses', permission: 'expenses.manage' },
      { label: 'Kategori Pengeluaran', icon: 'label', path: '/expense-categories', permission: 'expenses.manage' },
    ],
  },
  {
    title: 'Lainnya',
    items: [
      { label: 'Laporan', icon: 'bar_chart', path: '/reports', permission: 'reports.view' },
      { label: 'Cabang', icon: 'store', path: '/branches', permission: 'branches.manage' },
      { label: 'Pengaturan', icon: 'settings', path: '/settings' },
    ],
  },
];

/** Whether `path` is the page at `pathname` or one of its parents. */
export function isWithin(pathname: string, path: string): boolean {
  return path === '/' ? pathname === '/' : pathname === path || pathname.startsWith(`${path}/`);
}

function navItemAt(pathname: string): NavItem | undefined {
  return navGroups.flatMap(group => group.items).find(item => isWithin(pathname, item.path));
}

/** The menu's name for the page at `pathname`. */
export function pageTitle(pathname: string): string | undefined {
  return navItemAt(pathname)?.label;
}

/** What the page at `pathname` takes, if anything. */
export function pagePermission(pathname: string): Permission | undefined {
  return navItemAt(pathname)?.permission;
}
