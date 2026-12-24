import 'dart:convert';
import 'dart:math';
import 'dart:typed_data';
import 'package:cryptography/cryptography.dart';

class EncryptedBlob {
  final String nonceB64;
  final String ciphertextB64;

  const EncryptedBlob({
    required this.nonceB64,
    required this.ciphertextB64,
  });
}

class E2eeCrypto {
  static const int keyBytes = 32;
  static const int saltBytes = 16;
  static const int xNonceBytes = 24;

  static final Xchacha20 _aead = Xchacha20.poly1305Aead();
  static final Random _csprng = Random.secure();

  static Uint8List randomBytes(int length) {
    final bytes = Uint8List(length);
    for (var i = 0; i < length; i++) {
      bytes[i] = _csprng.nextInt(256);
    }
    return bytes;
  }

  static String generateRandomSaltB64() => base64Encode(randomBytes(saltBytes));

  static SecretKey generateMasterKey() => SecretKey(randomBytes(keyBytes));

  static Future<String> formatRecoveryKeyHex(SecretKey mk) async {
    final raw = await mk.extractBytes();
    final sb = StringBuffer();
    for (final b in raw) {
      sb.write(b.toRadixString(16).padLeft(2, '0'));
    }
    return sb.toString();
  }

  static SecretKey parseRecoveryKeyHex(String hexStr) {
    final clean = hexStr.trim().replaceAll('-', '').replaceAll(' ', '');
    if (clean.length != keyBytes * 2) {
      throw const FormatException('Recovery key must be 64 hex chars (256-bit)');
    }
    final out = Uint8List(keyBytes);
    for (var i = 0; i < keyBytes; i++) {
      out[i] = int.parse(clean.substring(i * 2, i * 2 + 2), radix: 16);
    }
    return SecretKey(out);
  }

  static Future<SecretKey> deriveKekArgon2id({
    required String passphrase,
    required String saltB64,
    int memoryKib = 65536,
    int iterations = 3,
  }) async {
    if (passphrase.length < 8) {
      throw ArgumentError('Passphrase must be at least 8 characters');
    }
    final salt = base64Decode(saltB64.trim());
    final argon2 = Argon2id(
      memory: memoryKib,
      parallelism: 1,
      iterations: iterations,
      hashLength: keyBytes,
    );
    return argon2.deriveKeyFromPassword(password: passphrase, nonce: salt);
  }

  static List<int> buildEntityAad({
    required String entityType,
    required String entityId,
    required int lamportClock,
    required String deviceId,
  }) {
    return utf8.encode(
      'orbynotes:v1:$entityType:$entityId:$lamportClock:$deviceId',
    );
  }

  static Future<EncryptedBlob> encryptBytes({
    required SecretKey key,
    required List<int> plaintext,
    required List<int> aad,
  }) async {
    final nonce = randomBytes(xNonceBytes);
    final box = await _aead.encrypt(
      plaintext,
      secretKey: key,
      nonce: nonce,
      aad: aad,
    );
    final combined = Uint8List(box.cipherText.length + box.mac.bytes.length)
      ..setRange(0, box.cipherText.length, box.cipherText)
      ..setRange(box.cipherText.length, box.cipherText.length + box.mac.bytes.length, box.mac.bytes);

    return EncryptedBlob(
      nonceB64: base64Encode(nonce),
      ciphertextB64: base64Encode(combined),
    );
  }

  static Future<List<int>> decryptBytes({
    required SecretKey key,
    required String nonceB64,
    required String ciphertextB64,
    required List<int> aad,
  }) async {
    final nonce = base64Decode(nonceB64.trim());
    final combined = base64Decode(ciphertextB64.trim());
    if (nonce.length != xNonceBytes || combined.length < 16) {
      throw const FormatException('Invalid XChaCha20 nonce or ciphertext');
    }
    final split = combined.length - 16;
    final box = SecretBox(
      combined.sublist(0, split),
      nonce: nonce,
      mac: Mac(combined.sublist(split)),
    );
    return _aead.decrypt(box, secretKey: key, aad: aad);
  }
}
