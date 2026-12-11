import { Link } from 'react-router-dom';
import { formatDate } from '@/utils';
import type { AuditLog } from './api';

const ACTION_LABEL: Record<string, string> = {
  'company.suspend': 'Suspend company',
  'company.activate': 'Aktifkan company',
  'company.support_session': 'Buka sesi support',
  'staff.create': 'Tambah staf',
  'staff.update': 'Ubah staf',
};

function changes(before: unknown, after: unknown): string {
  if (!after || typeof after !== 'object') return '';
  const old = (before && typeof before === 'object' ? before : {}) as Record<string, unknown>;
  return Object.entries(after as Record<string, unknown>)
    .filter(([key, value]) => JSON.stringify(old[key]) !== JSON.stringify(value))
    .map(([key, value]) => (key in old ? `${key}: ${JSON.stringify(old[key])} → ${JSON.stringify(value)}` : `${key}: ${JSON.stringify(value)}`))
    .join(', ');
}

export function AuditTable({ logs, showCompany = true }: { logs: AuditLog[]; showCompany?: boolean }) {
  if (logs.length === 0) {
    return <p className="px-4 py-10 text-center text-sm text-text-sub dark:text-gray-400">Belum ada aktivitas.</p>;
  }
  return (
    <div className="overflow-x-auto">
      <table className="w-full min-w-[720px] text-sm">
        <thead className="border-b border-gray-200 text-left text-xs uppercase text-text-sub dark:border-gray-800 dark:text-gray-400">
          <tr>
            <th className="px-4 py-3">Waktu</th>
            <th className="px-4 py-3">Staf</th>
            <th className="px-4 py-3">Aksi</th>
            {showCompany && <th className="px-4 py-3">Company</th>}
            <th className="px-4 py-3">Alasan</th>
            <th className="px-4 py-3">Perubahan</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-gray-100 align-top dark:divide-gray-800">
          {logs.map(log => (
            <tr key={log.id}>
              <td className="whitespace-nowrap px-4 py-3 text-text-sub dark:text-gray-400">{formatDate(log.created_at, 'dd MMM yyyy HH:mm')}</td>
              <td className="px-4 py-3">{log.actor_email}</td>
              <td className="px-4 py-3 font-medium">{ACTION_LABEL[log.action] ?? log.action}</td>
              {showCompany && (
                <td className="px-4 py-3">
                  {log.company_id ? <Link className="text-primary hover:underline" to={`/platform/companies/${log.company_id}`}>#{log.company_id}</Link> : '—'}
                </td>
              )}
              <td className="max-w-xs px-4 py-3">{log.reason}</td>
              <td className="max-w-sm break-words px-4 py-3 font-mono text-xs text-text-sub dark:text-gray-400">{changes(log.before, log.after)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
