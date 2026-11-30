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
