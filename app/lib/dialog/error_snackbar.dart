import 'package:flutter/material.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:localpost/logger.dart';

final scaffoldMessengerKey = GlobalKey<ScaffoldMessengerState>();

void showSnackBar(
  Widget content, {
  Duration duration = const Duration(seconds: 7),
}) {
  scaffoldMessengerKey.currentState?.showSnackBar(
    SnackBar(
      content: content,
      behavior: .floating,
      showCloseIcon: true,
      duration: duration,
    ),
  );
}

void showErrorSnackBar(Object error) {
  final message = formatErrorMessage(error);
  Log.error(message, target: callerName());
  showSnackBar(SelectableText(message));
}

String formatErrorMessage(Object error) {
  return error is AnyhowException ? error.message : error.toString();
}

final _frame = RegExp(r'^#\d+\s+(.+?)\s+\(');

String callerName({int depth = 2}) {
  final names = <String>[];
  for (final line in StackTrace.current.toString().split('\n')) {
    // skip "<asynchronous suspension>" lines
    final m = _frame.firstMatch(line);
    if (m != null) {
      names.add(m.group(1)!.replaceAll('.<anonymous closure>', ''));
    }
  }
  return depth < names.length ? names[depth] : 'dart';
}
