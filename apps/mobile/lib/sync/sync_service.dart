import 'dart:convert';
import 'package:cryptography/cryptography.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:http/http.dart' as http;
import 'package:sqflite/sqflite.dart';
import '../crypto/e2ee_crypto.dart';
import '../data/local_db.dart';

class SyncRunSummary {
  final int pushedCount;
  final int pulledCount;
  final int conflictCount;
  final int nextSeq;

  const SyncRunSummary({
    required this.pushedCount,
    required this.pulledCount,
    required this.conflictCount,
    required this.nextSeq,
  });
}

class SyncService {
  static const Duration _requestTimeout = Duration(seconds: 15);

  final LocalDb localDb;
  final FlutterSecureStorage secureStorage;
  final http.Client httpClient;

  SyncService({
    required this.localDb,
    FlutterSecureStorage? secureStorage,
    http.Client? httpClient,
  })  : secureStorage = secureStorage ?? const FlutterSecureStorage(),
        httpClient = httpClient ?? http.Client();

  static String validateServerUrl(String rawUrl) {
    final clean = rawUrl.trim().replaceAll(RegExp(r'/$'), '');
    final uri = Uri.tryParse(clean);
    if (uri == null || !uri.hasScheme || uri.host.isEmpty) {
      throw ArgumentError('Enter a valid sync server URL (e.g., https://sync.yourdomain.com)');
    }
    final isLocalHost = uri.host == 'localhost' ||
        uri.host == '127.0.0.1' ||
        uri.host == '10.0.2.2';
    if (uri.scheme != 'https' && !(uri.scheme == 'http' && isLocalHost)) {
      throw ArgumentError('Sync server URL must use HTTPS (HTTP allowed only for localhost/emulator)');
    }
    return clean;
  }

  Future<String> pairDevice({
    required String serverUrl,
    required String accountId,
    required String deviceName,
    required String passphrase,
    String? recoveryKeyHex,
  }) async {
    final cleanUrl = validateServerUrl(serverUrl);
    final cleanAccount = accountId.trim();
    if (cleanAccount.isEmpty) {
      throw ArgumentError('Account ID is required');
    }
    if (passphrase.length < 8) {
      throw ArgumentError('Passphrase must be at least 8 characters');
    }

    final deviceId = 'and_${DateTime.now().millisecondsSinceEpoch}';
    final saltB64 = E2eeCrypto.generateRandomSaltB64();
    final kek = await E2eeCrypto.deriveKekArgon2id(
      passphrase: passphrase,
      saltB64: saltB64,
    );
    final mk = (recoveryKeyHex != null && recoveryKeyHex.trim().isNotEmpty)
        ? E2eeCrypto.parseRecoveryKeyHex(recoveryKeyHex)
        : E2eeCrypto.generateMasterKey();
    final mkBytes = await mk.extractBytes();
    final wrapped = await E2eeCrypto.encryptBytes(
      key: kek,
      plaintext: mkBytes,
      aad: utf8.encode('orbynotes:mk_wrap:v1'),
    );

    final resp = await httpClient
        .post(
          Uri.parse('$cleanUrl/api/v1/auth/register-device'),
          headers: {'Content-Type': 'application/json'},
          body: jsonEncode({
            'account_id': cleanAccount,
            'account_label': cleanAccount,
            'device_id': deviceId,
            'device_name': deviceName.trim().isEmpty ? 'Android Device' : deviceName.trim(),
            'platform': 'android',
          }),
        )
        .timeout(_requestTimeout);
    if (resp.statusCode >= 300) {
      throw Exception('Sync server device pairing failed: ${resp.statusCode}');
    }
    final tokens = jsonDecode(resp.body) as Map<String, dynamic>;
    final bearerToken = tokens['bearer_token'] as String?;
    final refreshToken = tokens['refresh_token'] as String?;
    if (bearerToken == null || bearerToken.isEmpty || refreshToken == null) {
      throw Exception('Sync server returned incomplete auth tokens');
    }
    await secureStorage.write(key: 'orby_bearer_token', value: bearerToken);
    await secureStorage.write(key: 'orby_refresh_token', value: refreshToken);

    await localDb.db.update(
      'sync_state',
      {
        'sync_enabled': 1,
        'server_url': cleanUrl,
        'account_id': cleanAccount,
        'device_id': deviceId,
        'kdf_salt_b64': saltB64,
        'wrapped_mk_b64': wrapped.ciphertextB64,
        'wrapped_mk_nonce_b64': wrapped.nonceB64,
      },
      where: 'id = 1',
    );
    return E2eeCrypto.formatRecoveryKeyHex(mk);
  }

