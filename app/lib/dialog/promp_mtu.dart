import 'package:flutter/material.dart';
import 'package:localpost/core/lifecycle.dart';
import 'package:localpost/utils/input_formatter.dart';

Future<int?> promptMTU(BuildContext ctx, int init, int max) async => showDialog(
  context: ctx,
  builder: (context) => Lifecycle(
    initState: () => TextEditingController(text: init.toString()),
    dispose: (controller) {
      controller.dispose();
    },
    builder: (_, controller) => AlertDialog(
      title: const Text("MTU"),
      content: Column(
        mainAxisSize: .min,
        spacing: 8,
        children: [
          TextField(
            controller: controller,
            autofocus: true,
            keyboardType: .number,
            inputFormatters: [NumberFormatter(max)],
          ),
          Text(
            "Exceeding the network MTU may degrade performance",
            style: Theme.of(ctx).textTheme.bodySmall,
          ),
        ],
      ),
      actions: [
        TextButton(
          child: const Text("Save"),
          onPressed: () =>
              Navigator.pop(context, int.tryParse(controller.text)),
        ),
      ],
    ),
  ),
);
