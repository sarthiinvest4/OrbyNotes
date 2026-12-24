import 'dart:convert';
import 'dart:io';
import 'package:cryptography/cryptography.dart';
import 'package:sqflite/sqflite.dart';

class LocalDb {
  static const int schemaVersion = 2;
  final Database db;
  final String? dbPath;

  LocalDb(this.db, {this.dbPath});

  static Future<void> createSchema(Database db) async {
    await db.execute('''
      CREATE TABLE IF NOT EXISTS notes (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        content TEXT NOT NULL,
        folder_name TEXT NOT NULL DEFAULT 'Inbox',
        tags_csv TEXT NOT NULL DEFAULT '',
        is_favorite INTEGER NOT NULL DEFAULT 0,
        updated_at TEXT NOT NULL,
        deleted_at TEXT NULL
      )
    ''');
    await db.execute('''
      CREATE TABLE IF NOT EXISTS tasks (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        priority TEXT NOT NULL DEFAULT 'medium',
        status TEXT NOT NULL DEFAULT 'inbox',
        due_date TEXT NULL,
        project_name TEXT NOT NULL DEFAULT '',
        goal_name TEXT NOT NULL DEFAULT '',
        updated_at TEXT NOT NULL,
        deleted_at TEXT NULL
      )
    ''');
    await db.execute('''
      CREATE TABLE IF NOT EXISTS flashcards (
        id TEXT PRIMARY KEY,
        front TEXT NOT NULL,
        back TEXT NOT NULL,
        subject TEXT NOT NULL DEFAULT 'General',
        reps INTEGER NOT NULL DEFAULT 0,
        next_review TEXT NOT NULL,
        updated_at TEXT NOT NULL DEFAULT ''
      )
    ''');
    await db.execute('''
      CREATE TABLE IF NOT EXISTS finance_txs (
        id TEXT PRIMARY KEY,
        tx_type TEXT NOT NULL,
        title TEXT NOT NULL,
        amount_minor INTEGER NOT NULL,
        account_name TEXT NOT NULL DEFAULT 'Cash',
        category_name TEXT NOT NULL DEFAULT 'Other',
        tx_date TEXT NOT NULL,
        deleted_at TEXT NULL
      )
    ''');
    await db.execute('''
      CREATE TABLE IF NOT EXISTS vault_docs (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        category TEXT NOT NULL,
        masked_ref TEXT NOT NULL DEFAULT '',
        expiry_date TEXT NULL,
        sha256_hash TEXT NOT NULL,
        notes TEXT NOT NULL DEFAULT '',
        updated_at TEXT NOT NULL,
        deleted_at TEXT NULL
      )
    ''');
    await db.execute('''
      CREATE TABLE IF NOT EXISTS sync_state (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        sync_enabled INTEGER NOT NULL DEFAULT 0,
        server_url TEXT NOT NULL DEFAULT '',
        account_id TEXT NOT NULL DEFAULT '',
        device_id TEXT NOT NULL DEFAULT '',
        kdf_salt_b64 TEXT NOT NULL DEFAULT '',
        wrapped_mk_b64 TEXT NOT NULL DEFAULT '',
        wrapped_mk_nonce_b64 TEXT NOT NULL DEFAULT '',
        last_pulled_seq INTEGER NOT NULL DEFAULT 0,
        lamport_clock INTEGER NOT NULL DEFAULT 0
      )
    ''');
    await db.execute('''
      INSERT OR IGNORE INTO sync_state (id, sync_enabled, last_pulled_seq, lamport_clock)
      VALUES (1, 0, 0, 0)
    ''');
    await db.execute('''
      CREATE TABLE IF NOT EXISTS sync_outbox (
        change_id TEXT PRIMARY KEY,
        entity_type TEXT NOT NULL,
        entity_id TEXT NOT NULL,
        lamport_clock INTEGER NOT NULL,
        is_tombstone INTEGER NOT NULL DEFAULT 0,
        plaintext_json TEXT NOT NULL,
        status TEXT NOT NULL DEFAULT 'pending',
        created_at TEXT NOT NULL
      )
    ''');
    await db.execute('''
      CREATE TABLE IF NOT EXISTS sync_conflicts (
        id TEXT PRIMARY KEY,
        entity_type TEXT NOT NULL,
        entity_id TEXT NOT NULL,
        local_json TEXT NOT NULL,
        remote_json TEXT NOT NULL,
        status TEXT NOT NULL DEFAULT 'unresolved',
        created_at TEXT NOT NULL
      )
    ''');
    await db.execute('''
      CREATE TABLE IF NOT EXISTS app_prefs (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
      )
    ''');
    await _createIndexes(db);
  }

