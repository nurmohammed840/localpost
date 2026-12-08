// ignore_for_file: non_constant_identifier_names

import 'dart:async';
import 'dart:convert' show utf8;
import 'dart:io' show Platform, FileSystemEntity;

import 'package:flutter/foundation.dart';
import 'package:localpost/core/signal.dart';
import 'package:localpost/dialog/error_snackbar.dart';
import 'package:localpost/os/android_file_picker.dart';
import 'package:localpost/page/settings.dart';
import 'package:localpost/src/rust/api/bridge.dart';
import 'package:localpost/utils/delta_tracker.dart';
import 'package:localpost/utils/file_icon.dart';
import 'package:localpost/utils/format.dart';

final SERVER_STATE = CreateState<ServerState>(ServerLoading());
final CONNECTIONS = CreateState<List<Connection>>([]);
final UPLOADS = CreateState<List<FileUpload>>([]);
final DOWNLOADS = CreateState<List<FileDownload>>([]);

// dart format off
sealed class ServerState {}
class ServerLoading extends ServerState {}
class ServerClosed(final String message) extends ServerState {}
class ServerAddr(final String addr, final String qr) extends ServerState {
  int get port => int.parse(addr.split(':')[1]);
}
// dart format on

// dart format off
sealed class TransferState {
  String? error;

  bool get isError => error != null;
  bool get isPending => !isError && this is TransferPending;
  bool get isInit => !isError && this is TransferInit;
  bool get isComplete => !isError && this is TransferComplete;
  bool get isCanceled => !isError && this is TransferCanceled;
  bool get isDone => isError || isCanceled || isComplete;
}
class TransferPending() extends TransferState {}
class TransferInit() extends TransferState {}
class TransferCanceled() extends TransferState {}
class TransferComplete(final DateTime end) extends TransferState {
  new now(): this(.now());
}
// dart format on

class FormattedFileInfo(final FileInfo info) {
  final fileName = utf8.decode(info.name, allowMalformed: true);
  final lastModified = formatDate(info.lastModified);
  final size = formatBytes(info.size);

  final frameCount = info.numOfFrames();
  late final icon = fileIcon(fileName);

  DateTime start = .now();
  String get startedAt => formatDateTime(start);
}

class FileUpload(final FormattedFileInfo info, final SystemInfo peerInfo) {
  final STATE = CreateState<TransferState>(TransferPending());
  final STATS = CreateState<SendStats?>(null);

  late final Listenable signal = .merge([STATE, STATS]);

  final sentStatsDelta = DeltaTracker<int>();

  ResTaskAbortHandle? abortHandler;
  void cancel() {
    abortHandler?.abort();
    STATE.set(TransferCanceled());
  }

  bool remove() => UPLOADS.update((list) => list.remove(this));

  double? get progress {
    final stats = STATS.value;
    if (stats == null) return null;

    final total = info.frameCount;
    if (total == 0) return 0.0;

    final received = stats.progress;
    return received / total;
  }
}

class FileDownload(
  final FormattedFileInfo info,
  final ResFileRequest request,
  final SystemInfo peerInfo,
) {
  final STATE = CreateState<TransferState>(TransferPending());
  final STATS = CreateState<RecvStats?>(null);

  final recvStatsDelta = DeltaTracker<int>();

  ResTaskAbortHandle? abortHandler;
  void cancel() {
    abortHandler?.abort();
    STATE.set(TransferCanceled());
  }

  bool remove() => DOWNLOADS.update((list) => list.remove(this));

  double? get progress {
    final stats = STATS.value;
    if (stats == null) return null;

    final total = info.frameCount;
    if (total == 0) return 0.0;

    final received = stats.total.toInt() - stats.duplicate;
    return received / total;
  }

  Future reject() async {
    try {
      remove();
      await request.closeWithoutResponse();
    } catch (error) {
      showErrorSnackBar(error);
    } finally {
      request.dispose();
    }
  }

  Future accept() async {
    Timer? timer;

    final status = ResRecvStatus();
    void setStats() => STATS.set(status.read());

    try {
      final (h, task) = kReleaseMode
          ? await request.receive(
              file: await _openFile(info.fileName),
              status: status,
            )
          : await request.receiveWithoutSaving(status: status);

      abortHandler = h;

      info.start = .now();
      timer = Timer.periodic(const Duration(seconds: 1), (_) => setStats());

      setStats();
      STATE.set(TransferInit());
      await task.wait();
      setStats();
      STATE.set(TransferComplete.now());
    } catch (error) {
      STATE.update((me) => me.error = formatErrorMessage(error));
    } finally {
      timer?.cancel();
      status.dispose();
      request.dispose();
    }
  }
}

