import { createContext, useContext, useLayoutEffect, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import type { ReactNode } from 'react';
import type { Branch } from '@/types/branch';
import { workInBranch } from '@/services/api';
import { branchesService } from '@/services/branchesService';
import { useAuth } from '@/contexts/AuthContext';

const STORAGE_KEY = 'nexpos_active_branch_id';

interface BranchContextType {
  activeBranch: Branch | null;
  setActiveBranch: (branch: Branch) => void;
  branches: Branch[];
  isLoading: boolean;
}

const BranchContext = createContext<BranchContextType | undefined>(undefined);

export function BranchProvider({ children }: { children: ReactNode }) {
  const [pickedId, setPickedId] = useState(() => localStorage.getItem(STORAGE_KEY));
  const { user } = useAuth();

  const { data, isLoading } = useQuery({
    queryKey: ['branches', 'all'],
    queryFn: () => branchesService.getBranches({ per_page: 100, is_active: true }),
    staleTime: 5 * 60 * 1000, // 5 minutes
    enabled: !!user, // Don't fetch when unauthenticated (prevents 401 loop on /login page)
  });

  const branches = data?.data || [];

  // The branch picked on this device, else the user's own, else the first. Another
  // company's leftover pick is not in the list, so it never counts.
  const activeBranch =
    branches.find(b => String(b.id) === pickedId) ??
    branches.find(b => b.id === user?.default_branch?.id) ??
    branches[0] ??
    null;
  const activeId = activeBranch?.id ?? null;

  // Before the pages' own effects, which fetch with it.
  useLayoutEffect(() => workInBranch(activeId), [activeId]);

  const setActiveBranch = (branch: Branch) => {
    localStorage.setItem(STORAGE_KEY, String(branch.id));
    setPickedId(String(branch.id));
  };

  return (
    <BranchContext.Provider value={{ activeBranch, setActiveBranch, branches, isLoading }}>
      {children}
    </BranchContext.Provider>
  );
}

// eslint-disable-next-line react-refresh/only-export-components
export function useBranch() {
  const context = useContext(BranchContext);
  if (!context) throw new Error('useBranch must be used within BranchProvider');
  return context;
}
