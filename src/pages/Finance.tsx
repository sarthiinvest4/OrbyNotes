import React, { useCallback, useEffect, useState } from "react";
import {
  ArrowLeftRight,
  BarChart3,
  CreditCard,
  Download,
  Landmark,
  LayoutDashboard,
  Lock,
  PiggyBank,
  Plus,
  RefreshCw,
  Repeat,
  Shield,
  Trash2,
  Unlock,
  Upload,
  Wallet,
} from "lucide-react";
import { FinancePanels, formatMinor } from "../components/FinancePanels";
import {
  isTauriRuntime,
  tauriApi,
  type CsvPreviewRow,
  type DebtRecord,
  type FinanceAccountRecord,
  type FinanceBudgetRecord,
  type FinanceCategoryRecord,
  type FinanceDashboardData,
  type FinanceLockStatus,
  type FinanceTransactionRecord,
  type GoalRecord,
  type ProjectRecord,
  type RecurringRuleRecord,
  type SavingsGoalRecord,
} from "../services/tauri";

type FinTab =
  | "dashboard"
  | "accounts"
  | "transactions"
  | "budgets"
  | "savings"
  | "debts"
  | "recurring"
  | "reports";

export const Finance: React.FC = () => {
  const [tab, setTab] = useState<FinTab>("dashboard");
  const [uiLang, setUiLang] = useState<"en" | "hi">("en");
  const [monthKey, setMonthKey] = useState(() => new Date().toISOString().slice(0, 7));
  const [banner, setBanner] = useState<{ type: "ok" | "err" | "warn"; text: string } | null>(null);

  // Finance Lock State
  const [lockStatus, setLockStatus] = useState<FinanceLockStatus | null>(null);
  const [unlocked, setUnlocked] = useState(false);
  const [pinInput, setPinInput] = useState("");
  const [newPin, setNewPin] = useState("");
  const [curPin, setCurPin] = useState("");

  // Core Data
  const [dashboard, setDashboard] = useState<FinanceDashboardData | null>(null);
  const [accounts, setAccounts] = useState<FinanceAccountRecord[]>([]);
  const [categories, setCategories] = useState<FinanceCategoryRecord[]>([]);
  const [transactions, setTransactions] = useState<FinanceTransactionRecord[]>([]);
  const [budgets, setBudgets] = useState<FinanceBudgetRecord[]>([]);
  const [savings, setSavings] = useState<SavingsGoalRecord[]>([]);
  const [debts, setDebts] = useState<DebtRecord[]>([]);
  const [recurring, setRecurring] = useState<RecurringRuleRecord[]>([]);
  const [prodGoals, setProdGoals] = useState<GoalRecord[]>([]);
  const [prodProjects, setProdProjects] = useState<ProjectRecord[]>([]);

  // Account Form
  const [aName, setAName] = useState("");
  const [aType, setAType] = useState("savings");
  const [aOpen, setAOpen] = useState("0.00");
  const [aInst, setAInst] = useState("");

  // Transaction Form & Filters
  const [txType, setTxType] = useState<"expense" | "income" | "transfer">("expense");
  const [txTitle, setTxTitle] = useState("");
  const [txAmount, setTxAmount] = useState("");
  const [txDate, setTxDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [txAccId, setTxAccId] = useState("");
  const [txToAccId, setTxToAccId] = useState("");
  const [txCatId, setTxCatId] = useState("");
  const [txMethod, setTxMethod] = useState("UPI");
  const [txTags, setTxTags] = useState("");
  const [txDesc, setTxDesc] = useState("");

  const [fQuery, setFQuery] = useState("");
  const [fType, setFType] = useState("");
  const [fAcc, setFAcc] = useState("");
  const [newCatName, setNewCatName] = useState("");
  const [newCatType, setNewCatType] = useState("expense");

  // CSV Import Preview
  const [csvText, setCsvText] = useState("");
  const [csvPreview, setCsvPreview] = useState<CsvPreviewRow[] | null>(null);

  const loadFinanceData = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const lstat = await tauriApi.finGetLockStatus();
      setLockStatus(lstat);
      if (lstat.lock_enabled && !unlocked) {
        return;
      }
      setUnlocked(true);
      const [dash, accs, cats, txs, bgs, sgs, dbs, recs, pGoals, pProjs] = await Promise.all([
        tauriApi.finGetDashboard(monthKey),
        tauriApi.finListAccounts(true),
        tauriApi.finListCategories(),
        tauriApi.finSearchTransactions({
          query: fQuery || null,
          tx_type: fType || null,
          account_id: fAcc || null,
          limit: 80,
          offset: 0,
        }),
        tauriApi.finListBudgets(),
        tauriApi.finListSavingsGoals(),
        tauriApi.finListDebts(),
        tauriApi.finListRecurringRules(),
        tauriApi.prodListGoals().catch(() => []),
        tauriApi.prodListProjects().catch(() => []),
      ]);
      setDashboard(dash);
      setAccounts(accs);
      if (!txAccId && accs[0]) setTxAccId(accs[0].id);
      setCategories(cats);
      setTransactions(txs);
      setBudgets(bgs);
      setSavings(sgs);
      setDebts(dbs);
      setRecurring(recs);
      setProdGoals(pGoals);
      setProdProjects(pProjs);
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    }
  }, [monthKey, unlocked, fQuery, fType, fAcc, txAccId]);

  useEffect(() => {
    void loadFinanceData();
  }, [loadFinanceData]);

  // PIN Lock Gate
  if (lockStatus?.lock_enabled && !unlocked) {
    return (
      <div className="content-scroll" style={{ display: "flex", justifyContent: "center", alignItems: "center" }}>
        <div className="card" style={{ width: 380, gap: 12 }}>
          <div className="card-title"><Lock size={17} color="#38bdf8" /> Finance Vault Locked</div>
          <div style={{ fontSize: 12, color: "#94a3b8" }}>
            Enter your local Finance PIN to view accounts, balances, and transactions.
          </div>
          <input
            type="password"
            className="input-control"
            placeholder="Enter Finance PIN..."
            value={pinInput}
            onChange={(e) => setPinInput(e.target.value)}
            onKeyDown={async (e) => {
              if (e.key === "Enter") {
                const ok = await tauriApi.finVerifyLock(pinInput);
                if (ok) {
                  setPinInput("");
                  setUnlocked(true);
                  setBanner(null);
                } else {
                  setBanner({ type: "err", text: "Incorrect PIN." });
                }
              }
            }}
          />
          {banner && <div className="banner-notice banner-err">{banner.text}</div>}
          <button
            type="button"
            className="btn btn-primary"
            onClick={async () => {
              const ok = await tauriApi.finVerifyLock(pinInput);
              if (ok) {
                setPinInput("");
                setUnlocked(true);
                setBanner(null);
              } else {
                setBanner({ type: "err", text: "Incorrect PIN." });
              }
            }}
          >
            <Unlock size={14} /> Unlock Finance
          </button>
        </div>
      </div>
    );
  }

  const currency = lockStatus?.default_currency ?? dashboard?.currency ?? "INR";

  const labels: Record<FinTab, string> = {
    dashboard: uiLang === "hi" ? "वित्त डैशबोर्ड" : "Dashboard",
    accounts: uiLang === "hi" ? "खाते" : "Accounts",
    transactions: uiLang === "hi" ? "लेन-देन" : "Transactions",
    budgets: uiLang === "hi" ? "बजट" : "Budgets",
    savings: uiLang === "hi" ? "बचत" : "Savings",
    debts: uiLang === "hi" ? "ऋण" : "Debts",
    recurring: uiLang === "hi" ? "आवर्ती भुगतान" : "Recurring",
    reports: uiLang === "hi" ? "रिपोर्ट व AI" : "Reports & AI",
  };

  return (
    <div className="content-scroll" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      {/* Header & Controls */}
      <div className="card" style={{ gap: 10 }}>
        <div className="card-head">
          <div className="card-title">
            <Landmark size={17} color="#38bdf8" />
            <span>OrbyNotes — Personal Finance &amp; Budgeting (Phase 8 · Exact Minor Units)</span>
          </div>
          <div style={{ display: "flex", gap: 6, flexWrap: "wrap", alignItems: "center" }}>
            <input type="month" className="input-control" value={monthKey} onChange={(e) => setMonthKey(e.target.value)} />
            <select
              className="input-control"
              value={currency}
              onChange={async (e) => {
                await tauriApi.finSetDefaultCurrency(e.target.value);
                await loadFinanceData();
              }}
              aria-label="Default currency"
            >
              <option value="INR">INR (₹)</option>
              <option value="USD">USD ($)</option>
              <option value="EUR">EUR (€)</option>
              <option value="GBP">GBP (£)</option>
            </select>
            <select className="input-control" value={uiLang} onChange={(e) => setUiLang(e.target.value as "en" | "hi")}>
              <option value="en">UI: English</option>
              <option value="hi">UI: हिन्दी</option>
            </select>
            {lockStatus?.lock_enabled && (
              <button type="button" className="btn btn-sm" onClick={() => setUnlocked(false)}>
                <Lock size={12} /> Lock Now
              </button>
            )}
            <button type="button" className="btn btn-sm" onClick={() => void loadFinanceData()}>
              <RefreshCw size={13} />
            </button>
          </div>
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
          {(
            [
              ["dashboard", labels.dashboard, LayoutDashboard],
              ["accounts", labels.accounts, Landmark],
              ["transactions", labels.transactions, ArrowLeftRight],
              ["budgets", labels.budgets, Wallet],
              ["savings", labels.savings, PiggyBank],
              ["debts", labels.debts, CreditCard],
              ["recurring", labels.recurring, Repeat],
              ["reports", labels.reports, BarChart3],
            ] as const
          ).map(([id, lbl, Icon]) => (
            <button key={id} type="button" className={`btn btn-sm ${tab === id ? "btn-primary" : ""}`} onClick={() => setTab(id as FinTab)}>
              <Icon size={13} /> {lbl}
            </button>
          ))}
        </div>

        {banner && (
          <div className={`banner-notice ${banner.type === "ok" ? "banner-ok" : banner.type === "warn" ? "banner-warn" : "banner-err"}`}>
            {banner.text}
          </div>
        )}
      </div>

      {/* TAB 1: DASHBOARD */}
      {tab === "dashboard" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="grid-cards">
            <div className="card">
              <div className="card-title">Monthly Cash Flow ({monthKey})</div>
              <div className="card-body">
                <div>Total Income: <strong style={{ color: "#34d399" }}>{formatMinor(dashboard?.total_income_minor ?? 0, currency)}</strong></div>
                <div>Total Expenses: <strong style={{ color: "#f87171" }}>{formatMinor(dashboard?.total_expenses_minor ?? 0, currency)}</strong></div>
                <div>Net Cash Flow: <strong>{formatMinor(dashboard?.net_cash_flow_minor ?? 0, currency)}</strong></div>
              </div>
            </div>
            <div className="card">
              <div className="card-title">Balances (Clearly Distinguished)</div>
              <div className="card-body">
                <div>Cash &amp; Wallet Balance: <strong>{formatMinor(dashboard?.cash_balance_minor ?? 0, currency)}</strong></div>
                <div>Total Account Balances: <strong>{formatMinor(dashboard?.account_balance_total_minor ?? 0, currency)}</strong></div>
                <div>Savings Goals Tracked: <strong>{formatMinor(dashboard?.total_savings_minor ?? 0, currency)}</strong></div>
              </div>
            </div>
            <div className="card">
              <div className="card-title">Debt &amp; Net Worth</div>
              <div className="card-body">
                <div>Outstanding Debt: <strong style={{ color: "#fbbf24" }}>{formatMinor(dashboard?.total_debt_outstanding_minor ?? 0, currency)}</strong></div>
                <div>Estimated Net Worth: <strong>{formatMinor(dashboard?.net_worth_minor ?? 0, currency)}</strong></div>
                <div>Upcoming Recurring Rules: <strong>{dashboard?.upcoming_recurring.length ?? 0}</strong></div>
              </div>
            </div>
          </div>

          <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Active Account Balances</div>
              {(dashboard?.accounts.length ?? 0) === 0 ? (
                <div style={{ fontSize: 12, color: "#94a3b8" }}>Create your first account in Accounts to begin tracking offline.</div>
              ) : (
                dashboard?.accounts.map((a) => (
                  <div key={a.id} style={{ display: "flex", justifyContent: "space-between", fontSize: 12, padding: 6, borderBottom: "1px solid rgba(148,163,184,0.12)" }}>
                    <span><strong>{a.name}</strong> ({a.account_type})</span>
                    <strong>{a.formatted_balance}</strong>
                  </div>
                ))
              )}
            </div>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Budget Utilization</div>
              {(dashboard?.budgets.length ?? 0) === 0 ? (
                <div style={{ fontSize: 12, color: "#94a3b8" }}>No budgets created yet.</div>
              ) : (
                dashboard?.budgets.map((b) => (
                  <div key={b.id} style={{ display: "flex", justifyContent: "space-between", fontSize: 12, padding: 6, borderBottom: "1px solid rgba(148,163,184,0.12)" }}>
                    <span>{b.name}</span>
                    <span style={{ color: b.overspent ? "#f87171" : "#34d399" }}>
                      {formatMinor(b.actual_spent_minor, b.currency)} / {formatMinor(b.overall_limit_minor, b.currency)} ({b.utilization_pct}%)
                    </span>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      )}

      {/* TAB 2: ACCOUNTS & FINANCE LOCK */}
      {tab === "accounts" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="card" style={{ gap: 10 }}>
            <div className="card-title"><Landmark size={15} color="#38bdf8" /> Create Financial Account</div>
            <div style={{ display: "grid", gridTemplateColumns: "1fr 150px 140px 1fr auto", gap: 8 }}>
              <input className="input-control" placeholder="Account name (e.g. SBI Savings, Cash Wallet)..." value={aName} onChange={(e) => setAName(e.target.value)} />
              <select className="input-control" value={aType} onChange={(e) => setAType(e.target.value)}>
                <option value="cash">Cash</option>
                <option value="savings">Savings Account</option>
                <option value="current">Current Account</option>
                <option value="credit_card">Credit Card</option>
                <option value="wallet">Digital Wallet</option>
                <option value="investment">Investment Account</option>
                <option value="custom">Custom Account</option>
              </select>
              <input className="input-control" placeholder="Opening balance" value={aOpen} onChange={(e) => setAOpen(e.target.value)} />
              <input className="input-control" placeholder="Bank / Institution (optional)" value={aInst} onChange={(e) => setAInst(e.target.value)} />
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={async () => {
                  try {
                    await tauriApi.finCreateAccount({
                      name: aName,
                      accountType: aType,
                      currency,
                      openingBalanceDecimal: aOpen,
                      institution: aInst,
                    });
                    setAName("");
                    setAOpen("0.00");
                    setAInst("");
                    await loadFinanceData();
                  } catch (err) {
                    setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                  }
                }}
              >
                <Plus size={12} /> Add Account
              </button>
            </div>
          </div>

          <div className="grid-cards">
            {accounts.map((a) => (
              <div key={a.id} className="card" style={{ gap: 6 }}>
                <div className="card-head">
                  <strong>{a.name}</strong>
                  <span style={{ fontSize: 11, color: "#94a3b8" }}>{a.account_type}{a.is_archived ? " (Archived)" : ""}</span>
                </div>
                <div style={{ fontSize: 18, fontWeight: 700, color: "#38bdf8" }}>{a.formatted_balance}</div>
                <div style={{ fontSize: 11, color: "#94a3b8" }}>{a.institution || "Offline Local Account"}</div>
                <div style={{ display: "flex", gap: 6, marginTop: 4 }}>
                  <button type="button" className="btn btn-sm" onClick={() => { setFAcc(a.id); setTab("transactions"); }}>Ledger</button>
                  <button type="button" className="btn btn-sm" onClick={async () => { await tauriApi.finArchiveAccount(a.id, !a.is_archived); await loadFinanceData(); }}>
                    {a.is_archived ? "Restore" : "Archive"}
                  </button>
                  <button
                    type="button"
                    className="btn btn-danger btn-sm"
                    onClick={async () => {
                      if (window.confirm(`Delete account "${a.name}"? (Blocked if transactions exist)`)) {
                        try {
                          await tauriApi.finDeleteAccount(a.id, true);
                          await loadFinanceData();
                        } catch (err) {
                          setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                        }
                      }
                    }}
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              </div>
            ))}
          </div>

          <div className="card" style={{ gap: 8 }}>
            <div className="card-title"><Shield size={15} color="#38bdf8" /> Optional Application-Level Finance PIN Lock</div>
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
              {lockStatus?.lock_enabled && (
                <input type="password" className="input-control" placeholder="Current PIN" value={curPin} onChange={(e) => setCurPin(e.target.value)} />
              )}
              <input type="password" className="input-control" placeholder="New PIN (4+ chars; blank to disable)" value={newPin} onChange={(e) => setNewPin(e.target.value)} />
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={async () => {
                  try {
                    await tauriApi.finSetLock(curPin || null, newPin || null);
                    setCurPin("");
                    setNewPin("");
                    await loadFinanceData();
                    setBanner({ type: "ok", text: "Updated Finance Lock settings." });
                  } catch (err) {
                    setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                  }
                }}
              >
                {lockStatus?.lock_enabled ? "Update / Disable Lock" : "Enable PIN Lock"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* TAB 3: TRANSACTIONS & CSV IMPORT/EXPORT */}
      {tab === "transactions" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="card" style={{ gap: 8 }}>
            <div className="card-title">Record Transaction (Income, Expense, or Transfer)</div>
            <div style={{ display: "grid", gridTemplateColumns: "110px 1fr 120px 140px 150px 150px auto", gap: 6 }}>
              <select className="input-control" value={txType} onChange={(e) => setTxType(e.target.value as any)}>
                <option value="expense">Expense</option>
                <option value="income">Income</option>
                <option value="transfer">Transfer</option>
              </select>
              <input className="input-control" placeholder="Title (e.g. Groceries, Salary, ATM Transfer)..." value={txTitle} onChange={(e) => setTxTitle(e.target.value)} />
              <input className="input-control" placeholder="0.00" value={txAmount} onChange={(e) => setTxAmount(e.target.value)} />
              <input type="date" className="input-control" value={txDate} onChange={(e) => setTxDate(e.target.value)} />
              <select className="input-control" value={txAccId} onChange={(e) => setTxAccId(e.target.value)}>
                <option value="">From Account...</option>
                {accounts.filter((a) => !a.is_archived).map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
              </select>
              {txType === "transfer" ? (
                <select className="input-control" value={txToAccId} onChange={(e) => setTxToAccId(e.target.value)}>
                  <option value="">To Account...</option>
                  {accounts.filter((a) => !a.is_archived && a.id !== txAccId).map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
                </select>
              ) : (
                <select className="input-control" value={txCatId} onChange={(e) => setTxCatId(e.target.value)}>
                  <option value="">Category...</option>
                  {categories.filter((c) => c.category_type === txType).map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
                </select>
              )}
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={async () => {
                  try {
                    await tauriApi.finCreateTransaction({
                      tx_type: txType,
                      title: txTitle,
                      amount_decimal: txAmount,
                      tx_date: txDate,
                      account_id: txAccId,
                      to_account_id: txType === "transfer" ? txToAccId : null,
                      category_id: txType === "transfer" ? null : txCatId || null,
                      payment_method: txMethod,
                      description: txDesc,
                      tags_csv: txTags,
                    });
                    setTxTitle("");
                    setTxAmount("");
                    setTxDesc("");
                    await loadFinanceData();
                  } catch (err) {
                    setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                  }
                }}
              >
                Save Entry
              </button>
            </div>
            <div style={{ display: "grid", gridTemplateColumns: "140px 1fr 1fr 1fr auto", gap: 6 }}>
              <input className="input-control" placeholder="Method (UPI/Card/Cash)" value={txMethod} onChange={(e) => setTxMethod(e.target.value)} />
              <input className="input-control" placeholder="Tags CSV" value={txTags} onChange={(e) => setTxTags(e.target.value)} />
              <input className="input-control" placeholder="Notes / Description" value={txDesc} onChange={(e) => setTxDesc(e.target.value)} />
              <input className="input-control" placeholder="New custom category..." value={newCatName} onChange={(e) => setNewCatName(e.target.value)} />
              <div style={{ display: "flex", gap: 4 }}>
                <select className="input-control" value={newCatType} onChange={(e) => setNewCatType(e.target.value)}>
                  <option value="expense">Exp Cat</option>
                  <option value="income">Inc Cat</option>
                </select>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    if (!newCatName.trim()) return;
                    await tauriApi.finCreateCategory(newCatName.trim(), newCatType);
                    setNewCatName("");
                    await loadFinanceData();
                  }}
                >
                  +Cat
                </button>
              </div>
            </div>
          </div>

          {/* Search & Export / Import */}
          <div className="card" style={{ gap: 8 }}>
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
              <input className="input-control" style={{ flex: 1 }} placeholder="Search transactions..." value={fQuery} onChange={(e) => setFQuery(e.target.value)} />
              <select className="input-control" value={fType} onChange={(e) => setFType(e.target.value)}>
                <option value="">All Types</option>
                <option value="income">Income</option>
                <option value="expense">Expense</option>
                <option value="transfer">Transfer</option>
              </select>
              <select className="input-control" value={fAcc} onChange={(e) => setFAcc(e.target.value)}>
                <option value="">All Accounts</option>
                {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
              </select>
              <button
                type="button"
                className="btn btn-sm"
                onClick={async () => {
                  const csv = await tauriApi.finExportCsv();
                  const blob = new Blob([csv], { type: "text/csv;charset=utf-8" });
                  const url = URL.createObjectURL(blob);
                  const a = document.createElement("a");
                  a.href = url;
                  a.download = `orbynotes_finance_${monthKey}.csv`;
                  a.click();
                  URL.revokeObjectURL(url);
                }}
              >
                <Download size={12} /> Export CSV
              </button>
            </div>

            {transactions.map((t) => (
              <div key={t.id} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: 8, borderRadius: 8, border: "1px solid rgba(148,163,184,0.16)", background: "#0b1120", fontSize: 12 }}>
                <div>
                  <span style={{ color: t.tx_type === "income" ? "#34d399" : t.tx_type === "expense" ? "#f87171" : "#38bdf8", fontWeight: 700, marginRight: 6 }}>
                    [{t.tx_type.toUpperCase()}]
                  </span>
                  <strong>{t.title}</strong> · {t.account_name}
                  {t.to_account_name ? ` → ${t.to_account_name}` : ""}
                  {t.category_name ? ` · ${t.category_name}` : ""}
                  <div style={{ fontSize: 11, color: "#94a3b8" }}>{t.tx_date} · {t.payment_method}</div>
                </div>
                <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                  <strong>{t.formatted_amount}</strong>
                  <button
                    type="button"
                    className="btn btn-danger btn-sm"
                    onClick={async () => {
                      if (window.confirm(`Delete transaction "${t.title}"?`)) {
                        await tauriApi.finDeleteTransaction(t.id, true);
                        await loadFinanceData();
                      }
                    }}
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              </div>
            ))}

            <div style={{ borderTop: "1px solid rgba(148,163,184,0.16)", paddingTop: 8, display: "flex", flexDirection: "column", gap: 6 }}>
              <strong style={{ fontSize: 12 }}><Upload size={12} style={{ verticalAlign: "middle" }} /> CSV Import (Preview &amp; Duplicate Check Before Importing)</strong>
              <textarea
                className="input-control"
                style={{ minHeight: 65, fontSize: 11 }}
                placeholder="date,type,title,amount,category&#10;2026-12-24,expense,Coffee,120.00,Food"
                value={csvText}
                onChange={(e) => { setCsvText(e.target.value); setCsvPreview(null); }}
              />
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    if (!txAccId || !csvText.trim()) return;
                    const prev = await tauriApi.finPreviewCsv(csvText, txAccId);
                    setCsvPreview(prev);
                  }}
                >
                  Preview CSV
                </button>
                {csvPreview && (
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={async () => {
                      const rep = await tauriApi.finCommitCsv(csvText, txAccId, true);
                      setCsvText("");
                      setCsvPreview(null);
                      await loadFinanceData();
                      setBanner({
                        type: "ok",
                        text: `CSV Imported: ${rep.imported_count}, Skipped Duplicates: ${rep.skipped_duplicates}, Errors: ${rep.error_count}.`,
                      });
                    }}
                  >
                    Confirm Import Valid Rows
                  </button>
                )}
              </div>
              {csvPreview && (
                <div style={{ fontSize: 11.5, color: "#cbd5e1" }}>
                  {csvPreview.map((r) => (
                    <div key={r.line_number}>
                      Line {r.line_number}: {r.tx_date} | {r.title} | {formatMinor(r.amount_minor, currency)} |{" "}
                      {r.error ? <span style={{ color: "#f87171" }}>{r.error}</span> : r.is_duplicate ? <span style={{ color: "#fbbf24" }}>DUPLICATE</span> : <span style={{ color: "#34d399" }}>READY</span>}
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* TABS 4-8: BUDGETS, SAVINGS, DEBTS, RECURRING, REPORTS & AI */}
      {(tab === "budgets" || tab === "savings" || tab === "debts" || tab === "recurring" || tab === "reports") && (
        <FinancePanels
          activeSubTab={tab}
          currency={currency}
          monthKey={monthKey}
          dashboard={dashboard}
          accounts={accounts}
          categories={categories}
          budgets={budgets}
          savings={savings}
          debts={debts}
          recurring={recurring}
          prodGoals={prodGoals}
          prodProjects={prodProjects}
          onRefreshAll={loadFinanceData}
          setBanner={setBanner}
        />
      )}
    </div>
  );
};