class const Connection(
  final String peerServerAddr,
  final String peerAddr,
  final ResEndpoint endpoint,
  final SystemInfo systemInfo,
  final int mss,
) {
  int frameSize() => Settings.frameSizeOr(mss);

  Future disconnect() async {
    try {
      CONNECTIONS.update(
        (list) => list.removeWhere((c) => c.peerAddr == peerAddr),
      );

      await endpoint.disconnect();
    } catch (error) {
      showErrorSnackBar(error);
    } finally {
      endpoint.dispose();
    }
  }

  Future sendFileFromPath(String path) async {
    try {
      if (Platform.isAndroid) throw "unreachable";

      if (!await FileSystemEntity.isFile(path)) return;
      final file = ResFileReader.fromPath(path: path, frameSize: frameSize());
      await sendFile(file);
    } catch (error) {
      showErrorSnackBar(error);
    }
  }

  Future pickAndSendFile() async {
    try {
      final file = await _pickResFile(frameSize());
      if (file == null) return;
      await sendFile(file);
    } catch (error) {
      showErrorSnackBar(error);
    }
  }

  Future sendFile(ResFileReader file) async {
    late FileUpload upload;
    Timer? timer;

    final status = ResSendStatus();
    void setStats() => upload.STATS.set(status.read());

    try {
      upload = FileUpload(FormattedFileInfo(file.info()), systemInfo);

      UPLOADS.update((list) => list.add(upload));

      final (h, task) = await endpoint.sendFile(file: file, status: status);
      upload.abortHandler = h;

      upload.info.start = .now();
      timer = Timer.periodic(const Duration(seconds: 1), (_) => setStats());

      setStats();
      upload.STATE.set(TransferInit());
      await task.wait();
      setStats();
      upload.STATE.set(TransferComplete.now());
    } on SendError catch (error) {
      switch (error) {
        case SendError_Canceled():
          upload.remove();

        case SendError_Other(:final field0):
          upload.STATE.update((me) => me.error = field0);
      }
    } catch (error) {
      upload.STATE.update((me) => me.error = formatErrorMessage(error));
    } finally {
      timer?.cancel();
      status.dispose();
    }
  }
}

Future runServer({int port = 53971}) async {
  try {
    if (SERVER_STATE.value is ServerAddr) {
      throw 'Server is already running';
    }

    SERVER_STATE.set(ServerLoading());
    final (server, addr, qr) = await Server.bind(port: port);
    SERVER_STATE.set(ServerAddr(addr, qr));

    server.run().listen(
      cancelOnError: false,
      onError: (error, _) {
        showErrorSnackBar(error);
      },
      onDone: () {
        SERVER_STATE.set(ServerClosed("Server stopped"));
      },
      (conn) async {
        final (connection, systemInfo) = conn;
        try {
          final (endpoint, peerAddr, mss) = await connection.handshake();
          final peerServerAddr = "${peerAddr.split(':')[0]}:${systemInfo.port}";

          final conn = Connection(
            peerServerAddr,
            peerAddr,
            endpoint,
            systemInfo,
            mss,
          );

          CONNECTIONS.update((list) => list.add(conn));
          acceptRequests(conn);
        } catch (error) {
          showErrorSnackBar(error);
        }
      },
    );
  } catch (error) {
    SERVER_STATE.set(ServerClosed(formatErrorMessage(error)));
  }
}

Future openConnection(String peerServerAddr, {int timeoutMs = 3 * 1000}) async {
  try {
    if (CONNECTIONS.value.any(
      (connection) => connection.peerServerAddr == peerServerAddr,
    )) {
      throw 'Already connected to $peerServerAddr';
    }

    final myServer = switch (SERVER_STATE.value) {
      final ServerAddr ip => ip,
      _ => throw 'Server is not running',
    };

    if (kReleaseMode && peerServerAddr == myServer.addr) {
      throw "Cannot connect to self";
    }

    final (endpoint, systemInfo, mss) = await ResEndpoint.open(
      addr: peerServerAddr,
      timeoutMs: BigInt.from(timeoutMs),
      serverPort: myServer.port,
    );

    final conn = Connection(
      peerServerAddr,
      peerServerAddr,
      endpoint,
      systemInfo,
      mss,
    );

    CONNECTIONS.update((list) => list.add(conn));
    acceptRequests(conn);
  } catch (error) {
    showErrorSnackBar(error);
  }
}

void acceptRequests(Connection endpoint) {
  endpoint.endpoint.acceptRequests().listen(
    onDone: () => endpoint.disconnect(),
    cancelOnError: true,
    onError: (error, _) {
      showErrorSnackBar(error);
      return endpoint.disconnect();
    },
    (request) async {
      try {
        final info = await request.fileInfo();
        final fileDownload = FileDownload(
          FormattedFileInfo(info),
          request,
          endpoint.systemInfo,
        );

        DOWNLOADS.update((list) => list.add(fileDownload));

        if (Settings.AUTO_RECEIVE.value) await fileDownload.accept();
      } catch (error) {
        showErrorSnackBar(error);
      }
    },
  );
}

// -----------------------------------------------

String fmtPeerInfo(SystemInfo info) {
  return "${info.hostname} • ${info.osType} (${info.osName} ${info.osVersion})";
}

Future<ResFile> _openFile(String name) async {
  if (Platform.isAndroid) {
    final res = await AndroidFilePicker.createDownload(name: name);
    final file = ResFile.open(fd: res.fd, truncate: false);
    if (res.isExist) {
      file.dispose();
      throw "$name already exist";
    }
    return file;
  }

  return ResFile.create(name: name, truncate: false);
}

Future<ResFileReader?> _pickResFile(int frameSize) async {
  if (Platform.isAndroid) {
    final picked = await AndroidFilePicker.pickFile();
    if (picked == null) return null;

    return ResFileReader.fromFd(
      fd: picked.fd,
      name: picked.name,
      frameSize: frameSize,
    );
  }

  final path = await pickFile();
  if (path == null) return null;
  return ResFileReader.fromPath(path: path, frameSize: frameSize);
}
