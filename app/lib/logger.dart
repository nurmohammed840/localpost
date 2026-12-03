import 'dart:async';
import 'dart:collection';

import 'package:flutter/foundation.dart';
import 'package:localpost/src/rust/api/logger.dart';

class Log extends ChangeNotifier {
  static final instance = Log();

  static int get length => instance.queue.length;
  static LogEntry at(int i) => instance.queue.elementAt(i);

  static void error(String message) => instance.log(.error, message);
  static void warn(String message) => instance.log(.warn, message);
  static void info(String message) => instance.log(.info, message);
  static void debug(String message) => instance.log(.debug, message);
  static void trace(String message) => instance.log(.trace, message);

  void log(LogLevel level, String message, {String target = 'dart'}) {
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

  void start() {
    if (_sub != null) return;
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
