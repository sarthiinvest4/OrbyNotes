import 'dart:async';
import 'package:flutter/material.dart';
import '../data/local_db.dart';
import '../l10n/app_strings.dart';
import '../theme/orby_theme.dart';

class NoteEditorScreen extends StatefulWidget {
  final LocalDb localDb;
  final AppStrings strings;
  final Map<String, Object?>? initialNote;
  final Future<void> Function(String title)? onOpenWikilink;

  const NoteEditorScreen({
    super.key,
    required this.localDb,
    required this.strings,
    this.initialNote,
    this.onOpenWikilink,
  });

  @override
  State<NoteEditorScreen> createState() => _NoteEditorScreenState();
}

class _NoteEditorScreenState extends State<NoteEditorScreen> {
  late String _noteId;
  late final TextEditingController _titleCtrl;
  late final TextEditingController _folderCtrl;
  late final TextEditingController _tagsCtrl;
  late final TextEditingController _bodyCtrl;
  Timer? _autosaveTimer;
  bool _previewMode = false;
  bool _dirty = false;
  bool _saving = false;
  String? _statusNote;

  @override
  void initState() {
    super.initState();
    final n = widget.initialNote;
    _noteId = (n?['id'] as String?) ?? 'n_${DateTime.now().millisecondsSinceEpoch}';
    _titleCtrl = TextEditingController(text: (n?['title'] as String?) ?? '');
    _folderCtrl = TextEditingController(text: (n?['folder_name'] as String?) ?? 'Inbox');
    _tagsCtrl = TextEditingController(text: (n?['tags_csv'] as String?) ?? '');
    _bodyCtrl = TextEditingController(text: (n?['content'] as String?) ?? '');

    for (final c in [_titleCtrl, _folderCtrl, _tagsCtrl, _bodyCtrl]) {
      c.addListener(_scheduleAutosave);
    }
  }

  @override
  void dispose() {
    _autosaveTimer?.cancel();
    _titleCtrl.dispose();
    _folderCtrl.dispose();
    _tagsCtrl.dispose();
    _bodyCtrl.dispose();
    super.dispose();
  }

  void _scheduleAutosave() {
    _dirty = true;
    _autosaveTimer?.cancel();
    if (_titleCtrl.text.trim().isEmpty) return;
    _autosaveTimer = Timer(const Duration(milliseconds: 800), () {
      _persist(silent: true);
    });
  }

  Future<bool> _persist({bool silent = false}) async {
    final title = _titleCtrl.text.trim();
    if (title.isEmpty) {
      if (!silent && mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(widget.strings.requiredTitle)),
        );
      }
      return false;
    }
    if (!widget.localDb.db.isOpen) return false;
    setState(() => _saving = true);
    try {
      await widget.localDb.upsertNote(
        _noteId,
        title,
        _bodyCtrl.text,
        folder: _folderCtrl.text.trim(),
        tags: _tagsCtrl.text.trim(),
      );
      if (mounted) {
        setState(() {
          _dirty = false;
          _statusNote = widget.strings.autosaved;
        });
      }
      return true;
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  Future<void> _confirmAndDelete() async {
    final s = widget.strings;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(s.confirmDeleteTitle),
        content: Text(s.confirmDeleteBody),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, false),
            child: Text(s.cancel),
          ),
          ElevatedButton(
            style: ElevatedButton.styleFrom(backgroundColor: OrbyTokens.errorRed),
            onPressed: () => Navigator.pop(ctx, true),
            child: Text(s.delete),
          ),
        ],
      ),
    );
    if (confirmed == true) {
      _autosaveTimer?.cancel();
      await widget.localDb.deleteNote(_noteId);
      if (mounted) Navigator.pop(context, true);
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.strings;
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (didPop, _) async {
        if (didPop) return;
        _autosaveTimer?.cancel();
        if (_dirty && _titleCtrl.text.trim().isNotEmpty) {
          await _persist(silent: true);
        }
        if (context.mounted) Navigator.pop(context, true);
      },
      child: Scaffold(
        appBar: AppBar(
          title: Text(widget.initialNote == null ? s.newNote : s.edit),
          actions: [
            IconButton(
              tooltip: _previewMode ? s.edit : s.preview,
              icon: Icon(_previewMode ? Icons.edit_outlined : Icons.visibility_outlined),
              onPressed: () => setState(() => _previewMode = !_previewMode),
            ),
            if (widget.initialNote != null)
              IconButton(
                tooltip: s.delete,
                icon: const Icon(Icons.delete_outline, color: OrbyTokens.errorRed),
                onPressed: _confirmAndDelete,
              ),
            IconButton(
              tooltip: s.save,
              icon: _saving
                  ? const SizedBox(
                      width: 18,
                      height: 18,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    )
                  : const Icon(Icons.check),
              onPressed: () async {
                final ok = await _persist(silent: false);
                if (ok && context.mounted) Navigator.pop(context, true);
              },
            ),
          ],
        ),
        body: SafeArea(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: _previewMode
                ? _MarkdownPreview(
                    title: _titleCtrl.text,
                    folder: _folderCtrl.text,
                    tagsCsv: _tagsCtrl.text,
                    markdown: _bodyCtrl.text,
                    onTapWikilink: widget.onOpenWikilink,
                  )
                : ListView(
                    children: [
                      if (_statusNote != null)
                        Padding(
                          padding: const EdgeInsets.only(bottom: 8),
                          child: Row(
                            children: [
                              const Icon(Icons.cloud_off, size: 14, color: OrbyTokens.successGreen),
                              const SizedBox(width: 6),
                              Text(
                                _statusNote!,
                                style: const TextStyle(
                                  fontSize: 12,
                                  color: OrbyTokens.successGreen,
                                ),
                              ),
                            ],
                          ),
                        ),
                      TextField(
                        controller: _titleCtrl,
                        textInputAction: TextInputAction.next,
                        decoration: InputDecoration(labelText: s.titleLabel),
                      ),
                      const SizedBox(height: 10),
                      Row(
                        children: [
                          Expanded(
                            child: TextField(
                              controller: _folderCtrl,
                              decoration: InputDecoration(labelText: s.folderLabel),
                            ),
                          ),
                          const SizedBox(width: 10),
                          Expanded(
                            child: TextField(
                              controller: _tagsCtrl,
                              decoration: InputDecoration(labelText: s.tagsLabel),
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 10),
                      TextField(
                        controller: _bodyCtrl,
                        maxLines: 14,
                        minLines: 8,
                        keyboardType: TextInputType.multiline,
                        decoration: InputDecoration(
                          labelText: s.contentLabel,
                          alignLabelWithHint: true,
                        ),
                      ),
                      const SizedBox(height: 12),
                      ElevatedButton.icon(
                        onPressed: () async {
                          final ok = await _persist(silent: false);
                          if (ok && context.mounted) Navigator.pop(context, true);
                        },
                        icon: const Icon(Icons.save_outlined),
                        label: Text(s.save),
                      ),
                    ],
                  ),
          ),
        ),
      ),
    );
  }
}

