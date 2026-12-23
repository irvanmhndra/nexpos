import { useQuery, useMutation } from '@tanstack/react-query';
import { customersService } from '@/services/customersService';
import type { CreateCustomerRequest, UpdateCustomerRequest } from '@/types/customer';

interface UseCustomersParams {
  page?: number;
  per_page?: number;
  search?: string;
  is_member?: boolean;
}

export function useCustomers(params: UseCustomersParams = {}) {
  return useQuery({
    queryKey: ['customers', params],
    queryFn: () => customersService.getCustomers(params),
  });
}

export function useCustomer(id: number) {
  return useQuery({
    queryKey: ['customers', id],
    queryFn: () => customersService.getCustomer(id),
    enabled: !!id,
  });
}

export function useCreateCustomer() {
  return useMutation({
    mutationFn: (customer: CreateCustomerRequest) => customersService.createCustomer(customer),
  });
}

export function useUpdateCustomer() {
  return useMutation({
    mutationFn: ({ id, customer }: { id: number; customer: UpdateCustomerRequest }) =>
      customersService.updateCustomer(id, customer),
  });
}

export function useDeleteCustomer() {
  return useMutation({
    mutationFn: (id: number) => customersService.deleteCustomer(id),
  });
}
