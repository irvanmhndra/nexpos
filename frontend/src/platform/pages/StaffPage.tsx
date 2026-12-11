import { useState } from 'react';
import { Navigate } from 'react-router-dom';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import toast from 'react-hot-toast';
import { Badge, Button, Card, Input } from '@/components/ui';
import { getApiErrorMessage } from '@/utils';
import { createStaff, listCompanies, listStaff, updateStaff, type Staff, type StaffInput, type StaffRole } from '../api';
import { can, usePlatformUser } from '../usePlatformUser';

const ROLES: { value: StaffRole; label: string; help: string }[] = [
  { value: 'support', label: 'Support', help: 'Lihat company dan buka sesi support (hanya baca).' },
  { value: 'ops', label: 'Ops', help: 'Seperti support, plus suspend dan aktifkan company.' },
  { value: 'admin', label: 'Admin', help: 'Semua, termasuk kelola staf. Selalu melihat semua company.' },
];

interface FormState {
  email: string;
  name: string;
  password: string;
  role: StaffRole;
  allCompanies: boolean;
  companyIds: number[];
  isActive: boolean;
  reason: string;
}

function StaffForm({ staff, onClose }: { staff?: Staff; onClose: () => void }) {
  const queryClient = useQueryClient();
  const [form, setForm] = useState<FormState>({
    email: staff?.email ?? '',
    name: staff?.name ?? '',
    password: '',
    role: staff?.role ?? 'support',
    allCompanies: staff?.all_companies ?? false,
    companyIds: staff?.company_ids ?? [],
    isActive: staff?.is_active ?? true,
    reason: '',
  });
  const companies = useQuery({ queryKey: ['platform', 'companies', 'all'], queryFn: () => listCompanies({ page: 1 }) });

  const save = useMutation({
    mutationFn: () => {
      const input: StaffInput = {
        name: form.name,
        role: form.role,
        all_companies: form.allCompanies,
        company_ids: form.companyIds,
        reason: form.reason,
        ...(form.password ? { password: form.password } : {}),
      };
      return staff
        ? updateStaff(staff.id, { ...input, is_active: form.isActive })
        : createStaff({ ...input, email: form.email });
    },
    onSuccess: () => {
      toast.success(staff ? 'Staf diperbarui' : 'Staf ditambahkan');
      queryClient.invalidateQueries({ queryKey: ['platform'] });
      onClose();
    },
    onError: err => toast.error(getApiErrorMessage(err)),
  });

  const toggleCompany = (id: number) =>
    setForm(f => ({ ...f, companyIds: f.companyIds.includes(id) ? f.companyIds.filter(c => c !== id) : [...f.companyIds, id] }));
  const scoped = form.role !== 'admin' && !form.allCompanies;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4" onClick={onClose}>
      <form
        role="dialog"
        aria-modal="true"
        className="max-h-[90vh] w-full max-w-lg space-y-4 overflow-y-auto rounded-xl bg-white p-6 shadow-xl dark:bg-card-dark"
        onClick={e => e.stopPropagation()}
        onSubmit={e => { e.preventDefault(); save.mutate(); }}
      >
        <h2 className="text-lg font-semibold text-text-main dark:text-white">{staff ? `Ubah ${staff.name}` : 'Tambah staf'}</h2>
        {!staff && <Input label="Email" type="email" value={form.email} onChange={e => setForm({ ...form, email: e.target.value })} required />}
        <Input label="Nama" value={form.name} onChange={e => setForm({ ...form, name: e.target.value })} required minLength={3} />
        <Input
          label={staff ? 'Kata sandi baru (kosongkan jika tidak diganti)' : 'Kata sandi'}
          type="password"
          autoComplete="new-password"
          value={form.password}
          onChange={e => setForm({ ...form, password: e.target.value })}
          required={!staff}
          minLength={12}
          helperText="Minimal 12 karakter. Mengganti kata sandi mengeluarkan semua sesi staf ini."
        />
        <fieldset>
          <legend className="mb-1 text-sm font-medium text-text-main dark:text-white">Peran</legend>
          <div className="space-y-2">
            {ROLES.map(r => (
              <label key={r.value} className="flex cursor-pointer gap-2 text-sm">
                <input type="radio" name="role" checked={form.role === r.value} onChange={() => setForm({ ...form, role: r.value })} />
                <span><b>{r.label}</b> — <span className="text-text-sub dark:text-gray-400">{r.help}</span></span>
              </label>
            ))}
          </div>
        </fieldset>
        {form.role !== 'admin' && (
          <fieldset>
            <legend className="mb-1 text-sm font-medium text-text-main dark:text-white">Cakupan company</legend>
            <label className="flex gap-2 text-sm">
              <input type="checkbox" checked={form.allCompanies} onChange={e => setForm({ ...form, allCompanies: e.target.checked })} />
              Semua company
            </label>
            {scoped && (
              <div className="mt-2 max-h-48 space-y-1 overflow-y-auto rounded-lg border border-gray-200 p-2 dark:border-gray-700">
                {(companies.data?.data ?? []).map(c => (
                  <label key={c.id} className="flex gap-2 text-sm">
                    <input type="checkbox" checked={form.companyIds.includes(c.id)} onChange={() => toggleCompany(c.id)} />
                    {c.name} <span className="text-text-sub">({c.code})</span>
                  </label>
                ))}
                {companies.data && companies.data.total > companies.data.data.length && (
                  <p className="text-xs text-text-sub">Menampilkan {companies.data.data.length} company terbaru.</p>
                )}
              </div>
            )}
          </fieldset>
        )}
        {staff && (
          <label className="flex gap-2 text-sm">
            <input type="checkbox" checked={form.isActive} onChange={e => setForm({ ...form, isActive: e.target.checked })} />
            Akun aktif (menonaktifkan langsung mengeluarkan semua sesinya)
          </label>
        )}
        <Input label="Alasan" value={form.reason} onChange={e => setForm({ ...form, reason: e.target.value })} required minLength={5} helperText="Tercatat di audit log." />
        <div className="flex justify-end gap-2">
          <Button type="button" variant="ghost" onClick={onClose}>Batal</Button>
          <Button type="submit" isLoading={save.isPending}>Simpan</Button>
        </div>
      </form>
    </div>
  );
}

