import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

extension WatchListenable on Listenable {
  Watch watch(WatchableWidgetBuilder builder) => Watch(this, builder);
}

class CreateState<T> extends ChangeNotifier implements ValueListenable<T> {
  new(this._value);

  @override
  T get value => _value;
  T _value;

  set value(T newValue) {
    _value = newValue;
  }

  R update<R>(R Function(T) cb) {
    final output = cb(_value);
    notifyListeners();
    return output;
  }

  void set(T value) {
    if (_value == value) {
      return;
    }

    _value = value;
    notifyListeners();
  }

  void notify() {
    notifyListeners();
  }

  Watch watch(WatchableWidgetBuilder builder) => Watch(this, builder);

  @override
  String toString() => '${describeIdentity(this)}($value)';
}

typedef WatchableWidgetBuilder = Widget Function(BuildContext ctx);

class Watch extends StatefulWidget {
  const new(this.signal, this.builder, {super.key});

  final Listenable signal;
  final WatchableWidgetBuilder builder;

  @override
  State<Watch> createState() => _WatchState();
}

class _WatchState extends State<Watch> {
  @override
  void initState() {
    super.initState();
    widget.signal.addListener(_setState);
  }

  @override
  void didUpdateWidget(Watch old) {
    super.didUpdateWidget(old);
    if (old.signal != widget.signal) {
      old.signal.removeListener(_setState);
      widget.signal.addListener(_setState);
    }
  }

  @override
  void dispose() {
    widget.signal.removeListener(_setState);
    super.dispose();
  }

  void _setState() {
    if (mounted) {
      setState(() {});
    }
  }

  @override
  Widget build(ctx) => widget.builder(ctx);
}

class WatchWithLifecycle<T> extends StatefulWidget {
  const new(
    this.signal, {
    super.key,
    this.initState,
    this.dispose,
    required this.builder,
  });

  final Listenable signal;

  final T Function()? initState;
  final void Function(T value)? dispose;

  final Widget Function(BuildContext ctx, T value) builder;

  @override
  State<WatchWithLifecycle<T>> createState() => _WatchWithLifecycleState<T>();
}

class _WatchWithLifecycleState<T> extends State<WatchWithLifecycle<T>> {
  T? _value;

  @override
  void initState() {
    super.initState();
    assert(
      widget.initState != null || null is T,
      'initState is required when T is non-nullable',
    );

    _value = widget.initState?.call();
    widget.signal.addListener(_setState);
  }

  @override
  void didUpdateWidget(old) {
    super.didUpdateWidget(old);
    if (old.signal != widget.signal) {
      old.signal.removeListener(_setState);
      widget.signal.addListener(_setState);
    }
  }

  @override
  void dispose() {
    widget.signal.removeListener(_setState);
    widget.dispose?.call(_value as T);
    super.dispose();
  }

  void _setState() {
    if (mounted) {
      setState(() {});
    }
  }

  @override
  Widget build(ctx) => widget.builder(ctx, _value as T);
}
