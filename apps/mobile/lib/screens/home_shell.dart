import 'package:flutter/material.dart';
import '../data/local_db.dart';
import '../l10n/app_strings.dart';
import '../sync/sync_service.dart';
import '../theme/orby_theme.dart';
import '../ui/orby_widgets.dart';
import 'finance_vault_settings.dart';
import 'note_editor_screen.dart';
import 'study_knowledge_modules.dart';

enum OrbyModule {
  dashboard,
  notes,
  foldersTags,
  search,
  voice,
  tasks,
  projects,
  goals,
  calendar,
  study,
  knowledge,
  finance,
  vault,
  syncCenter,
}

class HomeShell extends StatefulWidget {
  final LocalDb localDb;
  final SyncService syncService;
  final OrbyThemePreference themePreference;
  final bool isHindi;
  final VoidCallback onCycleTheme;
  final ValueChanged<OrbyThemePreference> onSetTheme;
  final VoidCallback onToggleLang;
  final ValueChanged<bool> onSetLang;

  const HomeShell({
    super.key,
    required this.localDb,
    required this.syncService,
    required this.themePreference,
    required this.isHindi,
    required this.onCycleTheme,
    required this.onSetTheme,
    required this.onToggleLang,
    required this.onSetLang,
  });

  @override
  State<HomeShell> createState() => _HomeShellState();
}

class _HomeShellState extends State<HomeShell> {
  OrbyModule _selected = OrbyModule.dashboard;
  List<Map<String, Object?>> _notes = [];
  List<Map<String, Object?>> _tasks = [];
  List<Map<String, Object?>> _flashcards = [];
  List<Map<String, Object?>> _txs = [];
  List<Map<String, Object?>> _vaultDocs = [];
  int _outboxCount = 0;
  bool _syncEnabled = false;
  String? _selectedFolder;
  String? _selectedTag;
  String? _statusBanner;

  final _searchCtrl = TextEditingController();

  static const _bottomDestinations = [
    OrbyModule.dashboard,
    OrbyModule.notes,
    OrbyModule.tasks,
    OrbyModule.finance,
    OrbyModule.vault,
  ];

  @override
  void initState() {
    super.initState();
    _refresh();
  }

  @override
  void dispose() {
    _searchCtrl.dispose();
    super.dispose();
  }

  Future<void> _refresh() async {
    if (!widget.localDb.db.isOpen) return;
    final notes = await widget.localDb.listNotes(
      query: _searchCtrl.text,
      folder: _selected == OrbyModule.foldersTags ? _selectedFolder : null,
      tag: _selected == OrbyModule.foldersTags ? _selectedTag : null,
    );
    if (!widget.localDb.db.isOpen) return;
    final tasks = await widget.localDb.listTasks();
    if (!widget.localDb.db.isOpen) return;
    final cards = await widget.localDb.listFlashcards();
    if (!widget.localDb.db.isOpen) return;
    final txs = await widget.localDb.listTransactions();
    if (!widget.localDb.db.isOpen) return;
    final vault = await widget.localDb.listVaultDocs();
    if (!widget.localDb.db.isOpen) return;
    final outbox = await widget.localDb.pendingOutboxCount();
    if (!widget.localDb.db.isOpen) return;
    final syncState = await widget.localDb.getSyncState();
    if (!mounted) return;
    setState(() {
      _notes = notes;
      _tasks = tasks;
      _flashcards = cards;
      _txs = txs;
      _vaultDocs = vault;
      _outboxCount = outbox;
      _syncEnabled = (syncState['sync_enabled'] as int? ?? 0) == 1;
    });
  }

