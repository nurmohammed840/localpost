import 'dart:async';
import 'dart:collection';

import 'package:flutter/foundation.dart';
import 'package:localpost/core/signal.dart';
import 'package:localpost/src/rust/api/logger.dart';

class Log extends ChangeNotifier {
  static final instance = Log();

  static int get length => instance.queue.length;
  static LogEntry at(int i) => instance.queue.elementAt(i);

  static void error(String message, {String target = 'dart'}) =>
      instance.log(.error, message, target);

  static void warn(String message, {String target = 'dart'}) =>
      instance.log(.warn, message, target);

  static void info(String message, {String target = 'dart'}) =>
      instance.log(.info, message, target);

  static void debug(String message, {String target = 'dart'}) =>
      instance.log(.debug, message, target);

  static void trace(String message, {String target = 'dart'}) =>
      instance.log(.trace, message, target);

  static final lvl = CreateState(LogLevel.off);

  static void setLogLvl(LogLevel l) {
    lvl.set(l);
    setLogLevel(level: l);
  }

  void log(LogLevel level, String message, String target) {
    if (!enabled(level)) return;
    add(
      LogEntry(
        timeMillis: DateTime.now().millisecondsSinceEpoch,
        level: level,
        target: target,
        message: message,
      ),
    );
  }

  final maxSize = 1000;
  final ListQueue<LogEntry> queue = ListQueue<LogEntry>();

  Timer? _notifyTimer;
  StreamSubscription<LogEntry>? _sub;

  bool enabled(LogLevel level) =>
      level != .off && level.index <= lvl.value.index;

  void start() {
    if (_sub != null) return;
    lvl.set(getLogLevel());
    _sub = createLogStream().listen(add);
  }

  void add(LogEntry e) {
    queue.addLast(e);
    while (queue.length > maxSize) {
      queue.removeFirst();
    }

    // throttle UI rebuilds when logs in bursts
    _notifyTimer ??= Timer(const Duration(milliseconds: 100), () {
      _notifyTimer = null;
      notifyListeners();
    });
  }

  void clear() {
    queue.clear();
    notifyListeners();
  }

  @override
  Future dispose() async {
    super.dispose();
    _notifyTimer?.cancel();
    await _sub?.cancel();
  }
}
