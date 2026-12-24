import React from "react";

interface StatusCardProps {
  title: string;
  icon: React.ReactNode;
  statusLabel: string;
  tone: "ok" | "warn" | "err";
  children: React.ReactNode;
  footer?: React.ReactNode;
}

export const StatusCard: React.FC<StatusCardProps> = ({
  title,
  icon,
  statusLabel,
  tone,
  children,
  footer,
}) => {
  const badgeClass =
    tone === "ok" ? "badge-ok" : tone === "warn" ? "badge-warn" : "badge-err";

  return (
    <section className="card">
      <div className="card-head">
        <div className="card-title">
          {icon}
          <span>{title}</span>
        </div>
        <span className={`badge ${badgeClass}`}>{statusLabel}</span>
      </div>
      <div className="card-body">{children}</div>
      {footer && <div>{footer}</div>}
    </section>
  );
};