  String _moduleTitle(AppStrings s, OrbyModule m) {
    switch (m) {
      case OrbyModule.dashboard:
        return s.dashboard;
      case OrbyModule.notes:
        return s.notes;
      case OrbyModule.foldersTags:
        return s.foldersTags;
      case OrbyModule.search:
        return s.search;
      case OrbyModule.voice:
        return s.voice;
      case OrbyModule.tasks:
        return s.tasks;
      case OrbyModule.projects:
        return s.projects;
      case OrbyModule.goals:
        return s.goals;
      case OrbyModule.calendar:
        return s.calendar;
      case OrbyModule.study:
        return s.study;
      case OrbyModule.knowledge:
        return s.knowledge;
      case OrbyModule.finance:
        return s.finance;
      case OrbyModule.vault:
        return s.vault;
      case OrbyModule.syncCenter:
        return s.syncCenter;
    }
  }

  IconData _themeIcon() {
    switch (widget.themePreference) {
      case OrbyThemePreference.dark:
        return Icons.dark_mode;
      case OrbyThemePreference.light:
        return Icons.light_mode;
      case OrbyThemePreference.system:
        return Icons.brightness_auto;
    }
  }

  Future<void> _openNoteEditor({Map<String, Object?>? note}) async {
    final s = AppStrings(widget.isHindi);
    await Navigator.of(context).push<bool>(
      MaterialPageRoute(
        builder: (_) => NoteEditorScreen(
          localDb: widget.localDb,
          strings: s,
          initialNote: note,
          onOpenWikilink: (linkTitle) async {
            final matches = _notes.where(
              (n) => '${n['title'] ?? ''}'.toLowerCase() == linkTitle.toLowerCase(),
            );
            if (matches.isNotEmpty && mounted) {
              Navigator.of(context).pop();
              await _openNoteEditor(note: matches.first);
            } else if (mounted) {
              ScaffoldMessenger.of(context).showSnackBar(
                SnackBar(content: Text('No note titled "$linkTitle" found')),
              );
            }
          },
        ),
      ),
    );
    await _refresh();
  }

