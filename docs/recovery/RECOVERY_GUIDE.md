# OrbyNotes Key Backup & Account Recovery Guide

## Zero-Knowledge Reality
Because OrbyNotes does **not** hold your Master Encryption Key (`MK`) or passphrase, no administrator or server operator can decrypt your vault or reset your encryption key.

## Recovery Steps
1. During initial Sync setup on Windows Desktop or Android Mobile, copy or store your **256-bit Recovery Key** offline (password manager or physical safe).
2. Keep your passphrase separate from your Sync Server auth credentials.
3. On a new device:
   - Connect to your Sync Server URL and authenticate with your account.
   - Enter your passphrase OR paste your Recovery Key to unwrap the encrypted master key envelope locally.
   - Pull encrypted history (`since_seq = 0`) to reconstruct your local offline SQLite vault.
4. **Device Revocation:** If a phone or laptop is lost, open **Sync Center -> Paired Devices** on another trusted device and click **Revoke Device** immediately.
