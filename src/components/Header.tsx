import React from "react";
import { HardDrive, Monitor, Moon, Plus, RefreshCw, Search, ShieldCheck, Sun } from "lucide-react";
import { useOrbyTheme } from "../theme/ThemeProvider";

interface HeaderProps {
  title: string;
  offlineMode: boolean;
  onCreateNote: () => void;
  onOpenSearch: () => void;
  onOpenVaultTools: () => void;
  onRefresh: () => void;
  refreshing: boolean;
}

export const Header: React.FC<HeaderProps> = ({
  title,
  offlineMode,
  onCreateNote,
  onOpenSearch,
  onOpenVaultTools,
  onRefresh,
  refreshing,
}) => {
  const { preference, resolved, setPreference } = useOrbyTheme();

  const cycleTheme = () => {
    const order: Array<"dark" | "light" | "system"> = ["dark", "light", "system"];
    const next = order[(order.indexOf(preference) + 1) % order.length];
    setPreference(next);
  };

  return (
    <header className="topbar">
      <div className="topbar-title">{title}</div>
      <div className="topbar-actions">
        <span className="offline-pill" title="All data and local AI stay strictly on your device">
          <ShieldCheck size={14} />
          {offlineMode ? "Offline Mode Active" : "Local Mode"}
        </span>
        <button
          type="button"
          className="btn"
          onClick={cycleTheme}
          title={`Theme: ${preference} (resolved: ${resolved})`}
          aria-label="Switch color theme"
        >
          {preference === "system" ? (
            <Monitor size={14} />
          ) : resolved === "dark" ? (
            <Moon size={14} />
          ) : (
            <Sun size={14} />
          )}
          <span style={{ textTransform: "capitalize" }}>{preference}</span>
        </button>
        <button type="button" className="btn" onClick={onOpenSearch} title="Global Search (Ctrl+K)">
          <Search size={14} />
          Search
        </button>
        <button type="button" className="btn" onClick={onOpenVaultTools}>
          <HardDrive size={14} />
          Backup &amp; I/O
        </button>
        <button
          type="button"
          className="btn"
          onClick={onRefresh}
          disabled={refreshing}
          title="Refresh local diagnostics"
          aria-label="Refresh diagnostics"
        >
          <RefreshCw size={14} />
        </button>
        <button type="button" className="btn btn-primary" onClick={onCreateNote}>
          <Plus size={15} />
          New Note
        </button>
      </div>
    </header>
  );
};
