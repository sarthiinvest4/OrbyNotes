import 'package:flutter/material.dart';
import '../data/local_db.dart';
import '../l10n/app_strings.dart';
import '../theme/orby_theme.dart';

class StudyModuleView extends StatefulWidget {
  final LocalDb localDb;
  final AppStrings strings;
  final List<Map<String, Object?>> flashcards;
  final Future<void> Function() onRefresh;

  const StudyModuleView({
    super.key,
    required this.localDb,
    required this.strings,
    required this.flashcards,
    required this.onRefresh,
  });

  @override
  State<StudyModuleView> createState() => _StudyModuleViewState();
}

class _StudyModuleViewState extends State<StudyModuleView> {
  final _frontCtrl = TextEditingController();
  final _backCtrl = TextEditingController();
  final _subjectCtrl = TextEditingController(text: 'General');
  bool _reviewing = false;
  bool _quizMode = false;
  bool _revealed = false;
  int _idx = 0;
  int _quizCorrect = 0;
  int _quizAnswered = 0;

  @override
  void dispose() {
    _frontCtrl.dispose();
    _backCtrl.dispose();
    _subjectCtrl.dispose();
    super.dispose();
  }

  Future<void> _addCard() async {
    if (_frontCtrl.text.trim().isEmpty || _backCtrl.text.trim().isEmpty) return;
    await widget.localDb.upsertFlashcard(
      'fc_${DateTime.now().millisecondsSinceEpoch}',
      _frontCtrl.text,
      _backCtrl.text,
      subject: _subjectCtrl.text,
    );
    _frontCtrl.clear();
    _backCtrl.clear();
    await widget.onRefresh();
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.strings;
    final cards = widget.flashcards;

    if ((_reviewing || _quizMode) && cards.isNotEmpty) {
      final safeIdx = _idx % cards.length;
      final card = cards[safeIdx];
      return ListView(
        children: [
          Row(
            children: [
              Text(
                _quizMode ? s.startQuiz : s.startReview,
                style: Theme.of(context).textTheme.titleMedium,
              ),
              const Spacer(),
              TextButton(
                onPressed: () => setState(() {
                  _reviewing = false;
                  _quizMode = false;
                  _revealed = false;
                }),
                child: Text(s.close),
              ),
            ],
          ),
          if (_quizMode)
            Padding(
              padding: const EdgeInsets.only(bottom: 8),
              child: Text('Score: $_quizCorrect / $_quizAnswered'),
            ),
          Card(
            child: InkWell(
              onTap: () => setState(() => _revealed = !_revealed),
              child: Padding(
                padding: const EdgeInsets.all(20),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      '${card['subject'] ?? 'General'} • Reps: ${card['reps'] ?? 0}',
                      style: Theme.of(context).textTheme.labelMedium,
                    ),
                    const SizedBox(height: 12),
                    Text(
                      '${card['front'] ?? ''}',
                      style: Theme.of(context).textTheme.titleLarge,
                    ),
                    if (_revealed) ...[
                      const Divider(height: 24),
                      Text(
                        '${card['back'] ?? ''}',
                        style: Theme.of(context).textTheme.bodyLarge,
                      ),
                    ] else
                      Padding(
                        padding: const EdgeInsets.only(top: 16),
                        child: Text(
                          'Tap card to reveal answer',
                          style: Theme.of(context).textTheme.bodySmall,
                        ),
                      ),
                  ],
                ),
              ),
            ),
          ),
          const SizedBox(height: 12),
          if (_revealed)
            Row(
              children: [
                Expanded(
                  child: ElevatedButton(
                    style: ElevatedButton.styleFrom(backgroundColor: OrbyTokens.warningAmber),
                    onPressed: () async {
                      await widget.localDb.reviewFlashcard(
                        card['id'] as String,
                        remembered: false,
                      );
                      await widget.onRefresh();
                      if (!mounted) return;
                      setState(() {
                        _idx++;
                        _revealed = false;
                        if (_quizMode) _quizAnswered++;
                      });
                    },
                    child: const Text('Again'),
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: ElevatedButton(
                    style: ElevatedButton.styleFrom(backgroundColor: OrbyTokens.successGreen),
                    onPressed: () async {
                      await widget.localDb.reviewFlashcard(
                        card['id'] as String,
                        remembered: true,
                      );
                      await widget.onRefresh();
                      if (!mounted) return;
                      setState(() {
                        _idx++;
                        _revealed = false;
                        if (_quizMode) {
                          _quizAnswered++;
                          _quizCorrect++;
                        }
                      });
                    },
                    child: const Text('Got It'),
                  ),
                ),
              ],
            ),
        ],
      );
    }

    return ListView(
      children: [
        TextField(
          controller: _subjectCtrl,
          decoration: InputDecoration(labelText: s.subjectLabel),
        ),
        const SizedBox(height: 8),
        TextField(
          controller: _frontCtrl,
          decoration: InputDecoration(labelText: s.frontLabel),
        ),
        const SizedBox(height: 8),
        TextField(
          controller: _backCtrl,
          decoration: InputDecoration(labelText: s.backLabel),
        ),
        const SizedBox(height: 10),
        ElevatedButton.icon(
          onPressed: _addCard,
          icon: const Icon(Icons.add),
          label: Text(s.addFlashcard),
        ),
        if (cards.isNotEmpty) ...[
          const SizedBox(height: 10),
          Row(
            children: [
              Expanded(
                child: OutlinedButton.icon(
                  onPressed: () => setState(() {
                    _reviewing = true;
                    _quizMode = false;
                    _idx = 0;
                    _revealed = false;
                  }),
                  icon: const Icon(Icons.style_outlined),
                  label: Text(s.startReview),
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: OutlinedButton.icon(
                  onPressed: () => setState(() {
                    _quizMode = true;
                    _reviewing = false;
                    _idx = 0;
                    _quizCorrect = 0;
                    _quizAnswered = 0;
                    _revealed = false;
                  }),
                  icon: const Icon(Icons.quiz_outlined),
                  label: Text(s.startQuiz),
                ),
              ),
            ],
          ),
        ],
        const SizedBox(height: 12),
        if (cards.isEmpty)
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Text(s.noFlashcards),
            ),
          )
        else
          for (final c in cards)
            Card(
              margin: const EdgeInsets.only(bottom: 8),
              child: ListTile(
                minTileHeight: 48,
                title: Text('${c['front'] ?? ''}'),
                subtitle: Text('${c['subject'] ?? 'General'} • Reps: ${c['reps'] ?? 0}'),
                trailing: IconButton(
                  icon: const Icon(Icons.delete_outline),
                  onPressed: () async {
                    await widget.localDb.deleteFlashcard(c['id'] as String);
                    await widget.onRefresh();
                  },
                ),
              ),
            ),
      ],
    );
  }
}

