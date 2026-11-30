import 'package:flutter/material.dart';
import 'package:localpost/api.dart';
import 'package:localpost/widget/table.dart';

class Details extends StatelessWidget {
  const new({super.key, required this.info});

  final FormattedFileInfo info;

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
      bottom: const PreferredSize(
        preferredSize: .fromHeight(4),
        child: LinearProgressIndicator(minHeight: 3, value: 0.2),
      ),
    ),
    body: ListView(
      children: [
        const Center(child: TableHeader("Download Status")),
        CustomTable([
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