  Future<void> _openTaskDialog({Map<String, Object?>? existing}) async {
    final s = AppStrings(widget.isHindi);
    final titleCtrl = TextEditingController(text: '${existing?['title'] ?? ''}');
    final projectCtrl = TextEditingController(
      text: '${existing?['project_name'] ?? 'Personal'}',
    );
    final goalCtrl = TextEditingController(
      text: '${existing?['goal_name'] ?? 'Daily Execution'}',
    );
    var priority = '${existing?['priority'] ?? 'medium'}';
    var dueDate = existing?['due_date'] as String?;
    String? err;

    final saved = await showDialog<bool>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDlg) => AlertDialog(
          title: Text(existing == null ? s.newTask : s.edit),
          content: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                TextField(
                  controller: titleCtrl,
                  decoration: InputDecoration(labelText: s.taskTitleLabel),
                ),
                const SizedBox(height: 8),
                DropdownButtonFormField<String>(
                  initialValue: priority,
                  decoration: InputDecoration(labelText: s.priorityLabel),
                  items: const [
                    DropdownMenuItem(value: 'low', child: Text('Low')),
                    DropdownMenuItem(value: 'medium', child: Text('Medium')),
                    DropdownMenuItem(value: 'high', child: Text('High')),
                  ],
                  onChanged: (v) {
                    if (v != null) setDlg(() => priority = v);
                  },
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: projectCtrl,
                  decoration: InputDecoration(labelText: s.projectLabel),
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: goalCtrl,
                  decoration: InputDecoration(labelText: s.goalLabel),
                ),
                const SizedBox(height: 8),
                Row(
                  children: [
                    Expanded(child: Text('${s.dueDateLabel}: ${dueDate ?? 'None'}')),
                    TextButton(
                      onPressed: () async {
                        final picked = await showDatePicker(
                          context: ctx,
                          initialDate: DateTime.tryParse(dueDate ?? '') ?? DateTime.now(),
                          firstDate: DateTime(2020),
                          lastDate: DateTime(2100),
                        );
                        if (picked != null) {
                          setDlg(() => dueDate = picked.toIso8601String().substring(0, 10));
                        }
                      },
                      child: const Text('Pick'),
                    ),
                  ],
                ),
                if (err != null)
                  Text(err!, style: const TextStyle(color: OrbyTokens.errorRed)),
              ],
            ),
          ),
          actions: [
            TextButton(onPressed: () => Navigator.pop(ctx, false), child: Text(s.cancel)),
            ElevatedButton(
              onPressed: () async {
                if (titleCtrl.text.trim().isEmpty) {
                  setDlg(() => err = s.requiredTitle);
                  return;
                }
                await widget.localDb.upsertTask(
                  (existing?['id'] as String?) ??
                      't_${DateTime.now().millisecondsSinceEpoch}',
                  titleCtrl.text.trim(),
                  priority: priority,
                  status: '${existing?['status'] ?? 'inbox'}',
                  dueDate: dueDate,
                  projectName: projectCtrl.text,
                  goalName: goalCtrl.text,
                );
                if (ctx.mounted) Navigator.pop(ctx, true);
              },
              child: Text(s.save),
            ),
          ],
        ),
      ),
    );
    titleCtrl.dispose();
    projectCtrl.dispose();
    goalCtrl.dispose();
    if (saved == true) await _refresh();
  }

  Future<void> _confirmDeleteTask(String id) async {
    final s = AppStrings(widget.isHindi);
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(s.confirmDeleteTitle),
        content: Text(s.confirmDeleteBody),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx, false), child: Text(s.cancel)),
          ElevatedButton(
            style: ElevatedButton.styleFrom(backgroundColor: OrbyTokens.errorRed),
            onPressed: () => Navigator.pop(ctx, true),
            child: Text(s.delete),
          ),
        ],
      ),
    );
    if (ok == true) {
      await widget.localDb.deleteTask(id);
      await _refresh();
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = AppStrings(widget.isHindi);
    final bottomIndex = _bottomDestinations.indexOf(_selected);

    return PopScope(
      canPop: _selected == OrbyModule.dashboard,
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop && _selected != OrbyModule.dashboard) {
          setState(() => _selected = OrbyModule.dashboard);
        }
      },
      child: Scaffold(
        appBar: AppBar(
          title: Row(
            children: [
              const OrbyBrandMark(size: 28),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  '${s.appTitle} • ${_moduleTitle(s, _selected)}',
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w700),
                ),
              ),
            ],
          ),
          actions: [
            IconButton(
              tooltip: 'EN / HI',
              constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
              onPressed: widget.onToggleLang,
              icon: const Icon(Icons.translate),
            ),
            IconButton(
              tooltip: 'Theme (${widget.themePreference.name})',
              constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
              onPressed: widget.onCycleTheme,
              icon: Icon(_themeIcon()),
            ),
          ],
        ),
        drawer: Drawer(
          child: SafeArea(
            child: ListView(
              children: [
                DrawerHeader(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      const Row(
                        children: [
                          OrbyBrandMark(size: 36),
                          SizedBox(width: 10),
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  'OrbyNotes',
                                  style: TextStyle(fontSize: 19, fontWeight: FontWeight.bold),
                                ),
                                Text(
                                  'Capture • Organize • Learn • Achieve',
                                  style: TextStyle(fontSize: 10.5),
                                  overflow: TextOverflow.ellipsis,
                                ),
                              ],
                            ),
                          ),
                        ],
                      ),
                      const Spacer(),
                      OrbyStatusBadge(
                        text: _syncEnabled ? 'Sync On • Outbox: $_outboxCount' : 'Local-Only Mode',
                        color: _syncEnabled ? OrbyTokens.electricCyan : OrbyTokens.successGreen,
                      ),
                    ],
                  ),
                ),
                for (final m in OrbyModule.values)
                  ListTile(
                    minTileHeight: 48,
                    selected: _selected == m,
                    title: Text(_moduleTitle(s, m)),
                    onTap: () {
                      setState(() {
                        _selected = m;
                        _statusBanner = null;
                      });
                      Navigator.pop(context);
                      _refresh();
                    },
                  ),
              ],
            ),
          ),
        ),
        body: SafeArea(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              children: [
                if (_statusBanner != null)
                  Card(
                    margin: const EdgeInsets.only(bottom: 10),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                      child: Row(
                        children: [
                          const Icon(Icons.info_outline, size: 18),
                          const SizedBox(width: 8),
                          Expanded(child: Text(_statusBanner!)),
                          IconButton(
                            icon: const Icon(Icons.close, size: 18),
                            onPressed: () => setState(() => _statusBanner = null),
                          ),
                        ],
                      ),
                    ),
                  ),
                Expanded(child: _buildBody(s)),
              ],
            ),
          ),
        ),
        bottomNavigationBar: NavigationBar(
          selectedIndex: bottomIndex >= 0 ? bottomIndex : 0,
          onDestinationSelected: (idx) {
            setState(() {
              _selected = _bottomDestinations[idx];
              _statusBanner = null;
            });
            _refresh();
          },
          destinations: [
            NavigationDestination(icon: const Icon(Icons.dashboard_outlined), label: s.dashboard),
            NavigationDestination(icon: const Icon(Icons.description_outlined), label: s.notes),
            NavigationDestination(icon: const Icon(Icons.check_circle_outline), label: s.tasks),
            NavigationDestination(
              icon: const Icon(Icons.account_balance_wallet_outlined),
              label: s.finance,
            ),
            NavigationDestination(icon: const Icon(Icons.shield_outlined), label: s.vault),
          ],
        ),
      ),
    );
  }

  Widget _buildBody(AppStrings s) {
    switch (_selected) {
      case OrbyModule.dashboard:
        return _buildDashboard(s);
      case OrbyModule.notes:
      case OrbyModule.foldersTags:
      case OrbyModule.search:
        return _buildNotesWorkspace(s);
      case OrbyModule.tasks:
      case OrbyModule.projects:
      case OrbyModule.goals:
      case OrbyModule.calendar:
        return _buildProductivityWorkspace(s);
      case OrbyModule.study:
        return StudyModuleView(
          localDb: widget.localDb,
          strings: s,
          flashcards: _flashcards,
          onRefresh: _refresh,
        );
      case OrbyModule.knowledge:
        return KnowledgeModuleView(
          strings: s,
          notes: _notes,
          onOpenNote: (n) => _openNoteEditor(note: n),
        );
      case OrbyModule.voice:
        return VoiceUnavailableView(strings: s);
      case OrbyModule.finance:
        return FinanceModuleView(
          localDb: widget.localDb,
          strings: s,
          transactions: _txs,
          onRefresh: _refresh,
        );
      case OrbyModule.vault:
        return VaultModuleView(
          localDb: widget.localDb,
          strings: s,
          onRefresh: _refresh,
        );
      case OrbyModule.syncCenter:
        return SettingsSyncView(
          localDb: widget.localDb,
          syncService: widget.syncService,
          strings: s,
          themePreference: widget.themePreference,
          isHindi: widget.isHindi,
          onSetTheme: widget.onSetTheme,
          onSetLang: widget.onSetLang,
          onRefresh: _refresh,
          onBanner: (msg) => setState(() => _statusBanner = msg),
        );
    }
  }

  Widget _buildDashboard(AppStrings s) {
    final fin = LocalDb.summarizeTransactions(_txs);
    final net = (fin['net_minor'] ?? 0) / 100;
    return ListView(
      children: [
        Card(
          margin: const EdgeInsets.only(bottom: 12),
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  s.welcomeTitle,
                  style: Theme.of(context).textTheme.titleMedium?.copyWith(fontWeight: FontWeight.bold),
                ),
                const SizedBox(height: 4),
                Text(s.subtitle, style: Theme.of(context).textTheme.bodySmall),
                const SizedBox(height: 10),
                Wrap(
                  spacing: 8,
                  runSpacing: 6,
                  children: [
                    OrbyStatusBadge(text: s.offlineBadge, color: OrbyTokens.successGreen),
                    OrbyStatusBadge(
                      text: _syncEnabled ? 'Sync Ready ($_outboxCount pending)' : 'Local-Only',
                      color: _syncEnabled ? OrbyTokens.electricCyan : OrbyTokens.warningAmber,
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
        Text(s.quickActions, style: Theme.of(context).textTheme.titleSmall),
        const SizedBox(height: 8),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            ElevatedButton.icon(
              onPressed: () => _openNoteEditor(),
              icon: const Icon(Icons.note_add_outlined),
              label: Text(s.newNote),
            ),
            OutlinedButton.icon(
              onPressed: () => _openTaskDialog(),
              icon: const Icon(Icons.add_task_outlined),
              label: Text(s.newTask),
            ),
          ],
        ),
        const SizedBox(height: 12),
        OrbyMetricCard(
          label: s.notes,
          value: '${_notes.length}',
          subtitle: 'Local offline Markdown notes',
          icon: Icons.description_outlined,
        ),
        OrbyMetricCard(
          label: s.tasks,
          value: '${_tasks.length}',
          subtitle: 'Tasks tracked offline',
          icon: Icons.check_circle_outline,
        ),
        OrbyMetricCard(
          label: s.study,
          value: '${_flashcards.length}',
          subtitle: 'Offline flashcards',
          icon: Icons.style_outlined,
        ),
        OrbyMetricCard(
          label: s.finance,
          value: '₹${net.toStringAsFixed(2)}',
          subtitle: '${_txs.length} transactions logged',
          icon: Icons.account_balance_wallet_outlined,
        ),
        OrbyMetricCard(
          label: s.vault,
          value: '${_vaultDocs.length}',
          subtitle: 'Protected metadata records',
          icon: Icons.shield_outlined,
        ),
      ],
    );
  }

  Widget _buildNotesWorkspace(AppStrings s) {
    final folders = _notes.map((n) => '${n['folder_name'] ?? 'Inbox'}').toSet().toList()..sort();
    final tags = _notes
        .expand((n) => '${n['tags_csv'] ?? ''}'.split(','))
        .map((t) => t.trim())
        .where((t) => t.isNotEmpty)
        .toSet()
        .toList()
      ..sort();

    return Column(
      children: [
        TextField(
          controller: _searchCtrl,
          onChanged: (_) => _refresh(),
          decoration: InputDecoration(
            labelText: s.searchNotesHint,
            suffixIcon: _searchCtrl.text.isEmpty
                ? const Icon(Icons.search)
                : IconButton(
                    icon: const Icon(Icons.clear),
                    onPressed: () {
                      _searchCtrl.clear();
                      _refresh();
                    },
                  ),
          ),
        ),
        if (_selected == OrbyModule.foldersTags && (folders.isNotEmpty || tags.isNotEmpty)) ...[
          const SizedBox(height: 8),
          SizedBox(
            height: 40,
            child: ListView(
              scrollDirection: Axis.horizontal,
              children: [
                Padding(
                  padding: const EdgeInsets.only(right: 6),
                  child: FilterChip(
                    label: const Text('All'),
                    selected: _selectedFolder == null && _selectedTag == null,
                    onSelected: (_) {
                      setState(() {
                        _selectedFolder = null;
                        _selectedTag = null;
                      });
                      _refresh();
                    },
                  ),
                ),
                for (final f in folders)
                  Padding(
                    padding: const EdgeInsets.only(right: 6),
                    child: FilterChip(
                      label: Text(f),
                      selected: _selectedFolder == f,
                      onSelected: (sel) {
                        setState(() {
                          _selectedFolder = sel ? f : null;
                          _selectedTag = null;
                        });
                        _refresh();
                      },
                    ),
                  ),
                for (final t in tags)
                  Padding(
                    padding: const EdgeInsets.only(right: 6),
                    child: FilterChip(
                      label: Text('#$t'),
                      selected: _selectedTag == t,
                      onSelected: (sel) {
                        setState(() {
                          _selectedTag = sel ? t : null;
                          _selectedFolder = null;
                        });
                        _refresh();
                      },
                    ),
                  ),
              ],
            ),
          ),
        ],
        const SizedBox(height: 10),
        SizedBox(
          width: double.infinity,
          child: ElevatedButton.icon(
            onPressed: () => _openNoteEditor(),
            icon: const Icon(Icons.add),
            label: Text(s.newNote),
          ),
        ),
        const SizedBox(height: 10),
        Expanded(
          child: _notes.isEmpty
              ? Center(
                  child: Card(
                    child: Padding(
                      padding: const EdgeInsets.all(16),
                      child: Text(s.noNotes, textAlign: TextAlign.center),
                    ),
                  ),
                )
              : ListView.builder(
                  itemCount: _notes.length,
                  itemBuilder: (ctx, i) {
                    final n = _notes[i];
                    final tagsCsv = '${n['tags_csv'] ?? ''}';
                    return Card(
                      margin: const EdgeInsets.only(bottom: 8),
                      child: ListTile(
                        minTileHeight: 48,
                        onTap: () => _openNoteEditor(note: n),
                        title: Text('${n['title'] ?? ''}'),
                        subtitle: Text(
                          '${n['folder_name'] ?? 'Inbox'}${tagsCsv.isNotEmpty ? ' • $tagsCsv' : ''}\n${n['content'] ?? ''}',
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                        ),
                        isThreeLine: true,
                        trailing: const Icon(Icons.chevron_right),
                      ),
                    );
                  },
                ),
        ),
      ],
    );
  }

  Widget _buildProductivityWorkspace(AppStrings s) {
    final grouped = <String, List<Map<String, Object?>>>{};
    for (final t in _tasks) {
      final key = switch (_selected) {
        OrbyModule.projects => '${t['project_name'] ?? 'Personal'}',
        OrbyModule.goals => '${t['goal_name'] ?? 'Daily Execution'}',
        OrbyModule.calendar => '${t['due_date'] ?? 'Unscheduled'}',
        _ => 'All Tasks',
      };
      grouped.putIfAbsent(key, () => []).add(t);
    }

    return Column(
      children: [
        SizedBox(
          width: double.infinity,
          child: ElevatedButton.icon(
            onPressed: () => _openTaskDialog(),
            icon: const Icon(Icons.add_task),
            label: Text(s.newTask),
          ),
        ),
        const SizedBox(height: 10),
        Expanded(
          child: _tasks.isEmpty
              ? Center(
                  child: Card(
                    child: Padding(
                      padding: const EdgeInsets.all(16),
                      child: Text(s.noTasks, textAlign: TextAlign.center),
                    ),
                  ),
                )
              : ListView(
                  children: [
                    for (final entry in grouped.entries) ...[
                      if (_selected != OrbyModule.tasks)
                        Padding(
                          padding: const EdgeInsets.symmetric(vertical: 6),
                          child: Text(
                            '${entry.key} (${entry.value.length})',
                            style: Theme.of(context)
                                .textTheme
                                .titleSmall
                                ?.copyWith(color: OrbyTokens.electricCyan),
                          ),
                        ),
                      for (final t in entry.value)
                        Card(
                          margin: const EdgeInsets.only(bottom: 8),
                          child: ListTile(
                            minTileHeight: 48,
                            leading: Checkbox(
                              value: t['status'] == 'done',
                              onChanged: (checked) async {
                                await widget.localDb.toggleTaskCompleted(
                                  t['id'] as String,
                                  checked ?? false,
                                );
                                await _refresh();
                              },
                            ),
                            onTap: () => _openTaskDialog(existing: t),
                            title: Text(
                              '${t['title'] ?? ''}',
                              style: TextStyle(
                                decoration: t['status'] == 'done'
                                    ? TextDecoration.lineThrough
                                    : null,
                              ),
                            ),
                            subtitle: Text(
                              '${t['priority']} • ${t['project_name']} • ${t['goal_name']}'
                              '${t['due_date'] != null ? ' • Due ${t['due_date']}' : ''}',
                            ),
                            trailing: IconButton(
                              icon: const Icon(Icons.delete_outline, size: 20),
                              onPressed: () => _confirmDeleteTask(t['id'] as String),
                            ),
                          ),
                        ),
                    ],
                  ],
                ),
        ),
      ],
    );
  }
}
