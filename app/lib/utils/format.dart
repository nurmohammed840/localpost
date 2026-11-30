import 'package:intl/intl.dart';

String formatBytes(BigInt bytes) {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  double size = bytes.toDouble();
  int unit = 0;
  while (size >= 1000 && unit < units.length - 1) {
    size /= 1000;
    unit++;
  }
  return '${size.toStringAsFixed(unit == 0 ? 0 : 1)} ${units[unit]}';
}

final _dateFormatter = DateFormat('d MMM yyyy • h:mm a');

String formatDateTime(DateTime time) => _dateFormatter.format(time);

String formatDate(BigInt secs) => _dateFormatter.format(
  DateTime.fromMillisecondsSinceEpoch(secs.toInt() * 1000),
);

String formatDuration(Duration d) {
  if (d.inSeconds < 1) return '${d.inMilliseconds} ms';
  final h = d.inHours, m = d.inMinutes % 60, s = d.inSeconds % 60;
  return [if (h > 0) '${h}h', if (h > 0 || m > 0) '${m}m', '${s}s'].join(' ');
}

BigInt bytesPerSecond(BigInt bytes, Duration elapsed) {
  final millis = elapsed.inMilliseconds;
  return millis <= 0
      ? BigInt.zero
      : bytes * BigInt.from(1000) ~/ BigInt.from(millis);
}

String calSpeed(BigInt bytes, Duration elapsed) =>
    '${formatBytes(bytesPerSecond(bytes, elapsed))}/s';
