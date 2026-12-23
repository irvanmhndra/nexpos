import { useQuery, useMutation } from '@tanstack/react-query';
import { productCategoriesService } from '@/services/productCategoriesService';
import type { CreateProductCategoryRequest, UpdateProductCategoryRequest } from '@/types/product';

interface UseProductCategoriesParams {
  page?: number;
  per_page?: number;
  search?: string;
  is_active?: boolean;
}

export function useProductCategories(params: UseProductCategoriesParams = {}) {
  return useQuery({
    queryKey: ['product-categories', params],
    queryFn: () => productCategoriesService.getCategories(params),
  });
}

export function useAllProductCategories() {
  return useQuery({
    queryKey: ['product-categories', 'all'],
    queryFn: () => productCategoriesService.getAllCategories(),
  });
}

export function useProductCategory(id: number) {
  return useQuery({
    queryKey: ['product-categories', id],
    queryFn: () => productCategoriesService.getCategory(id),
    enabled: !!id,
  });
}

export function useCreateProductCategory() {
  return useMutation({
    mutationFn: (category: CreateProductCategoryRequest) => productCategoriesService.createCategory(category),
  });
}

export function useUpdateProductCategory() {
  return useMutation({
    mutationFn: ({ id, category }: { id: number; category: UpdateProductCategoryRequest }) =>
      productCategoriesService.updateCategory(id, category),
  });
}

export function useDeleteProductCategory() {
  return useMutation({
    mutationFn: (id: number) => productCategoriesService.deleteCategory(id),
  });
}