  Future<void> disconnectSync() async {
    await secureStorage.delete(key: 'orby_bearer_token');
    await secureStorage.delete(key: 'orby_refresh_token');
    await localDb.db.update(
      'sync_state',
      {'sync_enabled': 0},
      where: 'id = 1',
    );
  }

  Future<SyncRunSummary> syncNow(String passphrase) async {
    final rows = await localDb.db.query('sync_state', where: 'id = 1');
    if (rows.isEmpty) {
      throw StateError('Sync state is not initialized');
    }
    final cfg = rows.first;
    if ((cfg['sync_enabled'] as int? ?? 0) == 0) {
      throw StateError('E2EE Sync is not enabled yet');
    }
    if (passphrase.length < 8) {
      throw ArgumentError('Passphrase must be at least 8 characters');
    }
    final bearer = await secureStorage.read(key: 'orby_bearer_token');
    if (bearer == null || bearer.isEmpty) {
      throw StateError('Missing device auth token in Android Keystore');
    }

    final kek = await E2eeCrypto.deriveKekArgon2id(
      passphrase: passphrase,
      saltB64: cfg['kdf_salt_b64'] as String,
    );
    final rawMk = await E2eeCrypto.decryptBytes(
      key: kek,
      nonceB64: cfg['wrapped_mk_nonce_b64'] as String,
      ciphertextB64: cfg['wrapped_mk_b64'] as String,
      aad: utf8.encode('orbynotes:mk_wrap:v1'),
    );
    final masterKey = SecretKey(rawMk);

    final pending = await localDb.db.query(
      'sync_outbox',
      where: "status = 'pending'",
      orderBy: 'lamport_clock ASC',
      limit: 100,
    );
    final serverUrl = validateServerUrl(cfg['server_url'] as String);
    final deviceId = cfg['device_id'] as String;
    final envelopes = <Map<String, dynamic>>[];

    for (final p in pending) {
      final clock = p['lamport_clock'] as int;
      final entityType = p['entity_type'] as String;
      final entityId = p['entity_id'] as String;
      final aad = E2eeCrypto.buildEntityAad(
        entityType: entityType,
        entityId: entityId,
        lamportClock: clock,
        deviceId: deviceId,
      );
      final blob = await E2eeCrypto.encryptBytes(
        key: masterKey,
        plaintext: utf8.encode(p['plaintext_json'] as String),
        aad: aad,
      );
      envelopes.add({
        'change_id': p['change_id'],
        'entity_type': entityType,
        'entity_id': entityId,
        'lamport_clock': clock,
        'is_tombstone': (p['is_tombstone'] as int) != 0,
        'nonce_b64': blob.nonceB64,
        'ciphertext_b64': blob.ciphertextB64,
      });
    }

    var pushed = 0;
    if (envelopes.isNotEmpty) {
      final pushResp = await httpClient
          .post(
            Uri.parse('$serverUrl/api/v1/sync/push'),
            headers: {
              'Content-Type': 'application/json',
              'Authorization': 'Bearer $bearer',
            },
            body: jsonEncode({'changes': envelopes}),
          )
          .timeout(_requestTimeout);
      if (pushResp.statusCode >= 300) {
        throw Exception('Push failed: ${pushResp.statusCode}');
      }
      pushed = envelopes.length;
      await localDb.db.transaction((txn) async {
        for (final p in pending) {
          await txn.update(
            'sync_outbox',
            {'status': 'sent'},
            where: 'change_id = ?',
            whereArgs: [p['change_id']],
          );
        }
      });
    }

    final sinceSeq = cfg['last_pulled_seq'] as int? ?? 0;
    final pullResp = await httpClient
        .get(
          Uri.parse('$serverUrl/api/v1/sync/pull?since_seq=$sinceSeq&limit=200'),
          headers: {'Authorization': 'Bearer $bearer'},
        )
        .timeout(_requestTimeout);
    if (pullResp.statusCode >= 300) {
      throw Exception('Pull failed: ${pullResp.statusCode}');
    }
    final pullJson = jsonDecode(pullResp.body) as Map<String, dynamic>;
    final nextSeq = pullJson['next_seq'] as int? ?? sinceSeq;
    final remoteList = (pullJson['changes'] as List<dynamic>? ?? []);

    var pulled = 0;
    var conflicts = 0;
    for (final item in remoteList) {
      final ch = item as Map<String, dynamic>;
      if (ch['device_id'] == deviceId) continue;
      final entityType = ch['entity_type'] as String;
      final entityId = ch['entity_id'] as String;
      final isTombstone = (ch['is_tombstone'] as bool?) ?? false;

      final aad = E2eeCrypto.buildEntityAad(
        entityType: entityType,
        entityId: entityId,
        lamportClock: ch['lamport_clock'] as int,
        deviceId: ch['device_id'] as String,
      );
      final plainBytes = await E2eeCrypto.decryptBytes(
        key: masterKey,
        nonceB64: ch['nonce_b64'] as String,
        ciphertextB64: ch['ciphertext_b64'] as String,
        aad: aad,
      );
      final plainMap = jsonDecode(utf8.decode(plainBytes)) as Map<String, dynamic>;

      if (entityType == 'note') {
        if (isTombstone) {
          final now = DateTime.now().toUtc().toIso8601String();
          await localDb.db.update(
            'notes',
            {'deleted_at': plainMap['deleted_at'] ?? now, 'updated_at': now},
            where: 'id = ?',
            whereArgs: [entityId],
          );
        } else {
          final existing = await localDb.db.query(
            'notes',
            where: 'id = ?',
            whereArgs: [entityId],
          );
          final pendingLocal = await localDb.db.query(
            'sync_outbox',
            where: "entity_type = 'note' AND entity_id = ? AND status = 'pending'",
            whereArgs: [entityId],
          );
          if (existing.isNotEmpty && pendingLocal.isNotEmpty) {
            conflicts++;
            await localDb.db.insert(
              'sync_conflicts',
              {
                'id': 'conf_${entityId}_${DateTime.now().millisecondsSinceEpoch}',
                'entity_type': entityType,
                'entity_id': entityId,
                'local_json': jsonEncode(existing.first),
                'remote_json': jsonEncode(plainMap),
                'status': 'unresolved',
                'created_at': DateTime.now().toUtc().toIso8601String(),
              },
              conflictAlgorithm: ConflictAlgorithm.replace,
            );
          } else {
            await localDb.db.insert(
              'notes',
              {
                'id': entityId,
                'title': plainMap['title'] ?? 'Synced Note',
                'content': plainMap['content'] ?? '',
                'folder_name': plainMap['folder_name'] ?? 'Inbox',
                'tags_csv': plainMap['tags_csv'] ?? '',
                'is_favorite': plainMap['is_favorite'] ?? 0,
                'updated_at':
                    plainMap['updated_at'] ?? DateTime.now().toUtc().toIso8601String(),
                'deleted_at': null,
              },
              conflictAlgorithm: ConflictAlgorithm.replace,
            );
          }
        }
      } else if (entityType == 'task') {
        if (isTombstone) {
          final now = DateTime.now().toUtc().toIso8601String();
          await localDb.db.update(
            'tasks',
            {'deleted_at': plainMap['deleted_at'] ?? now, 'updated_at': now},
            where: 'id = ?',
            whereArgs: [entityId],
          );
        } else {
          await localDb.db.insert(
            'tasks',
            {
              'id': entityId,
              'title': plainMap['title'] ?? 'Synced Task',
              'priority': plainMap['priority'] ?? 'medium',
              'status': plainMap['status'] ?? 'inbox',
              'due_date': plainMap['due_date'],
              'project_name': plainMap['project_name'] ?? 'Personal',
              'goal_name': plainMap['goal_name'] ?? 'Daily Execution',
              'updated_at':
                  plainMap['updated_at'] ?? DateTime.now().toUtc().toIso8601String(),
              'deleted_at': null,
            },
            conflictAlgorithm: ConflictAlgorithm.replace,
          );
        }
      } else if (entityType == 'flashcard' && !isTombstone) {
        await localDb.db.insert(
          'flashcards',
          {
            'id': entityId,
            'front': plainMap['front'] ?? '',
            'back': plainMap['back'] ?? '',
            'subject': plainMap['subject'] ?? 'General',
            'reps': plainMap['reps'] ?? 0,
            'next_review':
                plainMap['next_review'] ?? DateTime.now().toUtc().toIso8601String(),
            'updated_at':
                plainMap['updated_at'] ?? DateTime.now().toUtc().toIso8601String(),
          },
          conflictAlgorithm: ConflictAlgorithm.replace,
        );
      }
      pulled++;
    }

    await localDb.db.update(
      'sync_state',
      {'last_pulled_seq': nextSeq},
      where: 'id = 1',
    );
    return SyncRunSummary(
      pushedCount: pushed,
      pulledCount: pulled,
      conflictCount: conflicts,
      nextSeq: nextSeq,
    );
  }
}
