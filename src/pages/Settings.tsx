import React from "react";
import {
  Bell,
  Bot,
  Database,
  Globe,
  HelpCircle,
  Info,
  Monitor,
  Moon,
  Palette,
  RefreshCw,
  Shield,
  Sun,
} from "lucide-react";
import { useOrbyTheme, type ThemePreference } from "../theme/ThemeProvider";
import type { OllamaStatus, OcrStatus, SystemStatus, WhisperStatus } from "../services/tauri";
import { DashboardCard, MetricCard, PageHeader, SecondaryButton, StatusBadge } from "../ui/DesignSystem";
import { OrbyLogo } from "../ui/OrbyLogo";

interface SettingsProps {
  systemStatus: SystemStatus | null;
  ollamaStatus: OllamaStatus | null;
  whisperStatus: WhisperStatus | null;
  ocrStatus: OcrStatus | null;
  onOpenSync: () => void;
  onOpenVaultTools: () => void;
  onOpenAskAi: () => void;
}

export const Settings: React.FC<SettingsProps> = ({
  systemStatus,
  ollamaStatus,
  whisperStatus,
  ocrStatus,
  onOpenSync,
  onOpenVaultTools,
  onOpenAskAi,
}) => {
  const { preference, resolved, setPreference } = useOrbyTheme();

  const themeOptions: Array<{ id: ThemePreference; label: string; icon: React.ReactNode }> = [
    { id: "dark", label: "Dark Premium (#070D1B)", icon: <Moon size={14} /> },
    { id: "light", label: "Clean Light", icon: <Sun size={14} /> },
    { id: "system", label: "System Preference", icon: <Monitor size={14} /> },
  ];

  return (
    <div className="content-scroll" style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <PageHeader
        title="Settings, Help & Brand Identity"
        subtitle="Configure OrbyNotes Official Design System V1.0 appearance, local AI, privacy storage, backup, and encrypted sync."
      />

      <div className="grid-cards">
        <MetricCard
          label="Active Appearance"
          value={resolved === "dark" ? "Dark Premium" : "Light Clean"}
          hint={`Preference: ${preference}`}
          tone="info"
          icon={<Palette size={15} />}
        />
        <MetricCard
          label="Local SQLite"
          value={systemStatus?.sqlite_operational ? "Operational" : "Checking"}
          hint={`${systemStatus?.note_count ?? 0} notes stored locally`}
          tone={systemStatus?.sqlite_operational ? "ok" : "warn"}
          icon={<Database size={15} />}
        />
        <MetricCard
          label="Offline Privacy"
          value="100% Local"
          hint="No mandatory cloud or telemetry"
          tone="ok"
          icon={<Shield size={15} />}
        />
      </div>

      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(320px, 1fr))", gap: 14 }}>
        <DashboardCard title="1. Appearance & Accessibility" subtitle="Centralized V1.0 tokens • Reduced motion respected">
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 6 }}>
            {themeOptions.map((opt) => (
              <button
                key={opt.id}
                type="button"
                className={`btn ${preference === opt.id ? "btn-primary" : ""}`}
                onClick={() => setPreference(opt.id)}
              >
                {opt.icon}
                {opt.label}
              </button>
            ))}
          </div>
          <p className="ds-secondary" style={{ marginTop: 10 }}>
            Theme preference persists locally across sessions and updates every module consistently.
          </p>
        </DashboardCard>

        <DashboardCard title="2. Language Support" subtitle="English + हिन्दी (Devanagari typography & OCR/STT)">
          <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
            <Globe size={15} />
            <span className="ds-secondary">
              Primary UI &amp; Typography: Inter / Noto Sans Devanagari • Module-level EN/HI switching enabled in Study, Voice, Finance, and Digital Vault.
            </span>
          </div>
        </DashboardCard>

        <DashboardCard title="3. Security, Storage & Backup" subtitle="Vault backups, integrity verification & local encryption">
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <SecondaryButton onClick={onOpenVaultTools}>
              <Database size={14} /> Open Backup &amp; Export Tools
            </SecondaryButton>
            <SecondaryButton onClick={onOpenSync}>
              <RefreshCw size={14} /> Configure E2EE Sync
            </SecondaryButton>
          </div>
        </DashboardCard>

        <DashboardCard title="4. Local AI, Speech & OCR Configuration" subtitle="Ollama + Whisper.cpp + Tesseract">
          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <div style={{ display: "flex", justifyContent: "space-between" }}>
              <span className="ds-secondary">Ollama Runtime</span>
              <StatusBadge tone={ollamaStatus?.running ? "ok" : "warn"}>
                {ollamaStatus?.running ? "Running (127.0.0.1:11434)" : "Stopped"}
              </StatusBadge>
            </div>
            <div style={{ display: "flex", justifyContent: "space-between" }}>
              <span className="ds-secondary">Whisper.cpp CLI</span>
              <StatusBadge tone={whisperStatus?.available ? "ok" : "warn"}>
                {whisperStatus?.available ? "Available" : "Optional Setup"}
              </StatusBadge>
            </div>
            <div style={{ display: "flex", justifyContent: "space-between" }}>
              <span className="ds-secondary">Tesseract OCR</span>
              <StatusBadge tone={ocrStatus?.available ? "ok" : "warn"}>
                {ocrStatus?.available ? "eng + hin ready" : "Optional Setup"}
              </StatusBadge>
            </div>
            <div style={{ marginTop: 6 }}>
              <SecondaryButton onClick={onOpenAskAi}>
                <Bot size={14} /> Open AI &amp; RAG Workspace
              </SecondaryButton>
            </div>
          </div>
        </DashboardCard>

        <DashboardCard title="5. Offline Notifications & Reminders" subtitle="Productivity, Study & Vault expiry alerts">
          <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
            <Bell size={15} />
            <span className="ds-secondary">
              Expiry alerts follow 90 / 30 / 7 / 1 day schedules locally without external push servers.
            </span>
          </div>
        </DashboardCard>

        <DashboardCard title="6. Help & About OrbyNotes" subtitle="Official Brand Identity V1.0">
          <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            <OrbyLogo size={38} withWordmark withTagline />
            <div className="ds-secondary" style={{ display: "flex", gap: 6, alignItems: "center" }}>
              <HelpCircle size={14} /> Keyboard shortcuts: <code>Ctrl+K</code> Search • <code>Ctrl+B</code> Collapse Sidebar
            </div>
            <div className="ds-secondary" style={{ display: "flex", gap: 6, alignItems: "center" }}>
              <Info size={14} /> Architecture: Tauri 2 + React + Rust + SQLite FTS5 + E2EE XChaCha20-Poly1305 Sync
            </div>
          </div>
        </DashboardCard>
      </div>
    </div>
  );
};
