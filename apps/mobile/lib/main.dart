import 'package:flutter/material.dart';
import 'package:path/path.dart' as p;
import 'package:sqflite/sqflite.dart';
import 'data/local_db.dart';
import 'screens/home_shell.dart';
import 'sync/sync_service.dart';
import 'theme/orby_theme.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final dbDir = await getDatabasesPath();
  final dbPath = p.join(dbDir, 'orbynotes_mobile.db');
  final db = await openDatabase(
    dbPath,
    version: LocalDb.schemaVersion,
    onConfigure: (db) async {
      await db.execute('PRAGMA foreign_keys = ON');
    },
    onCreate: (db, _) => LocalDb.createSchema(db),
    onUpgrade: (db, oldVersion, newVersion) =>
        LocalDb.onUpgrade(db, oldVersion, newVersion),
  );
  final localDb = LocalDb(db, dbPath: dbPath);
  final savedTheme = await localDb.getPref('theme_preference');
  final savedLang = await localDb.getPref('language');
  final syncService = SyncService(localDb: localDb);

  runApp(
    OrbyMobileApp(
      localDb: localDb,
      syncService: syncService,
      initialTheme: _parseTheme(savedTheme),
      initialIsHindi: savedLang == 'hi',
    ),
  );
}

OrbyThemePreference _parseTheme(String? raw) {
  switch (raw) {
    case 'light':
      return OrbyThemePreference.light;
    case 'system':
      return OrbyThemePreference.system;
    default:
      return OrbyThemePreference.dark;
  }
}

class OrbyMobileApp extends StatefulWidget {
  final LocalDb localDb;
  final SyncService syncService;
  final OrbyThemePreference initialTheme;
  final bool initialIsHindi;

  const OrbyMobileApp({
    super.key,
    required this.localDb,
    required this.syncService,
    this.initialTheme = OrbyThemePreference.dark,
    this.initialIsHindi = false,
  });

  @override
  State<OrbyMobileApp> createState() => _OrbyMobileAppState();
}

class _OrbyMobileAppState extends State<OrbyMobileApp> {
  late OrbyThemePreference _pref = widget.initialTheme;
  late bool _isHindi = widget.initialIsHindi;

  ThemeMode _toThemeMode() {
    switch (_pref) {
      case OrbyThemePreference.dark:
        return ThemeMode.dark;
      case OrbyThemePreference.light:
        return ThemeMode.light;
      case OrbyThemePreference.system:
        return ThemeMode.system;
    }
  }

  void _setTheme(OrbyThemePreference next) {
    setState(() => _pref = next);
    widget.localDb.setPref('theme_preference', next.name);
  }

  void _cycleTheme() {
    const order = OrbyThemePreference.values;
    _setTheme(order[(order.indexOf(_pref) + 1) % order.length]);
  }

  void _setLanguage(bool isHindi) {
    setState(() => _isHindi = isHindi);
    widget.localDb.setPref('language', isHindi ? 'hi' : 'en');
  }

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'OrbyNotes',
      debugShowCheckedModeBanner: false,
      theme: OrbyTheme.light(),
      darkTheme: OrbyTheme.dark(),
      themeMode: _toThemeMode(),
      home: HomeShell(
        localDb: widget.localDb,
        syncService: widget.syncService,
        themePreference: _pref,
        isHindi: _isHindi,
        onCycleTheme: _cycleTheme,
        onSetTheme: _setTheme,
        onToggleLang: () => _setLanguage(!_isHindi),
        onSetLang: _setLanguage,
      ),
    );
  }
}
