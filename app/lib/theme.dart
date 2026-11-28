import 'package:flutter/material.dart';

ThemeData darkTheme() {
  final dark = ThemeData.dark();
  final colors = dark.colorScheme;

  return dark.copyWith(
    colorScheme: colors.copyWith(
      errorContainer: colors.tertiaryContainer,
      onErrorContainer: colors.onTertiaryContainer,
    ),
  );
}
