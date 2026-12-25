package me.hex539.contest;

import static com.google.common.truth.Truth.assertThat;

import com.google.protobuf.TextFormat;
import com.google.protobuf.util.Durations;
import edu.clics.proto.ClicsContainerProto.ClicsContainer;
import edu.clics.proto.ClicsProto.ClicsContest;
import edu.clics.proto.ClicsProto.Contest;
import edu.clics.proto.ClicsProto.Problem;
import edu.clics.proto.ClicsProto.ScoreboardProblem;
import edu.clics.proto.ClicsProto.ScoreboardRow;
import edu.clics.proto.ClicsProto.ScoreboardScore;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import org.junit.Test;

public class ContestStorageTest {

  private static ClicsContest sampleContest() {
    return ClicsContest.newBuilder()
        .setContest(Contest.newBuilder()
            .setId("nwerc2025")
            .setName("NWERC 2025")
            .setContestDuration(Durations.fromHours(5))
            .setPenaltyTime(20)
            .build())
        .putProblems("A", Problem.newBuilder().setId("A").setLabel("A").setName("Alpha").build())
        .addScoreboard(ScoreboardRow.newBuilder()
            .setRank(1)
            .setTeamId("team1")
            .setScore(ScoreboardScore.newBuilder().setNumSolved(1).setTotalTime(42).build())
            .addProblems(ScoreboardProblem.newBuilder()
                .setProblemId("A")
                .setNumJudged(1)
                .setSolved(true)
                .setTime(42)
                .build())
            .build())
        .build();
  }

  @Test
  public void roundTripBinaryContainer() throws Exception {
    ClicsContest original = sampleContest();
    ByteArrayOutputStream out = new ByteArrayOutputStream();
    ContestStorage.write(original, out);
    byte[] bytes = out.toByteArray();

    // Verify on-wire format is wrapped in ClicsContainer.
    ClicsContainer container = ClicsContainer.parseFrom(bytes);
    assertThat(container.getContestCase()).isEqualTo(ClicsContainer.ContestCase.CLICS_V1);

    ClicsContest loaded = ContestStorage.read(new ByteArrayInputStream(bytes));
    assertThat(loaded).isEqualTo(original);
  }

  @Test
  public void roundTripTextContainer() throws Exception {
    ClicsContest original = sampleContest();
    StringBuilder out = new StringBuilder();
    ContestStorage.writeText(original, out);

    assertThat(out.toString()).contains("clics_v1");
    ClicsContest loaded = ContestStorage.read(
        new ByteArrayInputStream(out.toString().getBytes(StandardCharsets.UTF_8)),
        /* isTextFormat= */ true);
    assertThat(loaded).isEqualTo(original);
  }

  @Test
  public void readLegacyRawBinaryContest() throws Exception {
    ClicsContest original = sampleContest();
    byte[] legacyBytes = original.toByteArray();

    ClicsContest loaded = ContestStorage.read(new ByteArrayInputStream(legacyBytes));
    assertThat(loaded).isEqualTo(original);
  }

  @Test
  public void readLegacyRawTextContest() throws Exception {
    ClicsContest original = sampleContest();
    String legacyText = TextFormat.printer().printToString(original);

    ClicsContest loaded = ContestStorage.read(
        new ByteArrayInputStream(legacyText.getBytes(StandardCharsets.UTF_8)),
        /* isTextFormat= */ true);
    assertThat(loaded).isEqualTo(original);
  }

  @Test
  public void readEmptyInput() throws Exception {
    assertThat(ContestStorage.read(new ByteArrayInputStream(new byte[0])))
        .isEqualTo(ClicsContest.getDefaultInstance());
    assertThat(ContestStorage.read(new ByteArrayInputStream(new byte[0]), true))
        .isEqualTo(ClicsContest.getDefaultInstance());
  }
}
