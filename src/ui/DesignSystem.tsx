import React, { useEffect, useState } from "react";
import { AlertTriangle, CheckCircle2, Loader2, Search, X } from "lucide-react";

export const PrimaryButton: React.FC<React.ButtonHTMLAttributes<HTMLButtonElement>> = ({
  children,
  className = "",
  ...rest
}) => (
  <button type="button" className={`btn btn-primary ${className}`} {...rest}>
    {children}
  </button>
);

export const SecondaryButton: React.FC<React.ButtonHTMLAttributes<HTMLButtonElement>> = ({
  children,
  className = "",
  ...rest
}) => (
  <button type="button" className={`btn ${className}`} {...rest}>
    {children}
  </button>
);

export const IconButton: React.FC<
  React.ButtonHTMLAttributes<HTMLButtonElement> & { label: string }
> = ({ children, label, className = "", ...rest }) => (
  <button
    type="button"
    className={`btn ds-icon-btn ${className}`}
    aria-label={label}
    title={label}
    {...rest}
  >
    {children}
  </button>
);

export const InputField: React.FC<
  React.InputHTMLAttributes<HTMLInputElement> & { label?: string; error?: string }
> = ({ label, error, className = "", ...rest }) => (
  <label className="ds-field-wrap">
    {label && <span className="ds-caption">{label}</span>}
    <input className={`input-control ${className}`} {...rest} />
    {error && <span className="ds-field-err">{error}</span>}
  </label>
);

export const SearchField: React.FC<React.InputHTMLAttributes<HTMLInputElement>> = ({
  className = "",
  ...rest
}) => (
  <div className={`ds-search-box ${className}`}>
    <Search size={14} aria-hidden="true" />
    <input className="ds-search-input" {...rest} />
  </div>
);

export const Dropdown: React.FC<
  React.SelectHTMLAttributes<HTMLSelectElement> & { label?: string }
> = ({ label, children, className = "", ...rest }) => (
  <label className="ds-field-wrap">
    {label && <span className="ds-caption">{label}</span>}
    <select className={`input-control ${className}`} {...rest}>
      {children}
    </select>
  </label>
);

export const Tabs: React.FC<{
  items: Array<{ id: string; label: string }>;
  activeId: string;
  onChange: (id: string) => void;
}> = ({ items, activeId, onChange }) => (
  <div role="tablist" className="ds-tabs">
    {items.map((item) => {
      const active = item.id === activeId;
      return (
        <button
          key={item.id}
          type="button"
          role="tab"
          aria-selected={active}
          className={`btn ${active ? "btn-primary" : ""}`}
          onClick={() => onChange(item.id)}
        >
          {item.label}
        </button>
      );
    })}
  </div>
);

export const FilterChips: React.FC<{
  options: Array<{ id: string; label: string }>;
  selectedId: string;
  onSelect: (id: string) => void;
}> = ({ options, selectedId, onSelect }) => (
  <div className="ds-chip-row">
    {options.map((opt) => (
      <button
        key={opt.id}
        type="button"
        className={`ds-chip ${opt.id === selectedId ? "is-active" : ""}`}
        onClick={() => onSelect(opt.id)}
      >
        {opt.label}
      </button>
    ))}
  </div>
);

export const StatusBadge: React.FC<{
  tone?: "ok" | "warn" | "err" | "info";
  children: React.ReactNode;
}> = ({ tone = "info", children }) => (
  <span className={`badge badge-${tone}`}>{children}</span>
);

export const MetricCard: React.FC<{
  label: string;
  value: string | number;
  hint?: string;
  tone?: "ok" | "warn" | "err" | "info";
  icon?: React.ReactNode;
}> = ({ label, value, hint, tone = "info", icon }) => (
  <div className="status-card ds-metric-card">
    <div className="ds-metric-head">
      <span className="ds-caption">{label}</span>
      {icon}
    </div>
    <div className={`ds-metric-val tone-${tone}`}>{value}</div>
    {hint && <div className="ds-secondary">{hint}</div>}
  </div>
);

