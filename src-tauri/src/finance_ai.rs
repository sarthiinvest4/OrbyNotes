use crate::finance_engine::{format_minor_units, get_finance_dashboard};
use crate::rag_engine::call_local_ollama_chat;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::AtomicBool;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FinanceAiInsightResponse {
    pub month_key: String,
    pub analysis_markdown: String,
    pub calculation_basis: Vec<String>,
    pub disclaimer: String,
}

/// On-demand local Ollama financial summary over exact SQLite totals.
/// Never executes transactions, modifies budgets/accounts, invents balances,
/// or gives investment guarantees / personalized investment advice.
pub async fn analyze_finances_with_ai(
    db_path: &Path,
    ollama_url: &str,
    chat_model: &str,
    month_key: &str,
    user_question: &str,
    cancel_flag: &AtomicBool,
) -> Result<FinanceAiInsightResponse, String> {
    let (resolved_month, basis_lines, prompt_ctx) = {
        let conn = Connection::open(db_path).map_err(|e| format!("DB open failed: {e}"))?;
        let dash = get_finance_dashboard(&conn, month_key)?;
        let cur = &dash.currency;

        let mut basis = vec![
            format!("Month: {}", dash.month_key),
            format!("Verified Income: {}", format_minor_units(dash.total_income_minor, cur)),
            format!("Verified Expenses (excluding transfers): {}", format_minor_units(dash.total_expenses_minor, cur)),
            format!("Net Cash Flow: {}", format_minor_units(dash.net_cash_flow_minor, cur)),
            format!("Account Balance Total: {}", format_minor_units(dash.account_balance_total_minor, cur)),
            format!("Savings Tracked: {}", format_minor_units(dash.total_savings_minor, cur)),
            format!("Debt Outstanding: {}", format_minor_units(dash.total_debt_outstanding_minor, cur)),
        ];

        for cs in dash.category_spending.iter().take(6) {
            basis.push(format!("Category [{}]: {}", cs.category_name, format_minor_units(cs.spent_minor, cur)));
        }
        for b in dash.budgets.iter().take(4) {
            basis.push(format!(
                "Budget [{}]: {} / {} ({:.1}%, overspent={})",
                b.name,
                format_minor_units(b.actual_spent_minor, cur),
                format_minor_units(b.overall_limit_minor, cur),
                b.utilization_pct,
                b.overspent
            ));
        }
        for m in dash.monthly_cash_flow.iter().take(4) {
            basis.push(format!(
                "Monthly History [{}]: Income {} vs Expense {}",
                m.month,
                format_minor_units(m.income_minor, cur),
                format_minor_units(m.expense_minor, cur)
            ));
        }

        let ctx = basis.join("\n");
        (dash.month_key, basis, ctx)
    };

    let q = if user_question.trim().is_empty() {
        "Summarize my monthly expenses, cash flow, budget overruns, recurring obligations, and practical general savings opportunities."
    } else {
        user_question.trim()
    };

    let sys = "You are OrbyNotes Local AI Finance Assistant operating completely offline.\n\
        RULES:\n\
        1. Base EVERY figure strictly on the verified database summary provided; show exact calculation basis.\n\
        2. NEVER invent transactions, balances, or guaranteed investment returns, and NEVER give personalized investment instructions.\n\
        3. Explicitly state that suggestions are informational estimates requiring user review before editing budgets or accounts.";

    let reply = call_local_ollama_chat(
        ollama_url,
        chat_model,
        vec![
            serde_json::json!({ "role": "system", "content": sys }),
            serde_json::json!({ "role": "user", "content": format!("VERIFIED LEDGER TOTALS:\n{prompt_ctx}\n\nQUESTION: {q}") }),
        ],
        cancel_flag,
    )
    .await?;

    Ok(FinanceAiInsightResponse {
        month_key: resolved_month,
        analysis_markdown: reply,
        calculation_basis: basis_lines,
        disclaimer: "Informational local analysis only — not financial/investment advice. Does not execute transactions or alter budgets.".to_string(),
    })
}
