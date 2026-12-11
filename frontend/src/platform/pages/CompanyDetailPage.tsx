import { useState } from 'react';
import { Link, useParams } from 'react-router-dom';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import toast from 'react-hot-toast';
import { Badge, Button, Card, Icon } from '@/components/ui';
import { formatCurrency, formatDate, getApiErrorMessage } from '@/utils';
import { getCompany, listAudit, openSupportSession, setCompanyActive } from '../api';
import { AuditTable } from '../AuditTable';
import { ReasonDialog } from '../ReasonDialog';
import { startSupportSession } from '../supportSession';
import { can, usePlatformUser } from '../usePlatformUser';

type Dialog = 'suspend' | 'activate' | 'support' | null;

export function CompanyDetailPage() {
  const id = Number(useParams().id);
  const queryClient = useQueryClient();
  const { data: user } = usePlatformUser();
  const [dialog, setDialog] = useState<Dialog>(null);

  const company = useQuery({ queryKey: ['platform', 'company', id], queryFn: () => getCompany(id) });
  const audit = useQuery({ queryKey: ['platform', 'audit', { company_id: id }], queryFn: () => listAudit({ company_id: id }) });

  const refresh = () => {
    queryClient.invalidateQueries({ queryKey: ['platform'] });
  };

  const toggle = useMutation({
    mutationFn: ({ active, reason }: { active: boolean; reason: string }) => setCompanyActive(id, active, reason),
    onSuccess: (c) => {
      toast.success(c.is_active ? 'Company diaktifkan' : 'Company disuspend');
      setDialog(null);
      refresh();
    },
    onError: err => toast.error(getApiErrorMessage(err)),
  });

  const support = useMutation({
    mutationFn: (reason: string) => openSupportSession(id, reason),
    onSuccess: session => {
      setDialog(null);
      refresh();
      startSupportSession(session);
    },
    onError: err => toast.error(getApiErrorMessage(err)),
  });

  if (company.isError) {
    return (
      <div className="py-16 text-center text-text-sub dark:text-gray-400">
        Company tidak ditemukan, atau di luar cakupan akun kamu. <Link to="/platform" className="text-primary hover:underline">Kembali</Link>
      </div>
    );
  }
  const c = company.data;
  if (!c) return <p className="py-16 text-center text-text-sub">Memuat…</p>;

  const stats = [
    { label: 'User', value: c.users },
    { label: 'Cabang', value: c.branches },
    { label: 'Order 30 hari', value: c.orders_30d },
    { label: 'Omzet 30 hari', value: formatCurrency(c.revenue_30d) },
  ];

  return (
    <div className="space-y-6">
      <Link to="/platform" className="inline-flex items-center gap-1 text-sm text-text-sub hover:text-text-main dark:text-gray-400">
        <Icon name="arrow_back" size={16} /> Semua company
      </Link>

      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <div className="flex items-center gap-3">
            <h1 className="text-2xl font-bold text-text-main dark:text-white">{c.name}</h1>
            <Badge variant={c.is_active ? 'success' : 'danger'}>{c.is_active ? 'Aktif' : 'Disuspend'}</Badge>
          </div>
          <p className="text-sm text-text-sub dark:text-gray-400">
            {c.code} · #{c.id} · daftar {formatDate(c.created_at)} · order terakhir {c.last_order_at ? formatDate(c.last_order_at, 'dd MMM yyyy HH:mm') : 'belum ada'}
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button
            variant="outline"
            leftIcon={<Icon name="support_agent" size={18} />}
            disabled={!c.is_active}
            title={c.is_active ? undefined : 'Aktifkan company dulu'}
            onClick={() => setDialog('support')}
          >
            Buka sesi support
          </Button>
          {can(user, 'suspend') &&
            (c.is_active ? (
              <Button variant="danger" onClick={() => setDialog('suspend')}>Suspend</Button>
            ) : (
              <Button onClick={() => setDialog('activate')}>Aktifkan</Button>
            ))}
        </div>
      </div>

      <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
        {stats.map(s => (
          <Card key={s.label} padding="md">
            <div className="text-xs uppercase text-text-sub dark:text-gray-400">{s.label}</div>
            <div className="mt-1 text-xl font-semibold tabular-nums text-text-main dark:text-white">{s.value}</div>
          </Card>
        ))}
      </div>

      <Card padding="none">
        <div className="border-b border-gray-200 px-4 py-3 font-semibold text-text-main dark:border-gray-800 dark:text-white">Riwayat aksi tim</div>
        <AuditTable logs={audit.data?.data ?? []} showCompany={false} />
      </Card>

      {dialog === 'support' && (
        <ReasonDialog
          title="Buka sesi support"
          description={`Membuka app sebagai owner ${c.name} di tab baru, selama 30 menit, hanya baca.`}
          confirmLabel="Buka"
          isLoading={support.isPending}
          onConfirm={reason => support.mutate(reason)}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === 'suspend' && (
        <ReasonDialog
          title={`Suspend ${c.name}?`}
          description="Semua user company ini langsung tidak bisa masuk atau memakai app, sampai diaktifkan lagi. Data tidak dihapus."
          confirmLabel="Suspend"
          danger
          isLoading={toggle.isPending}
          onConfirm={reason => toggle.mutate({ active: false, reason })}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === 'activate' && (
        <ReasonDialog
          title={`Aktifkan ${c.name}?`}
          description="User company ini bisa masuk dan memakai app lagi."
          confirmLabel="Aktifkan"
          isLoading={toggle.isPending}
          onConfirm={reason => toggle.mutate({ active: true, reason })}
          onClose={() => setDialog(null)}
        />
      )}
    </div>
  );
}