export function StaffPage() {
  const { data: user } = usePlatformUser();
  const [editing, setEditing] = useState<Staff | 'new' | null>(null);
  const staff = useQuery({ queryKey: ['platform', 'staff'], queryFn: listStaff, enabled: can(user, 'manageStaff') });

  if (user && !can(user, 'manageStaff')) return <Navigate to="/platform" replace />;

  return (
    <div className="space-y-4">
      <div className="flex items-end justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold text-text-main dark:text-white">Staf</h1>
          <p className="text-sm text-text-sub dark:text-gray-400">Akun tim internal, terpisah dari akun pelanggan.</p>
        </div>
        <Button onClick={() => setEditing('new')}>Tambah staf</Button>
      </div>
      <Card padding="none" className="overflow-x-auto">
        <table className="w-full min-w-[640px] text-sm">
          <thead className="border-b border-gray-200 text-left text-xs uppercase text-text-sub dark:border-gray-800 dark:text-gray-400">
            <tr>
              <th className="px-4 py-3">Nama</th>
              <th className="px-4 py-3">Peran</th>
              <th className="px-4 py-3">Cakupan</th>
              <th className="px-4 py-3">Status</th>
              <th className="px-4 py-3" />
            </tr>
          </thead>
          <tbody className="divide-y divide-gray-100 dark:divide-gray-800">
            {(staff.data ?? []).map(s => (
              <tr key={s.id}>
                <td className="px-4 py-3">
                  <div className="font-medium">{s.name}</div>
                  <div className="text-xs text-text-sub dark:text-gray-400">{s.email}</div>
                </td>
                <td className="px-4 py-3 capitalize">{s.role}</td>
                <td className="px-4 py-3">{s.role === 'admin' || s.all_companies ? 'Semua company' : `${s.company_ids.length} company`}</td>
                <td className="px-4 py-3"><Badge size="sm" variant={s.is_active ? 'success' : 'gray'}>{s.is_active ? 'Aktif' : 'Nonaktif'}</Badge></td>
                <td className="px-4 py-3 text-right"><Button size="sm" variant="ghost" onClick={() => setEditing(s)}>Ubah</Button></td>
              </tr>
            ))}
          </tbody>
        </table>
      </Card>
      {editing && <StaffForm staff={editing === 'new' ? undefined : editing} onClose={() => setEditing(null)} />}
    </div>
  );
}