  static Future<void> _createIndexes(DatabaseExecutor exec) async {
    await exec.execute(
      'CREATE INDEX IF NOT EXISTS idx_notes_active ON notes(deleted_at, updated_at DESC)',
    );
    await exec.execute(
      'CREATE INDEX IF NOT EXISTS idx_tasks_active ON tasks(deleted_at, updated_at DESC)',
    );
    await exec.execute(
      'CREATE INDEX IF NOT EXISTS idx_outbox_pending ON sync_outbox(status, lamport_clock ASC)',
    );
  }

  static Future<bool> _hasColumn(
    DatabaseExecutor exec,
    String table,
    String column,
  ) async {
    final rows = await exec.rawQuery('PRAGMA table_info($table)');
    return rows.any((r) => r['name'] == column);
  }

  static Future<void> onUpgrade(
    Database db,
    int oldVersion,
    int newVersion,
  ) async {
    if (oldVersion < 2) {
      await db.transaction((txn) async {
        await txn.execute('''
          CREATE TABLE IF NOT EXISTS app_prefs (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
          )
        ''');
        if (!await _hasColumn(txn, 'tasks', 'deleted_at')) {
          await txn.execute('ALTER TABLE tasks ADD COLUMN deleted_at TEXT NULL');
        }
        if (!await _hasColumn(txn, 'flashcards', 'updated_at')) {
          await txn.execute(
            "ALTER TABLE flashcards ADD COLUMN updated_at TEXT NOT NULL DEFAULT ''",
          );
        }
        if (!await _hasColumn(txn, 'finance_txs', 'deleted_at')) {
          await txn.execute('ALTER TABLE finance_txs ADD COLUMN deleted_at TEXT NULL');
        }
        if (!await _hasColumn(txn, 'vault_docs', 'notes')) {
          await txn.execute(
            "ALTER TABLE vault_docs ADD COLUMN notes TEXT NOT NULL DEFAULT ''",
          );
        }
        if (!await _hasColumn(txn, 'vault_docs', 'deleted_at')) {
          await txn.execute('ALTER TABLE vault_docs ADD COLUMN deleted_at TEXT NULL');
        }
        await _createIndexes(txn);
      });
    }
  }

  Future<int> _nextLamportClock(DatabaseExecutor exec) async {
    await exec.execute('UPDATE sync_state SET lamport_clock = lamport_clock + 1 WHERE id = 1');
    final rows = await exec.query('sync_state', columns: ['lamport_clock'], where: 'id = 1');
    return (rows.first['lamport_clock'] as int?) ?? 1;
  }

  Future<int> nextLamportClock() => _nextLamportClock(db);

  // --- Preferences ---
  Future<String?> getPref(String key) async {
    final rows = await db.query('app_prefs', where: 'key = ?', whereArgs: [key]);
    if (rows.isEmpty) return null;
    return rows.first['value'] as String?;
  }

  Future<void> setPref(String key, String value) async {
    await db.insert(
      'app_prefs',
      {'key': key, 'value': value},
      conflictAlgorithm: ConflictAlgorithm.replace,
    );
  }

  // --- Notes ---
  Future<void> upsertNote(
    String id,
    String title,
    String content, {
    String folder = 'Inbox',
    String tags = '',
    bool isFavorite = false,
  }) async {
    final now = DateTime.now().toUtc().toIso8601String();
    final record = {
      'id': id,
      'title': title,
      'content': content,
      'folder_name': folder.trim().isEmpty ? 'Inbox' : folder.trim(),
      'tags_csv': tags.trim(),
      'is_favorite': isFavorite ? 1 : 0,
      'updated_at': now,
      'deleted_at': null,
    };
    await db.transaction((txn) async {
      await txn.insert('notes', record, conflictAlgorithm: ConflictAlgorithm.replace);
      final clock = await _nextLamportClock(txn);
      await txn.insert('sync_outbox', {
        'change_id': 'mob_${id}_$clock',
        'entity_type': 'note',
        'entity_id': id,
        'lamport_clock': clock,
        'is_tombstone': 0,
        'plaintext_json': jsonEncode(record),
        'status': 'pending',
        'created_at': now,
      });
    });
  }

  Future<void> deleteNote(String id) async {
    final now = DateTime.now().toUtc().toIso8601String();
    await db.transaction((txn) async {
      await txn.update(
        'notes',
        {'deleted_at': now, 'updated_at': now},
        where: 'id = ?',
        whereArgs: [id],
      );
      final clock = await _nextLamportClock(txn);
      await txn.insert('sync_outbox', {
        'change_id': 'mob_del_${id}_$clock',
        'entity_type': 'note',
        'entity_id': id,
        'lamport_clock': clock,
        'is_tombstone': 1,
        'plaintext_json': jsonEncode({'id': id, 'deleted_at': now}),
        'status': 'pending',
        'created_at': now,
      });
    });
  }

