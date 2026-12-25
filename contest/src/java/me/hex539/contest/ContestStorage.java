package me.hex539.contest;

import com.google.protobuf.TextFormat;
import edu.clics.proto.ClicsContainerProto.ClicsContainer;
import edu.clics.proto.ClicsProto;
import edu.clics.proto.v1.ClicsV1Proto;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import me.hex539.interop.ClicsUpgrader;

/**
 * Reads and writes CLICS contest snapshots using the {@link ClicsContainer} wrapper format,
 * transparently upgrading CLICS v1 snapshots (both container-wrapped and legacy raw
 * {@code ClicsContest} files) to CLICS 2026-01 on read.
 */
public final class ContestStorage {
  private ContestStorage() {}

  public static ClicsContainer wrap(ClicsProto.ClicsContest contest) {
    return ClicsContainer.newBuilder()
        .setClicsV202601(contest)
        .build();
  }

  public static ClicsProto.ClicsContest unwrap(ClicsContainer container) {
    switch (container.getContestCase()) {
      case CLICS_V2026_01:
        return container.getClicsV202601();
      case CLICS_V1:
        return ClicsUpgrader.toV2026(container.getClicsV1());
      case CONTEST_NOT_SET:
        return ClicsProto.ClicsContest.getDefaultInstance();
      default:
        throw new IllegalArgumentException(
            "Unsupported contest container format: " + container.getContestCase());
    }
  }

  public static void write(ClicsProto.ClicsContest contest, OutputStream out) throws IOException {
    wrap(contest).writeTo(out);
  }

  public static void writeText(ClicsProto.ClicsContest contest, Appendable out) throws IOException {
    TextFormat.printer().print(wrap(contest), out);
  }

  public static ClicsProto.ClicsContest read(InputStream in) throws IOException {
    return read(in, /* isTextFormat= */ false);
  }

  public static ClicsProto.ClicsContest read(InputStream in, boolean isTextFormat)
      throws IOException {
    final byte[] bytes = in.readAllBytes();
    if (isTextFormat) {
      final String text = new String(bytes, StandardCharsets.UTF_8);
      try {
        ClicsContainer.Builder container = ClicsContainer.newBuilder();
        TextFormat.merge(text, container);
        return unwrap(container.build());
      } catch (TextFormat.ParseException e) {
        ClicsV1Proto.ClicsContest.Builder legacy = ClicsV1Proto.ClicsContest.newBuilder();
        TextFormat.merge(text, legacy);
        return ClicsUpgrader.toV2026(legacy.build());
      }
    }

    final ClicsContainer container = ClicsContainer.parseFrom(bytes);
    if (container.getContestCase() != ClicsContainer.ContestCase.CONTEST_NOT_SET) {
      return unwrap(container);
    }
    if (container.getUnknownFields().asMap().isEmpty()) {
      return ClicsProto.ClicsContest.getDefaultInstance();
    }
    // Fall back to legacy raw CLICS v1 ClicsContest (fields 1-16, reserved in ClicsContainer).
    return ClicsUpgrader.toV2026(ClicsV1Proto.ClicsContest.parseFrom(bytes));
  }
}
