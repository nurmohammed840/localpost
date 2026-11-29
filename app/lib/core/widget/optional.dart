import 'package:flutter/material.dart';

class Optional extends StatelessWidget {
  const Optional({super.key, required this.condition, required this.builder});

  final bool condition;
  final WidgetBuilder builder;

  @override
  Widget build(ctx) {
    if (condition) return builder(ctx);
    return const SizedBox.shrink();
  }
}

extension OptionalWidgetExt<T> on T? {
  Widget mapWidget(Widget Function(T value) builder) {
    final value = this;
    if (value == null) return const SizedBox.shrink();
    return builder(value);
  }
}

extension OptionExt<T> on T? {
  bool get isNotNull => this != null;
  bool get isNull => this == null;

  U? map<U>(U Function(T) f) {
    final value = this;
    return value == null ? null : f(value);
  }
}

extension NonOptionMap<T extends Object> on T {
  Never map(Never f) => throw UnsupportedError('map needs a nullable receiver');
}

extension BoolExt on bool {
  T? then<T>(T Function() f) => this ? f() : null;
  T? thenUse<T>(T value) => this ? value : null;
}
