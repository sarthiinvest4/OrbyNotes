import React, { useState } from "react";
import {
  AlertTriangle,
  BarChart3,
  Bot,
  Check,
  CreditCard,
  Pause,
  PiggyBank,
  Play,
  Plus,
  Repeat,
  Sparkles,
  Wallet,
} from "lucide-react";
import {
  tauriApi,
  type DebtRecord,
  type FinanceAccountRecord,
  type FinanceAiInsightResponse,
  type FinanceBudgetRecord,
  type FinanceCategoryRecord,
  type FinanceDashboardData,
  type GoalRecord,
  type ProjectRecord,
  type RecurringRuleRecord,
  type SavingsGoalRecord,
} from "../services/tauri";

export function formatMinor(minor: number, currency: string): string {
  const sym =
    currency === "USD" ? "$" : currency === "EUR" ? "€" : currency === "GBP" ? "£" : "₹";
  const sign = minor < 0 ? "-" : "";
  const abs = Math.abs(minor);
  const whole = Math.floor(abs / 100).toLocaleString("en-IN");
  const frac = String(abs % 100).padStart(2, "0");
  return `${sign}${sym}${whole}.${frac}`;
}

interface FinancePanelsProps {
  activeSubTab: "budgets" | "savings" | "debts" | "recurring" | "reports";
  currency: string;
  monthKey: string;
  dashboard: FinanceDashboardData | null;
  accounts: FinanceAccountRecord[];
  categories: FinanceCategoryRecord[];
  budgets: FinanceBudgetRecord[];
  savings: SavingsGoalRecord[];
  debts: DebtRecord[];
  recurring: RecurringRuleRecord[];
  prodGoals: GoalRecord[];
  prodProjects: ProjectRecord[];
  onRefreshAll: () => Promise<void>;
  setBanner: (b: { type: "ok" | "err" | "warn"; text: string } | null) => void;
}

