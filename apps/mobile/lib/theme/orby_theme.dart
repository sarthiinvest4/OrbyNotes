import 'package:flutter/material.dart';

enum OrbyThemePreference { dark, light, system }

class OrbyTokens {
  // Official Design System V1.0 — Dark Theme
  static const darkBgPrimary = Color(0xFF070D1B);
  static const darkBgSecondary = Color(0xFF0D172B);
  static const darkSurfacePrimary = Color(0xFF111E36);
  static const darkSurfaceSecondary = Color(0xFF172541);
  static const darkBorder = Color(0xFF243758);
  static const darkTextPrimary = Color(0xFFF4F7FF);
  static const darkTextSecondary = Color(0xFFA9B9D3);
  static const darkTextMuted = Color(0xFF71829E);

  // Official Design System V1.0 — Brand & Accents
  static const primaryBlue = Color(0xFF1685FF);
  static const electricCyan = Color(0xFF00D4FF);
  static const purple = Color(0xFF9B72FF);
  static const successGreen = Color(0xFF20D6A0);
  static const warningAmber = Color(0xFFFFB547);
  static const errorRed = Color(0xFFFF5D73);

  // Official Design System V1.0 — Engineered Light Theme
  static const lightBgPrimary = Color(0xFFF4F7FB);
  static const lightBgSecondary = Color(0xFFEAF0F8);
  static const lightSurfacePrimary = Color(0xFFFFFFFF);
  static const lightSurfaceSecondary = Color(0xFFF8FAFD);
  static const lightBorder = Color(0xFFCBD7E8);
  static const lightTextPrimary = Color(0xFF0D172B);
  static const lightTextSecondary = Color(0xFF3E506E);
  static const lightPrimaryBlue = Color(0xFF0F6FE0);
  static const lightSuccessGreen = Color(0xFF0E9F72);
}

class OrbyTheme {
  static ThemeData dark() {
    return ThemeData(
      useMaterial3: true,
      brightness: Brightness.dark,
      colorScheme: const ColorScheme.dark(
        primary: OrbyTokens.primaryBlue,
        secondary: OrbyTokens.electricCyan,
        tertiary: OrbyTokens.purple,
        surface: OrbyTokens.darkSurfacePrimary,
        error: OrbyTokens.errorRed,
        onPrimary: Colors.white,
        onSurface: OrbyTokens.darkTextPrimary,
      ),
      scaffoldBackgroundColor: OrbyTokens.darkBgPrimary,
      appBarTheme: const AppBarTheme(
        backgroundColor: OrbyTokens.darkBgSecondary,
        foregroundColor: OrbyTokens.darkTextPrimary,
        elevation: 0,
      ),
      cardTheme: CardThemeData(
        color: OrbyTokens.darkSurfacePrimary,
        elevation: 0,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(12),
          side: const BorderSide(color: OrbyTokens.darkBorder),
        ),
      ),
      navigationBarTheme: NavigationBarThemeData(
        backgroundColor: OrbyTokens.darkBgSecondary,
        indicatorColor: OrbyTokens.primaryBlue.withValues(alpha: 0.2),
      ),
      elevatedButtonTheme: ElevatedButtonThemeData(
        style: ElevatedButton.styleFrom(
          minimumSize: const Size(48, 48),
          backgroundColor: OrbyTokens.primaryBlue,
          foregroundColor: Colors.white,
          shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
        ),
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: OrbyTokens.darkSurfaceSecondary,
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(10),
          borderSide: const BorderSide(color: OrbyTokens.darkBorder),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(10),
          borderSide: const BorderSide(color: OrbyTokens.darkBorder),
        ),
      ),
    );
  }

  static ThemeData light() {
    return ThemeData(
      useMaterial3: true,
      brightness: Brightness.light,
      colorScheme: const ColorScheme.light(
        primary: OrbyTokens.lightPrimaryBlue,
        secondary: Color(0xFF0099C8),
        tertiary: Color(0xFF734AE8),
        surface: OrbyTokens.lightSurfacePrimary,
        error: Color(0xFFDC2F4A),
        onPrimary: Colors.white,
        onSurface: OrbyTokens.lightTextPrimary,
      ),
      scaffoldBackgroundColor: OrbyTokens.lightBgPrimary,
      appBarTheme: const AppBarTheme(
        backgroundColor: OrbyTokens.lightSurfacePrimary,
        foregroundColor: OrbyTokens.lightTextPrimary,
        elevation: 0,
      ),
      cardTheme: CardThemeData(
        color: OrbyTokens.lightSurfacePrimary,
        elevation: 0,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(12),
          side: const BorderSide(color: OrbyTokens.lightBorder),
        ),
      ),
      navigationBarTheme: NavigationBarThemeData(
        backgroundColor: OrbyTokens.lightSurfacePrimary,
        indicatorColor: OrbyTokens.lightPrimaryBlue.withValues(alpha: 0.14),
      ),
      elevatedButtonTheme: ElevatedButtonThemeData(
        style: ElevatedButton.styleFrom(
          minimumSize: const Size(48, 48),
          backgroundColor: OrbyTokens.lightPrimaryBlue,
          foregroundColor: Colors.white,
          shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
        ),
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: OrbyTokens.lightSurfaceSecondary,
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(10),
          borderSide: const BorderSide(color: OrbyTokens.lightBorder),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(10),
          borderSide: const BorderSide(color: OrbyTokens.lightBorder),
        ),
      ),
    );
  }
}
