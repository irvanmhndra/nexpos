import { useQuery, useMutation } from '@tanstack/react-query';
import { productsService } from '@/services/productsService';
import type { CreateProductRequest, UpdateProductRequest } from '@/types/product';

interface UseProductsParams {
  page?: number;
  per_page?: number;
  search?: string;
  category_id?: number;
  is_active?: boolean;
}

export function useProducts(params: UseProductsParams = {}) {
  return useQuery({
    queryKey: ['products', params],
    queryFn: () => productsService.getProducts(params),
  });
}

export function useProduct(id: number) {
  return useQuery({
    queryKey: ['products', id],
    queryFn: () => productsService.getProduct(id),
    enabled: !!id,
  });
}

export function useCreateProduct() {
  return useMutation({
    mutationFn: (product: CreateProductRequest) => productsService.createProduct(product),
  });
}

export function useUpdateProduct() {
  return useMutation({
    mutationFn: ({ id, product }: { id: number; product: UpdateProductRequest }) =>
      productsService.updateProduct(id, product),
  });
}

export function useDeleteProduct() {
  return useMutation({
    mutationFn: (id: number) => productsService.deleteProduct(id),
  });
}
