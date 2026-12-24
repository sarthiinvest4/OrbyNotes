import React, { useState } from "react";
import {
  Archive,
  Bot,
  CheckSquare,
  ChevronLeft,
  ChevronRight,
  Clock,
  FileText,
  Folder,
  FolderPlus,
  HardDrive,
  Home,
  Landmark,
  Layers,
  Mic,
  Network,
  Pencil,
  RefreshCw,
  ScanText,
  Search,
  Settings as SettingsIcon,
  ShieldCheck,
  Star,
  Tag,
  Trash2,
  type LucideIcon,
} from "lucide-react";
import type { FolderRecord, TagRecord } from "../services/tauri";
import { OrbyLogo } from "../ui/OrbyLogo";

export type NavSection =
  | "home"
  | "all"
  | "recent"
  | "favorites"
  | "folders"
  | "tags"
  | "archived"
  | "trash"
  | "scan"
  | "voice"
  | "ask"
  | "flashcards"
  | "knowledge"
  | "productivity"
  | "finance"
  | "vault"
  | "sync"
  | "settings";

interface SidebarProps {
  active: NavSection;
  collapsed?: boolean;
  onToggleCollapse?: () => void;
  folders: FolderRecord[];
  selectedFolderId: string | null;
  tags: TagRecord[];
  selectedTag: string | null;
  onSelect: (section: NavSection) => void;
  onSelectFolder: (folderId: string | null) => void;
  onSelectTag: (tagName: string | null) => void;
  onCreateFolder: (name: string, parentId?: string | null) => Promise<void>;
  onRenameFolder: (folderId: string, name: string) => Promise<void>;
  onDeleteFolder: (folder: FolderRecord) => void;
  onOpenSearch: () => void;
  onOpenVaultTools: () => void;
}

const PRIMARY_ITEMS: Array<{ id: NavSection; label: string; icon: LucideIcon }> = [
  { id: "home", label: "Dashboard", icon: Home },
  { id: "all", label: "Notes", icon: FileText },
  { id: "voice", label: "Voice Notes", icon: Mic },
  { id: "knowledge", label: "Knowledge", icon: Network },
  { id: "flashcards", label: "Study", icon: Layers },
  { id: "productivity", label: "Productivity", icon: CheckSquare },
  { id: "finance", label: "Finance", icon: Landmark },
  { id: "vault", label: "Digital Vault", icon: ShieldCheck },
  { id: "ask", label: "AI Assistant", icon: Bot },
];

const SECONDARY_ITEMS: Array<{ id: NavSection; label: string; icon: LucideIcon }> = [
  { id: "recent", label: "Recent", icon: Clock },
  { id: "favorites", label: "Favorites", icon: Star },
  { id: "folders", label: "Folders", icon: Folder },
  { id: "tags", label: "Tags", icon: Tag },
  { id: "scan", label: "Scan & OCR", icon: ScanText },
  { id: "sync", label: "E2EE Sync", icon: RefreshCw },
  { id: "archived", label: "Archived", icon: Archive },
  { id: "trash", label: "Trash", icon: Trash2 },
  { id: "settings", label: "Settings & Help", icon: SettingsIcon },
];

