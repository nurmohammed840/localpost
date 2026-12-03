import 'package:flutter/material.dart';
import 'package:localpost/src/rust/api/logger.dart';

class LogViewer extends StatelessWidget {
  const new({super.key});

  @override
  Widget build(_) => Scaffold(
    appBar: AppBar(
      title: const Text("Activity Log"),
      actionsPadding: const .only(right: 12),
      actions: const [FilterLog()],
    ),
  );
}

class FilterLog extends StatelessWidget {
  const new({super.key});

  static final logLevelLabels = {
    for (final l in LogLevel.values)
      l: l.name[0].toUpperCase() + l.name.substring(1),
  };

  @override
  Widget build(_) => PopupMenuButton(
    tooltip: "Filter Log",
    position: .under,
    icon: const Icon(Icons.filter_list),
    onSelected: (l) => setLogLevel(level: l),
    itemBuilder: (_) {
      final current = getLogLevel();
      return [
        for (final MapEntry(key: l, value: label) in logLevelLabels.entries)
          CheckedPopupMenuItem(
            value: l,
            checked: l == current,
            child: Text(label),
          ),
      ];
    },
  );
}
