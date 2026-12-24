import 'dart:io';
import 'package:flutter/material.dart';
import 'package:path/path.dart' as p;
import '../data/local_db.dart';
import '../l10n/app_strings.dart';
import '../sync/sync_service.dart';
import '../theme/orby_theme.dart';
import '../ui/orby_widgets.dart';

class FinanceModuleView extends StatefulWidget {
  final LocalDb localDb;
  final AppStrings strings;
  final List<Map<String, Object?>> transactions;
  final Future<void> Function() onRefresh;

  const FinanceModuleView({
    super.key,
    required this.localDb,
    required this.strings,
    required this.transactions,
    required this.onRefresh,
  });

  @override
  State<FinanceModuleView> createState() => _FinanceModuleViewState();
}

class _FinanceModuleViewState extends State<FinanceModuleView> {
  Future<void> _openTxDialog({Map<String, Object?>? existing}) async {
    final s = widget.strings;
    final titleCtrl = TextEditingController(text: '${existing?['title'] ?? ''}');
    final amtCtrl = TextEditingController(
      text: existing == null
          ? ''
          : (((existing['amount_minor'] as int?) ?? 0) / 100).toStringAsFixed(2),
    );
    final catCtrl = TextEditingController(
      text: '${existing?['category_name'] ?? 'General'}',
    );
    final accCtrl = TextEditingController(
      text: '${existing?['account_name'] ?? 'Savings'}',
    );
    var txType = '${existing?['tx_type'] ?? 'expense'}';
    var txDate = '${existing?['tx_date'] ?? DateTime.now().toIso8601String().substring(0, 10)}';
    String? err;

    final saved = await showDialog<bool>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDlg) => AlertDialog(
          title: Text(existing == null ? s.addTransaction : s.edit),
          content: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                DropdownButtonFormField<String>(
                  initialValue: txType,
                  decoration: const InputDecoration(labelText: 'Type'),
                  items: [
                    DropdownMenuItem(value: 'expense', child: Text(s.expense)),
                    DropdownMenuItem(value: 'income', child: Text(s.income)),
                    DropdownMenuItem(value: 'transfer', child: Text(s.transfer)),
                  ],
                  onChanged: (v) {
                    if (v != null) setDlg(() => txType = v);
                  },
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: titleCtrl,
                  decoration: InputDecoration(labelText: s.titleLabel),
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: amtCtrl,
                  keyboardType: const TextInputType.numberWithOptions(decimal: true),
                  decoration: InputDecoration(labelText: s.amountInr),
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: catCtrl,
                  decoration: InputDecoration(labelText: s.categoryLabel),
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: accCtrl,
                  decoration: InputDecoration(labelText: s.accountLabel),
                ),
                const SizedBox(height: 8),
                Row(
                  children: [
                    Expanded(child: Text('Date: $txDate')),
                    TextButton(
                      onPressed: () async {
                        final picked = await showDatePicker(
                          context: ctx,
                          initialDate: DateTime.tryParse(txDate) ?? DateTime.now(),
                          firstDate: DateTime(2000),
                          lastDate: DateTime(2100),
                        );
                        if (picked != null) {
                          setDlg(() => txDate = picked.toIso8601String().substring(0, 10));
                        }
                      },
                      child: const Text('Pick'),
                    ),
                  ],
                ),
                if (err != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 6),
                    child: Text(err!, style: const TextStyle(color: OrbyTokens.errorRed)),
                  ),
              ],
            ),
          ),
          actions: [
            TextButton(onPressed: () => Navigator.pop(ctx, false), child: Text(s.cancel)),
            ElevatedButton(
              onPressed: () async {
                final val = double.tryParse(amtCtrl.text.trim());
                if (titleCtrl.text.trim().isEmpty) {
                  setDlg(() => err = s.requiredTitle);
                  return;
                }
                if (val == null || val <= 0) {
                  setDlg(() => err = s.invalidAmount);
                  return;
                }
                await widget.localDb.addTransaction(
                  (existing?['id'] as String?) ??
                      'tx_${DateTime.now().millisecondsSinceEpoch}',
                  txType,
                  titleCtrl.text,
                  (val * 100).round(),
                  catCtrl.text,
                  accountName: accCtrl.text,
                  txDate: txDate,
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
    amtCtrl.dispose();
    catCtrl.dispose();
    accCtrl.dispose();
    if (saved == true) await widget.onRefresh();
  }

  Future<void> _confirmDelete(String id) async {
    final s = widget.strings;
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
      await widget.localDb.deleteTransaction(id);
      await widget.onRefresh();
    }
  }

  String _fmt(int minor) => '₹${(minor / 100).toStringAsFixed(2)}';

  @override
  Widget build(BuildContext context) {
    final s = widget.strings;
    final summary = LocalDb.summarizeTransactions(widget.transactions);
    final net = summary['net_minor'] ?? 0;

    return ListView(
      children: [
        Card(
          margin: const EdgeInsets.only(bottom: 12),
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(s.netBalance, style: Theme.of(context).textTheme.labelMedium),
                const SizedBox(height: 4),
                Text(
                  _fmt(net),
                  style: Theme.of(context).textTheme.headlineSmall?.copyWith(
                        fontWeight: FontWeight.bold,
                        color: net >= 0 ? OrbyTokens.successGreen : OrbyTokens.errorRed,
                      ),
                ),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 16,
                  runSpacing: 6,
                  children: [
                    Text('${s.income}: ${_fmt(summary['income_minor'] ?? 0)}',
                        style: const TextStyle(color: OrbyTokens.successGreen)),
                    Text('${s.expense}: ${_fmt(summary['expense_minor'] ?? 0)}',
                        style: const TextStyle(color: OrbyTokens.errorRed)),
                    Text('${s.transfer}: ${_fmt(summary['transfer_minor'] ?? 0)}',
                        style: const TextStyle(color: OrbyTokens.electricCyan)),
                  ],
                ),
              ],
            ),
          ),
        ),
        ElevatedButton.icon(
          onPressed: () => _openTxDialog(),
          icon: const Icon(Icons.add),
          label: Text(s.addTransaction),
        ),
        const SizedBox(height: 12),
        if (widget.transactions.isEmpty)
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Text(s.noTransactions),
            ),
          )
        else
          for (final tx in widget.transactions)
            Card(
              margin: const EdgeInsets.only(bottom: 8),
              child: ListTile(
                minTileHeight: 48,
                onTap: () => _openTxDialog(existing: tx),
                title: Text('${tx['title'] ?? ''}'),
                subtitle: Text(
                  '${tx['tx_type']} • ${tx['category_name']} • ${tx['account_name']} • ${tx['tx_date']}',
                ),
                trailing: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Text(
                      _fmt((tx['amount_minor'] as int?) ?? 0),
                      style: TextStyle(
                        fontWeight: FontWeight.bold,
                        color: tx['tx_type'] == 'income'
                            ? OrbyTokens.successGreen
                            : tx['tx_type'] == 'transfer'
                                ? OrbyTokens.electricCyan
                                : OrbyTokens.errorRed,
                      ),
                    ),
                    IconButton(
                      icon: const Icon(Icons.delete_outline, size: 20),
                      onPressed: () => _confirmDelete(tx['id'] as String),
                    ),
                  ],
                ),
              ),
            ),
      ],
    );
  }
}

