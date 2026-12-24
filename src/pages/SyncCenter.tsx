import React, { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  KeyRound,
  RefreshCw,
  Shield,
  Smartphone,
  UploadCloud,
} from "lucide-react";
import {
  isTauriRuntime,
  tauriApi,
  type SyncConflictRecord,
  type SyncDeviceItem,
  type SyncSetupResult,
  type SyncStatusSummary,
} from "../services/tauri";

export const SyncCenter: React.FC = () => {
  const [status, setStatus] = useState<SyncStatusSummary | null>(null);
  const [conflicts, setConflicts] = useState<SyncConflictRecord[]>([]);
  const [devices, setDevices] = useState<SyncDeviceItem[]>([]);

  const [serverUrl, setServerUrl] = useState("http://127.0.0.1:8443");
  const [accountId, setAccountId] = useState("personal-vault");
  const [deviceName, setDeviceName] = useState("Windows Desktop");
  const [passphrase, setPassphrase] = useState("");
  const [recoveryInput, setRecoveryInput] = useState("");
  const [setupResult, setSetupResult] = useState<SyncSetupResult | null>(null);

  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadSyncData = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const [st, cf] = await Promise.all([
        tauriApi.syncGetStatus(),
        tauriApi.syncListConflicts(),
      ]);
      setStatus(st);
      setConflicts(cf);
      if (st.server_url) setServerUrl(st.server_url);
      if (st.account_id) setAccountId(st.account_id);
      if (st.sync_enabled) {
        const devs = await tauriApi.syncListDevices().catch(() => []);
        setDevices(devs);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, []);

  useEffect(() => {
    void loadSyncData();
  }, [loadSyncData]);

  const handleConfigure = async () => {
    setError(null);
    setNotice(null);
    setBusy(true);
    try {
      const res = await tauriApi.syncConfigureE2ee({
        serverUrl,
        accountId,
        deviceName,
        passphrase,
        existingRecoveryHex: recoveryInput.trim() || null,
      });
      setSetupResult(res);
      setNotice(
        "E2EE Sync paired! Save your 256-bit Recovery Key offline immediately; it is never sent to the server."
      );
      await loadSyncData();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleQueueNotes = async () => {
    setError(null);
    try {
      const cnt = await tauriApi.syncQueueSnapshot();
      setNotice(`Queued ${cnt} note change envelopes into local E2EE outbox`);
      await loadSyncData();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleSyncNow = async () => {
    if (!passphrase) {
      setError("Enter your local E2EE Sync passphrase to unlock the master key in memory.");
      return;
    }
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const rep = await tauriApi.syncRunNow(passphrase);
      setNotice(
        `Sync complete: pushed ${rep.pushed_count}, pulled ${rep.pulled_count}, conflicts=${rep.conflicts_detected}, cursor=${rep.new_cursor_seq}`
      );
      await loadSyncData();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleResolve = async (
    conflictId: string,
    decision: "kept_local" | "kept_remote" | "kept_both"
  ) => {
    try {
      await tauriApi.syncResolveConflict(conflictId, decision);
      await loadSyncData();
      setNotice(`Conflict marked ${decision}`);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleRevoke = async (targetDeviceId: string) => {
    if (
      !window.confirm(
        `Revoke device ${targetDeviceId}? It will be blocked from pushing or pulling encrypted deltas.`
      )
    ) {
      return;
    }
    try {
      await tauriApi.syncRevokeDevice(targetDeviceId);
      await loadSyncData();
      setNotice(`Revoked device ${targetDeviceId}`);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <div style={{ padding: 20, height: "100%", overflowY: "auto", display: "flex", flexDirection: "column", gap: 14 }}>
      <div>
        <h2 style={{ margin: 0, display: "flex", alignItems: "center", gap: 8 }}>
          <Shield size={20} color="#38bdf8" />
          End-to-End Encrypted Sync Center
        </h2>
        <div style={{ fontSize: 12, color: "#94a3b8", marginTop: 2 }}>
          Zero-Knowledge Architecture • Argon2id KDF + XChaCha20-Poly1305 • Disabled by Default Until Paired
        </div>
      </div>

      <div style={{ display: "grid", gridTemplateColumns: "repeat(4, minmax(140px, 1fr))", gap: 10 }}>
        <div className="status-card" style={{ padding: 12 }}>
          <div style={{ fontSize: 11, color: "#94a3b8" }}>Sync Status</div>
          <div style={{ fontSize: 18, fontWeight: 700, color: status?.sync_enabled ? "#34d399" : "#94a3b8" }}>
            {status?.sync_enabled ? "E2EE Active" : "Offline Only"}
          </div>
        </div>
        <div className="status-card" style={{ padding: 12 }}>
          <div style={{ fontSize: 11, color: "#94a3b8" }}>Pending Outbox</div>
          <div style={{ fontSize: 18, fontWeight: 700 }}>{status?.pending_outbox_count ?? 0}</div>
        </div>
        <div className="status-card" style={{ padding: 12 }}>
          <div style={{ fontSize: 11, color: "#94a3b8" }}>Cursor / Clock</div>
          <div style={{ fontSize: 18, fontWeight: 700 }}>
            seq #{status?.last_pulled_seq ?? 0} • L{status?.lamport_clock ?? 0}
          </div>
        </div>
        <div className="status-card" style={{ padding: 12 }}>
          <div style={{ fontSize: 11, color: "#94a3b8" }}>Conflicts</div>
          <div style={{ fontSize: 18, fontWeight: 700, color: (status?.unresolved_conflicts_count ?? 0) > 0 ? "#fbbf24" : "#34d399" }}>
            {status?.unresolved_conflicts_count ?? 0}
          </div>
        </div>
      </div>

      {error && (
        <div className="error-banner" style={{ display: "flex", gap: 8, alignItems: "center" }}>
          <AlertTriangle size={16} /> <span>{error}</span>
        </div>
      )}
      {notice && (
        <div
          style={{
            padding: "8px 12px",
            borderRadius: 6,
            background: "rgba(16,185,129,0.14)",
            border: "1px solid rgba(16,185,129,0.35)",
            color: "#6ee7b7",
            fontSize: 13,
            display: "flex",
            gap: 8,
            alignItems: "center",
          }}
        >
          <CheckCircle2 size={16} /> <span>{notice}</span>
        </div>
      )}

      {setupResult && (
        <div className="status-card" style={{ padding: 14, border: "1px solid #fbbf24" }}>
          <strong style={{ display: "flex", alignItems: "center", gap: 6, color: "#fbbf24" }}>
            <KeyRound size={16} /> Save Your 256-Bit Recovery Key (Shown Once)
          </strong>
          <div style={{ marginTop: 8, fontFamily: "monospace", wordBreak: "break-all", fontSize: 13 }}>
            {setupResult.recovery_key_hex}
          </div>
          <div style={{ fontSize: 11, color: "#94a3b8", marginTop: 6 }}>
            Key Fingerprint: {setupResult.status.recovery_fingerprint} • Auth Token Preview:{" "}
            {setupResult.bearer_token_preview}
          </div>
        </div>
      )}

      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 14 }}>
        <div className="status-card" style={{ padding: 14, display: "flex", flexDirection: "column", gap: 8 }}>
          <strong>1. Self-Hosted Server & Key Pairing</strong>
          <input
            className="input-control"
            placeholder="https://sync.yourdomain.example or http://127.0.0.1:8443"
            value={serverUrl}
            onChange={(e) => setServerUrl(e.target.value)}
          />
          <input
            className="input-control"
            placeholder="Account ID (e.g., personal-vault)"
            value={accountId}
            onChange={(e) => setAccountId(e.target.value)}
          />
          <input
            className="input-control"
            placeholder="Device Name"
            value={deviceName}
            onChange={(e) => setDeviceName(e.target.value)}
          />
          <input
            type="password"
            className="input-control"
            placeholder="Encryption Passphrase (min 8 chars, never leaves device)"
            value={passphrase}
            onChange={(e) => setPassphrase(e.target.value)}
          />
          <input
            className="input-control"
            placeholder="Optional 64-hex Recovery Key (to join existing E2EE vault)"
            value={recoveryInput}
            onChange={(e) => setRecoveryInput(e.target.value)}
          />
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 4 }}>
            <button type="button" className="btn btn-primary" disabled={busy} onClick={() => void handleConfigure()}>
              Pair Device & Initialize E2EE Keys
            </button>
            <button type="button" className="btn" onClick={() => void handleQueueNotes()}>
              <UploadCloud size={14} /> Queue Modified Notes
            </button>
            <button type="button" className="btn btn-primary" disabled={busy || !status?.sync_enabled} onClick={() => void handleSyncNow()}>
              <RefreshCw size={14} /> Sync Encrypted Deltas Now
            </button>
          </div>
          {status?.recovery_fingerprint && (
            <div style={{ fontSize: 12, color: "#94a3b8", marginTop: 4 }}>
              Active Device ID: <code>{status.device_id}</code> • Recovery Fingerprint:{" "}
              <code>{status.recovery_fingerprint}</code>
            </div>
          )}
        </div>

        <div className="status-card" style={{ padding: 14, display: "flex", flexDirection: "column", gap: 8 }}>
          <strong style={{ display: "flex", alignItems: "center", gap: 6 }}>
            <Smartphone size={15} /> 2. Paired Devices & Revocation
          </strong>
          {devices.length === 0 ? (
            <div style={{ fontSize: 12, color: "#94a3b8" }}>
              No paired device telemetry loaded yet. Pair with a self-hosted Sync Server to view devices.
            </div>
          ) : (
            devices.map((d) => (
              <div
                key={d.device_id}
                style={{
                  padding: 8,
                  borderRadius: 6,
                  border: "1px solid var(--border-subtle)",
                  background: "var(--bg-secondary)",
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 13 }}>
                    {d.device_name} ({d.platform})
                  </div>
                  <div style={{ fontSize: 11, color: "#94a3b8" }}>
                    {d.device_id} • {d.revoked ? "REVOKED" : "Active"}
                  </div>
                </div>
                {!d.revoked && (
                  <button type="button" className="btn btn-danger" onClick={() => void handleRevoke(d.device_id)}>
                    Revoke
                  </button>
                )}
              </div>
            ))
          )}
        </div>
      </div>

      {/* Conflict Queue */}
      <div className="status-card" style={{ padding: 14 }}>
        <strong>3. Conflict Queue ({conflicts.length}) — Zero Silent Overwrites</strong>
        {conflicts.length === 0 ? (
          <div style={{ fontSize: 12, color: "#94a3b8", marginTop: 6 }}>
            No sync conflicts detected. Concurrent edits from offline devices appear here for manual inspection.
          </div>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 8, marginTop: 8 }}>
            {conflicts.map((c) => (
              <div
                key={c.id}
                style={{
                  padding: 10,
                  borderRadius: 6,
                  border: "1px solid var(--border-subtle)",
                  background: "var(--bg-secondary)",
                }}
              >
                <div style={{ fontSize: 13, fontWeight: 600 }}>
                  {c.entity_type} ({c.entity_id}) — Status: {c.resolution_status}
                </div>
                <div style={{ fontSize: 12, color: "#94a3b8", margin: "4px 0" }}>
                  Remote device: {c.remote_device_id} (clock {c.remote_lamport_clock})
                </div>
                {c.resolution_status === "unresolved" && (
                  <div style={{ display: "flex", gap: 8 }}>
                    <button type="button" className="btn" onClick={() => void handleResolve(c.id, "kept_local")}>
                      Keep Local
                    </button>
                    <button type="button" className="btn" onClick={() => void handleResolve(c.id, "kept_remote")}>
                      Keep Remote
                    </button>
                    <button type="button" className="btn btn-primary" onClick={() => void handleResolve(c.id, "kept_both")}>
                      Keep Both Copies
                    </button>
                  </div>
                )}
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
