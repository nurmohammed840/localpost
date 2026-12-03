import 'package:flutter/material.dart';
import 'package:localpost/core/signal.dart';
import 'package:localpost/logger.dart';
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
    body: Log.instance.watch(
      (_) => ListView.builder(
        reverse: true,
        itemCount: Log.length,
        itemBuilder: (_, index) => Padding(
          padding: const .symmetric(horizontal: 12, vertical: 2),
          child: LogText(Log.at(Log.length - 1 - index)),
        ),
      ),
    ),
  );
}

class LogText extends StatelessWidget {
  const new(this.item, {super.key});

  final LogEntry item;

  @override
  Widget build(_) => SelectableText.rich(
    style: const TextStyle(fontFamily: 'monospace'),
    TextSpan(
      children: [
        TextSpan(
          text: '${item.target}: ',
          style: TextStyle(color: _color(item.level)),
        ),
        TextSpan(text: item.message),
      ],
    ),
  );
}

Color _color(LogLevel l) => switch (l) {
  .off => Colors.grey,
  .error => Colors.red,
  .warn => Colors.orange,
  .info => Colors.green,
  .debug => Colors.blue,
  .trace => Colors.grey,
};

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
