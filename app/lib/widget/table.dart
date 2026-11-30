import 'package:flutter/material.dart';

class CustomTable extends StatelessWidget {
  const new(this.children, {super.key});

  final List<TableRow> children;

  @override
  Widget build(ctx) => Table(
    border: .all(color: Theme.of(ctx).colorScheme.outlineVariant),
    columnWidths: const {1: FlexColumnWidth(1.618)},
    children: children,
  );
}

class TableHeader extends StatelessWidget {
  const TableHeader(this.header, {super.key});

  final String header;

  @override
  Widget build(ctx) => Padding(
    padding: const .all(8),
    child: Text(header, style: Theme.of(ctx).textTheme.titleSmall),
  );
}

TableRow tableRow(String title, Object? value) => TableRow(
  children: [
    Padding(padding: const .all(8), child: Text(title)),
    Padding(padding: const .all(8), child: Text(value.toString())),
  ],
);