class VaultModuleView extends StatefulWidget {
  final LocalDb localDb;
  final AppStrings strings;
  final Future<void> Function() onRefresh;

  const VaultModuleView({
    super.key,
    required this.localDb,
    required this.strings,
    required this.onRefresh,
  });

  @override
  State<VaultModuleView> createState() => _VaultModuleViewState();
}

class _VaultModuleViewState extends State<VaultModuleView> {
  final _searchCtrl = TextEditingController();
  List<Map<String, Object?>> _docs = [];

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _searchCtrl.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    if (!widget.localDb.db.isOpen) return;
    final docs = await widget.localDb.listVaultDocs(query: _searchCtrl.text);
    if (mounted) setState(() => _docs = docs);
  }

  Future<void> _openAddDialog() async {
    final s = widget.strings;
    final titleCtrl = TextEditingController();
    final refCtrl = TextEditingController();
    final notesCtrl = TextEditingController();
    var category = 'Identity';
    String? expiryDate;
    String? err;

    final saved = await showDialog<bool>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDlg) => AlertDialog(
          title: Text(s.addVaultDoc),
          content: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                TextField(
                  controller: titleCtrl,
                  decoration: InputDecoration(labelText: s.docTitleLabel),
                ),
                const SizedBox(height: 8),
                DropdownButtonFormField<String>(
                  initialValue: category,
                  decoration: InputDecoration(labelText: s.categoryLabel),
                  items: const [
                    DropdownMenuItem(value: 'Identity', child: Text('Identity')),
                    DropdownMenuItem(value: 'Insurance', child: Text('Insurance')),
                    DropdownMenuItem(value: 'Medical', child: Text('Medical')),
                    DropdownMenuItem(value: 'Education', child: Text('Education')),
                    DropdownMenuItem(value: 'Financial', child: Text('Financial')),
                    DropdownMenuItem(value: 'Other', child: Text('Other')),
                  ],
                  onChanged: (v) {
                    if (v != null) setDlg(() => category = v);
                  },
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: refCtrl,
                  decoration: InputDecoration(labelText: s.sensitiveIdLabel),
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: notesCtrl,
                  maxLines: 2,
                  decoration: InputDecoration(labelText: s.vaultNotesLabel),
                ),
                const SizedBox(height: 8),
                Row(
                  children: [
                    Expanded(child: Text('${s.expiryDateLabel}: ${expiryDate ?? 'None'}')),
                    TextButton(
                      onPressed: () async {
                        final picked = await showDatePicker(
                          context: ctx,
                          initialDate: DateTime.now().add(const Duration(days: 365)),
                          firstDate: DateTime(2000),
                          lastDate: DateTime(2100),
                        );
                        if (picked != null) {
                          setDlg(() => expiryDate = picked.toIso8601String().substring(0, 10));
                        }
                      },
                      child: const Text('Pick'),
                    ),
                  ],
                ),
                if (err != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 6),
                    child: Text(err!, style: const TextStyle(color: OrbyTokens.errorRed)),
                  ),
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
                await widget.localDb.addVaultDoc(
                  'vd_${DateTime.now().millisecondsSinceEpoch}',
                  titleCtrl.text,
                  category,
                  refCtrl.text,
                  expiryDate: expiryDate,
                  notes: notesCtrl.text,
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
    refCtrl.dispose();
    notesCtrl.dispose();
    if (saved == true) {
      await _load();
      await widget.onRefresh();
    }
  }

  ({String label, Color color}) _expiryBadge(String? expiry) {
    if (expiry == null || expiry.isEmpty) {
      return (label: 'No Expiry', color: OrbyTokens.electricCyan);
    }
    final dt = DateTime.tryParse(expiry);
    if (dt == null) return (label: expiry, color: OrbyTokens.electricCyan);
    final days = dt.difference(DateTime.now()).inDays;
    if (days < 0) return (label: 'Expired ($expiry)', color: OrbyTokens.errorRed);
    if (days <= 30) return (label: 'Expiring Soon ($expiry)', color: OrbyTokens.warningAmber);
    return (label: 'Valid ($expiry)', color: OrbyTokens.successGreen);
  }

  Future<void> _previewDoc(Map<String, Object?> doc) async {
    final s = widget.strings;
    final exp = _expiryBadge(doc['expiry_date'] as String?);
    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text('${doc['title'] ?? ''}'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('${s.categoryLabel}: ${doc['category'] ?? ''}'),
            const SizedBox(height: 6),
            Text('Masked Ref: ${doc['masked_ref'] ?? ''}'),
            const SizedBox(height: 6),
            OrbyStatusBadge(text: exp.label, color: exp.color),
            const SizedBox(height: 8),
            Text(
              'SHA-256: ${doc['sha256_hash'] ?? ''}',
              style: const TextStyle(fontSize: 11),
            ),
            if ('${doc['notes'] ?? ''}'.isNotEmpty) ...[
              const SizedBox(height: 8),
              Text('${s.vaultNotesLabel}: ${doc['notes']}'),
            ],
          ],
        ),
        actions: [
          TextButton(
            style: TextButton.styleFrom(foregroundColor: OrbyTokens.errorRed),
            onPressed: () async {
              Navigator.pop(ctx);
              await _confirmDelete(doc['id'] as String);
            },
            child: Text(s.delete),
          ),
          ElevatedButton(onPressed: () => Navigator.pop(ctx), child: Text(s.close)),
        ],
      ),
    );
  }

  Future<void> _confirmDelete(String id) async {
    final s = widget.strings;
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
      await widget.localDb.deleteVaultDoc(id);
      await _load();
      await widget.onRefresh();
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.strings;
    return ListView(
      children: [
        Card(
          margin: const EdgeInsets.only(bottom: 10),
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Row(
              children: [
                const Icon(Icons.privacy_tip_outlined, color: OrbyTokens.electricCyan),
                const SizedBox(width: 10),
                Expanded(child: Text(s.vaultPrivacyNote, style: const TextStyle(fontSize: 12))),
              ],
            ),
          ),
        ),
        TextField(
          controller: _searchCtrl,
          onChanged: (_) => _load(),
          decoration: InputDecoration(
            labelText: s.vaultSearchHint,
            suffixIcon: _searchCtrl.text.isEmpty
                ? const Icon(Icons.search)
                : IconButton(
                    icon: const Icon(Icons.clear),
                    onPressed: () {
                      _searchCtrl.clear();
                      _load();
                    },
                  ),
          ),
        ),
        const SizedBox(height: 10),
        ElevatedButton.icon(
          onPressed: _openAddDialog,
          icon: const Icon(Icons.add_moderator_outlined),
          label: Text(s.addVaultDoc),
        ),
        const SizedBox(height: 12),
        if (_docs.isEmpty)
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Text(s.noVaultDocs),
            ),
          )
        else
          for (final d in _docs)
            Card(
              margin: const EdgeInsets.only(bottom: 8),
              child: ListTile(
                minTileHeight: 48,
                onTap: () => _previewDoc(d),
                title: Text('${d['title'] ?? ''}'),
                subtitle: Text(
                  '${d['category']} • ${d['masked_ref']} • ${d['expiry_date'] ?? 'No Expiry'}',
                ),
                trailing: IconButton(
                  icon: const Icon(Icons.delete_outline, size: 20),
                  onPressed: () => _confirmDelete(d['id'] as String),
                ),
              ),
            ),
      ],
    );
  }
}