  Future<List<Map<String, Object?>>> listNotes({
    String? query,
    String? folder,
    String? tag,
  }) async {
    final whereClauses = <String>['deleted_at IS NULL'];
    final args = <Object?>[];

    if (query != null && query.trim().isNotEmpty) {
      final like = '%${query.trim()}%';
      whereClauses.add('(title LIKE ? OR content LIKE ? OR tags_csv LIKE ?)');
      args.addAll([like, like, like]);
    }
    if (folder != null && folder.trim().isNotEmpty) {
      whereClauses.add('folder_name = ?');
      args.add(folder.trim());
    }
    if (tag != null && tag.trim().isNotEmpty) {
      whereClauses.add('tags_csv LIKE ?');
      args.add('%${tag.trim()}%');
    }

    return db.query(
      'notes',
      where: whereClauses.join(' AND '),
      whereArgs: args,
      orderBy: 'updated_at DESC',
    );
  }

  // --- Tasks ---
  Future<void> upsertTask(
    String id,
    String title, {
    String priority = 'medium',
    String status = 'inbox',
    String? dueDate,
    String projectName = 'Personal',
    String goalName = 'Daily Execution',
  }) async {
    final now = DateTime.now().toUtc().toIso8601String();
    final row = {
      'id': id,
      'title': title,
      'priority': priority,
      'status': status,
      'due_date': dueDate,
      'project_name': projectName.trim().isEmpty ? 'Personal' : projectName.trim(),
      'goal_name': goalName.trim().isEmpty ? 'Daily Execution' : goalName.trim(),
      'updated_at': now,
      'deleted_at': null,
    };
    await db.transaction((txn) async {
      await txn.insert('tasks', row, conflictAlgorithm: ConflictAlgorithm.replace);
      final clock = await _nextLamportClock(txn);
      await txn.insert('sync_outbox', {
        'change_id': 'mob_${id}_$clock',
        'entity_type': 'task',
        'entity_id': id,
        'lamport_clock': clock,
        'is_tombstone': 0,
        'plaintext_json': jsonEncode(row),
        'status': 'pending',
        'created_at': now,
      });
    });
  }

  Future<void> toggleTaskCompleted(String id, bool completed) async {
    final now = DateTime.now().toUtc().toIso8601String();
    final newStatus = completed ? 'done' : 'inbox';
    await db.transaction((txn) async {
      await txn.update(
        'tasks',
        {'status': newStatus, 'updated_at': now},
        where: 'id = ?',
        whereArgs: [id],
      );
      final rows = await txn.query('tasks', where: 'id = ?', whereArgs: [id]);
      if (rows.isNotEmpty) {
        final clock = await _nextLamportClock(txn);
        await txn.insert('sync_outbox', {
          'change_id': 'mob_${id}_$clock',
          'entity_type': 'task',
          'entity_id': id,
          'lamport_clock': clock,
          'is_tombstone': 0,
          'plaintext_json': jsonEncode(rows.first),
          'status': 'pending',
          'created_at': now,
        });
      }
    });
  }

  Future<void> deleteTask(String id) async {
    final now = DateTime.now().toUtc().toIso8601String();
    await db.transaction((txn) async {
      await txn.update(
        'tasks',
        {'deleted_at': now, 'updated_at': now},
        where: 'id = ?',
        whereArgs: [id],
      );
      final clock = await _nextLamportClock(txn);
      await txn.insert('sync_outbox', {
        'change_id': 'mob_del_${id}_$clock',
        'entity_type': 'task',
        'entity_id': id,
        'lamport_clock': clock,
        'is_tombstone': 1,
        'plaintext_json': jsonEncode({'id': id, 'deleted_at': now}),
        'status': 'pending',
        'created_at': now,
      });
    });
  }

  Future<List<Map<String, Object?>>> listTasks() async {
    return db.query(
      'tasks',
      where: 'deleted_at IS NULL',
      orderBy: "CASE WHEN status = 'done' THEN 1 ELSE 0 END ASC, updated_at DESC",
    );
  }

