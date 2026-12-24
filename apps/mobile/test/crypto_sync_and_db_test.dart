import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/testing.dart';
import 'package:http/http.dart' as http;
import 'package:orbynotes_mobile/crypto/e2ee_crypto.dart';
import 'package:orbynotes_mobile/data/local_db.dart';
import 'package:orbynotes_mobile/main.dart';
import 'package:orbynotes_mobile/sync/sync_service.dart';
import 'package:sqflite_common_ffi/sqflite_ffi.dart';

void main() {
  sqfliteFfiInit();

  test('Argon2id + XChaCha20-Poly1305 encrypt/decrypt & tamper rejection', () async {
    final salt = E2eeCrypto.generateRandomSaltB64();
    final kek = await E2eeCrypto.deriveKekArgon2id(
      passphrase: 'OrbyStrongPassword!2026',
      saltB64: salt,
      memoryKib: 4096,
      iterations: 2,
    );
    final mk = E2eeCrypto.generateMasterKey();
    final aad = E2eeCrypto.buildEntityAad(
      entityType: 'note',
      entityId: 'note_42',
      lamportClock: 7,
      deviceId: 'and_dev_1',
    );
    final blob = await E2eeCrypto.encryptBytes(
      key: mk,
      plaintext: utf8.encode('{"title":"UPSC Polity","content":"Article 21"}'),
      aad: aad,
    );

    final decrypted = await E2eeCrypto.decryptBytes(
      key: mk,
      nonceB64: blob.nonceB64,
      ciphertextB64: blob.ciphertextB64,
      aad: aad,
    );
    expect(utf8.decode(decrypted), contains('Article 21'));

    final wrongKey = E2eeCrypto.generateMasterKey();
    await expectLater(
      E2eeCrypto.decryptBytes(
        key: wrongKey,
        nonceB64: blob.nonceB64,
        ciphertextB64: blob.ciphertextB64,
        aad: aad,
      ),
      throwsA(anything),
    );

    final wrongAad = E2eeCrypto.buildEntityAad(
      entityType: 'note',
      entityId: 'note_999',
      lamportClock: 7,
      deviceId: 'and_dev_1',
    );
    await expectLater(
      E2eeCrypto.decryptBytes(
        key: mk,
        nonceB64: blob.nonceB64,
        ciphertextB64: blob.ciphertextB64,
        aad: wrongAad,
      ),
      throwsA(anything),
    );

    final hex = await E2eeCrypto.formatRecoveryKeyHex(mk);
    final parsed = E2eeCrypto.parseRecoveryKeyHex(hex);
    expect(await parsed.extractBytes(), await mk.extractBytes());
    expect(kek, isNotNull);
  });

  test('Offline SQLite CRUD, soft-delete tombstones, finance balance, study & vault masking',
      () async {
    final db = await databaseFactoryFfi.openDatabase(
      inMemoryDatabasePath,
      options: OpenDatabaseOptions(
        version: LocalDb.schemaVersion,
        onCreate: (d, _) => LocalDb.createSchema(d),
        onUpgrade: (d, o, n) => LocalDb.onUpgrade(d, o, n),
      ),
    );
    try {
      final localDb = LocalDb(db);
      await localDb.upsertNote('n1', 'Offline Note', 'Synced safely [[Polity]]', tags: 'upsc');
      await localDb.upsertTask('t1', 'Revise Ethics', projectName: 'UPSC', goalName: 'GS4');
      await localDb.toggleTaskCompleted('t1', true);
      await localDb.upsertFlashcard('fc1', 'Art 21?', 'Right to Life', subject: 'Polity');
      await localDb.reviewFlashcard('fc1', remembered: true);

      await localDb.addTransaction('tx1', 'income', 'Salary', 500000, 'Income');
      await localDb.addTransaction('tx2', 'expense', 'Books', 45050, 'Education');
      await localDb.addTransaction('tx3', 'transfer', 'Savings Transfer', 100000, 'Transfer');
      await localDb.addVaultDoc('vd1', 'Health Insurance', 'Insurance', 'POL123456789');

      final notes = await localDb.listNotes(query: 'Offline');
      expect(notes.length, 1);
      final tasks = await localDb.listTasks();
      expect(tasks.first['status'], 'done');
      final cards = await localDb.listFlashcards();
      expect(cards.first['reps'], 1);

      final txs = await localDb.listTransactions();
      final fin = LocalDb.summarizeTransactions(txs);
      expect(fin['income_minor'], 500000);
      expect(fin['expense_minor'], 45050);
      expect(fin['transfer_minor'], 100000);
      expect(fin['net_minor'], 454950);

      final vaultRows = await localDb.listVaultDocs(query: 'Health');
      expect(vaultRows.first['masked_ref'], '********6789');
      expect((vaultRows.first['sha256_hash'] as String).length, 64);

      await localDb.deleteNote('n1');
      expect((await localDb.listNotes()).length, 0);
      expect(await localDb.runIntegrityCheck(), isTrue);

      final backupJson = await localDb.exportBackupJson();
      expect(backupJson, contains('Health Insurance'));
      expect(backupJson, isNot(contains('POL123456789')));
    } finally {
      await db.close();
    }
  });

  test('Non-destructive schema v1 -> v2 upgrade preserves existing data', () async {
    final db = await databaseFactoryFfi.openDatabase(
      inMemoryDatabasePath,
      options: OpenDatabaseOptions(
        version: 1,
        onCreate: (d, _) async {
          await d.execute('''
            CREATE TABLE notes (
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
          await d.execute('''
            CREATE TABLE tasks (
              id TEXT PRIMARY KEY,
              title TEXT NOT NULL,
              priority TEXT NOT NULL DEFAULT 'medium',
              status TEXT NOT NULL DEFAULT 'inbox',
              due_date TEXT NULL,
              project_name TEXT NOT NULL DEFAULT '',
              goal_name TEXT NOT NULL DEFAULT '',
              updated_at TEXT NOT NULL
            )
          ''');
          await d.execute('''
            CREATE TABLE flashcards (
              id TEXT PRIMARY KEY,
              front TEXT NOT NULL,
              back TEXT NOT NULL,
              subject TEXT NOT NULL DEFAULT 'General',
              reps INTEGER NOT NULL DEFAULT 0,
              next_review TEXT NOT NULL
            )
          ''');
          await d.execute('''
            CREATE TABLE finance_txs (
              id TEXT PRIMARY KEY,
              tx_type TEXT NOT NULL,
              title TEXT NOT NULL,
              amount_minor INTEGER NOT NULL,
              account_name TEXT NOT NULL DEFAULT 'Cash',
              category_name TEXT NOT NULL DEFAULT 'Other',
              tx_date TEXT NOT NULL
            )
          ''');
          await d.execute('''
            CREATE TABLE vault_docs (
              id TEXT PRIMARY KEY,
              title TEXT NOT NULL,
              category TEXT NOT NULL,
              masked_ref TEXT NOT NULL DEFAULT '',
              expiry_date TEXT NULL,
              sha256_hash TEXT NOT NULL,
              updated_at TEXT NOT NULL
            )
          ''');
          await d.execute('''
            CREATE TABLE sync_state (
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
          await d.execute('''
            CREATE TABLE sync_outbox (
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
          await d.insert('notes', {
            'id': 'legacy_n1',
            'title': 'Legacy Note',
            'content': 'Keep me safe',
            'updated_at': '2026-01-01T00:00:00Z',
          });
        },
      ),
    );
    try {
      await LocalDb.onUpgrade(db, 1, 2);
      final localDb = LocalDb(db);
      final notes = await localDb.listNotes();
      expect(notes.length, 1);
      expect(notes.first['title'], 'Legacy Note');
      await localDb.setPref('language', 'hi');
      expect(await localDb.getPref('language'), 'hi');
    } finally {
      await db.close();
    }
  });

  test('SyncService validates HTTPS URLs and rejects insecure remote HTTP', () {
    expect(
      () => SyncService.validateServerUrl('http://evil.example.com'),
      throwsArgumentError,
    );
    expect(
      SyncService.validateServerUrl('https://sync.orbynotes.local/'),
      'https://sync.orbynotes.local',
    );
    expect(
      SyncService.validateServerUrl('http://127.0.0.1:8443'),
      'http://127.0.0.1:8443',
    );
  });

  testWidgets('OrbyMobileApp renders dashboard, toggles Hindi & Theme and persists prefs',
      (tester) async {
    late Database db;
    await tester.runAsync(() async {
      db = await databaseFactoryFfi.openDatabase(
        inMemoryDatabasePath,
        options: OpenDatabaseOptions(
          version: LocalDb.schemaVersion,
          onCreate: (d, _) => LocalDb.createSchema(d),
          onUpgrade: (d, o, n) => LocalDb.onUpgrade(d, o, n),
        ),
      );
    });
    addTearDown(() async {
      await tester.runAsync(() => db.close());
    });

    final localDb = LocalDb(db);
    await tester.pumpWidget(
      OrbyMobileApp(
        localDb: localDb,
        syncService: SyncService(
          localDb: localDb,
          httpClient: MockClient((_) async => http.Response('{}', 200)),
        ),
      ),
    );
    await tester.runAsync(() => Future.delayed(const Duration(milliseconds: 120)));
    await tester.pump();

    expect(find.textContaining('OrbyNotes'), findsAtLeastNWidgets(1));
    await tester.tap(find.byIcon(Icons.translate));
    await tester.pump();
    expect(find.textContaining('डैशबोर्ड'), findsAtLeastNWidgets(1));

    await tester.tap(find.byIcon(Icons.dark_mode));
    await tester.pump();
    expect(find.byIcon(Icons.light_mode), findsOneWidget);

    await tester.runAsync(() => Future.delayed(const Duration(milliseconds: 200)));
    final savedLang = await tester.runAsync(() => localDb.getPref('language'));
    final savedTheme = await tester.runAsync(() => localDb.getPref('theme_preference'));
    expect(savedLang, 'hi');
    expect(savedTheme, 'light');
  });
}
