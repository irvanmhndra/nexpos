interface NavItem {
  label: string;
  icon: string;
  path: string;
}

interface NavGroup {
  title: string;
  items: NavItem[];
}

export const navGroups: NavGroup[] = [
  {
    title: '',
    items: [
      { label: 'Dashboard', icon: 'dashboard', path: '/' },
      { label: 'Kasir', icon: 'point_of_sale', path: '/pos' },
      { label: 'Pesanan', icon: 'receipt_long', path: '/orders' },
    ],
  },
  {
    title: 'Katalog',
    items: [
      { label: 'Produk', icon: 'inventory_2', path: '/products' },
      { label: 'Kategori', icon: 'category', path: '/categories' },
      { label: 'Inventaris', icon: 'warehouse', path: '/inventory' },
      { label: 'Stock Opname', icon: 'fact_check', path: '/stock-opnames' },
    ],
  },
  {
    title: 'Pelanggan',
    items: [
      { label: 'Pelanggan', icon: 'group', path: '/customers' },
      { label: 'Promo', icon: 'local_offer', path: '/promotions' },
    ],
  },
  {
    title: 'Pembelian',
    items: [
      { label: 'Supplier', icon: 'local_shipping', path: '/suppliers' },
      { label: 'Purchase Order', icon: 'shopping_bag', path: '/purchase-orders' },
    ],
  },
  {
    title: 'Keuangan',
    items: [
      { label: 'Shift', icon: 'schedule', path: '/shifts' },
      { label: 'Rekap Harian', icon: 'account_balance', path: '/daily-settlements' },
      { label: 'Pengeluaran', icon: 'receipt', path: '/expenses' },
      { label: 'Kategori Pengeluaran', icon: 'label', path: '/expense-categories' },
    ],
  },
  {
    title: 'Lainnya',
    items: [
      { label: 'Laporan', icon: 'bar_chart', path: '/reports' },
      { label: 'Cabang', icon: 'store', path: '/branches' },
      { label: 'Pengaturan', icon: 'settings', path: '/settings' },
    ],
  },
];

/** Whether `path` is the page at `pathname` or one of its parents. */
export function isWithin(pathname: string, path: string): boolean {
  return path === '/' ? pathname === '/' : pathname === path || pathname.startsWith(`${path}/`);
}

/** The menu's name for the page at `pathname`. */
export function pageTitle(pathname: string): string | undefined {
  return navGroups.flatMap(group => group.items).find(item => isWithin(pathname, item.path))?.label;
}