  // --- Flashcards / Study ---
  Future<void> upsertFlashcard(
    String id,
    String front,
    String back, {
    String subject = 'General',
    int reps = 0,
    String? nextReview,
  }) async {
    final now = DateTime.now().toUtc().toIso8601String();
    final row = {
      'id': id,
      'front': front.trim(),
      'back': back.trim(),
      'subject': subject.trim().isEmpty ? 'General' : subject.trim(),
      'reps': reps,
      'next_review': nextReview ?? now,
      'updated_at': now,
    };
    await db.transaction((txn) async {
      await txn.insert('flashcards', row, conflictAlgorithm: ConflictAlgorithm.replace);
      final clock = await _nextLamportClock(txn);
      await txn.insert('sync_outbox', {
        'change_id': 'mob_${id}_$clock',
        'entity_type': 'flashcard',
        'entity_id': id,
        'lamport_clock': clock,
        'is_tombstone': 0,
        'plaintext_json': jsonEncode(row),
        'status': 'pending',
        'created_at': now,
      });
    });
  }

  Future<void> reviewFlashcard(String id, {required bool remembered}) async {
    final rows = await db.query('flashcards', where: 'id = ?', whereArgs: [id]);
    if (rows.isEmpty) return;
    final currentReps = (rows.first['reps'] as int?) ?? 0;
    final nextReps = remembered ? currentReps + 1 : 0;
    final intervalDays = remembered ? (1 << nextReps.clamp(0, 5)) : 0;
    final nextDue = DateTime.now()
        .toUtc()
        .add(Duration(days: intervalDays))
        .toIso8601String();
    final now = DateTime.now().toUtc().toIso8601String();

    await db.transaction((txn) async {
      await txn.update(
        'flashcards',
        {'reps': nextReps, 'next_review': nextDue, 'updated_at': now},
        where: 'id = ?',
        whereArgs: [id],
      );
      final updated = await txn.query('flashcards', where: 'id = ?', whereArgs: [id]);
      if (updated.isNotEmpty) {
        final clock = await _nextLamportClock(txn);
        await txn.insert('sync_outbox', {
          'change_id': 'mob_${id}_$clock',
          'entity_type': 'flashcard',
          'entity_id': id,
          'lamport_clock': clock,
          'is_tombstone': 0,
          'plaintext_json': jsonEncode(updated.first),
          'status': 'pending',
          'created_at': now,
        });
      }
    });
  }

  Future<void> deleteFlashcard(String id) async {
    await db.delete('flashcards', where: 'id = ?', whereArgs: [id]);
  }

  Future<List<Map<String, Object?>>> listFlashcards() async {
    return db.query('flashcards', orderBy: 'next_review ASC');
  }

  // --- Finance ---
  Future<void> addTransaction(
    String id,
    String txType,
    String title,
    int amountMinor,
    String category, {
    String accountName = 'Savings',
    String? txDate,
  }) async {
    final dateStr = txDate ?? DateTime.now().toIso8601String().substring(0, 10);
    final row = {
      'id': id,
      'tx_type': txType,
      'title': title.trim(),
      'amount_minor': amountMinor,
      'account_name': accountName.trim().isEmpty ? 'Savings' : accountName.trim(),
      'category_name': category.trim().isEmpty ? 'Other' : category.trim(),
      'tx_date': dateStr,
      'deleted_at': null,
    };
    await db.insert('finance_txs', row, conflictAlgorithm: ConflictAlgorithm.replace);
  }

  Future<void> deleteTransaction(String id) async {
    final now = DateTime.now().toUtc().toIso8601String();
    await db.update(
      'finance_txs',
      {'deleted_at': now},
      where: 'id = ?',
      whereArgs: [id],
    );
  }

  Future<List<Map<String, Object?>>> listTransactions() async {
    return db.query(
      'finance_txs',
      where: 'deleted_at IS NULL',
      orderBy: 'tx_date DESC, id DESC',
    );
  }

  static Map<String, int> summarizeTransactions(List<Map<String, Object?>> txs) {
    var income = 0;
    var expense = 0;
    var transfer = 0;
    for (final tx in txs) {
      final amt = (tx['amount_minor'] as int?) ?? 0;
      switch (tx['tx_type']) {
        case 'income':
          income += amt;
          break;
        case 'transfer':
          transfer += amt;
          break;
        default:
          expense += amt;
      }
    }
    return {
      'income_minor': income,
      'expense_minor': expense,
      'transfer_minor': transfer,
      'net_minor': income - expense,
    };
  }