class _MarkdownPreview extends StatelessWidget {
  final String title;
  final String folder;
  final String tagsCsv;
  final String markdown;
  final Future<void> Function(String title)? onTapWikilink;

  const _MarkdownPreview({
    required this.title,
    required this.folder,
    required this.tagsCsv,
    required this.markdown,
    this.onTapWikilink,
  });

  @override
  Widget build(BuildContext context) {
    final lines = markdown.split('\n');
    final wikilinks = RegExp(r'\[\[([^\]]+)\]\]')
        .allMatches(markdown)
        .map((m) => m.group(1)!.trim())
        .where((s) => s.isNotEmpty)
        .toSet()
        .toList();

    return ListView(
      children: [
        Text(
          title.trim().isEmpty ? 'Untitled' : title.trim(),
          style: Theme.of(context).textTheme.headlineSmall?.copyWith(fontWeight: FontWeight.bold),
        ),
        const SizedBox(height: 6),
        Wrap(
          spacing: 8,
          runSpacing: 6,
          children: [
            Chip(label: Text(folder.trim().isEmpty ? 'Inbox' : folder.trim())),
            for (final t in tagsCsv.split(',').map((e) => e.trim()).where((e) => e.isNotEmpty))
              Chip(label: Text('#$t')),
          ],
        ),
        const Divider(height: 24),
        for (final raw in lines) _renderLine(context, raw),
        if (wikilinks.isNotEmpty) ...[
          const Divider(height: 24),
          Text('Linked Concepts', style: Theme.of(context).textTheme.titleSmall),
          const SizedBox(height: 8),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              for (final link in wikilinks)
                ActionChip(
                  avatar: const Icon(Icons.link, size: 16),
                  label: Text(link),
                  onPressed: onTapWikilink == null ? null : () => onTapWikilink!(link),
                ),
            ],
          ),
        ],
      ],
    );
  }

  Widget _renderLine(BuildContext context, String line) {
    final trimmed = line.trimLeft();
    if (trimmed.startsWith('### ')) {
      return Padding(
        padding: const EdgeInsets.only(top: 10, bottom: 4),
        child: Text(
          trimmed.substring(4),
          style: Theme.of(context).textTheme.titleSmall?.copyWith(fontWeight: FontWeight.bold),
        ),
      );
    }
    if (trimmed.startsWith('## ')) {
      return Padding(
        padding: const EdgeInsets.only(top: 12, bottom: 4),
        child: Text(
          trimmed.substring(3),
          style: Theme.of(context).textTheme.titleMedium?.copyWith(fontWeight: FontWeight.bold),
        ),
      );
    }
    if (trimmed.startsWith('# ')) {
      return Padding(
        padding: const EdgeInsets.only(top: 14, bottom: 6),
        child: Text(
          trimmed.substring(2),
          style: Theme.of(context).textTheme.titleLarge?.copyWith(fontWeight: FontWeight.bold),
        ),
      );
    }
    if (trimmed.startsWith('- [x] ') || trimmed.startsWith('- [X] ')) {
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 2),
        child: Row(
          children: [
            const Icon(Icons.check_box, size: 18, color: OrbyTokens.successGreen),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                trimmed.substring(6),
                style: const TextStyle(decoration: TextDecoration.lineThrough),
              ),
            ),
          ],
        ),
      );
    }
    if (trimmed.startsWith('- [ ] ')) {
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 2),
        child: Row(
          children: [
            const Icon(Icons.check_box_outline_blank, size: 18),
            const SizedBox(width: 8),
            Expanded(child: Text(trimmed.substring(6))),
          ],
        ),
      );
    }
    if (trimmed.startsWith('- ') || trimmed.startsWith('* ')) {
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 2),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text('•  '),
            Expanded(child: Text(trimmed.substring(2))),
          ],
        ),
      );
    }
    if (trimmed.startsWith('> ')) {
      return Container(
        margin: const EdgeInsets.symmetric(vertical: 4),
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
        decoration: const BoxDecoration(
          border: Border(left: BorderSide(color: OrbyTokens.electricCyan, width: 3)),
        ),
        child: Text(trimmed.substring(2)),
      );
    }
    if (trimmed.isEmpty) return const SizedBox(height: 8);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 2),
      child: Text(line.replaceAll('**', '')),
    );
  }
}
