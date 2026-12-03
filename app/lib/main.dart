// ignore_for_file: non_constant_identifier_names

import 'package:flutter/material.dart';
import 'package:localpost/api.dart';
import 'package:localpost/core/signal.dart';
import 'package:localpost/dialog/error_snackbar.dart';
import 'package:localpost/logger.dart';
import 'package:localpost/page/settings.dart';
import 'package:localpost/screen/home.dart';
import 'package:localpost/screen/transfer.dart';
import 'package:localpost/src/rust/frb_generated.dart';
import 'package:localpost/theme.dart';

Future main() async {
  await RustLib.init();

  Log.instance.start();
  runApp(const MyApp());

  await Settings.load();
  await runServer();
}

class MyApp extends StatelessWidget {
  const MyApp({super.key});

  @override
  Widget build(_) => Settings.THEME.watch(
    (_) => MaterialApp(
      scaffoldMessengerKey: scaffoldMessengerKey,
      debugShowCheckedModeBanner: false,
      themeMode: Settings.THEME.value,
      theme: .light(),
      darkTheme: darkTheme(),
      title: 'Local Post',
      home: const MainPage(),
    ),
  );
}

class MainPage extends StatelessWidget {
  const MainPage({super.key});

  static final SCREEN_IDX = CreateState(0);

  static const screens = [HomeScreen(), TransferScreen()];
  static const destinations = [
    NavigationDestination(
      icon: Icon(Icons.home_outlined),
      selectedIcon: Icon(Icons.home),
      label: 'Home',
    ),
    TransferNavigationIcon(),
  ];

  @override
  Widget build(_) => SCREEN_IDX.watch(
    (_) => Scaffold(
      body: IndexedStack(index: SCREEN_IDX.value, children: screens),
      bottomNavigationBar: NavigationBar(
        labelBehavior: .alwaysHide,
        selectedIndex: SCREEN_IDX.value,
        onDestinationSelected: SCREEN_IDX.set,
        destinations: destinations,
      ),
    ),
  );
}

class TransferNavigationIcon extends StatelessWidget {
  const new({super.key});

  static Listenable signal = .merge([UPLOADS, DOWNLOADS]);

  static Widget badge(IconData icon) => signal.watch((_) {
    final count = UPLOADS.value.length + DOWNLOADS.value.length;

    return Badge(
      alignment: .topRight,
      offset: const Offset(8, -8),
      isLabelVisible: count != 0,
      label: Text('$count'),
      child: Icon(icon),
    );
  });

  @override
  Widget build(_) => NavigationDestination(
    icon: badge(Icons.swap_vert_outlined),
    selectedIcon: badge(Icons.swap_vert),
    label: 'Transfer',
  );
}