export const Sidebar: React.FC<SidebarProps> = ({
  active,
  collapsed = false,
  onToggleCollapse,
  folders,
  selectedFolderId,
  tags,
  selectedTag,
  onSelect,
  onSelectFolder,
  onSelectTag,
  onCreateFolder,
  onRenameFolder,
  onDeleteFolder,
  onOpenSearch,
  onOpenVaultTools,
}) => {
  const [newFolderName, setNewFolderName] = useState("");
  const [parentForNew, setParentForNew] = useState<string>("");
  const [tagSearch, setTagSearch] = useState("");

  const handleAddFolder = async () => {
    if (!newFolderName.trim()) return;
    await onCreateFolder(newFolderName.trim(), parentForNew || null);
    setNewFolderName("");
  };

  const renderFolderNodes = (parentId: string | null, depth = 0): React.ReactNode => {
    const children = folders.filter((f) => f.parent_id === parentId);
    return children.map((folder) => {
      const isSelected = active === "folders" && selectedFolderId === folder.id;
      return (
        <div key={folder.id}>
          <div
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              paddingLeft: depth * 12,
              gap: 4,
            }}
          >
            <button
              type="button"
              onClick={() => {
                onSelect("folders");
                onSelectFolder(folder.id);
              }}
              className={`nav-item ${isSelected ? "active" : ""}`}
              style={{ flex: 1, padding: "5px 8px" }}
            >
              <span className="nav-left">
                <Folder size={13} />
                <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                  {folder.name}
                </span>
              </span>
              <span className="ds-caption">{folder.note_count}</span>
            </button>
            <button
              type="button"
              className="tool-btn"
              title="Rename folder"
              onClick={async () => {
                const next = window.prompt("Rename folder:", folder.name);
                if (next && next.trim()) {
                  await onRenameFolder(folder.id, next.trim());
                }
              }}
            >
              <Pencil size={11} />
            </button>
            <button
              type="button"
              className="tool-btn"
              title="Delete folder safely"
              onClick={() => onDeleteFolder(folder)}
            >
              <Trash2 size={11} />
            </button>
          </div>
          {renderFolderNodes(folder.id, depth + 1)}
        </div>
      );
    });
  };

  const filteredTags = tags.filter((t) =>
    t.name.toLowerCase().includes(tagSearch.trim().toLowerCase())
  );

  return (
    <aside className={`sidebar ${collapsed ? "is-collapsed" : ""}`}>
      <div>
        <div className="brand-box">
          <OrbyLogo size={30} withWordmark={!collapsed} withTagline={!collapsed} />
          {onToggleCollapse && (
            <button
              type="button"
              className="tool-btn"
              onClick={onToggleCollapse}
              title={collapsed ? "Expand sidebar (Ctrl+B)" : "Collapse sidebar (Ctrl+B)"}
              aria-label="Toggle sidebar"
            >
              {collapsed ? <ChevronRight size={15} /> : <ChevronLeft size={15} />}
            </button>
          )}
        </div>

        {!collapsed && (
          <div style={{ display: "flex", gap: 6, marginBottom: 8 }}>
            <button
              type="button"
              className="btn btn-sm"
              style={{ flex: 1, justifyContent: "space-between" }}
              onClick={onOpenSearch}
            >
              <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
                <Search size={13} />
                Search (FTS5)
              </span>
              <span className="ds-caption">Ctrl+K</span>
            </button>
            <button
              type="button"
              className="btn btn-sm"
              title="Backup, Restore, Import & Export"
              onClick={onOpenVaultTools}
            >
              <HardDrive size={13} />
            </button>
          </div>
        )}

        {!collapsed && <div className="nav-section-label">Core Workspace</div>}
        <nav className="nav-list" aria-label="Core modules">
          {PRIMARY_ITEMS.map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.id}
                type="button"
                title={item.label}
                onClick={() => onSelect(item.id)}
                className={`nav-item ${active === item.id ? "active" : ""}`}
              >
                <span className="nav-left">
                  <Icon size={16} />
                  {!collapsed && <span>{item.label}</span>}
                </span>
              </button>
            );
          })}
        </nav>

        {!collapsed && <div className="nav-section-label">Views &amp; Tools</div>}
        <nav className="nav-list" aria-label="Secondary views and tools">
          {SECONDARY_ITEMS.map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.id}
                type="button"
                title={item.label}
                onClick={() => onSelect(item.id)}
                className={`nav-item ${active === item.id ? "active" : ""}`}
              >
                <span className="nav-left">
                  <Icon size={15} />
                  {!collapsed && <span>{item.label}</span>}
                </span>
              </button>
            );
          })}
        </nav>

        {!collapsed && (
          <>
            <div className="nav-section-label">Folders</div>
            <div style={{ padding: "0 4px 8px" }}>
              <div style={{ display: "flex", gap: 4, marginBottom: 6 }}>
                <input
                  type="text"
                  className="input-control"
                  style={{ flex: 1, minWidth: 0 }}
                  value={newFolderName}
                  onChange={(e) => setNewFolderName(e.target.value)}
                  placeholder="New folder..."
                />
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={handleAddFolder}
                  title="Create folder"
                >
                  <FolderPlus size={13} />
                </button>
              </div>
              {folders.length > 0 && (
                <select
                  className="input-control"
                  style={{ width: "100%", marginBottom: 6 }}
                  value={parentForNew}
                  onChange={(e) => setParentForNew(e.target.value)}
                  aria-label="Parent folder for new folder"
                >
                  <option value="">Parent: Root</option>
                  {folders.map((f) => (
                    <option key={f.id} value={f.id}>
                      Parent: {f.name}
                    </option>
                  ))}
                </select>
              )}
              <div>{renderFolderNodes(null)}</div>
            </div>

            <div className="nav-section-label">Tags</div>
            <div style={{ padding: "0 4px 8px" }}>
              <input
                type="text"
                className="input-control"
                style={{ width: "100%", marginBottom: 6 }}
                value={tagSearch}
                onChange={(e) => setTagSearch(e.target.value)}
                placeholder="Filter tags..."
              />
              <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
                {filteredTags.slice(0, 20).map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    className="tag-chip"
                    style={{
                      cursor: "pointer",
                      borderColor:
                        active === "tags" && selectedTag === t.name
                          ? "var(--accent)"
                          : "var(--border-subtle)",
                    }}
                    onClick={() => {
                      onSelect("tags");
                      onSelectTag(t.name);
                    }}
                  >
                    #{t.name} ({t.note_count})
                  </button>
                ))}
              </div>
            </div>
          </>
        )}
      </div>

      {!collapsed && (
        <div className="sidebar-footer">
          <div>OrbyNotes · Design System V1.0</div>
          <div>100% Offline &amp; Local-First</div>
        </div>
      )}
    </aside>
  );
};
