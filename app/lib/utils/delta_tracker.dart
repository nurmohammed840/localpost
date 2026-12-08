class DeltaTracker<T extends num> {
  T? _last;
  T? _delta;

  T read(T value) {
    final last = _last;
    if (last == null) {
      _delta = (value - value) as T; // zero of T
    } else if (value != last) {
      _delta = (value - last) as T;
    }
    _last = value;
    return _delta!;
  }
}
