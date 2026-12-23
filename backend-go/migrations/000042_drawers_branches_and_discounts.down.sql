DELETE FROM role_permissions WHERE permission_id IN (SELECT id FROM permissions WHERE code = 'orders.discount');
DELETE FROM permissions WHERE code = 'orders.discount';
ALTER TABLE users DROP COLUMN all_branches;
ALTER TABLE payments DROP COLUMN refund_shift_id, DROP COLUMN shift_id;
