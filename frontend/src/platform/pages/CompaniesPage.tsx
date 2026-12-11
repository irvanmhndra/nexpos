import { useState } from 'react';
import { Link } from 'react-router-dom';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { Badge, Card, Input } from '@/components/ui';
import { formatCurrency, formatDate } from '@/utils';
import { listCompanies } from '../api';

const STATUSES = [
  { value: '', label: 'Semua' },
  { value: 'active', label: 'Aktif' },
  { value: 'suspended', label: 'Disuspend' },
];

export function CompaniesPage() {
  const [search, setSearch] = useState('');
  const [status, setStatus] = useState('');
  const [page, setPage] = useState(1);
  const { data, isLoading, isError } = useQuery({
    queryKey: ['platform', 'companies', search, status, page],
    queryFn: () => listCompanies({ search, status, page }),
    placeholderData: keepPreviousData,
  });
  const companies = data?.data ?? [];

  return (
    <div className="space-y-4">
      <div>
        <h1 className="text-2xl font-bold text-text-main dark:text-white">Company</h1>
        <p className="text-sm text-text-sub dark:text-gray-400">
          {data ? `${data.total} company` : 'Memuat…'} · angka 30 hari terakhir, hanya order selesai
        </p>
      </div>
      <div className="flex flex-wrap gap-3">
        <div className="w-full max-w-xs">
          <Input
            placeholder="Cari nama atau kode"
            value={search}
            onChange={e => { setSearch(e.target.value); setPage(1); }}
          />
        </div>
        <div className="flex gap-1 rounded-lg bg-gray-100 p-1 dark:bg-gray-800">
          {STATUSES.map(s => (
            <button
              key={s.value}
              type="button"
              onClick={() => { setStatus(s.value); setPage(1); }}
              className={`rounded-md px-3 py-1 text-sm ${status === s.value ? 'bg-white shadow dark:bg-gray-700 dark:text-white' : 'text-text-sub dark:text-gray-400'}`}
            >
              {s.label}
            </button>
          ))}
        </div>
      </div>

      <Card padding="none" className="overflow-x-auto">
        <table className="w-full min-w-[760px] text-sm">
          <thead className="border-b border-gray-200 text-left text-xs uppercase text-text-sub dark:border-gray-800 dark:text-gray-400">
            <tr>
              <th className="px-4 py-3">Company</th>
              <th className="px-4 py-3">Status</th>
              <th className="px-4 py-3 text-right">User</th>
              <th className="px-4 py-3 text-right">Cabang</th>
              <th className="px-4 py-3 text-right">Order 30h</th>
              <th className="px-4 py-3 text-right">Omzet 30h</th>
              <th className="px-4 py-3">Order terakhir</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-gray-100 dark:divide-gray-800">
            {companies.map(c => (
              <tr key={c.id} className="hover:bg-gray-50 dark:hover:bg-gray-800/50">
                <td className="px-4 py-3">
                  <Link to={`/platform/companies/${c.id}`} className="font-medium text-primary hover:underline">{c.name}</Link>
                  <div className="text-xs text-text-sub dark:text-gray-400">{c.code} · daftar {formatDate(c.created_at)}</div>
                </td>
                <td className="px-4 py-3">
                  <Badge variant={c.is_active ? 'success' : 'danger'} size="sm">{c.is_active ? 'Aktif' : 'Disuspend'}</Badge>
                </td>
                <td className="px-4 py-3 text-right tabular-nums">{c.users}</td>
                <td className="px-4 py-3 text-right tabular-nums">{c.branches}</td>
                <td className="px-4 py-3 text-right tabular-nums">{c.orders_30d}</td>
                <td className="px-4 py-3 text-right tabular-nums">{formatCurrency(c.revenue_30d)}</td>
                <td className="px-4 py-3 text-text-sub dark:text-gray-400">{c.last_order_at ? formatDate(c.last_order_at) : 'Belum ada'}</td>
              </tr>
            ))}
            {!isLoading && companies.length === 0 && (
              <tr>
                <td colSpan={7} className="px-4 py-10 text-center text-text-sub dark:text-gray-400">
                  {isError ? 'Gagal memuat data.' : 'Tidak ada company yang cocok.'}
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </Card>

      {data && data.totalPages > 1 && (
        <div className="flex items-center justify-end gap-2 text-sm">
          <button type="button" disabled={page <= 1} onClick={() => setPage(p => p - 1)} className="rounded px-3 py-1 disabled:opacity-40">Sebelumnya</button>
          <span className="text-text-sub dark:text-gray-400">{page} / {data.totalPages}</span>
          <button type="button" disabled={page >= data.totalPages} onClick={() => setPage(p => p + 1)} className="rounded px-3 py-1 disabled:opacity-40">Berikutnya</button>
        </div>
      )}
    </div>
  );
}
