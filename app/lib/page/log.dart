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

  static final labels = {
    for (final value in LogLevel.values)
      value: value.name[0].toUpperCase() + value.name.substring(1),
  };

  @override
  Widget build(_) => PopupMenuButton(
    tooltip: "Filter Log",
    position: .under,
    icon: const Icon(Icons.filter_list),
    onSelected: (l) => setLogLevel(level: l),
    itemBuilder: (_) => [
      for (final log in labels.entries)
        CheckedPopupMenuItem(
          value: log.key,
          checked: log.key == getLogLevel(),
          child: Text(log.value),
        ),
    ],
  );
}