class SettingsSyncView extends StatefulWidget {
  final LocalDb localDb;
  final SyncService syncService;
  final AppStrings strings;
  final OrbyThemePreference themePreference;
  final bool isHindi;
  final ValueChanged<OrbyThemePreference> onSetTheme;
  final ValueChanged<bool> onSetLang;
  final Future<void> Function() onRefresh;
  final ValueChanged<String?> onBanner;

  const SettingsSyncView({
    super.key,
    required this.localDb,
    required this.syncService,
    required this.strings,
    required this.themePreference,
    required this.isHindi,
    required this.onSetTheme,
    required this.onSetLang,
    required this.onRefresh,
    required this.onBanner,
  });

  @override
  State<SettingsSyncView> createState() => _SettingsSyncViewState();
}

class _SettingsSyncViewState extends State<SettingsSyncView> {
  final _urlCtrl = TextEditingController();
  final _accCtrl = TextEditingController();
  final _passCtrl = TextEditingController();
  Map<String, Object?>? _stats;
  Map<String, Object?>? _syncState;
  bool _busy = false;

  @override
  void initState() {
    super.initState();
    _loadInfo();
  }

  @override
  void dispose() {
    _urlCtrl.dispose();
    _accCtrl.dispose();
    _passCtrl.dispose();
    super.dispose();
  }

