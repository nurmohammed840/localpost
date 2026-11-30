import 'package:flutter/material.dart';
import 'package:localpost/api.dart';
import 'package:localpost/widget/table.dart';

class Details extends StatelessWidget {
  const new({
    super.key,
    required this.info,
    required this.progress,
    required this.child,
  });

  final FormattedFileInfo info;
  final Widget progress;
  final Widget child;

  @override
  Widget build(ctx) => Scaffold(
    appBar: AppBar(
      toolbarHeight: 72,
      titleSpacing: 0,
      title: ListTile(
        leading: Icon(info.icon, size: 32),
        contentPadding: .zero,
        title: Text(info.fileName, maxLines: 1, overflow: .ellipsis),
        subtitle: Text(info.size),
      ),
      bottom: PreferredSize(
        preferredSize: const .fromHeight(4),
        child: progress,
      ),
    ),
    body: ListView(
      children: [
        child,
        const Center(child: TableHeader("File")),
        CustomTable([
          tableRow("Size", "${info.info.size} bytes"),
          tableRow("Created", info.lastModified),
        ]),
        const Center(child: TableHeader("Frame")),
        CustomTable([
          tableRow("Size", info.info.frameSize),
          tableRow("Count", info.frameCount),
        ]),
      ],
    ),
  );
}
