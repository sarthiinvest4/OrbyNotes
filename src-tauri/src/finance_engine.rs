use crate::notes_engine::{now_iso, resolve_inside_dir};
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use uuid::Uuid;

// ================================ EXACT DECIMAL / MINOR UNIT MATH ================================

/// Exact decimal string -> integer minor currency units (e.g. paise/cents).
/// Never uses binary floating point arithmetic.
pub fn parse_decimal_to_minor(raw: &str, allow_negative: bool) -> Result<i64, String> {
    let cleaned = raw
        .trim()
        .replace([',', '₹', '$', '€', '£', ' '], "");
    if cleaned.is_empty() {
        return Err("Amount cannot be empty".to_string());
    }
    let (neg, unsigned) = if let Some(rest) = cleaned.strip_prefix('-') {
        if !allow_negative {
            return Err("Amount cannot be negative".to_string());
        }
        (true, rest)
    } else if let Some(rest) = cleaned.strip_prefix('+') {
        (false, rest)
    } else {
        (false, cleaned.as_str())
    };

    let parts: Vec<&str> = unsigned.split('.').collect();
    if parts.len() > 2 {
        return Err(format!("Invalid decimal amount '{raw}'"));
    }
    let whole_str = if parts[0].is_empty() { "0" } else { parts[0] };
    if !whole_str.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("Invalid numeric amount '{raw}'"));
    }
    let whole: i128 = whole_str
        .parse()
        .map_err(|_| format!("Amount out of range '{raw}'"))?;

    let frac: i128 = if parts.len() == 2 {
        let fstr = parts[1];
        if fstr.len() > 2 || !fstr.chars().all(|c| c.is_ascii_digit()) {
            return Err("Amount may have at most 2 decimal places".to_string());
        }
        match fstr.len() {
            0 => 0,
            1 => fstr.parse::<i128>().unwrap_or(0) * 10,
            _ => fstr.parse::<i128>().unwrap_or(0),
        }
    } else {
        0
    };

    let total = whole
        .checked_mul(100)
        .and_then(|w| w.checked_add(frac))
        .ok_or_else(|| "Amount overflow".to_string())?;
    let signed = if neg { -total } else { total };
    i64::try_from(signed).map_err(|_| "Amount exceeds 64-bit integer limit".to_string())
}

pub fn format_minor_units(minor: i64, currency: &str) -> String {
    let sym = match currency.trim().to_uppercase().as_str() {
        "USD" => "$",
        "EUR" => "€",
        "GBP" => "£",
        _ => "₹",
    };
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    let whole = abs / 100;
    let frac = abs % 100;
    let w_str = whole.to_string();
    let mut grouped = String::with_capacity(w_str.len() + 6);
    for (idx, ch) in w_str.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let rev: String = grouped.chars().rev().collect();
    format!("{sign}{sym}{rev}.{frac:02}")
}

fn validate_ymd(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| format!("Invalid date '{s}'; expected YYYY-MM-DD"))?;
    Ok(s.to_string())
}

