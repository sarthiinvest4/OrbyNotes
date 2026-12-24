-- OrbyNotes Migration 009: Phase 8 Personal Finance, Budgeting & Planning
-- Uses exact integer minor currency units (paise/cents) — ZERO binary floating-point arithmetic.

INSERT OR IGNORE INTO settings (key, value, updated_at)
VALUES ('finance_currency', 'INR', datetime('now'));

CREATE TABLE IF NOT EXISTS finance_accounts (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    account_type TEXT NOT NULL CHECK(account_type IN (
        'cash', 'savings', 'current', 'credit_card', 'wallet', 'investment', 'custom'
    )),
    currency TEXT NOT NULL DEFAULT 'INR',
    opening_balance_minor INTEGER NOT NULL DEFAULT 0,
    current_balance_minor INTEGER NOT NULL DEFAULT 0,
    institution TEXT NOT NULL DEFAULT '',
    is_archived INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_fa_type_arch ON finance_accounts(account_type, is_archived);

CREATE TABLE IF NOT EXISTS finance_categories (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    category_type TEXT NOT NULL CHECK(category_type IN ('income', 'expense')),
    parent_id TEXT NULL REFERENCES finance_categories(id) ON DELETE SET NULL,
    is_default INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    UNIQUE(name, category_type, parent_id)
);

-- Seed Default Income & Expense Categories
INSERT OR IGNORE INTO finance_categories (id, name, category_type, parent_id, is_default, created_at) VALUES
('cat_inc_salary', 'Salary', 'income', NULL, 1, datetime('now')),
('cat_inc_business', 'Business', 'income', NULL, 1, datetime('now')),
('cat_inc_freelance', 'Freelance', 'income', NULL, 1, datetime('now')),
('cat_inc_interest', 'Interest', 'income', NULL, 1, datetime('now')),
('cat_inc_other', 'Other Income', 'income', NULL, 1, datetime('now')),
('cat_exp_food', 'Food', 'expense', NULL, 1, datetime('now')),
('cat_exp_housing', 'Housing', 'expense', NULL, 1, datetime('now')),
('cat_exp_transport', 'Transport', 'expense', NULL, 1, datetime('now')),
('cat_exp_shopping', 'Shopping', 'expense', NULL, 1, datetime('now')),
('cat_exp_education', 'Education', 'expense', NULL, 1, datetime('now')),
('cat_exp_healthcare', 'Healthcare', 'expense', NULL, 1, datetime('now')),
('cat_exp_utilities', 'Utilities', 'expense', NULL, 1, datetime('now')),
('cat_exp_entertainment', 'Entertainment', 'expense', NULL, 1, datetime('now')),
('cat_exp_travel', 'Travel', 'expense', NULL, 1, datetime('now')),
('cat_exp_other', 'Other Expenses', 'expense', NULL, 1, datetime('now'));

CREATE TABLE IF NOT EXISTS finance_transactions (
    id TEXT PRIMARY KEY,
    tx_type TEXT NOT NULL CHECK(tx_type IN ('income', 'expense', 'transfer')),
    title TEXT NOT NULL,
    amount_minor INTEGER NOT NULL CHECK(amount_minor > 0),
    currency TEXT NOT NULL DEFAULT 'INR',
    tx_date TEXT NOT NULL, -- YYYY-MM-DD local date
    account_id TEXT NOT NULL REFERENCES finance_accounts(id) ON DELETE RESTRICT,
    to_account_id TEXT NULL REFERENCES finance_accounts(id) ON DELETE RESTRICT,
    category_id TEXT NULL REFERENCES finance_categories(id) ON DELETE SET NULL,
    payment_method TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    tags_csv TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    receipt_path TEXT NULL,
    recurring_id TEXT NULL,
    duplicate_hash TEXT NOT NULL,
    is_archived INTEGER NOT NULL DEFAULT 0,
    deleted_at TEXT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK(tx_type != 'transfer' OR (to_account_id IS NOT NULL AND to_account_id != account_id))
);

CREATE INDEX IF NOT EXISTS idx_ftx_date_type ON finance_transactions(deleted_at, is_archived, tx_date DESC, tx_type);
CREATE INDEX IF NOT EXISTS idx_ftx_account ON finance_transactions(account_id, to_account_id);
CREATE INDEX IF NOT EXISTS idx_ftx_category ON finance_transactions(category_id, tx_date);
CREATE INDEX IF NOT EXISTS idx_ftx_duphash ON finance_transactions(duplicate_hash, deleted_at);

CREATE TABLE IF NOT EXISTS finance_budgets (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    period_type TEXT NOT NULL CHECK(period_type IN ('monthly', 'weekly', 'custom')),
    period_key TEXT NOT NULL, -- e.g. '2026-12' or custom label
    start_date TEXT NOT NULL, -- YYYY-MM-DD
    end_date TEXT NOT NULL,   -- YYYY-MM-DD
    overall_limit_minor INTEGER NOT NULL CHECK(overall_limit_minor >= 0),
    currency TEXT NOT NULL DEFAULT 'INR',
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_fb_dates ON finance_budgets(start_date, end_date, is_active);

CREATE TABLE IF NOT EXISTS finance_budget_categories (
    id TEXT PRIMARY KEY,
    budget_id TEXT NOT NULL REFERENCES finance_budgets(id) ON DELETE CASCADE,
    category_id TEXT NOT NULL REFERENCES finance_categories(id) ON DELETE CASCADE,
    limit_minor INTEGER NOT NULL CHECK(limit_minor >= 0),
    UNIQUE(budget_id, category_id)
);

CREATE TABLE IF NOT EXISTS savings_goals (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'Emergency Fund',
    target_amount_minor INTEGER NOT NULL CHECK(target_amount_minor > 0),
    current_saved_minor INTEGER NOT NULL DEFAULT 0 CHECK(current_saved_minor >= 0),
    monthly_target_minor INTEGER NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'INR',
    target_date TEXT NULL,
    linked_account_id TEXT NULL REFERENCES finance_accounts(id) ON DELETE SET NULL,
    linked_goal_id TEXT NULL REFERENCES goals(id) ON DELETE SET NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active', 'completed', 'paused')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS savings_contributions (
    id TEXT PRIMARY KEY,
    savings_goal_id TEXT NOT NULL REFERENCES savings_goals(id) ON DELETE CASCADE,
    amount_minor INTEGER NOT NULL CHECK(amount_minor > 0),
    contributed_at TEXT NOT NULL,
    linked_tx_id TEXT NULL REFERENCES finance_transactions(id) ON DELETE SET NULL,
    confirmed_by_user INTEGER NOT NULL DEFAULT 1,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS debts (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    debt_type TEXT NOT NULL CHECK(debt_type IN ('personal', 'credit_card', 'education', 'home', 'vehicle', 'other')),
    lender TEXT NOT NULL DEFAULT '',
    principal_minor INTEGER NOT NULL CHECK(principal_minor >= 0),
    outstanding_minor INTEGER NOT NULL CHECK(outstanding_minor >= 0),
    interest_rate_bps INTEGER NULL, -- integer basis points (e.g. 850 = 8.50%), NULL when unavailable
    emi_minor INTEGER NULL,
    due_day_of_month INTEGER NULL,
    start_date TEXT NULL,
    end_date TEXT NULL,
    currency TEXT NOT NULL DEFAULT 'INR',
    linked_project_id TEXT NULL REFERENCES projects(id) ON DELETE SET NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active', 'paid_off', 'paused')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS debt_payments (
    id TEXT PRIMARY KEY,
    debt_id TEXT NOT NULL REFERENCES debts(id) ON DELETE CASCADE,
    amount_minor INTEGER NOT NULL CHECK(amount_minor > 0),
    principal_component_minor INTEGER NOT NULL DEFAULT 0,
    interest_component_minor INTEGER NOT NULL DEFAULT 0,
    paid_at TEXT NOT NULL,
    linked_tx_id TEXT NULL REFERENCES finance_transactions(id) ON DELETE SET NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS recurring_transactions (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    tx_type TEXT NOT NULL CHECK(tx_type IN ('income', 'expense', 'transfer')),
    amount_minor INTEGER NOT NULL CHECK(amount_minor > 0),
    currency TEXT NOT NULL DEFAULT 'INR',
    account_id TEXT NOT NULL REFERENCES finance_accounts(id) ON DELETE RESTRICT,
    to_account_id TEXT NULL REFERENCES finance_accounts(id) ON DELETE RESTRICT,
    category_id TEXT NULL REFERENCES finance_categories(id) ON DELETE SET NULL,
    frequency TEXT NOT NULL CHECK(frequency IN ('daily', 'weekly', 'monthly', 'yearly')),
    next_due_date TEXT NOT NULL, -- YYYY-MM-DD
    last_posted_date TEXT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active', 'paused')),
    require_confirmation INTEGER NOT NULL DEFAULT 1,
    missed_count INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS finance_reminders (
    id TEXT PRIMARY KEY,
    target_type TEXT NOT NULL,
    target_id TEXT NULL,
    title TEXT NOT NULL,
    remind_at TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'scheduled' CHECK(status IN ('scheduled', 'snoozed', 'dismissed')),
    dedup_key TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Privacy-safe audit log: NEVER records transaction descriptions, amounts, or balances.
CREATE TABLE IF NOT EXISTS finance_audit_history (
    id TEXT PRIMARY KEY,
    action_type TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_fah_time ON finance_audit_history(created_at DESC);
