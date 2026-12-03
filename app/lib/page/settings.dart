// ignore_for_file: non_constant_identifier_names

import 'package:flutter/material.dart';
import 'package:localpost/core/signal.dart';
import 'package:localpost/dialog/promp_mtu.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:url_launcher/url_launcher.dart';

const applicationLegalese = "© 2026 Nur";

class Settings extends StatelessWidget {
  const new({super.key});

  static final store = SharedPreferencesAsync();

  static final THEME = CreateState(ThemeMode.dark);
  static final AUTO_RECEIVE = CreateState(true);

  static final MTU = CreateState(1500);

  static int safeFrameSize() => _MTU.clamp(MTU.value) - (20 + 8);

  static Future load() async {
    final isDark = await store.getBool("Settings.isDark") ?? true;
    final isAutoReceive = await store.getBool("Settings.autoReceive") ?? true;
    final mtu = await store.getInt("Settings.mtu") ?? 1500;

    THEME.set(isDark == true ? .dark : .light);
    AUTO_RECEIVE.set(isAutoReceive);
    MTU.set(_MTU.clamp(mtu));
  }

  @override
  Widget build(ctx) => Scaffold(
    appBar: AppBar(title: const Text("Settings")),
    body: ListView(
      children: [
        THEME.watch(
          (_) => SwitchListTile(
            secondary: const Icon(Icons.dark_mode),
            title: const Text("Dark Mode"),
            subtitle: const Text("Use dark theme"),
            value: THEME.value == .dark,
            onChanged: (value) async {
              THEME.set(value ? .dark : .light);
              return store.setBool("Settings.isDark", value);
            },
          ),
        ),

        AUTO_RECEIVE.watch(
          (_) => SwitchListTile(
            secondary: const Icon(Icons.file_download_outlined),
            title: const Text('Auto Receive'),
            subtitle: const Text(
              'Automatically start downloading received files',
            ),
            value: AUTO_RECEIVE.value,
            onChanged: (value) async {
              AUTO_RECEIVE.set(value);
              return store.setBool("Settings.autoReceive", value);
            },
          ),
        ),

        MTU.watch(
          (ctx) => ListTile(
            leading: const Icon(Icons.network_check),
            title: const Text("MTU"),
            subtitle: const Text("Maximum transmission unit (bytes)"),
            trailing: Text(
              MTU.value.toString(),
              style: Theme.of(ctx).textTheme.titleMedium,
            ),
            onTap: () async {
              final val = await promptMTU(ctx, MTU.value);
              if (val == null) return;

              MTU.set(_MTU.clamp(val));
              await store.setInt("Settings.mtu", MTU.value);
            },
          ),
        ),

        const Divider(),

        ListTile(
          leading: const Icon(Icons.code),
          title: const Text("Source code"),
          subtitle: const Text("View repository on GitHub"),
          onTap: () => launchUrl(
            mode: .externalApplication,
            Uri.parse("https://github.com/nurmohammed840/localpost"),
          ),
        ),

        ListTile(
          leading: const Icon(Icons.question_mark),
          title: const Text("About"),
          subtitle: const Text("App info & licenses"),
          onTap: () {
            showAboutDialog(
              context: ctx,
              applicationVersion: "0.1.0",
              applicationLegalese: applicationLegalese,
            );
          },
        ),
      ],
    ),
  );
}

class _MTU {
  static const min = 1200;
  static const max = 3000;

  static int clamp(int mtu) => mtu.clamp(min, max);
}