export const FinancePanels: React.FC<FinancePanelsProps> = ({
  activeSubTab,
  currency,
  monthKey,
  dashboard,
  accounts,
  categories,
  budgets,
  savings,
  debts,
  recurring,
  prodGoals,
  prodProjects,
  onRefreshAll,
  setBanner,
}) => {
  // Budgets
  const [bName, setBName] = useState("");
  const [bType, setBType] = useState("monthly");
  const [bStart, setBStart] = useState(() => `${monthKey}-01`);
  const [bEnd, setBEnd] = useState(() => `${monthKey}-28`);
  const [bLimit, setBLimit] = useState("");
  const [catBudgetId, setCatBudgetId] = useState("");
  const [catId, setCatId] = useState("");
  const [catLimit, setCatLimit] = useState("");

  // Savings
  const [sName, setSName] = useState("");
  const [sCat, setSCat] = useState("Emergency Fund");
  const [sTarget, setSTarget] = useState("");
  const [sMonthly, setSMonthly] = useState("");
  const [sAccId, setSAccId] = useState("");
  const [sGoalId, setSGoalId] = useState("");
  const [contribAmt, setContribAmt] = useState<Record<string, string>>({});

  // Debts
  const [dName, setDName] = useState("");
  const [dType, setDType] = useState("education");
  const [dLender, setDLender] = useState("");
  const [dPrincipal, setDPrincipal] = useState("");
  const [dOut, setDOut] = useState("");
  const [dRatePct, setDRatePct] = useState("");
  const [dEmi, setDEmi] = useState("");
  const [dProjId, setDProjId] = useState("");
  const [payAmt, setPayAmt] = useState<Record<string, string>>({});

  // Recurring
  const [rTitle, setRTitle] = useState("");
  const [rType, setRType] = useState("expense");
  const [rAmt, setRAmt] = useState("");
  const [rAcc, setRAcc] = useState("");
  const [rCat, setRCat] = useState("");
  const [rFreq, setRFreq] = useState("monthly");
  const [rDue, setRDue] = useState(() => new Date().toISOString().slice(0, 10));

  // AI Finance Assistant
  const [aiQ, setAiQ] = useState("");
  const [aiBusy, setAiBusy] = useState(false);
  const [aiResult, setAiResult] = useState<FinanceAiInsightResponse | null>(null);

  if (activeSubTab === "budgets") {
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="card" style={{ gap: 10 }}>
          <div className="card-title"><Wallet size={15} color="#38bdf8" /> Create Budget (Actual Expense Tracking Only — Excludes Transfers)</div>
          <div style={{ display: "grid", gridTemplateColumns: "1fr 120px 140px 140px 130px auto", gap: 6 }}>
            <input className="input-control" placeholder="Budget name..." value={bName} onChange={(e) => setBName(e.target.value)} />
            <select className="input-control" value={bType} onChange={(e) => setBType(e.target.value)}>
              <option value="monthly">Monthly</option>
              <option value="weekly">Weekly</option>
              <option value="custom">Custom</option>
            </select>
            <input type="date" className="input-control" value={bStart} onChange={(e) => setBStart(e.target.value)} />
            <input type="date" className="input-control" value={bEnd} onChange={(e) => setBEnd(e.target.value)} />
            <input className="input-control" placeholder="Limit (e.g. 25000.00)" value={bLimit} onChange={(e) => setBLimit(e.target.value)} />
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={async () => {
                try {
                  await tauriApi.finCreateBudget({
                    name: bName,
                    periodType: bType,
                    startDate: bStart,
                    endDate: bEnd,
                    overallLimitDecimal: bLimit,
                  });
                  setBName("");
                  setBLimit("");
                  await onRefreshAll();
                } catch (err) {
                  setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                }
              }}
            >
              <Plus size={12} /> Create Budget
            </button>
          </div>

          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 140px auto", gap: 6 }}>
            <select className="input-control" value={catBudgetId} onChange={(e) => setCatBudgetId(e.target.value)}>
              <option value="">Allocate to budget...</option>
              {budgets.map((b) => <option key={b.id} value={b.id}>{b.name}</option>)}
            </select>
            <select className="input-control" value={catId} onChange={(e) => setCatId(e.target.value)}>
              <option value="">Expense category...</option>
              {categories.filter((c) => c.category_type === "expense").map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
            </select>
            <input className="input-control" placeholder="Category limit" value={catLimit} onChange={(e) => setCatLimit(e.target.value)} />
            <button
              type="button"
              className="btn btn-sm"
              onClick={async () => {
                if (!catBudgetId || !catId) return;
                await tauriApi.finSetBudgetCategoryLimit(catBudgetId, catId, catLimit);
                setCatLimit("");
                await onRefreshAll();
              }}
            >
              Set Category Limit
            </button>
          </div>
        </div>

        <div className="grid-cards">
          {budgets.map((b) => (
            <div key={b.id} className="card" style={{ gap: 6, borderColor: b.overspent ? "rgba(248,113,113,0.55)" : undefined }}>
              <div className="card-head">
                <strong>{b.name}</strong>
                {b.overspent && (
                  <span style={{ color: "#f87171", fontSize: 11 }}>
                    <AlertTriangle size={12} style={{ verticalAlign: "middle" }} /> Overspent
                  </span>
                )}
              </div>
              <div style={{ fontSize: 12 }}>
                Budget: <strong>{formatMinor(b.overall_limit_minor, b.currency)}</strong> · Spent: <strong>{formatMinor(b.actual_spent_minor, b.currency)}</strong> ({b.utilization_pct}%)
              </div>
              <div style={{ fontSize: 12, color: b.remaining_minor < 0 ? "#f87171" : "#34d399" }}>
                Remaining: <strong>{formatMinor(b.remaining_minor, b.currency)}</strong> ({b.start_date} to {b.end_date})
              </div>
              {b.categories.map((c) => (
                <div key={c.id} style={{ fontSize: 11.5, color: "#cbd5e1", paddingLeft: 6 }}>
                  {c.category_name}: {formatMinor(c.spent_minor, b.currency)} / {formatMinor(c.limit_minor, b.currency)} ({c.utilization_pct}%)
                </div>
              ))}
            </div>
          ))}
        </div>
      </div>
    );
  }

  if (activeSubTab === "savings") {
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="card" style={{ gap: 10 }}>
          <div className="card-title"><PiggyBank size={15} color="#38bdf8" /> Savings Goals (Requires User Contribution Confirmation)</div>
          <div style={{ display: "grid", gridTemplateColumns: "1fr 140px 130px 130px 150px 150px auto", gap: 6 }}>
            <input className="input-control" placeholder="Savings goal name..." value={sName} onChange={(e) => setSName(e.target.value)} />
            <select className="input-control" value={sCat} onChange={(e) => setSCat(e.target.value)}>
              <option value="Emergency Fund">Emergency Fund</option>
              <option value="Education">Education</option>
              <option value="Travel">Travel</option>
              <option value="Vehicle">Vehicle</option>
              <option value="Home Purchase">Home Purchase</option>
              <option value="Custom">Custom</option>
            </select>
            <input className="input-control" placeholder="Target amount" value={sTarget} onChange={(e) => setSTarget(e.target.value)} />
            <input className="input-control" placeholder="Monthly target" value={sMonthly} onChange={(e) => setSMonthly(e.target.value)} />
            <select className="input-control" value={sAccId} onChange={(e) => setSAccId(e.target.value)}>
              <option value="">Linked Account...</option>
              {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
            </select>
            <select className="input-control" value={sGoalId} onChange={(e) => setSGoalId(e.target.value)}>
              <option value="">Phase 7 Goal...</option>
              {prodGoals.map((g) => <option key={g.id} value={g.id}>{g.title}</option>)}
            </select>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={async () => {
                try {
                  await tauriApi.finCreateSavingsGoal({
                    name: sName,
                    category: sCat,
                    targetDecimal: sTarget,
                    monthlyTargetDecimal: sMonthly || "0",
                    linkedAccountId: sAccId || null,
                    linkedGoalId: sGoalId || null,
                  });
                  setSName("");
                  setSTarget("");
                  setSMonthly("");
                  await onRefreshAll();
                } catch (err) {
                  setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                }
              }}
            >
              Add Goal
            </button>
          </div>
        </div>

        <div className="grid-cards">
          {savings.map((sg) => (
            <div key={sg.id} className="card" style={{ gap: 8 }}>
              <div className="card-head">
                <strong>{sg.name}</strong>
                <span style={{ fontSize: 11, color: "#34d399" }}>{sg.progress_pct}%</span>
              </div>
              <div style={{ fontSize: 12 }}>
                Saved: <strong>{formatMinor(sg.current_saved_minor, sg.currency)}</strong> / {formatMinor(sg.target_amount_minor, sg.currency)}
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <input className="input-control" style={{ flex: 1 }} placeholder="Contribution amount..." value={contribAmt[sg.id] ?? ""} onChange={(e) => setContribAmt((p) => ({ ...p, [sg.id]: e.target.value }))} />
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={async () => {
                    const amt = contribAmt[sg.id] ?? "";
                    if (!amt.trim()) return;
                    if (window.confirm(`Confirm saving contribution of ${amt}?`)) {
                      await tauriApi.finAddSavingsContribution({
                        savingsGoalId: sg.id,
                        amountDecimal: amt,
                        confirmContribution: true,
                        notes: "Confirmed savings contribution",
                      });
                      setContribAmt((p) => ({ ...p, [sg.id]: "" }));
                      await onRefreshAll();
                    }
                  }}
                >
                  Confirm Save
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>
    );
  }

  if (activeSubTab === "debts") {
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="card" style={{ gap: 10 }}>
          <div className="card-title"><CreditCard size={15} color="#38bdf8" /> Debts &amp; Liabilities Tracker</div>
          <div style={{ display: "grid", gridTemplateColumns: "1fr 130px 130px 120px 120px 100px 110px 140px auto", gap: 6 }}>
            <input className="input-control" placeholder="Loan / card name..." value={dName} onChange={(e) => setDName(e.target.value)} />
            <select className="input-control" value={dType} onChange={(e) => setDType(e.target.value)}>
              <option value="personal">Personal Loan</option>
              <option value="credit_card">Credit Card</option>
              <option value="education">Education Loan</option>
              <option value="home">Home Loan</option>
              <option value="vehicle">Vehicle Loan</option>
              <option value="other">Other</option>
            </select>
            <input className="input-control" placeholder="Lender" value={dLender} onChange={(e) => setDLender(e.target.value)} />
            <input className="input-control" placeholder="Principal" value={dPrincipal} onChange={(e) => setDPrincipal(e.target.value)} />
            <input className="input-control" placeholder="Outstanding" value={dOut} onChange={(e) => setDOut(e.target.value)} />
            <input className="input-control" placeholder="Rate %" value={dRatePct} onChange={(e) => setDRatePct(e.target.value)} />
            <input className="input-control" placeholder="EMI" value={dEmi} onChange={(e) => setDEmi(e.target.value)} />
            <select className="input-control" value={dProjId} onChange={(e) => setDProjId(e.target.value)}>
              <option value="">Phase 7 Project...</option>
              {prodProjects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
            </select>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={async () => {
                try {
                  const bps = dRatePct.trim() ? Math.round(Number(dRatePct) * 100) : null;
                  await tauriApi.finCreateDebt({
                    name: dName,
                    debtType: dType,
                    lender: dLender,
                    principalDecimal: dPrincipal,
                    outstandingDecimal: dOut || dPrincipal,
                    interestRateBps: bps,
                    emiDecimal: dEmi || null,
                    linkedProjectId: dProjId || null,
                  });
                  setDName("");
                  setDPrincipal("");
                  setDOut("");
                  await onRefreshAll();
                } catch (err) {
                  setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                }
              }}
            >
              Add Debt
            </button>
          </div>
        </div>

        <div className="grid-cards">
          {debts.map((d) => (
            <div key={d.id} className="card" style={{ gap: 8 }}>
              <div className="card-head">
                <strong>{d.name} ({d.lender || d.debt_type})</strong>
                <span style={{ fontSize: 11, color: "#38bdf8" }}>{d.paid_pct}% paid</span>
              </div>
              <div style={{ fontSize: 12 }}>
                Outstanding: <strong>{formatMinor(d.outstanding_minor, d.currency)}</strong> / {formatMinor(d.principal_minor, d.currency)}
                {d.interest_rate_bps ? ` · Rate: ${(d.interest_rate_bps / 100).toFixed(2)}% (est monthly interest)` : " · Rate not provided (no interest claim)"}
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <input className="input-control" style={{ flex: 1 }} placeholder="Repayment amount..." value={payAmt[d.id] ?? ""} onChange={(e) => setPayAmt((p) => ({ ...p, [d.id]: e.target.value }))} />
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={async () => {
                    const amt = payAmt[d.id] ?? "";
                    if (!amt.trim()) return;
                    await tauriApi.finRecordDebtPayment(d.id, amt, "Recorded EMI / repayment");
                    setPayAmt((p) => ({ ...p, [d.id]: "" }));
                    await onRefreshAll();
                  }}
                >
                  Record Payment
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>
    );
  }

  if (activeSubTab === "recurring") {
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="card" style={{ gap: 10 }}>
          <div className="card-title"><Repeat size={15} color="#38bdf8" /> Recurring Rules (Explicit Confirmation Required Before Posting)</div>
          <div style={{ display: "grid", gridTemplateColumns: "1fr 110px 120px 140px 140px 110px 140px auto", gap: 6 }}>
            <input className="input-control" placeholder="Title (Rent, Salary, SIP)..." value={rTitle} onChange={(e) => setRTitle(e.target.value)} />
            <select className="input-control" value={rType} onChange={(e) => setRType(e.target.value)}>
              <option value="expense">Expense</option>
              <option value="income">Income</option>
            </select>
            <input className="input-control" placeholder="Amount" value={rAmt} onChange={(e) => setRAmt(e.target.value)} />
            <select className="input-control" value={rAcc} onChange={(e) => setRAcc(e.target.value)}>
              <option value="">Account...</option>
              {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
            </select>
            <select className="input-control" value={rCat} onChange={(e) => setRCat(e.target.value)}>
              <option value="">Category...</option>
              {categories.filter((c) => c.category_type === rType).map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
            </select>
            <select className="input-control" value={rFreq} onChange={(e) => setRFreq(e.target.value)}>
              <option value="daily">Daily</option>
              <option value="weekly">Weekly</option>
              <option value="monthly">Monthly</option>
              <option value="yearly">Yearly</option>
            </select>
            <input type="date" className="input-control" value={rDue} onChange={(e) => setRDue(e.target.value)} />
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={async () => {
                if (!rAcc) return;
                await tauriApi.finCreateRecurringRule({
                  title: rTitle,
                  txType: rType,
                  amountDecimal: rAmt,
                  accountId: rAcc,
                  categoryId: rCat || null,
                  frequency: rFreq,
                  nextDueDate: rDue,
                });
                setRTitle("");
                setRAmt("");
                await onRefreshAll();
              }}
            >
              Add Rule
            </button>
          </div>
        </div>

        <div className="card" style={{ gap: 6 }}>
          {recurring.map((r) => (
            <div key={r.id} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: 8, borderRadius: 8, border: "1px solid rgba(148,163,184,0.16)", fontSize: 12 }}>
              <div>
                <strong>[{r.tx_type.toUpperCase()}] {r.title}</strong> · {formatMinor(r.amount_minor, r.currency)} ({r.frequency}) · Next Due: <strong>{r.next_due_date}</strong> · [{r.status}]
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  disabled={r.status === "paused"}
                  onClick={async () => {
                    if (window.confirm(`Confirm posting "${r.title}" (${formatMinor(r.amount_minor, r.currency)}) for ${r.next_due_date}?`)) {
                      await tauriApi.finPostRecurringOccurrence(r.id, true);
                      await onRefreshAll();
                    }
                  }}
                >
                  <Check size={12} /> Post Due Occurrence
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    await tauriApi.finToggleRecurringRuleStatus(r.id, r.status === "paused" ? "active" : "paused");
                    await onRefreshAll();
                  }}
                >
                  {r.status === "paused" ? <Play size={12} /> : <Pause size={12} />}
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>
    );
  }

  // ==================== REPORTS & LOCAL AI FINANCE ASSISTANT ====================
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
        <div className="card" style={{ gap: 6 }}>
          <div className="card-title"><BarChart3 size={14} color="#38bdf8" /> Monthly Income vs Expense Cash Flow</div>
          {dashboard?.monthly_cash_flow.map((m) => (
            <div key={m.month} style={{ display: "flex", justifyContent: "space-between", fontSize: 12, padding: 6, borderBottom: "1px solid rgba(148,163,184,0.12)" }}>
              <strong>{m.month}</strong>
              <span>
                In: <strong style={{ color: "#34d399" }}>{formatMinor(m.income_minor, currency)}</strong> · Out:{" "}
                <strong style={{ color: "#f87171" }}>{formatMinor(m.expense_minor, currency)}</strong> · Net: <strong>{formatMinor(m.net_minor, currency)}</strong>
              </span>
            </div>
          ))}
        </div>
        <div className="card" style={{ gap: 6 }}>
          <div className="card-title">Category-wise Spending ({monthKey})</div>
          {dashboard?.category_spending.map((c) => (
            <div key={c.category_name} style={{ display: "flex", justifyContent: "space-between", fontSize: 12, padding: 6, borderBottom: "1px solid rgba(148,163,184,0.12)" }}>
              <span>{c.category_name}</span>
              <strong>{formatMinor(c.spent_minor, currency)}</strong>
            </div>
          ))}
        </div>
      </div>

      <div className="card" style={{ gap: 10 }}>
        <div className="card-title"><Bot size={15} color="#38bdf8" /> Local AI Finance Assistant (Offline Ollama · Read-Only Estimates)</div>
        <div style={{ display: "flex", gap: 8 }}>
          <input className="input-control" style={{ flex: 1 }} placeholder="Ask about your monthly spending, budget overruns, cash flow, or savings opportunities..." value={aiQ} onChange={(e) => setAiQ(e.target.value)} />
          <button
            type="button"
            className="btn btn-primary btn-sm"
            disabled={aiBusy}
            onClick={async () => {
              setAiBusy(true);
              try {
                const res = await tauriApi.finAiAnalyzeFinances(monthKey, aiQ);
                setAiResult(res);
              } catch (err) {
                setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
              } finally {
                setAiBusy(false);
              }
            }}
          >
            <Sparkles size={12} /> {aiBusy ? "Analyzing Locally..." : "Analyze Finances"}
          </button>
        </div>

        {aiResult && (
          <div style={{ display: "flex", flexDirection: "column", gap: 8, padding: 10, borderRadius: 8, background: "#0b1120", border: "1px solid rgba(56,189,248,0.25)" }}>
            <div style={{ fontSize: 11, color: "#fbbf24" }}>{aiResult.disclaimer}</div>
            <div style={{ fontSize: 12.5, whiteSpace: "pre-wrap", lineHeight: 1.6 }}>{aiResult.analysis_markdown}</div>
            <div style={{ fontSize: 11, color: "#94a3b8", borderTop: "1px solid rgba(148,163,184,0.14)", paddingTop: 6 }}>
              <strong>Calculation Basis:</strong> {aiResult.calculation_basis.join(" | ")}
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
