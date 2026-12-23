import { MutationCache, QueryClient, QueryClientProvider } from '@tanstack/react-query';
import toast from 'react-hot-toast';
import type { ReactNode } from 'react';
import { getApiErrorMessage } from '@/utils';

const queryClient = new QueryClient({
  // One write touches many screens: a sale changes stock, the dashboard, the
  // shift and the reports. Everything is marked stale and what is on screen is
  // fetched again, instead of each hook listing (and forgetting) what it affects.
  mutationCache: new MutationCache({
    onSuccess: () => {
      void queryClient.invalidateQueries();
    },
  }),
  defaultOptions: {
    queries: {
      staleTime: 5 * 60 * 1000, // 5 minutes
      gcTime: 10 * 60 * 1000, // 10 minutes (previously cacheTime)
      retry: 1,
      refetchOnWindowFocus: false,
    },
    mutations: {
      onError: (error, _variables, _context, mutation) => {
        if (mutation.meta?.suppressToast) return;
        toast.error(getApiErrorMessage(error));
      },
    },
  },
});

interface QueryProviderProps {
  children: ReactNode;
}

export function QueryProvider({ children }: QueryProviderProps) {
  return <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>;
}