export const DashboardCard: React.FC<{
  title: string;
  subtitle?: string;
  actions?: React.ReactNode;
  children: React.ReactNode;
}> = ({ title, subtitle, actions, children }) => (
  <section className="status-card ds-dash-card">
    <header className="ds-dash-card-head">
      <div>
        <h3 className="ds-card-title" style={{ margin: 0 }}>
          {title}
        </h3>
        {subtitle && <div className="ds-caption">{subtitle}</div>}
      </div>
      {actions}
    </header>
    <div>{children}</div>
  </section>
);

export const PageHeader: React.FC<{
  title: string;
  subtitle?: string;
  actions?: React.ReactNode;
}> = ({ title, subtitle, actions }) => (
  <div className="ds-page-header">
    <div>
      <h1 className="ds-page-title">{title}</h1>
      {subtitle && <p className="ds-secondary" style={{ margin: "4px 0 0" }}>{subtitle}</p>}
    </div>
    {actions && <div className="ds-page-actions">{actions}</div>}
  </div>
);

export const Breadcrumbs: React.FC<{ items: Array<{ label: string; onClick?: () => void }> }> = ({
  items,
}) => (
  <nav aria-label="Breadcrumb" className="ds-breadcrumbs">
    {items.map((item, idx) => (
      <span key={`${item.label}-${idx}`} className="ds-crumb-item">
        {idx > 0 && <span aria-hidden="true">/</span>}
        {item.onClick ? (
          <button type="button" className="ds-crumb-link" onClick={item.onClick}>
            {item.label}
          </button>
        ) : (
          <span>{item.label}</span>
        )}
      </span>
    ))}
  </nav>
);

