import 'package:flutter/material.dart';

Future<int?> promptMTU(BuildContext ctx, int init) async {
  final controller = TextEditingController(text: init.toString());

  final value = await showDialog<int>(
    context: ctx,
    builder: (context) => AlertDialog(
      title: const Text("MTU"),
      content: Column(
        mainAxisSize: .min,
        spacing: 8,
        children: [
          TextField(
            controller: controller,
            autofocus: true,
            keyboardType: .number,
          ),
          Text(
            "Exceeding the network MTU may degrade performance",
            style: Theme.of(ctx).textTheme.bodySmall,
          ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text("Cancel"),
        ),
        TextButton(
          child: const Text("Save"),
          onPressed: () =>
              Navigator.pop(context, int.tryParse(controller.text)),
        ),
      ],
    ),
  );

  controller.dispose();
  return value;
}
