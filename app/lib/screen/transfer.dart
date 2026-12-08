import 'package:flutter/material.dart';
import 'package:localpost/api.dart';
import 'package:localpost/core/signal.dart';
import 'package:localpost/core/widget/optional.dart';
import 'package:localpost/page/details.dart';
import 'package:localpost/widget/appbar.dart';

class TransferScreen extends StatelessWidget {
  const new({super.key});

  static Listenable signal = .merge([UPLOADS, DOWNLOADS]);

  @override
  Widget build(_) => Scaffold(
    appBar: appBar(title: const Text('Transfer')),
    body: signal.watch((_) {
      final uploads = UPLOADS.value;
      final downloads = DOWNLOADS.value;

      if (uploads.isEmpty && downloads.isEmpty) {
        return const Center(child: EmptyHistory());
      }

      return CustomScrollView(
        slivers: [
          if (uploads.isNotEmpty) ...[
            const GroupHeader(title: 'Upload'),
            SliverList.builder(
              itemCount: uploads.length,
              itemBuilder: (_, index) => fileUploadCard(uploads[index]),
            ),
          ],

          if (downloads.isNotEmpty) ...[
            const GroupHeader(title: 'Download'),
            SliverList.builder(
              itemCount: downloads.length,
              itemBuilder: (_, index) => fileDownloadCard(downloads[index]),
            ),
          ],

          // ...
        ],
      );
    }),
  );
}

Watch fileUploadCard(FileUpload item) => item.STATE.watch((ctx) {
  final state = item.STATE.value;

  final progress = item.STATS.watch((_) {
    if (state.isComplete) {
      return const SizedBox.shrink();
    }
    return LinearProgressIndicator(minHeight: 3, value: item.progress);
  });

  return FileCard(
    info: item.info,
    color: state.isError.then(() => Theme.of(ctx).colorScheme.errorContainer),
    progress: progress,
    trailing: state.isInit
        ? IconButton(
            tooltip: 'Cancel',
            icon: const Icon(Icons.stop_circle_outlined),
            onPressed: item.cancel,
          )
        : state.isDone
        ? IconButton(
            tooltip: 'Remove',
            icon: const Icon(Icons.close),
            onPressed: item.remove,
          )
        : null,

    onTap: (!state.isPending).thenUse(() {
      Navigator.push(
        ctx,
        MaterialPageRoute(builder: (_) => FileUploadDetails(item, progress)),
      );
    }),
  );
});

Watch fileDownloadCard(FileDownload item) => item.STATE.watch((ctx) {
  final state = item.STATE.value;

  final progress = item.STATS.watch((_) {
    if (state.isPending || state.isComplete) {
      return const SizedBox.shrink();
    }
    return LinearProgressIndicator(minHeight: 3, value: item.progress);
  });

  return FileCard(
    info: item.info,
    color: state.isError.then(() => Theme.of(ctx).colorScheme.errorContainer),
    trailing: state.isInit
        ? IconButton(
            tooltip: 'Cancel',
            icon: const Icon(Icons.stop_circle_outlined),
            onPressed: item.cancel,
          )
        : state.isPending
        ? AcceptRejectButtons(req: item)
        : state.isDone
        ? IconButton(
            tooltip: 'Remove',
            icon: const Icon(Icons.close),
            onPressed: item.remove,
          )
        : null,

    progress: progress,
    onTap: (!state.isPending).thenUse(() {
      Navigator.push(
        ctx,
        MaterialPageRoute(builder: (_) => FileDownloadDetails(item, progress)),
      );
    }),
  );
});

class EmptyHistory extends StatelessWidget {
  const new({super.key});

  @override
  Widget build(BuildContext context) => const Column(
    mainAxisSize: .min,
    spacing: 12,
    children: [
      Icon(Icons.inbox_outlined, size: 64, color: Colors.grey),
      Text(
        'The history is empty',
        style: TextStyle(fontSize: 16, color: Colors.grey),
      ),
    ],
  );
}

class FileCard extends StatelessWidget {
  const new({
    super.key,
    required this.info,
    this.color,
    this.trailing,
    this.progress,
    this.onTap,
  });

  final Color? color;
  final FormattedFileInfo info;
  final Widget? trailing;
  final Widget? progress;
  final VoidCallback? onTap;

  @override
  Widget build(_) => Card(
    elevation: 0,
    color: color,
    clipBehavior: .antiAlias,
    margin: const .symmetric(horizontal: 12, vertical: 6),
    shape: RoundedRectangleBorder(borderRadius: .circular(8)),
    child: Column(
      mainAxisSize: .min,
      children: [
        ListTile(
          leading: Icon(info.icon, size: 32),
          title: Text(info.fileName, maxLines: 1, overflow: .ellipsis),
          trailing: trailing,
          onTap: onTap,
          subtitle: Column(
            crossAxisAlignment: .start,
            children: [Text(info.lastModified), Text(info.size)],
          ),
        ),
        ?progress,
      ],
    ),
  );
}

class AcceptRejectButtons extends StatelessWidget {
  const new({super.key, required this.req});

  final FileDownload req;

  @override
  Widget build(ctx) {
    final scheme = Theme.of(ctx).colorScheme;

    return Row(
      mainAxisSize: .min,
      children: [
        IconButton(
          tooltip: 'Reject',
          color: scheme.error,
          icon: const Icon(Icons.close),
          onPressed: req.reject,
        ),
        IconButton(
          tooltip: 'Accept',
          color: scheme.primary,
          icon: const Icon(Icons.check),
          onPressed: req.accept,
        ),
      ],
    );
  }
}

class GroupHeader extends StatelessWidget {
  const new({super.key, required this.title});

  final String title;

  @override
  Widget build(ctx) => SliverToBoxAdapter(
    child: Padding(
      padding: const .fromLTRB(16, 16, 16, 4),
      child: Text(
        title,
        style: TextStyle(
          color: Theme.of(ctx).colorScheme.primary,
          fontSize: 14,
        ),
      ),
    ),
  );
}
