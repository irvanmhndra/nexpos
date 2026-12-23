import { useDeferredValue, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import toast from 'react-hot-toast';
import { Card, Button, Input, Icon } from '@/components/ui';
import { useSuppliers } from '@/hooks/useSuppliers';
import { useCreatePurchaseOrder } from '@/hooks/usePurchaseOrders';
import { useBranch } from '@/contexts/BranchContext';
import { formatCurrency, showApiError } from '@/utils';
import { useProducts } from '@/hooks/useProducts';
import type { Product, ProductVariant } from '@/types/product';

interface POItemRow {
  product_variant_id: number;
  sku: string;
  variant_name: string;
  quantity: number;
  unit_cost: number;
}

/** "Kopi Susu", or "Kaos - Merah" for a product with variants. */
function itemName(product: Product, variant: ProductVariant): string {
  return (product.variants?.length ?? 0) > 1 ? `${product.name} - ${variant.name}` : product.name;
}

/**
 * Finds products by name or SKU. Items only come from here, so every line is a
 * product of the shop and receiving it adds to that product's stock.
 */
function ProductSearch({ onPick }: { onPick: (item: POItemRow) => void }) {
  const [search, setSearch] = useState('');
  const term = useDeferredValue(search.trim());
  const { data, isFetching } = useProducts({ search: term, per_page: 8, is_active: true });
  const results = (data?.data ?? []).flatMap(product =>
    (product.variants ?? []).filter(v => v.is_active).map(variant => ({ product, variant }))
  );

  const pick = (product: Product, variant: ProductVariant) => {
    onPick({
      product_variant_id: variant.id,
      sku: variant.sku,
      variant_name: itemName(product, variant),
      quantity: 1,
      unit_cost: Number(variant.last_purchase_cost) || Number(variant.standard_cost) || 0,
    });
    setSearch('');
  };

  return (
    <div className="p-4 border-b border-border-light dark:border-border-dark">
      <Input
        placeholder="Cari nama produk atau SKU untuk menambah item..."
        leftIcon={<Icon name="search" size={20} />}
        value={search}
        onChange={e => setSearch(e.target.value)}
        onKeyDown={e => {
          if (e.key !== 'Enter') return;
          e.preventDefault();
          if (results.length === 1 && term === search.trim() && !isFetching) {
            pick(results[0].product, results[0].variant);
          }
        }}
        fullWidth
      />
      {term && (
        <ul className="mt-2 divide-y divide-border-light dark:divide-border-dark rounded-lg border border-border-light dark:border-border-dark">
          {results.map(({ product, variant }) => (
            <li key={variant.id}>
              <button
                type="button"
                onClick={() => pick(product, variant)}
                className="w-full flex items-center justify-between gap-4 px-4 py-2.5 text-left text-sm hover:bg-background-light dark:hover:bg-background-dark transition-colors"
              >
                <span className="font-medium text-text-main dark:text-white">{itemName(product, variant)}</span>
                <span className="font-mono text-xs text-text-sub dark:text-gray-400">{variant.sku}</span>
              </button>
            </li>
          ))}
          {results.length === 0 && (
            <li className="px-4 py-2.5 text-sm text-text-sub dark:text-gray-400">
              {isFetching ? 'Mencari...' : 'Produk tidak ditemukan. Tambahkan dulu di menu Produk.'}
            </li>
          )}
        </ul>
      )}
    </div>
  );
}

export function PurchaseOrderFormPage() {
  const navigate = useNavigate();
  const { activeBranch } = useBranch();

  const [supplierId, setSupplierId] = useState<string>('');
  const [notes, setNotes] = useState('');
  const [items, setItems] = useState<POItemRow[]>([]);

  const { data: suppliersData } = useSuppliers({ per_page: 200, is_active: true });
  const createPO = useCreatePurchaseOrder();

  const suppliers = suppliersData?.data || [];

  const addItem = (picked: POItemRow) => {
    setItems(prev =>
      prev.some(item => item.product_variant_id === picked.product_variant_id)
        ? prev.map(item =>
            item.product_variant_id === picked.product_variant_id
              ? { ...item, quantity: item.quantity + 1 }
              : item
          )
        : [...prev, picked]
    );
  };

  const updateItem = (id: number, field: 'quantity' | 'unit_cost', value: number) => {
    setItems(prev =>
      prev.map(item => (item.product_variant_id === id ? { ...item, [field]: value } : item))
    );
  };

  const removeItem = (id: number) => {
    setItems(prev => prev.filter(item => item.product_variant_id !== id));
  };

  const totalAmount = items.reduce((sum, item) => sum + item.quantity * item.unit_cost, 0);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();

    if (!supplierId) {
      toast.error('Pilih supplier terlebih dahulu');
      return;
    }

    if (!activeBranch) {
      toast.error('Pilih cabang terlebih dahulu');
      return;
    }

    if (items.length === 0) {
      toast.error('Tambahkan minimal satu item');
      return;
    }

    try {
      const po = await createPO.mutateAsync({
        supplier_id: Number(supplierId),
        branch_id: activeBranch.id,
        notes: notes || undefined,
        items,
      });
      toast.success('Purchase Order berhasil dibuat');
      navigate(`/purchase-orders/${po.id}`);
    } catch (err) {
      showApiError(err);
    }
  };

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center gap-4">
        <button
          onClick={() => navigate('/purchase-orders')}
          className="p-2 hover:bg-background-light dark:hover:bg-background-dark rounded-lg transition-colors"
        >
          <Icon name="arrow_back" size={20} className="text-text-sub" />
        </button>
        <div>
          <h1 className="text-2xl md:text-3xl font-bold text-text-main dark:text-white">
            Buat Purchase Order
          </h1>
          <p className="text-text-sub dark:text-gray-400 text-sm mt-1">
            Isi detail pembelian barang dari supplier
          </p>
        </div>
      </div>

      <form onSubmit={handleSubmit} className="space-y-6">
        {/* PO Info */}
        <Card variant="bordered" padding="md">
          <h2 className="text-lg font-semibold text-text-main dark:text-white mb-4">
            Informasi PO
          </h2>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
            <div>
              <label className="block text-sm font-medium text-text-main dark:text-white mb-1">
                Supplier <span className="text-red-500">*</span>
              </label>
              <select
                value={supplierId}
                onChange={e => setSupplierId(e.target.value)}
                required
                className="w-full rounded-lg border border-border-light dark:border-border-dark bg-white dark:bg-background-dark px-3 py-2 text-sm text-text-main dark:text-white focus:outline-none focus:ring-2 focus:ring-primary"
              >
                <option value="">-- Pilih Supplier --</option>
                {suppliers.map(s => (
                  <option key={s.id} value={s.id}>
                    {s.name} ({s.code})
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label className="block text-sm font-medium text-text-main dark:text-white mb-1">
                Cabang
              </label>
              <div className="w-full rounded-lg border border-border-light dark:border-border-dark bg-gray-50 dark:bg-background-dark px-3 py-2 text-sm text-text-main dark:text-white">
                {activeBranch?.name || 'Belum ada cabang aktif'}
              </div>
            </div>

            <div className="sm:col-span-2">
              <label className="block text-sm font-medium text-text-main dark:text-white mb-1">
                Catatan
              </label>
              <textarea
                className="w-full rounded-lg border border-border-light dark:border-border-dark bg-white dark:bg-background-dark px-3 py-2 text-sm text-text-main dark:text-white placeholder:text-text-sub focus:outline-none focus:ring-2 focus:ring-primary"
                rows={3}
                placeholder="Catatan PO (opsional)"
                value={notes}
                onChange={e => setNotes(e.target.value)}
              />
            </div>
          </div>
        </Card>

        {/* Items */}
        <Card variant="bordered" padding="none">
          <div className="flex items-center justify-between p-4 border-b border-border-light dark:border-border-dark">
            <h2 className="text-lg font-semibold text-text-main dark:text-white">Item Pembelian</h2>
          </div>

          <ProductSearch onPick={addItem} />

          <div className="overflow-x-auto">
            <table className="w-full">
              <thead>
                <tr className="bg-background-light dark:bg-background-dark border-b border-border-light dark:border-border-dark">
                  <th className="px-4 py-3 text-left text-xs font-semibold text-text-sub dark:text-gray-400 uppercase tracking-wider">
                    Produk
                  </th>
                  <th className="px-4 py-3 text-left text-xs font-semibold text-text-sub dark:text-gray-400 uppercase tracking-wider">
                    Qty
                  </th>
                  <th className="px-4 py-3 text-left text-xs font-semibold text-text-sub dark:text-gray-400 uppercase tracking-wider">
                    Harga Beli
                  </th>
                  <th className="px-4 py-3 text-left text-xs font-semibold text-text-sub dark:text-gray-400 uppercase tracking-wider">
                    Subtotal
                  </th>
                  <th className="px-4 py-3"></th>
                </tr>
              </thead>
              <tbody>
                {items.length === 0 && (
                  <tr>
                    <td colSpan={5} className="px-4 py-8 text-center text-sm text-text-sub dark:text-gray-400">
                      Belum ada item. Cari produk di atas untuk menambahkan.
                    </td>
                  </tr>
                )}
                {items.map(item => (
                  <tr
                    key={item.product_variant_id}
                    className="border-b border-border-light dark:border-border-dark last:border-0"
                  >
                    <td className="px-4 py-3">
                      <p className="text-sm font-medium text-text-main dark:text-white">{item.variant_name}</p>
                      <p className="text-xs font-mono text-text-sub dark:text-gray-400">{item.sku}</p>
                    </td>
                    <td className="px-4 py-3 w-24">
                      <Input
                        type="number"
                        min="1"
                        value={String(item.quantity)}
                        onChange={e => updateItem(item.product_variant_id, 'quantity', parseInt(e.target.value) || 1)}
                        fullWidth
                      />
                    </td>
                    <td className="px-4 py-3 w-40">
                      <Input
                        type="number"
                        min="0"
                        placeholder="0"
                        value={String(item.unit_cost)}
                        onChange={e => updateItem(item.product_variant_id, 'unit_cost', parseFloat(e.target.value) || 0)}
                        fullWidth
                      />
                    </td>
                    <td className="px-4 py-3 w-36">
                      <span className="text-sm font-medium text-text-main dark:text-gray-200">
                        {formatCurrency(item.quantity * item.unit_cost)}
                      </span>
                    </td>
                    <td className="px-4 py-3">
                      <button
                        type="button"
                        onClick={() => removeItem(item.product_variant_id)}
                        className="p-1.5 hover:bg-red-50 dark:hover:bg-red-900/20 rounded-lg transition-colors"
                        title="Hapus item"
                      >
                        <Icon name="delete" size={18} className="text-red-500" />
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="px-4 py-4 border-t border-border-light dark:border-border-dark flex items-center justify-between">
            <span className="text-sm font-semibold text-text-sub dark:text-gray-400 uppercase tracking-wider">
              Total
            </span>
            <span className="text-xl font-bold text-text-main dark:text-white">
              {formatCurrency(totalAmount)}
            </span>
          </div>
        </Card>

        {/* Actions */}
        <div className="flex items-center justify-end gap-3">
          <Button
            type="button"
            variant="outline"
            onClick={() => navigate('/purchase-orders')}
          >
            Batal
          </Button>
          <Button type="submit" disabled={createPO.isPending}>
            {createPO.isPending ? 'Menyimpan...' : 'Buat Purchase Order'}
          </Button>
        </div>
      </form>
    </div>
  );
}