export function DataTable<T>({
  columns,
  rows,
  emptyLabel = "No records found.",
}: {
  columns: Array<{ key: string; header: string; render: (row: T) => React.ReactNode }>;
  rows: T[];
  emptyLabel?: string;
}) {
  if (rows.length === 0) return <EmptyState title={emptyLabel} />;
  return (
    <div className="ds-table-wrap">
      <table className="ds-table">
        <thead>
          <tr>
            {columns.map((c) => (
              <th key={c.key}>{c.header}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((r, idx) => (
            <tr key={idx}>
              {columns.map((c) => (
                <td key={c.key}>{c.render(r)}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export const EmptyState: React.FC<{
  title: string;
  description?: string;
  action?: React.ReactNode;
}> = ({ title, description, action }) => (
  <div className="ds-empty-state">
    <div className="ds-card-title">{title}</div>
    {description && <div className="ds-secondary">{description}</div>}
    {action}
  </div>
);

export const LoadingState: React.FC<{ label?: string }> = ({ label = "Loading..." }) => (
  <div className="ds-loading-state" role="status">
    <Loader2 size={16} />
    <span>{label}</span>
  </div>
);

export const ErrorState: React.FC<{ message: string; onRetry?: () => void }> = ({
  message,
  onRetry,
}) => (
  <div className="banner-notice banner-err" role="alert" style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
    <span style={{ display: "flex", alignItems: "center", gap: 8 }}>
      <AlertTriangle size={15} />
      {message}
    </span>
    {onRetry && (
      <SecondaryButton onClick={onRetry}>Retry</SecondaryButton>
    )}
  </div>
);

export const ToastNotification: React.FC<{
  tone?: "ok" | "err" | "warn";
  message: string;
  onDismiss?: () => void;
}> = ({ tone = "ok", message, onDismiss }) => (
  <div className={`banner-notice banner-${tone} ds-toast`} role="status">
    <span style={{ display: "flex", alignItems: "center", gap: 8 }}>
      {tone === "ok" ? <CheckCircle2 size={15} /> : <AlertTriangle size={15} />}
      {message}
    </span>
    {onDismiss && (
      <button type="button" className="ds-crumb-link" onClick={onDismiss} aria-label="Dismiss notification">
        <X size={14} />
      </button>
    )}
  </div>
);

export const ProgressIndicator: React.FC<{ value: number; max?: number; label?: string }> = ({
  value,
  max = 100,
  label,
}) => {
  const pct = max > 0 ? Math.min(100, Math.max(0, (value / max) * 100)) : 0;
  return (
    <div>
      {label && <div className="ds-caption" style={{ marginBottom: 4 }}>{label}</div>}
      <div className="ds-progress-track" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
        <div className="ds-progress-fill" style={{ width: `${pct}%` }} />
      </div>
    </div>
  );
};

export const ChartContainer: React.FC<{ title: string; children: React.ReactNode }> = ({
  title,
  children,
}) => (
  <DashboardCard title={title}>
    <div className="ds-chart-frame">{children}</div>
  </DashboardCard>
);

export const Modal: React.FC<{
  open: boolean;
  title: string;
  onClose: () => void;
  children: React.ReactNode;
}> = ({ open, title, onClose, children }) => {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" role="dialog" aria-modal="true" aria-label={title} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <strong>{title}</strong>
          <IconButton label="Close dialog" onClick={onClose}>
            <X size={14} />
          </IconButton>
        </div>
        <div className="modal-body">{children}</div>
      </div>
    </div>
  );
};

export const ConfirmationDialog: React.FC<{
  open: boolean;
  title: string;
  message: string;
  confirmLabel?: string;
  destructive?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}> = ({
  open,
  title,
  message,
  confirmLabel = "Confirm",
  destructive = false,
  onConfirm,
  onCancel,
}) => (
  <Modal open={open} title={title} onClose={onCancel}>
    <p className="ds-secondary" style={{ margin: 0 }}>{message}</p>
    <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
      <SecondaryButton onClick={onCancel}>Cancel</SecondaryButton>
      <button
        type="button"
        className={`btn ${destructive ? "btn-danger" : "btn-primary"}`}
        onClick={onConfirm}
      >
        {confirmLabel}
      </button>
    </div>
  </Modal>
);

export const Drawer: React.FC<{
  open: boolean;
  title: string;
  onClose: () => void;
  children: React.ReactNode;
}> = ({ open, title, onClose, children }) => {
  if (!open) return null;
  return (
    <div className="modal-backdrop" style={{ justifyContent: "flex-end", paddingTop: 0 }} onClick={onClose}>
      <aside className="ds-drawer" role="dialog" aria-label={title} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <strong>{title}</strong>
          <IconButton label="Close drawer" onClick={onClose}>
            <X size={14} />
          </IconButton>
        </div>
        <div className="modal-body">{children}</div>
      </aside>
    </div>
  );
};

export const Tooltip: React.FC<{ text: string; children: React.ReactNode }> = ({ text, children }) => (
  <span title={text} style={{ display: "inline-flex" }}>
    {children}
  </span>
);

export const ContextMenu: React.FC<{
  items: Array<{ label: string; onClick: () => void }>;
}> = ({ items }) => {
  const [open, setOpen] = useState(false);
  return (
    <div style={{ position: "relative", display: "inline-block" }}>
      <SecondaryButton onClick={() => setOpen((v) => !v)}>•••</SecondaryButton>
      {open && (
        <div className="ds-context-menu" role="menu">
          {items.map((it) => (
            <button
              key={it.label}
              type="button"
              role="menuitem"
              className="ds-context-item"
              onClick={() => {
                setOpen(false);
                it.onClick();
              }}
            >
              {it.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
};

export const FloatingActionButton: React.FC<
  React.ButtonHTMLAttributes<HTMLButtonElement> & { label: string }
> = ({ children, label, ...rest }) => (
  <button type="button" className="btn btn-primary ds-fab" aria-label={label} title={label} {...rest}>
    {children}
  </button>
);
