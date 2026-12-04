import 'dart:io' show Platform;

import 'package:desktop_drop/desktop_drop.dart';
import 'package:flutter/material.dart';
import 'package:localpost/api.dart';
import 'package:localpost/core/signal.dart';
import 'package:localpost/src/rust/api/bridge.dart';
import 'package:localpost/widget/appbar.dart';
import 'package:localpost/widget/qrcode.dart';

class HomeScreen extends StatelessWidget {
  const new({super.key});

  static Listenable signal = .merge([SERVER_STATE, CONNECTIONS]);

  @override
  Widget build(_) => Scaffold(
    appBar: appBar(title: const Text('Local Post')),
    body: signal.watch(
      (_) => switch (SERVER_STATE.value) {
        ServerLoading() => const Center(child: CircularProgressIndicator()),
        ServerClosed(:final message) => Padding(
          padding: const .all(24.0),
          child: Center(child: ServerClosedView(message: message)),
        ),
        final ServerAddr ip =>
          CONNECTIONS.value.isEmpty
              ? Center(child: QrCode(ip: ip))
              : ConnectionList(list: CONNECTIONS.value),
      },
    ),
  );
}

class ServerClosedView extends StatelessWidget {
  const new({super.key, required this.message});

  final String message;

  @override
  Widget build(ctx) => Column(
    mainAxisSize: .min,
    spacing: 16,
    children: [
      Icon(
        Icons.wifi_off_rounded,
        size: 64,
        color: Theme.of(ctx).colorScheme.error,
      ),
      Text(message, textAlign: .center),
      FilledButton.icon(
        onPressed: runServer,
        icon: const Icon(Icons.refresh),
        label: const Text('Reload'),
      ),
    ],
  );
}

class ConnectionList extends StatelessWidget {
  const new({super.key, required this.list});

  final List<Connection> list;

  @override
  Widget build(_) => ListView.builder(
    padding: const .all(16),
    itemCount: list.length,
    itemBuilder: (_, index) {
      final connection = list[index];

      final child = ConnectionWidget(
        connection: connection,
        info: connection.systemInfo,
      );

      return Card(
        elevation: 0,
        margin: const .only(bottom: 10),
        shape: RoundedRectangleBorder(borderRadius: .circular(8)),
        child: Platform.isAndroid
            ? child
            : DropTarget(
                child: child,
                onDragDone: (details) => Future.wait(
                  details.files.map((f) => connection.sendFileFromPath(f.path)),
                ),
              ),
      );
    },
  );
}

class ConnectionWidget extends StatelessWidget {
  const new({super.key, required this.info, required this.connection});

  final SystemInfo info;
  final Connection connection;

  @override
  Widget build(ctx) => Column(
    children: [
      ListTile(
        isThreeLine: true,
        leading: Icon(getOsIcon(info.osType), size: 40),
        trailing: IconButton(
          tooltip: 'Disconnect',
          onPressed: connection.disconnect,
          icon: const Icon(Icons.link_off),
          color: Theme.of(ctx).colorScheme.error,
        ),

        title: Text(info.hostname),
        subtitle: Column(
          crossAxisAlignment: .start,
          children: [
            Text(connection.peerServerAddr),
            Text('${info.osName} ${info.osVersion}'),
            Text('${info.osType} • ${info.architecture}'),
          ],
        ),
      ),

      Padding(
        padding: const .all(8.0),
        child: Align(
          alignment: .centerRight,
          child: FilledButton.tonalIcon(
            icon: const Icon(Icons.upload_file),
            label: const Text('Send file'),
            onPressed: connection.pickAndSendFile,
          ),
        ),
      ),
    ],
  );
}

IconData getOsIcon(String osType) => switch (osType.toLowerCase()) {
  'android' => Icons.android,
  'ios' => Icons.phone_iphone,
  'macos' => Icons.apple,
  'linux' => Icons.computer,
  'windows' => Icons.window_sharp,
  _ => Icons.devices,
};