  // --- Digital Vault ---
  Future<void> addVaultDoc(
    String id,
    String title,
    String category,
    String rawRef, {
    String? expiryDate,
    String notes = '',
  }) async {
    final cleanRef = rawRef.trim();
    final masked = cleanRef.isEmpty
        ? 'N/A'
        : cleanRef.length <= 4
            ? '****'
            : ('*' * (cleanRef.length - 4)) + cleanRef.substring(cleanRef.length - 4);
    final digest = await Sha256().hash(utf8.encode('$id|$title|$category|$cleanRef'));
    final shaHex = digest.bytes
        .map((b) => b.toRadixString(16).padLeft(2, '0'))
        .join();
    await db.insert(
      'vault_docs',
      {
        'id': id,
        'title': title.trim(),
        'category': category.trim().isEmpty ? 'Other' : category.trim(),
        'masked_ref': masked,
        'expiry_date': (expiryDate != null && expiryDate.trim().isNotEmpty)
            ? expiryDate.trim()
            : null,
        'sha256_hash': shaHex,
        'notes': notes.trim(),
        'updated_at': DateTime.now().toUtc().toIso8601String(),
        'deleted_at': null,
      },
      conflictAlgorithm: ConflictAlgorithm.replace,
    );
  }

  Future<List<Map<String, Object?>>> listVaultDocs({String? query}) async {
    if (query == null || query.trim().isEmpty) {
      return db.query(
        'vault_docs',
        where: 'deleted_at IS NULL',
        orderBy: 'updated_at DESC',
      );
    }
    final like = '%${query.trim()}%';
    return db.query(
      'vault_docs',
      where: 'deleted_at IS NULL AND (title LIKE ? OR category LIKE ? OR notes LIKE ?)',
      whereArgs: [like, like, like],
      orderBy: 'updated_at DESC',
    );
  }

  Future<void> deleteVaultDoc(String id) async {
    final now = DateTime.now().toUtc().toIso8601String();
    await db.update(
      'vault_docs',
      {'deleted_at': now, 'updated_at': now},
      where: 'id = ?',
      whereArgs: [id],
    );
  }

  // --- Sync & Storage Diagnostics ---
  Future<int> pendingOutboxCount() async {
    final rows = await db.rawQuery(
      "SELECT COUNT(*) AS cnt FROM sync_outbox WHERE status = 'pending'",
    );
    return (rows.first['cnt'] as int?) ?? 0;
  }

  Future<int> unresolvedConflictsCount() async {
    final rows = await db.rawQuery(
      "SELECT COUNT(*) AS cnt FROM sync_conflicts WHERE status = 'unresolved'",
    );
    return (rows.first['cnt'] as int?) ?? 0;
  }

  Future<Map<String, Object?>> getSyncState() async {
    final rows = await db.query('sync_state', where: 'id = 1');
    if (rows.isEmpty) {
      return {
        'sync_enabled': 0,
        'server_url': '',
        'account_id': '',
        'device_id': '',
        'last_pulled_seq': 0,
      };
    }
    return rows.first;
  }

  Future<bool> runIntegrityCheck() async {
    final rows = await db.rawQuery('PRAGMA integrity_check');
    if (rows.isEmpty) return false;
    final val = rows.first.values.first?.toString().toLowerCase();
    return val == 'ok';
  }

  Future<Map<String, Object?>> getStorageStats() async {
    Future<int> count(String sql) async {
      final r = await db.rawQuery(sql);
      return (r.first.values.first as int?) ?? 0;
    }

    int? dbSizeBytes;
    if (dbPath != null && dbPath!.isNotEmpty) {
      final file = File(dbPath!);
      if (await file.exists()) {
        dbSizeBytes = await file.length();
      }
    }

    return {
      'notes': await count('SELECT COUNT(*) FROM notes WHERE deleted_at IS NULL'),
      'tasks': await count('SELECT COUNT(*) FROM tasks WHERE deleted_at IS NULL'),
      'flashcards': await count('SELECT COUNT(*) FROM flashcards'),
      'finance_txs': await count('SELECT COUNT(*) FROM finance_txs WHERE deleted_at IS NULL'),
      'vault_docs': await count('SELECT COUNT(*) FROM vault_docs WHERE deleted_at IS NULL'),
      'pending_outbox': await pendingOutboxCount(),
      'conflicts': await unresolvedConflictsCount(),
      'db_size_bytes': dbSizeBytes ?? 0,
      'db_path': dbPath ?? 'in-memory',
    };
  }

  Future<String> exportBackupJson() async {
    final payload = {
      'app': 'OrbyNotes',
      'schema_version': schemaVersion,
      'exported_at': DateTime.now().toUtc().toIso8601String(),
      'notes': await listNotes(),
      'tasks': await listTasks(),
      'flashcards': await listFlashcards(),
      'finance_txs': await listTransactions(),
      'vault_docs': await listVaultDocs(),
    };
    return const JsonEncoder.withIndent('  ').convert(payload);
  }
}
