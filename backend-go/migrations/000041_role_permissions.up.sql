-- The API checks permissions from here on. These cover the screens that had none.
INSERT INTO permissions (code, name, module, description) VALUES
('customers.manage', 'Manage Customers', 'customers', 'Can add and update customers'),
('customers.delete', 'Delete Customers', 'customers', 'Can delete customers'),
('promotions.manage', 'Manage Promotions', 'promotions', 'Can create/update/delete promotions'),
('purchasing.manage', 'Manage Purchasing', 'purchasing', 'Can view and manage suppliers and purchase orders'),
('shifts.manage', 'Manage Shifts', 'shifts', 'Can view and close the shifts of other cashiers'),
('settlements.manage', 'Manage Daily Settlements', 'settlements', 'Can view and manage daily settlements'),
('expenses.manage', 'Manage Expenses', 'expenses', 'Can view and manage expenses')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
JOIN permissions p ON p.code IN (
    'customers.manage', 'customers.delete', 'promotions.manage', 'purchasing.manage',
    'shifts.manage', 'settlements.manage', 'expenses.manage'
)
WHERE r.company_id IS NULL
  AND (r.code IN ('owner', 'admin') OR (r.code = 'staff' AND p.code = 'customers.manage'))
ON CONFLICT DO NOTHING;

-- Users created in the app never got the role that was sent. A company left
-- without an owner gets its oldest active user; everyone else becomes staff.
UPDATE users u
SET role_id = (SELECT id FROM roles WHERE code = 'owner' AND company_id IS NULL)
WHERE u.id IN (
    SELECT DISTINCT ON (c.company_id) c.id
    FROM users c
    WHERE c.status = 'active'
      AND NOT EXISTS (
          SELECT 1 FROM users o JOIN roles r ON r.id = o.role_id
          WHERE o.company_id = c.company_id AND o.status = 'active'
            AND r.code = 'owner' AND r.company_id IS NULL
      )
    ORDER BY c.company_id, c.id
);

UPDATE users
SET role_id = (SELECT id FROM roles WHERE code = 'staff' AND company_id IS NULL)
WHERE role_id IS NULL;
