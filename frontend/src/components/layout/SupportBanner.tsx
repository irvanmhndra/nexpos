import { useEffect, useState } from 'react';
import { Icon } from '@/components/ui';
import { endSupportSession, readSupportFlag } from '@/platform/supportSession';

/** Shown on every tenant screen while a platform support session is in use. */
export function SupportBanner() {
  const [flag] = useState(readSupportFlag);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    if (!flag) return;
    const timer = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(timer);
  }, [flag]);

  if (!flag) return null;
  const minutes = Math.max(0, Math.ceil((flag.expiresAt - now) / 60_000));

  const close = () => {
    endSupportSession();
    window.close();
    window.location.replace('/platform');
  };

  return (
    <div className="flex items-center gap-3 bg-amber-500 px-4 py-2 text-sm font-medium text-white">
      <Icon name="support_agent" size={18} />
      <span className="flex-1">
        Sesi support <b>{flag.company}</b> — hanya baca, semua akses tercatat. Sisa {minutes} menit.
      </span>
      <button type="button" onClick={close} className="rounded bg-white/20 px-3 py-1 hover:bg-white/30">
        Akhiri sesi
      </button>
    </div>
  );
}