class KnowledgeModuleView extends StatefulWidget {
  final AppStrings strings;
  final List<Map<String, Object?>> notes;
  final Future<void> Function(Map<String, Object?> note) onOpenNote;

  const KnowledgeModuleView({
    super.key,
    required this.strings,
    required this.notes,
    required this.onOpenNote,
  });

  @override
  State<KnowledgeModuleView> createState() => _KnowledgeModuleViewState();
}

class _KnowledgeModuleViewState extends State<KnowledgeModuleView> {
  final _queryCtrl = TextEditingController();

  @override
  void dispose() {
    _queryCtrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.strings;
    final q = _queryCtrl.text.trim().toLowerCase();
    final linkRegex = RegExp(r'\[\[([^\]]+)\]\]');
    final entries = <({Map<String, Object?> note, List<String> links, List<String> tags})>[];

    for (final n in widget.notes) {
      final title = '${n['title'] ?? ''}';
      final content = '${n['content'] ?? ''}';
      final tagsCsv = '${n['tags_csv'] ?? ''}';
      final links = linkRegex
          .allMatches(content)
          .map((m) => m.group(1)!.trim())
          .where((e) => e.isNotEmpty)
          .toSet()
          .toList();
      final tags = tagsCsv
          .split(',')
          .map((e) => e.trim())
          .where((e) => e.isNotEmpty)
          .toList();
      if (q.isEmpty ||
          title.toLowerCase().contains(q) ||
          links.any((l) => l.toLowerCase().contains(q)) ||
          tags.any((t) => t.toLowerCase().contains(q))) {
        if (links.isNotEmpty || tags.isNotEmpty || q.isNotEmpty) {
          entries.add((note: n, links: links, tags: tags));
        }
      }
    }

    return ListView(
      children: [
        Text(s.knowledgeHint, style: Theme.of(context).textTheme.bodySmall),
        const SizedBox(height: 8),
        TextField(
          controller: _queryCtrl,
          onChanged: (_) => setState(() {}),
          decoration: InputDecoration(
            labelText: s.search,
            suffixIcon: _queryCtrl.text.isEmpty
                ? const Icon(Icons.hub_outlined)
                : IconButton(
                    icon: const Icon(Icons.clear),
                    onPressed: () {
                      _queryCtrl.clear();
                      setState(() {});
                    },
                  ),
          ),
        ),
        const SizedBox(height: 12),
        if (entries.isEmpty)
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Text(s.noKnowledge),
            ),
          )
        else
          for (final item in entries)
            Card(
              margin: const EdgeInsets.only(bottom: 8),
              child: ListTile(
                minTileHeight: 48,
                title: Text('${item.note['title'] ?? ''}'),
                subtitle: Text(
                  [
                    if (item.links.isNotEmpty) 'Links: ${item.links.join(', ')}',
                    if (item.tags.isNotEmpty) 'Tags: ${item.tags.map((t) => '#$t').join(' ')}',
                  ].join(' • '),
                ),
                trailing: const Icon(Icons.open_in_new, size: 18),
                onTap: () => widget.onOpenNote(item.note),
              ),
            ),
      ],
    );
  }
}

class VoiceUnavailableView extends StatelessWidget {
  final AppStrings strings;
  const VoiceUnavailableView({super.key, required this.strings});

  @override
  Widget build(BuildContext context) {
    return Center(
      child: Card(
        child: Padding(
          padding: const EdgeInsets.all(20),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(Icons.desktop_windows_outlined, size: 40, color: OrbyTokens.warningAmber),
              const SizedBox(height: 12),
              Text(
                strings.voiceUnavailableTitle,
                style: Theme.of(context).textTheme.titleMedium?.copyWith(fontWeight: FontWeight.bold),
                textAlign: TextAlign.center,
              ),
              const SizedBox(height: 8),
              Text(strings.voiceUnavailableBody, textAlign: TextAlign.center),
            ],
          ),
        ),
      ),
    );
  }
}
