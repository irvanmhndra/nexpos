import { useState } from 'react';
import { Button } from '@/components/ui';

interface ReasonDialogProps {
  title: string;
  description: string;
  confirmLabel: string;
  danger?: boolean;
  isLoading?: boolean;
  onConfirm: (reason: string) => void;
  onClose: () => void;
}

/** Every platform write needs a reason; it goes into the audit log. */
export function ReasonDialog({ title, description, confirmLabel, danger, isLoading, onConfirm, onClose }: ReasonDialogProps) {
  const [reason, setReason] = useState('');
  const tooShort = reason.trim().length < 5;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4" onClick={onClose}>
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="reason-title"
        className="w-full max-w-md rounded-xl bg-white p-6 shadow-xl dark:bg-card-dark"
        onClick={e => e.stopPropagation()}
      >
        <h2 id="reason-title" className="text-lg font-semibold text-text-main dark:text-white">{title}</h2>
        <p className="mt-1 text-sm text-text-sub dark:text-gray-400">{description}</p>
        <label className="mt-4 block text-sm font-medium text-text-main dark:text-white" htmlFor="reason">
          Alasan (nomor tiket atau keterangan)
        </label>
        <textarea
          id="reason"
          autoFocus
          rows={3}
          maxLength={500}
          value={reason}
          onChange={e => setReason(e.target.value)}
          className="mt-1 w-full rounded-lg border border-gray-300 bg-white p-2 text-sm dark:border-gray-700 dark:bg-gray-900 dark:text-white"
          placeholder="Contoh: Tiket #123, pelanggan minta dicek laporan penjualan"
        />
        <p className="mt-1 text-xs text-text-sub dark:text-gray-400">Minimal 5 karakter. Tercatat di audit log.</p>
        <div className="mt-5 flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>Batal</Button>
          <Button
            variant={danger ? 'danger' : 'primary'}
            disabled={tooShort}
            isLoading={isLoading}
            onClick={() => onConfirm(reason.trim())}
          >
            {confirmLabel}
          </Button>
        </div>
      </div>
    </div>
  );
}
