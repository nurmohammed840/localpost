import 'package:flutter/services.dart';

class PickedFile {
  const PickedFile({required this.fd, required this.name});

  final int fd;
  final String name;

  @override
  String toString() => 'PickedFile(fd: $fd, name: $name)';
}

/// A file in the public Downloads directory. The caller owns [fd] (read/write,
/// not truncated) and must close it. [isExist] is true if the file already
/// existed and was opened as is, false if a new empty file was created.
class DownloadFile {
  const DownloadFile({
    required this.fd,
    required this.name,
    required this.isExist,
  });

  final int fd;
  final String name;
  final bool isExist;

  @override
  String toString() => 'DownloadFile(fd: $fd, name: $name, isExist: $isExist)';
}

class AndroidFilePicker {
  static const MethodChannel _channel = MethodChannel('app/file_fd');

  static Future<PickedFile?> pickFile({bool writable = false}) async {
    final res = await _channel.invokeMapMethod<String, dynamic>('pickFile', {
      'writable': writable,
    });
    if (res == null) return null;

    return PickedFile(fd: res['fd'] as int, name: res['name'] as String);
  }

  /// Opens or creates [name] in the public Downloads directory and returns a
  /// writable, detached file descriptor. There is no finish/abort step.
  static Future<DownloadFile> createDownload({required String name}) async {
    final res = await _channel.invokeMapMethod<String, dynamic>(
      'createDownload',
      {'name': name},
    );

    return DownloadFile(
      fd: res!['fd'] as int,
      name: res['name'] as String,
      isExist: res['isExist'] as bool,
    );
  }
}
