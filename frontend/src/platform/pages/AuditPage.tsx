import { useState } from 'react';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { Card } from '@/components/ui';
import { listAudit } from '../api';
import { AuditTable } from '../AuditTable';

const ACTIONS = [
  { value: '', label: 'Semua aksi' },
  { value: 'company.suspend', label: 'Suspend' },
  { value: 'company.activate', label: 'Aktifkan' },
  { value: 'company.support_session', label: 'Sesi support' },
  { value: 'staff.create', label: 'Tambah staf' },
  { value: 'staff.update', label: 'Ubah staf' },
];

export function AuditPage() {
  const [action, setAction] = useState('');
  const [page, setPage] = useState(1);
  const { data } = useQuery({
    queryKey: ['platform', 'audit', { action, page }],
    queryFn: () => listAudit({ action, page }),
    placeholderData: keepPreviousData,
  });

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold text-text-main dark:text-white">Audit log</h1>
          <p className="text-sm text-text-sub dark:text-gray-400">Setiap aksi tim, siapa, kenapa, dan apa yang berubah. Tidak bisa diubah atau dihapus.</p>
        </div>
        <select
          aria-label="Filter aksi"
          value={action}
          onChange={e => { setAction(e.target.value); setPage(1); }}
          className="rounded-lg border border-gray-300 bg-white px-3 py-2 text-sm dark:border-gray-700 dark:bg-gray-900 dark:text-white"
        >
          {ACTIONS.map(a => <option key={a.value} value={a.value}>{a.label}</option>)}
        </select>
      </div>
      <Card padding="none"><AuditTable logs={data?.data ?? []} /></Card>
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
