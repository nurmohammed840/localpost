import 'package:flutter/material.dart';
import 'package:localpost/api.dart';
import 'package:localpost/core/signal.dart';
import 'package:localpost/core/widget/optional.dart';
import 'package:localpost/src/rust/api/bridge.dart';
import 'package:localpost/utils/format.dart';
import 'package:localpost/widget/table.dart';

class Details extends StatelessWidget {
  const new({
    super.key,
    required this.info,
    required this.progress,
    required this.isDownload,
    required this.peerInfo,
    required this.state,
    required this.child,
  });

  final FormattedFileInfo info;
  final Widget progress;
  final SystemInfo peerInfo;
  final CreateState<TransferState> state;

  final bool isDownload;

  final Widget child;

  @override
  Widget build(ctx) => Scaffold(
    appBar: AppBar(
      toolbarHeight: 72,
      titleSpacing: 0,
      title: ListTile(
        leading: Icon(info.icon, size: 32),
        contentPadding: .zero,
        title: Text(info.fileName, maxLines: 1, overflow: .ellipsis),
        subtitle: Text(info.size),
      ),
      bottom: PreferredSize(
        preferredSize: const .fromHeight(4),
        child: progress,
      ),
    ),
    body: ListView(
      children: [
        Center(
          child: TableHeader(isDownload ? "Download Status" : "Upload Status"),
        ),
        state.watch(
          (_) => CustomTable([
            tableRow(isDownload ? "From" : "To", fmtPeerInfo(peerInfo)),
            tableRow(isDownload ? "Received at" : "Sent at", info.startedAt),
            if (state.value case TransferComplete(:final end)) ...[
              tableRow("Elapsed", formatDuration(end.difference(info.start))),
              tableRow(
                "Speed",
                calSpeed(info.info.size, end.difference(info.start)),
              ),
            ],

            ?state.value.error.map((err) => tableRow("Error", err)),
          ]),
        ),
        const Center(child: TableHeader("File")),
        CustomTable([
          tableRow("Name", info.fileName),
          tableRow("Size", "${info.info.size} bytes"),
          tableRow("Created at", info.lastModified),
        ]),
        const Center(child: TableHeader("Frame")),
        CustomTable([
          tableRow("Size", "${info.info.frameSize} bytes"),
          tableRow("Count", info.frameCount),
        ]),
        child,
      ],
    ),
  );
}

class FileUploadDetails extends StatelessWidget {
  const new(this.item, this.progress, {super.key});

  final Widget progress;
  final FileUpload item;

  @override
  Widget build(_) => Details(
    isDownload: false,
    state: item.STATE,
    info: item.info,
    progress: progress,
    peerInfo: item.peerInfo,
    child: item.signal.watch((_) {
      final stats = item.STATS.value;
      if (stats == null) return const SizedBox.shrink();

      final sendDelta = item.sentStatsDelta.read(stats.sent.toInt());
      final throughput = sendDelta * item.info.info.frameSize;

      return Column(
        children: [
          const Center(child: TableHeader("Protocol Stats")),
          CustomTable([
            if (item.STATE.value.isDone) ...[
              tableRow("Sent", stats.sent),
              tableRow(
                "Recv Ack (C + S)",
                "${stats.ack.cumulative} + ${stats.ack.selective}",
              ),
              tableRow("Lost", stats.lost),
              tableRow("Retransmit", stats.sent.toInt() - item.info.frameCount),
            ] else ...[
              tableRow("Throughput", formatBytes(BigInt.from(throughput))),
              tableRow("Window", stats.window),
              tableRow("Sent", "${stats.sent} ($sendDelta)"),
              tableRow(
                "Recv Ack (C + S)",
                "${stats.ack.cumulative} + ${stats.ack.selective}",
              ),
              tableRow("Lost", stats.lost),
              tableRow("SRTT", "${stats.srtt} ms"),
              tableRow("RTO", "${stats.rto} ms"),
            ],
          ]),
        ],
      );
    }),
  );
}

class FileDownloadDetails extends StatelessWidget {
  const new(this.item, this.progress, {super.key});

  final Widget progress;
  final FileDownload item;

  @override
  Widget build(_) => Details(
    isDownload: true,
    state: item.STATE,
    info: item.info,
    progress: progress,
    peerInfo: item.peerInfo,
    child: item.STATS.watch((_) {
      final stats = item.STATS.value;
      if (stats == null) return const SizedBox.shrink();

      final recv = stats.total.toInt() - stats.duplicate;
      final recvDelta = item.recvStatsDelta.read(recv);
      final throughput = recvDelta * item.info.info.frameSize;

      return Column(
        children: [
          const Center(child: TableHeader("Protocol Stats")),
          CustomTable([
            if (item.STATE.value.isInit)
              tableRow("Throughput", formatBytes(BigInt.from(throughput))),

            tableRow("Received", stats.total),
            tableRow("Duplicate", stats.duplicate),

            tableRow(
              "Sent Ack (C + S)",
              "${stats.ack.cumulative} + ${stats.ack.selective}",
            ),
          ]),
        ],
      );
    }),
  );
}