  Future<void> _loadInfo() async {
    if (!widget.localDb.db.isOpen) return;
    final stats = await widget.localDb.getStorageStats();
    final sync = await widget.localDb.getSyncState();
    if (!mounted) return;
    setState(() {
      _stats = stats;
      _syncState = sync;
      if (_urlCtrl.text.isEmpty) _urlCtrl.text = '${sync['server_url'] ?? ''}';
      if (_accCtrl.text.isEmpty) _accCtrl.text = '${sync['account_id'] ?? ''}';
    });
  }

  Future<void> _exportBackup() async {
    final jsonStr = await widget.localDb.exportBackupJson();
    final baseDir = widget.localDb.dbPath != null
        ? p.dirname(widget.localDb.dbPath!)
        : Directory.systemTemp.path;
    final fileName = 'orbynotes_backup_${DateTime.now().millisecondsSinceEpoch}.json';
    final outFile = File(p.join(baseDir, fileName));
    await outFile.writeAsString(jsonStr);
    widget.onBanner('Local backup saved: ${outFile.path}');
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.strings;
    final syncEnabled = (_syncState?['sync_enabled'] as int? ?? 0) == 1;
    final dbBytes = (_stats?['db_size_bytes'] as int?) ?? 0;

    return ListView(
      children: [
        Card(
          margin: const EdgeInsets.only(bottom: 12),
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(s.appearanceSection, style: Theme.of(context).textTheme.titleMedium),
                const SizedBox(height: 10),
                DropdownButtonFormField<OrbyThemePreference>(
                  initialValue: widget.themePreference,
                  decoration: InputDecoration(labelText: s.themeLabel),
                  items: const [
                    DropdownMenuItem(value: OrbyThemePreference.dark, child: Text('Dark (Default)')),
                    DropdownMenuItem(value: OrbyThemePreference.light, child: Text('Light')),
                    DropdownMenuItem(value: OrbyThemePreference.system, child: Text('System')),
                  ],
                  onChanged: (v) {
                    if (v != null) widget.onSetTheme(v);
                  },
                ),
                const SizedBox(height: 10),
                DropdownButtonFormField<bool>(
                  initialValue: widget.isHindi,
                  decoration: InputDecoration(labelText: s.languageLabel),
                  items: const [
                    DropdownMenuItem(value: false, child: Text('English')),
                    DropdownMenuItem(value: true, child: Text('हिंदी (Hindi)')),
                  ],
                  onChanged: (v) {
                    if (v != null) widget.onSetLang(v);
                  },
                ),
              ],
            ),
          ),
        ),
        Card(
          margin: const EdgeInsets.only(bottom: 12),
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(s.storageSection, style: Theme.of(context).textTheme.titleMedium),
                const SizedBox(height: 8),
                Text(
                  'SQLite Size: ${(dbBytes / 1024).toStringAsFixed(1)} KB\n'
                  'Notes: ${_stats?['notes'] ?? 0} • Tasks: ${_stats?['tasks'] ?? 0} • '
                  'Cards: ${_stats?['flashcards'] ?? 0}\n'
                  'Finance: ${_stats?['finance_txs'] ?? 0} • Vault: ${_stats?['vault_docs'] ?? 0} • '
                  'Outbox: ${_stats?['pending_outbox'] ?? 0}',
                ),
                const SizedBox(height: 10),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    OutlinedButton.icon(
                      onPressed: () async {
                        final ok = await widget.localDb.runIntegrityCheck();
                        widget.onBanner(ok
                            ? 'SQLite PRAGMA integrity_check: OK'
                            : 'SQLite integrity_check failed!');
                      },
                      icon: const Icon(Icons.verified_outlined),
                      label: Text(s.verifyIntegrity),
                    ),
                    OutlinedButton.icon(
                      onPressed: _exportBackup,
                      icon: const Icon(Icons.download_outlined),
                      label: Text(s.exportBackup),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
        Card(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(s.syncSection, style: Theme.of(context).textTheme.titleMedium),
                const SizedBox(height: 8),
                OrbyStatusBadge(
                  text: syncEnabled
                      ? 'Paired: ${_syncState?['account_id']} (${_syncState?['device_id']})'
                      : s.syncLocalOnlyLabel,
                  color: syncEnabled ? OrbyTokens.electricCyan : OrbyTokens.warningAmber,
                ),
                const SizedBox(height: 10),
                TextField(
                  controller: _urlCtrl,
                  decoration: const InputDecoration(
                    labelText: 'Self-Hosted Sync URL (HTTPS)',
                    hintText: 'https://sync.yourdomain.com',
                  ),
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: _accCtrl,
                  decoration: const InputDecoration(labelText: 'Account ID'),
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: _passCtrl,
                  obscureText: true,
                  decoration: const InputDecoration(
                    labelText: 'E2EE Passphrase (min 8 chars, stays local)',
                  ),
                ),
                const SizedBox(height: 10),
                ElevatedButton(
                  onPressed: _busy
                      ? null
                      : () async {
                          setState(() => _busy = true);
                          try {
                            final rec = await widget.syncService.pairDevice(
                              serverUrl: _urlCtrl.text,
                              accountId: _accCtrl.text,
                              deviceName: 'Android Phone',
                              passphrase: _passCtrl.text,
                            );
                            await _loadInfo();
                            widget.onBanner(
                              'Paired! Save your 256-bit recovery key safely (len=${rec.length}).',
                            );
                          } catch (e) {
                            widget.onBanner('Sync pairing failed: $e');
                          } finally {
                            if (mounted) setState(() => _busy = false);
                          }
                        },
                  child: const Text('Pair Device & Generate Keys'),
                ),
                const SizedBox(height: 8),
                Row(
                  children: [
                    Expanded(
                      child: ElevatedButton(
                        onPressed: (_busy || !syncEnabled)
                            ? null
                            : () async {
                                setState(() => _busy = true);
                                try {
                                  final rep = await widget.syncService.syncNow(_passCtrl.text);
                                  await widget.onRefresh();
                                  await _loadInfo();
                                  widget.onBanner(
                                    'Synced: pushed ${rep.pushedCount}, pulled ${rep.pulledCount}, conflicts ${rep.conflictCount}',
                                  );
                                } catch (e) {
                                  widget.onBanner('Sync error: $e');
                                } finally {
                                  if (mounted) setState(() => _busy = false);
                                }
                              },
                        child: const Text('Run Encrypted Sync'),
                      ),
                    ),
                    if (syncEnabled) ...[
                      const SizedBox(width: 8),
                      OutlinedButton(
                        onPressed: _busy
                            ? null
                            : () async {
                                await widget.syncService.disconnectSync();
                                await _loadInfo();
                                widget.onBanner('Sync disconnected. Local-only mode active.');
                              },
                        child: const Text('Disconnect'),
                      ),
                    ],
                  ],
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}