fn sha256_hex(input: &str) -> String {
    let mut h = Sha256::new();
    h.update(input.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Privacy-preserving audit entry: records ONLY action/entity metadata, NEVER descriptions/amounts/balances.
fn log_finance_audit(conn: &Connection, action_type: &str, entity_type: &str, entity_id: &str) {
    let _ = conn.execute(
        "INSERT INTO finance_audit_history (id, action_type, entity_type, entity_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![Uuid::new_v4().to_string(), action_type, entity_type, entity_id, now_iso()],
    );
}

// ================================ DATA MODELS ================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FinanceAccountRecord {
    pub id: String,
    pub name: String,
    pub account_type: String,
    pub currency: String,
    pub opening_balance_minor: i64,
    pub current_balance_minor: i64,
    pub formatted_balance: String,
    pub institution: String,
    pub is_archived: bool,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FinanceCategoryRecord {
    pub id: String,
    pub name: String,
    pub category_type: String,
    pub parent_id: Option<String>,
    pub is_default: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FinanceTransactionRecord {
    pub id: String,
    pub tx_type: String,
    pub title: String,
    pub amount_minor: i64,
    pub formatted_amount: String,
    pub currency: String,
    pub tx_date: String,
    pub account_id: String,
    pub account_name: String,
    pub to_account_id: Option<String>,
    pub to_account_name: Option<String>,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub payment_method: String,
    pub description: String,
    pub tags_csv: String,
    pub notes: String,
    pub receipt_path: Option<String>,
    pub is_archived: bool,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CreateTransactionInput {
    pub tx_type: String,
    pub title: String,
    pub amount_decimal: String,
    pub currency: Option<String>,
    pub tx_date: String,
    pub account_id: String,
    pub to_account_id: Option<String>,
    pub category_id: Option<String>,
    pub payment_method: Option<String>,
    pub description: Option<String>,
    pub tags_csv: Option<String>,
    pub notes: Option<String>,
    pub receipt_path: Option<String>,
    pub allow_duplicate: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TransactionFilter {
    pub query: Option<String>,
    pub tx_type: Option<String>,
    pub account_id: Option<String>,
    pub category_id: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BudgetCategoryAllocation {
    pub id: String,
    pub category_id: String,
    pub category_name: String,
    pub limit_minor: i64,
    pub spent_minor: i64,
    pub utilization_pct: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FinanceBudgetRecord {
    pub id: String,
    pub name: String,
    pub period_type: String,
    pub period_key: String,
    pub start_date: String,
    pub end_date: String,
    pub overall_limit_minor: i64,
    pub actual_spent_minor: i64,
    pub remaining_minor: i64,
    pub utilization_pct: f64,
    pub overspent: bool,
    pub currency: String,
    pub categories: Vec<BudgetCategoryAllocation>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SavingsGoalRecord {
    pub id: String,
    pub name: String,
    pub category: String,
    pub target_amount_minor: i64,
    pub current_saved_minor: i64,
    pub monthly_target_minor: i64,
    pub progress_pct: f64,
    pub currency: String,
    pub target_date: Option<String>,
    pub linked_account_id: Option<String>,
    pub linked_goal_id: Option<String>,
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DebtRecord {
    pub id: String,
    pub name: String,
    pub debt_type: String,
    pub lender: String,
    pub principal_minor: i64,
    pub outstanding_minor: i64,
    pub paid_pct: f64,
    pub interest_rate_bps: Option<i64>,
    pub emi_minor: Option<i64>,
    pub due_day_of_month: Option<i64>,
    pub currency: String,
    pub linked_project_id: Option<String>,
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RecurringRuleRecord {
    pub id: String,
    pub title: String,
    pub tx_type: String,
    pub amount_minor: i64,
    pub currency: String,
    pub account_id: String,
    pub to_account_id: Option<String>,
    pub category_id: Option<String>,
    pub frequency: String,
    pub next_due_date: String,
    pub last_posted_date: Option<String>,
    pub status: String,
    pub require_confirmation: bool,
    pub missed_count: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CsvPreviewRow {
    pub line_number: usize,
    pub tx_date: String,
    pub tx_type: String,
    pub title: String,
    pub amount_minor: i64,
    pub category_name: String,
    pub is_duplicate: bool,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CsvImportReport {
    pub imported_count: usize,
    pub skipped_duplicates: usize,
    pub error_count: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CategorySpendItem {
    pub category_name: String,
    pub spent_minor: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MonthlyCashFlowPoint {
    pub month: String,
    pub income_minor: i64,
    pub expense_minor: i64,
    pub net_minor: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FinanceDashboardData {
    pub currency: String,
    pub month_key: String,
    pub total_income_minor: i64,
    pub total_expenses_minor: i64,
    pub net_cash_flow_minor: i64,
    pub cash_balance_minor: i64,
    pub account_balance_total_minor: i64,
    pub total_savings_minor: i64,
    pub total_debt_outstanding_minor: i64,
    pub net_worth_minor: i64,
    pub category_spending: Vec<CategorySpendItem>,
    pub monthly_cash_flow: Vec<MonthlyCashFlowPoint>,
    pub accounts: Vec<FinanceAccountRecord>,
    pub budgets: Vec<FinanceBudgetRecord>,
    pub upcoming_recurring: Vec<RecurringRuleRecord>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FinanceLockStatus {
    pub lock_enabled: bool,
    pub default_currency: String,
}

// ================================ FINANCE LOCK & SETTINGS ================================

pub fn get_default_currency(conn: &Connection) -> String {
    conn.query_row(
        "SELECT value FROM settings WHERE key = 'finance_currency'",
        [],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .unwrap_or(None)
    .unwrap_or_else(|| "INR".to_string())
}

pub fn set_default_currency(conn: &Connection, currency: &str) -> Result<String, String> {
    let cur = currency.trim().to_uppercase();
    if !matches!(cur.as_str(), "INR" | "USD" | "EUR" | "GBP") {
        return Err("Supported currencies: INR, USD, EUR, GBP".to_string());
    }
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES ('finance_currency', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![cur, now_iso()],
    )
    .map_err(|e| e.to_string())?;
    Ok(cur)
}

pub fn get_finance_lock_status(conn: &Connection) -> FinanceLockStatus {
    let stored: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'finance_lock_hash'",
            [],
            |r| r.get(0),
        )
        .optional()
        .unwrap_or(None);
    FinanceLockStatus {
        lock_enabled: stored.as_deref().map(|s| !s.is_empty()).unwrap_or(false),
        default_currency: get_default_currency(conn),
    }
}

pub fn verify_finance_lock(conn: &Connection, pin: &str) -> Result<bool, String> {
    let stored: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'finance_lock_hash'",
            [],
            |r| r.get(0),
        )
        .optional()
        .unwrap_or(None);
    let Some(val) = stored.filter(|s| !s.is_empty()) else {
        return Ok(true);
    };
    let Some((salt, expected_hash)) = val.split_once('$') else {
        return Ok(false);
    };
    let actual_hash = sha256_hex(&format!("{salt}:{}", pin.trim()));
    Ok(actual_hash == expected_hash)
}

pub fn set_finance_lock(
    conn: &Connection,
    current_pin: Option<&str>,
    new_pin: Option<&str>,
) -> Result<FinanceLockStatus, String> {
    let status = get_finance_lock_status(conn);
    if status.lock_enabled {
        let cur = current_pin.unwrap_or("");
        if !verify_finance_lock(conn, cur)? {
            return Err("Current PIN/passcode is incorrect".to_string());
        }
    }
    let val = match new_pin.map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => {
            if p.len() < 4 {
                return Err("Finance PIN must be at least 4 characters".to_string());
            }
            let salt = Uuid::new_v4().to_string();
            let digest = sha256_hex(&format!("{salt}:{p}"));
            format!("{salt}${digest}")
        }
        None => String::new(),
    };
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES ('finance_lock_hash', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![val, now_iso()],
    )
    .map_err(|e| e.to_string())?;
    Ok(get_finance_lock_status(conn))
}

// ================================ ACCOUNTS & CATEGORIES ================================

pub fn recalculate_account_balance(conn: &Connection, account_id: &str) -> Result<i64, String> {
    let opening: i64 = conn
        .query_row(
            "SELECT opening_balance_minor FROM finance_accounts WHERE id = ?1",
            params![account_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("Account not found: {e}"))?;

    let inc: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_minor), 0) FROM finance_transactions
             WHERE deleted_at IS NULL AND account_id = ?1 AND tx_type = 'income'",
            params![account_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let exp_out: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_minor), 0) FROM finance_transactions
             WHERE deleted_at IS NULL AND account_id = ?1 AND tx_type IN ('expense', 'transfer')",
            params![account_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let tr_in: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_minor), 0) FROM finance_transactions
             WHERE deleted_at IS NULL AND to_account_id = ?1 AND tx_type = 'transfer'",
            params![account_id],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let balance = opening + inc - exp_out + tr_in;
    conn.execute(
        "UPDATE finance_accounts SET current_balance_minor = ?1, updated_at = ?2 WHERE id = ?3",
        params![balance, now_iso(), account_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(balance)
}

pub fn create_account(
    conn: &Connection,
    name: &str,
    account_type: &str,
    currency: Option<&str>,
    opening_balance_decimal: &str,
    institution: &str,
) -> Result<FinanceAccountRecord, String> {
    let clean = name.trim();
    if clean.is_empty() {
        return Err("Account name cannot be empty".to_string());
    }
    let opening_minor = parse_decimal_to_minor(opening_balance_decimal, true)?;
    let cur = currency
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| get_default_currency(conn));
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO finance_accounts
         (id, name, account_type, currency, opening_balance_minor, current_balance_minor, institution, is_archived, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, 0, ?7, ?7)",
        params![id, clean, account_type.trim().to_lowercase(), cur, opening_minor, institution.trim(), now],
    )
    .map_err(|e| format!("Failed creating account: {e}"))?;
    log_finance_audit(conn, "create_account", "finance_account", &id);
    Ok(list_accounts(conn, true)?.into_iter().find(|a| a.id == id).unwrap())
}

pub fn list_accounts(conn: &Connection, include_archived: bool) -> Result<Vec<FinanceAccountRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, name, account_type, currency, opening_balance_minor, current_balance_minor, institution, is_archived, created_at
             FROM finance_accounts WHERE (?1 = 1 OR is_archived = 0) ORDER BY created_at ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![if include_archived { 1 } else { 0 }], |r| {
            let cur: String = r.get(3)?;
            let bal: i64 = r.get(5)?;
            Ok(FinanceAccountRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                account_type: r.get(2)?,
                currency: cur.clone(),
                opening_balance_minor: r.get(4)?,
                current_balance_minor: bal,
                formatted_balance: format_minor_units(bal, &cur),
                institution: r.get(6)?,
                is_archived: r.get::<_, i64>(7)? != 0,
                created_at: r.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn archive_account(conn: &Connection, account_id: &str, archived: bool) -> Result<(), String> {
    conn.execute(
        "UPDATE finance_accounts SET is_archived = ?1, updated_at = ?2 WHERE id = ?3",
        params![if archived { 1 } else { 0 }, now_iso(), account_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_account(conn: &Connection, account_id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting an account requires confirmation".to_string());
    }
    let tx_cnt: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM finance_transactions WHERE account_id = ?1 OR to_account_id = ?1",
            params![account_id.trim()],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if tx_cnt > 0 {
        return Err("ACCOUNT_HAS_HISTORY: Accounts with transaction history cannot be deleted. Archive the account instead.".to_string());
    }
    conn.execute("DELETE FROM finance_accounts WHERE id = ?1", params![account_id.trim()])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_categories(conn: &Connection) -> Result<Vec<FinanceCategoryRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, name, category_type, parent_id, is_default FROM finance_categories ORDER BY category_type, is_default DESC, name ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(FinanceCategoryRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                category_type: r.get(2)?,
                parent_id: r.get(3)?,
                is_default: r.get::<_, i64>(4)? != 0,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn create_category(
    conn: &Connection,
    name: &str,
    category_type: &str,
    parent_id: Option<&str>,
) -> Result<FinanceCategoryRecord, String> {
    let clean = name.trim();
    if clean.is_empty() {
        return Err("Category name cannot be empty".to_string());
    }
    let ct = match category_type.trim().to_lowercase().as_str() {
        "income" | "expense" => category_type.trim().to_lowercase(),
        _ => return Err("Category type must be income or expense".to_string()),
    };
    let id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO finance_categories (id, name, category_type, parent_id, is_default, created_at) VALUES (?1, ?2, ?3, ?4, 0, ?5)",
        params![id, clean, ct, parent_id.map(str::trim).filter(|s| !s.is_empty()), now_iso()],
    )
    .map_err(|e| e.to_string())?;
    Ok(FinanceCategoryRecord {
        id,
        name: clean.to_string(),
        category_type: ct,
        parent_id: parent_id.map(str::to_string),
        is_default: false,
    })
}

// ================================ TRANSACTIONS & TRANSFERS ================================

fn compute_tx_dup_hash(tx_date: &str, tx_type: &str, amount_minor: i64, account_id: &str, title: &str) -> String {
    let norm_t = title.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    sha256_hex(&format!("{tx_date}|{tx_type}|{amount_minor}|{account_id}|{norm_t}"))
}

pub fn create_transaction(
    conn: &Connection,
    receipts_dir: Option<&Path>,
    input: CreateTransactionInput,
) -> Result<FinanceTransactionRecord, String> {
    let clean_title = input.title.trim();
    if clean_title.is_empty() {
        return Err("Transaction title cannot be empty".to_string());
    }
    let tt = match input.tx_type.trim().to_lowercase().as_str() {
        "income" | "expense" | "transfer" => input.tx_type.trim().to_lowercase(),
        other => return Err(format!("Invalid tx_type '{other}'")),
    };
    let amount_minor = parse_decimal_to_minor(&input.amount_decimal, false)?;
    if amount_minor <= 0 {
        return Err("Transaction amount must be strictly greater than zero".to_string());
    }
    let tx_date = validate_ymd(&input.tx_date)?;
    let acc_id = input.account_id.trim();
    let to_acc = input.to_account_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if tt == "transfer" {
        let tgt = to_acc.ok_or_else(|| "Transfer requires a destination account".to_string())?;
        if tgt == acc_id {
            return Err("Source and destination accounts must differ for transfers".to_string());
        }
    }

    let safe_receipt = match (input.receipt_path.as_deref().map(str::trim).filter(|s| !s.is_empty()), receipts_dir) {
        (Some(rp), Some(rdir)) => {
            let abs = resolve_inside_dir(rdir, Path::new(rp))?;
            Some(abs.file_name().and_then(|n| n.to_str()).unwrap_or(rp).to_string())
        }
        (Some(rp), None) => Some(rp.to_string()),
        (None, _) => None,
    };

    let dup_hash = compute_tx_dup_hash(&tx_date, &tt, amount_minor, acc_id, clean_title);
    if !input.allow_duplicate.unwrap_or(false) {
        let dup_cnt: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM finance_transactions WHERE duplicate_hash = ?1 AND deleted_at IS NULL",
                params![dup_hash],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if dup_cnt > 0 {
            return Err("DUPLICATE_TRANSACTION: An identical transaction on this date/account already exists.".to_string());
        }
    }

    let cur = input
        .currency
        .as_deref()
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| get_default_currency(conn));

    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO finance_transactions
         (id, tx_type, title, amount_minor, currency, tx_date, account_id, to_account_id, category_id,
          payment_method, description, tags_csv, notes, receipt_path, recurring_id, duplicate_hash, is_archived, deleted_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, NULL, ?15, 0, NULL, ?16, ?16)",
        params![
            id,
            tt,
            clean_title,
            amount_minor,
            cur,
            tx_date,
            acc_id,
            if tt == "transfer" { to_acc } else { None },
            if tt == "transfer" { None } else { input.category_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) },
            input.payment_method.as_deref().unwrap_or("").trim(),
            input.description.as_deref().unwrap_or("").trim(),
            input.tags_csv.as_deref().unwrap_or("").trim(),
            input.notes.as_deref().unwrap_or("").trim(),
            safe_receipt,
            dup_hash,
            now
        ],
    )
    .map_err(|e| format!("Failed saving transaction: {e}"))?;

    recalculate_account_balance(conn, acc_id)?;
    if let Some(tgt) = to_acc {
        if tt == "transfer" {
            recalculate_account_balance(conn, tgt)?;
        }
    }
    log_finance_audit(conn, "create_transaction", "finance_transaction", &id);
    search_transactions(
        conn,
        &TransactionFilter {
            query: None,
            tx_type: None,
            account_id: None,
            category_id: None,
            start_date: Some(tx_date.clone()),
            end_date: Some(tx_date),
            limit: Some(50),
            offset: Some(0),
        },
    )?
    .into_iter()
    .find(|t| t.id == id)
    .ok_or_else(|| "Transaction lookup failed".to_string())
}

pub fn delete_transaction(conn: &Connection, tx_id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting a transaction requires confirmation".to_string());
    }
    let (acc_id, to_acc): (String, Option<String>) = conn
        .query_row(
            "SELECT account_id, to_account_id FROM finance_transactions WHERE id = ?1",
            params![tx_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| format!("Transaction not found: {e}"))?;
    conn.execute(
        "UPDATE finance_transactions SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2",
        params![now_iso(), tx_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    recalculate_account_balance(conn, &acc_id)?;
    if let Some(tgt) = to_acc {
        recalculate_account_balance(conn, &tgt)?;
    }
    log_finance_audit(conn, "delete_transaction", "finance_transaction", tx_id.trim());
    Ok(())
}

pub fn search_transactions(conn: &Connection, f: &TransactionFilter) -> Result<Vec<FinanceTransactionRecord>, String> {
    let q = f.query.as_deref().map(|s| format!("%{}%", s.trim())).filter(|s| s.len() > 2);
    let tt = f.tx_type.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let aid = f.account_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let cid = f.category_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let sd = f.start_date.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let ed = f.end_date.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let limit = f.limit.unwrap_or(80).clamp(1, 200) as i64;
    let offset = f.offset.unwrap_or(0) as i64;

    let mut stmt = conn
        .prepare(
            "SELECT t.id, t.tx_type, t.title, t.amount_minor, t.currency, t.tx_date,
                    t.account_id, a.name, t.to_account_id, ta.name, t.category_id, c.name,
                    t.payment_method, t.description, t.tags_csv, t.notes, t.receipt_path, t.is_archived, t.created_at
             FROM finance_transactions t
             JOIN finance_accounts a ON a.id = t.account_id
             LEFT JOIN finance_accounts ta ON ta.id = t.to_account_id
             LEFT JOIN finance_categories c ON c.id = t.category_id
             WHERE t.deleted_at IS NULL
               AND (?1 IS NULL OR t.tx_type = ?1)
               AND (?2 IS NULL OR t.account_id = ?2 OR t.to_account_id = ?2)
               AND (?3 IS NULL OR t.category_id = ?3)
               AND (?4 IS NULL OR t.tx_date >= ?4)
               AND (?5 IS NULL OR t.tx_date <= ?5)
               AND (?6 IS NULL OR t.title LIKE ?6 OR t.description LIKE ?6 OR t.tags_csv LIKE ?6)
             ORDER BY t.tx_date DESC, t.created_at DESC
             LIMIT ?7 OFFSET ?8",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![tt, aid, cid, sd, ed, q, limit, offset], |r| {
            let amt: i64 = r.get(3)?;
            let cur: String = r.get(4)?;
            Ok(FinanceTransactionRecord {
                id: r.get(0)?,
                tx_type: r.get(1)?,
                title: r.get(2)?,
                amount_minor: amt,
                formatted_amount: format_minor_units(amt, &cur),
                currency: cur,
                tx_date: r.get(5)?,
                account_id: r.get(6)?,
                account_name: r.get(7)?,
                to_account_id: r.get(8)?,
                to_account_name: r.get(9)?,
                category_id: r.get(10)?,
                category_name: r.get(11)?,
                payment_method: r.get(12)?,
                description: r.get(13)?,
                tags_csv: r.get(14)?,
                notes: r.get(15)?,
                receipt_path: r.get(16)?,
                is_archived: r.get::<_, i64>(17)? != 0,
                created_at: r.get(18)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

// ================================ BUDGETS, SAVINGS, DEBTS & RECURRING ================================

pub fn create_budget(
    conn: &Connection,
    name: &str,
    period_type: &str,
    start_date: &str,
    end_date: &str,
    overall_limit_decimal: &str,
) -> Result<FinanceBudgetRecord, String> {
    let clean = name.trim();
    if clean.is_empty() {
        return Err("Budget name cannot be empty".to_string());
    }
    let sd = validate_ymd(start_date)?;
    let ed = validate_ymd(end_date)?;
    if ed < sd {
        return Err("Budget end date must not precede start date".to_string());
    }
    let limit_minor = parse_decimal_to_minor(overall_limit_decimal, false)?;
    let pt = match period_type.trim().to_lowercase().as_str() {
        "monthly" | "weekly" | "custom" => period_type.trim().to_lowercase(),
        _ => "monthly".to_string(),
    };
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    let pkey = sd.chars().take(7).collect::<String>();
    conn.execute(
        "INSERT INTO finance_budgets (id, name, period_type, period_key, start_date, end_date, overall_limit_minor, currency, is_active, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9, ?9)",
        params![id, clean, pt, pkey, sd, ed, limit_minor, get_default_currency(conn), now],
    )
    .map_err(|e| e.to_string())?;
    Ok(list_budgets(conn)?.into_iter().find(|b| b.id == id).unwrap())
}

pub fn set_budget_category_limit(
    conn: &Connection,
    budget_id: &str,
    category_id: &str,
    limit_decimal: &str,
) -> Result<(), String> {
    let lim = parse_decimal_to_minor(limit_decimal, false)?;
    conn.execute(
        "INSERT INTO finance_budget_categories (id, budget_id, category_id, limit_minor)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(budget_id, category_id) DO UPDATE SET limit_minor = excluded.limit_minor",
        params![Uuid::new_v4().to_string(), budget_id.trim(), category_id.trim(), lim],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_budgets(conn: &Connection) -> Result<Vec<FinanceBudgetRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, name, period_type, period_key, start_date, end_date, overall_limit_minor, currency FROM finance_budgets WHERE is_active = 1 ORDER BY start_date DESC LIMIT 30")
        .map_err(|e| e.to_string())?;
    let base: Vec<(String, String, String, String, String, String, i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let mut out = Vec::new();
    for (id, name, period_type, period_key, start_date, end_date, overall_limit_minor, currency) in base {
        // Strictly sum EXPENSE transactions only (never transfers!)
        let actual_spent_minor: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(amount_minor), 0) FROM finance_transactions
                 WHERE deleted_at IS NULL AND tx_type = 'expense' AND tx_date >= ?1 AND tx_date <= ?2",
                params![start_date, end_date],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let remaining_minor = overall_limit_minor - actual_spent_minor;
        let util_bps: i64 = if overall_limit_minor > 0 {
            ((actual_spent_minor as i128 * 1000) / overall_limit_minor as i128) as i64
        } else {
            0
        };

        let mut cstmt = conn
            .prepare(
                "SELECT fbc.id, fbc.category_id, fc.name, fbc.limit_minor
                 FROM finance_budget_categories fbc JOIN finance_categories fc ON fc.id = fbc.category_id
                 WHERE fbc.budget_id = ?1",
            )
            .map_err(|e| e.to_string())?;
        let cats: Vec<BudgetCategoryAllocation> = cstmt
            .query_map(params![id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .map(|(cid_row, cat_id, cname, clim)| {
                let cspent: i64 = conn
                    .query_row(
                        "SELECT COALESCE(SUM(amount_minor), 0) FROM finance_transactions
                         WHERE deleted_at IS NULL AND tx_type = 'expense' AND category_id = ?1 AND tx_date >= ?2 AND tx_date <= ?3",
                        params![cat_id, start_date, end_date],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);
                let cu = if clim > 0 {
                    (((cspent as i128 * 1000) / clim as i128) as f64) / 10.0
                } else {
                    0.0
                };
                BudgetCategoryAllocation {
                    id: cid_row,
                    category_id: cat_id,
                    category_name: cname,
                    limit_minor: clim,
                    spent_minor: cspent,
                    utilization_pct: cu,
                }
            })
            .collect();

        out.push(FinanceBudgetRecord {
            id,
            name,
            period_type,
            period_key,
            start_date,
            end_date,
            overall_limit_minor,
            actual_spent_minor,
            remaining_minor,
            utilization_pct: (util_bps as f64) / 10.0,
            overspent: overall_limit_minor > 0 && actual_spent_minor > overall_limit_minor,
            currency,
            categories: cats,
        });
    }
    Ok(out)
}

pub fn create_savings_goal(
    conn: &Connection,
    name: &str,
    category: &str,
    target_decimal: &str,
    monthly_target_decimal: &str,
    target_date: Option<&str>,
    linked_account_id: Option<&str>,
    linked_goal_id: Option<&str>,
) -> Result<SavingsGoalRecord, String> {
    let target_minor = parse_decimal_to_minor(target_decimal, false)?;
    if target_minor <= 0 {
        return Err("Savings target must be positive".to_string());
    }
    let monthly_minor = if monthly_target_decimal.trim().is_empty() {
        0
    } else {
        parse_decimal_to_minor(monthly_target_decimal, false)?
    };
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO savings_goals (id, name, category, target_amount_minor, current_saved_minor, monthly_target_minor, currency, target_date, linked_account_id, linked_goal_id, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6, ?7, ?8, ?9, 'active', ?10, ?10)",
        params![
            id,
            name.trim(),
            category.trim(),
            target_minor,
            monthly_minor,
            get_default_currency(conn),
            target_date.map(str::trim).filter(|s| !s.is_empty()),
            linked_account_id.map(str::trim).filter(|s| !s.is_empty()),
            linked_goal_id.map(str::trim).filter(|s| !s.is_empty()),
            now
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(list_savings_goals(conn)?.into_iter().find(|s| s.id == id).unwrap())
}

pub fn add_savings_contribution(
    conn: &mut Connection,
    savings_goal_id: &str,
    amount_decimal: &str,
    linked_tx_id: Option<&str>,
    confirm_contribution: bool,
    notes: &str,
) -> Result<SavingsGoalRecord, String> {
    if !confirm_contribution && linked_tx_id.is_none() {
        return Err("Explicit user confirmation is required to record a manual savings contribution.".to_string());
    }
    let amt = parse_decimal_to_minor(amount_decimal, false)?;
    if amt <= 0 {
        return Err("Contribution amount must be positive".to_string());
    }
    let now = now_iso();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO savings_contributions (id, savings_goal_id, amount_minor, contributed_at, linked_tx_id, confirmed_by_user, notes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?4)",
        params![
            Uuid::new_v4().to_string(),
            savings_goal_id.trim(),
            amt,
            now,
            linked_tx_id.map(str::trim).filter(|s| !s.is_empty()),
            notes.trim()
        ],
    )
    .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE savings_goals
         SET current_saved_minor = current_saved_minor + ?1,
             status = CASE WHEN current_saved_minor + ?1 >= target_amount_minor THEN 'completed' ELSE status END,
             updated_at = ?2
         WHERE id = ?3",
        params![amt, now, savings_goal_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    list_savings_goals(conn)?.into_iter().find(|s| s.id == savings_goal_id.trim()).ok_or_else(|| "Savings goal not found".to_string())
}

pub fn list_savings_goals(conn: &Connection) -> Result<Vec<SavingsGoalRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, name, category, target_amount_minor, current_saved_minor, monthly_target_minor, currency, target_date, linked_account_id, linked_goal_id, status FROM savings_goals ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            let tgt: i64 = r.get(3)?;
            let cur: i64 = r.get(4)?;
            let pct = if tgt > 0 {
                (((cur as i128 * 1000) / tgt as i128).clamp(0, 1000) as f64) / 10.0
            } else {
                0.0
            };
            Ok(SavingsGoalRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                category: r.get(2)?,
                target_amount_minor: tgt,
                current_saved_minor: cur,
                monthly_target_minor: r.get(5)?,
                progress_pct: pct,
                currency: r.get(6)?,
                target_date: r.get(7)?,
                linked_account_id: r.get(8)?,
                linked_goal_id: r.get(9)?,
                status: r.get(10)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn create_debt(
    conn: &Connection,
    name: &str,
    debt_type: &str,
    lender: &str,
    principal_decimal: &str,
    outstanding_decimal: &str,
    interest_rate_bps: Option<i64>,
    emi_decimal: Option<&str>,
    due_day: Option<i64>,
    linked_project_id: Option<&str>,
) -> Result<DebtRecord, String> {
    let principal_minor = parse_decimal_to_minor(principal_decimal, false)?;
    let outstanding_minor = parse_decimal_to_minor(outstanding_decimal, false)?;
    let emi_minor = match emi_decimal.map(str::trim).filter(|s| !s.is_empty()) {
        Some(e) => Some(parse_decimal_to_minor(e, false)?),
        None => None,
    };
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO debts (id, name, debt_type, lender, principal_minor, outstanding_minor, interest_rate_bps, emi_minor, due_day_of_month, start_date, end_date, currency, linked_project_id, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL, ?11, ?12, 'active', ?10, ?10)",
        params![
            id,
            name.trim(),
            debt_type.trim().to_lowercase(),
            lender.trim(),
            principal_minor,
            outstanding_minor,
            interest_rate_bps,
            emi_minor,
            due_day,
            now,
            get_default_currency(conn),
            linked_project_id.map(str::trim).filter(|s| !s.is_empty()),
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(list_debts(conn)?.into_iter().find(|d| d.id == id).unwrap())
}

pub fn record_debt_payment(
    conn: &mut Connection,
    debt_id: &str,
    amount_decimal: &str,
    notes: &str,
) -> Result<DebtRecord, String> {
    let amt = parse_decimal_to_minor(amount_decimal, false)?;
    if amt <= 0 {
        return Err("Payment amount must be positive".to_string());
    }
    let (out_minor, rate_bps): (i64, Option<i64>) = conn
        .query_row(
            "SELECT outstanding_minor, interest_rate_bps FROM debts WHERE id = ?1",
            params![debt_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| format!("Debt not found: {e}"))?;

    // Compute exact integer-rounded monthly interest ONLY if interest_rate_bps is genuinely stored
    let interest_comp: i64 = match rate_bps {
        Some(bps) if bps > 0 => ((out_minor as i128 * bps as i128) / 120_000) as i64,
        _ => 0,
    };
    let principal_comp = (amt - interest_comp).max(0);
    let new_out = (out_minor - principal_comp.min(amt)).max(0);
    let now = now_iso();

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO debt_payments (id, debt_id, amount_minor, principal_component_minor, interest_component_minor, paid_at, linked_tx_id, notes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?6)",
        params![Uuid::new_v4().to_string(), debt_id.trim(), amt, principal_comp, interest_comp, now, notes.trim()],
    )
    .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE debts SET outstanding_minor = ?1, status = CASE WHEN ?1 = 0 THEN 'paid_off' ELSE status END, updated_at = ?2 WHERE id = ?3",
        params![new_out, now, debt_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    list_debts(conn)?.into_iter().find(|d| d.id == debt_id.trim()).ok_or_else(|| "Debt not found".to_string())
}

pub fn list_debts(conn: &Connection) -> Result<Vec<DebtRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, name, debt_type, lender, principal_minor, outstanding_minor, interest_rate_bps, emi_minor, due_day_of_month, currency, linked_project_id, status FROM debts ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            let p: i64 = r.get(4)?;
            let o: i64 = r.get(5)?;
            let paid_pct = if p > 0 {
                ((((p - o).max(0) as i128 * 1000) / p as i128).clamp(0, 1000) as f64) / 10.0
            } else {
                0.0
            };
            Ok(DebtRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                debt_type: r.get(2)?,
                lender: r.get(3)?,
                principal_minor: p,
                outstanding_minor: o,
                paid_pct,
                interest_rate_bps: r.get(6)?,
                emi_minor: r.get(7)?,
                due_day_of_month: r.get(8)?,
                currency: r.get(9)?,
                linked_project_id: r.get(10)?,
                status: r.get(11)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn create_recurring_rule(
    conn: &Connection,
    title: &str,
    tx_type: &str,
    amount_decimal: &str,
    account_id: &str,
    to_account_id: Option<&str>,
    category_id: Option<&str>,
    frequency: &str,
    next_due_date: &str,
) -> Result<RecurringRuleRecord, String> {
    let amt = parse_decimal_to_minor(amount_decimal, false)?;
    let due = validate_ymd(next_due_date)?;
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO recurring_transactions (id, title, tx_type, amount_minor, currency, account_id, to_account_id, category_id, frequency, next_due_date, last_posted_date, status, require_confirmation, missed_count, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL, 'active', 1, 0, ?11, ?11)",
        params![
            id,
            title.trim(),
            tx_type.trim().to_lowercase(),
            amt,
            get_default_currency(conn),
            account_id.trim(),
            to_account_id.map(str::trim).filter(|s| !s.is_empty()),
            category_id.map(str::trim).filter(|s| !s.is_empty()),
            frequency.trim().to_lowercase(),
            due,
            now
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(list_recurring_rules(conn)?.into_iter().find(|r| r.id == id).unwrap())
}

pub fn list_recurring_rules(conn: &Connection) -> Result<Vec<RecurringRuleRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, title, tx_type, amount_minor, currency, account_id, to_account_id, category_id, frequency, next_due_date, last_posted_date, status, require_confirmation, missed_count FROM recurring_transactions ORDER BY next_due_date ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(RecurringRuleRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                tx_type: r.get(2)?,
                amount_minor: r.get(3)?,
                currency: r.get(4)?,
                account_id: r.get(5)?,
                to_account_id: r.get(6)?,
                category_id: r.get(7)?,
                frequency: r.get(8)?,
                next_due_date: r.get(9)?,
                last_posted_date: r.get(10)?,
                status: r.get(11)?,
                require_confirmation: r.get::<_, i64>(12)? != 0,
                missed_count: r.get(13)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn toggle_recurring_rule_status(conn: &Connection, rule_id: &str, status: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE recurring_transactions SET status = ?1, updated_at = ?2 WHERE id = ?3",
        params![if status == "paused" { "paused" } else { "active" }, now_iso(), rule_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Posts one scheduled occurrence ONLY on explicit confirmation (`confirm_post == true`),
/// prevents duplicate posting on the same due date, and advances `next_due_date`.
pub fn post_recurring_occurrence(
    conn: &Connection,
    rule_id: &str,
    confirm_post: bool,
) -> Result<FinanceTransactionRecord, String> {
    if !confirm_post {
        return Err("Confirmation required before posting a recurring transaction.".to_string());
    }
    let rule = list_recurring_rules(conn)?
        .into_iter()
        .find(|r| r.id == rule_id.trim())
        .ok_or_else(|| "Recurring rule not found".to_string())?;
    if rule.status == "paused" {
        return Err("Paused recurring rules cannot post until resumed.".to_string());
    }
    if rule.last_posted_date.as_deref() == Some(rule.next_due_date.as_str()) {
        return Err("DUPLICATE_RECURRING: This due occurrence was already posted.".to_string());
    }

    let dec_str = format!("{}.{:02}", rule.amount_minor / 100, rule.amount_minor % 100);
    let posted_tx = create_transaction(
        conn,
        None,
        CreateTransactionInput {
            tx_type: rule.tx_type.clone(),
            title: rule.title.clone(),
            amount_decimal: dec_str,
            currency: Some(rule.currency.clone()),
            tx_date: rule.next_due_date.clone(),
            account_id: rule.account_id.clone(),
            to_account_id: rule.to_account_id.clone(),
            category_id: rule.category_id.clone(),
            payment_method: Some("recurring".to_string()),
            description: Some("Confirmed recurring entry".to_string()),
            tags_csv: Some("recurring".to_string()),
            notes: None,
            receipt_path: None,
            allow_duplicate: Some(false),
        },
    )?;

    let cur_d = NaiveDate::parse_from_str(&rule.next_due_date, "%Y-%m-%d").unwrap();
    let next_d = match rule.frequency.as_str() {
        "daily" => cur_d + Duration::days(1),
        "weekly" => cur_d + Duration::days(7),
        "yearly" => cur_d.with_year(cur_d.year() + 1).unwrap_or(cur_d + Duration::days(365)),
        _ => cur_d + Duration::days(30),
    };
    conn.execute(
        "UPDATE recurring_transactions SET last_posted_date = ?1, next_due_date = ?2, updated_at = ?3 WHERE id = ?4",
        params![rule.next_due_date, next_d.format("%Y-%m-%d").to_string(), now_iso(), rule.id],
    )
    .map_err(|e| e.to_string())?;
    Ok(posted_tx)
}

// ================================ CSV IMPORT / EXPORT ================================

pub fn preview_csv_transactions(
    conn: &Connection,
    csv_text: &str,
    default_account_id: &str,
) -> Vec<CsvPreviewRow> {
    let mut rows = Vec::new();
    for (idx, line) in csv_text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || (idx == 0 && trimmed.to_lowercase().starts_with("date,")) {
            continue;
        }
        let cols: Vec<&str> = trimmed.split(',').map(str::trim).collect();
        if cols.len() < 4 {
            rows.push(CsvPreviewRow {
                line_number: idx + 1,
                tx_date: "".to_string(),
                tx_type: "".to_string(),
                title: trimmed.to_string(),
                amount_minor: 0,
                category_name: "".to_string(),
                is_duplicate: false,
                error: Some("Expected at least 4 columns: date,type,title,amount[,category]".to_string()),
            });
            continue;
        }
        let date_res = validate_ymd(cols[0]);
        let tt = cols[1].to_lowercase();
        let title = cols[2].to_string();
        let amt_res = parse_decimal_to_minor(cols[3], false);
        let cat = cols.get(4).copied().unwrap_or("Other Expenses").to_string();

        let err = if let Err(e) = &date_res {
            Some(e.clone())
        } else if !matches!(tt.as_str(), "income" | "expense") {
            Some("CSV type must be income or expense".to_string())
        } else if title.trim().is_empty() {
            Some("Empty title".to_string())
        } else if let Err(e) = &amt_res {
            Some(e.clone())
        } else if amt_res.as_ref().copied().unwrap_or(0) <= 0 {
            Some("Amount must be > 0".to_string())
        } else {
            None
        };

        let amt_val = amt_res.unwrap_or(0);
        let d_val = date_res.unwrap_or_default();
        let is_dup = if err.is_none() {
            let dh = compute_tx_dup_hash(&d_val, &tt, amt_val, default_account_id, &title);
            conn.query_row(
                "SELECT COUNT(*) FROM finance_transactions WHERE duplicate_hash = ?1 AND deleted_at IS NULL",
                params![dh],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
                > 0
        } else {
            false
        };

        rows.push(CsvPreviewRow {
            line_number: idx + 1,
            tx_date: d_val,
            tx_type: tt,
            title,
            amount_minor: amt_val,
            category_name: cat,
            is_duplicate: is_dup,
            error: err,
        });
    }
    rows
}

pub fn commit_csv_import(
    conn: &Connection,
    csv_text: &str,
    default_account_id: &str,
    confirm_import: bool,
) -> Result<CsvImportReport, String> {
    if !confirm_import {
        return Err("Confirm CSV import after reviewing preview.".to_string());
    }
    let preview = preview_csv_transactions(conn, csv_text, default_account_id);
    let mut imported_count = 0usize;
    let mut skipped_duplicates = 0usize;
    let mut error_count = 0usize;

    for row in preview {
        if row.error.is_some() {
            error_count += 1;
            continue;
        }
        if row.is_duplicate {
            skipped_duplicates += 1;
            continue;
        }
        let cat_id: Option<String> = conn
            .query_row(
                "SELECT id FROM finance_categories WHERE LOWER(name) = LOWER(?1) AND category_type = ?2 LIMIT 1",
                params![row.category_name, row.tx_type],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        let dec = format!("{}.{:02}", row.amount_minor / 100, row.amount_minor % 100);
        create_transaction(
            conn,
            None,
            CreateTransactionInput {
                tx_type: row.tx_type,
                title: row.title,
                amount_decimal: dec,
                currency: None,
                tx_date: row.tx_date,
                account_id: default_account_id.to_string(),
                to_account_id: None,
                category_id: cat_id,
                payment_method: Some("csv-import".to_string()),
                description: None,
                tags_csv: Some("imported".to_string()),
                notes: None,
                receipt_path: None,
                allow_duplicate: Some(false),
            },
        )?;
        imported_count += 1;
    }

    Ok(CsvImportReport {
        imported_count,
        skipped_duplicates,
        error_count,
    })
}

pub fn export_transactions_csv(conn: &Connection, start_date: Option<&str>, end_date: Option<&str>) -> Result<String, String> {
    let txs = search_transactions(
        conn,
        &TransactionFilter {
            query: None,
            tx_type: None,
            account_id: None,
            category_id: None,
            start_date: start_date.map(str::to_string),
            end_date: end_date.map(str::to_string),
            limit: Some(200),
            offset: Some(0),
        },
    )?;
    let mut lines = vec!["date,type,title,amount,currency,account,category".to_string()];
    for t in txs {
        let dec = format!("{}.{:02}", t.amount_minor / 100, t.amount_minor % 100);
        lines.push(format!(
            "{},{},\"{}\",{},{},\"{}\",\"{}\"",
            t.tx_date,
            t.tx_type,
            t.title.replace('"', "'"),
            dec,
            t.currency,
            t.account_name.replace('"', "'"),
            t.category_name.unwrap_or_default().replace('"', "'")
        ));
    }
    Ok(lines.join("\n"))
}

// ================================ DASHBOARD & REPORTS ================================

pub fn get_finance_dashboard(conn: &Connection, month_key: &str) -> Result<FinanceDashboardData, String> {
    let cur = get_default_currency(conn);
    let m_prefix = if month_key.trim().len() >= 7 {
        month_key.trim()[..7].to_string()
    } else {
        chrono::Utc::now().format("%Y-%m").to_string()
    };
    let like_pat = format!("{m_prefix}%");

    let total_income_minor: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_minor), 0) FROM finance_transactions WHERE deleted_at IS NULL AND tx_type = 'income' AND tx_date LIKE ?1",
            params![like_pat],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let total_expenses_minor: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_minor), 0) FROM finance_transactions WHERE deleted_at IS NULL AND tx_type = 'expense' AND tx_date LIKE ?1",
            params![like_pat],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let net_cash_flow_minor = total_income_minor - total_expenses_minor;

    let accounts = list_accounts(conn, false)?;
    let cash_balance_minor: i64 = accounts
        .iter()
        .filter(|a| a.account_type == "cash" || a.account_type == "wallet")
        .map(|a| a.current_balance_minor)
        .sum();
    let account_balance_total_minor: i64 = accounts.iter().map(|a| a.current_balance_minor).sum();
    let total_savings_minor: i64 = list_savings_goals(conn)?
        .into_iter()
        .map(|s| s.current_saved_minor)
        .sum();
    let total_debt_outstanding_minor: i64 = list_debts(conn)?
        .into_iter()
        .map(|d| d.outstanding_minor)
        .sum();
    let net_worth_minor = account_balance_total_minor - total_debt_outstanding_minor;

    let mut cstmt = conn
        .prepare(
            "SELECT COALESCE(fc.name, 'Uncategorized'), SUM(ft.amount_minor)
             FROM finance_transactions ft
             LEFT JOIN finance_categories fc ON fc.id = ft.category_id
             WHERE ft.deleted_at IS NULL AND ft.tx_type = 'expense' AND ft.tx_date LIKE ?1
             GROUP BY COALESCE(fc.name, 'Uncategorized')
             ORDER BY SUM(ft.amount_minor) DESC",
        )
        .map_err(|e| e.to_string())?;
    let category_spending = cstmt
        .query_map(params![like_pat], |r| {
            Ok(CategorySpendItem {
                category_name: r.get(0)?,
                spent_minor: r.get(1)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let mut mstmt = conn
        .prepare(
            "SELECT SUBSTR(tx_date, 1, 7) AS mo,
                    SUM(CASE WHEN tx_type = 'income' THEN amount_minor ELSE 0 END),
                    SUM(CASE WHEN tx_type = 'expense' THEN amount_minor ELSE 0 END)
             FROM finance_transactions
             WHERE deleted_at IS NULL AND tx_type IN ('income', 'expense')
             GROUP BY mo ORDER BY mo DESC LIMIT 6",
        )
        .map_err(|e| e.to_string())?;
    let monthly_cash_flow = mstmt
        .query_map([], |r| {
            let inc: i64 = r.get(1)?;
            let exp: i64 = r.get(2)?;
            Ok(MonthlyCashFlowPoint {
                month: r.get(0)?,
                income_minor: inc,
                expense_minor: exp,
                net_minor: inc - exp,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    Ok(FinanceDashboardData {
        currency: cur,
        month_key: m_prefix,
        total_income_minor,
        total_expenses_minor,
        net_cash_flow_minor,
        cash_balance_minor,
        account_balance_total_minor,
        total_savings_minor,
        total_debt_outstanding_minor,
        net_worth_minor,
        category_spending,
        monthly_cash_flow,
        accounts,
        budgets: list_budgets(conn)?,
        upcoming_recurring: list_recurring_rules(conn)?,
    })
}
