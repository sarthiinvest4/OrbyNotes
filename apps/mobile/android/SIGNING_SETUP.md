# Android Release Signing & Security Configuration

1. Generate your private upload keystore locally (NEVER commit `.jks` or passwords to Git):
   ```powershell
   keytool -genkey -v -keystore orbynotes-upload.jks -keyalg RSA -keysize 2048 -validity 10000 -alias orbynotes
   ```
2. Configure `android/key.properties` locally (gitignored) with:
   - `storePassword=...`
   - `keyPassword=...`
   - `keyAlias=orbynotes`
   - `storeFile=orbynotes-upload.jks`
3. Build release bundle with R8/ProGuard shrinking:
   ```powershell
   flutter build appbundle --release
   ```
4. For local QA testing:
   ```powershell
   flutter build apk --release
   ```
