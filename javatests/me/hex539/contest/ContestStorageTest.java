package me.hex539.contest;

import static com.google.common.truth.Truth.assertThat;

import com.google.protobuf.TextFormat;
import com.google.protobuf.util.Durations;
import edu.clics.proto.ClicsContainerProto.ClicsContainer;
import edu.clics.proto.ClicsProto.ClicsContest;
import edu.clics.proto.ClicsProto.Contest;
import edu.clics.proto.ClicsProto.Problem;
import edu.clics.proto.ClicsProto.Scoreboard;
import edu.clics.proto.ClicsProto.ScoreboardProblem;
import edu.clics.proto.ClicsProto.ScoreboardRow;
import edu.clics.proto.ClicsProto.ScoreboardScore;
import edu.clics.proto.v1.ClicsV1Proto;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import org.junit.Test;

public class ContestStorageTest {

  private static ClicsV1Proto.ClicsContest sampleV1Contest() {
    return ClicsV1Proto.ClicsContest.newBuilder()
        .setContest(ClicsV1Proto.Contest.newBuilder()
            .setId("nwerc2025")
            .setName("NWERC 2025")
            .setContestDuration(Durations.fromHours(5))
            .setPenaltyTime(20)
            .build())
        .putProblems("A", ClicsV1Proto.Problem.newBuilder()
            .setId("A").setLabel("A").setName("Alpha").build())
        .putProblems("B", ClicsV1Proto.Problem.newBuilder()
            .setId("B").setLabel("B").setName("Beta").build())
        .addScoreboard(ClicsV1Proto.ScoreboardRow.newBuilder()
            .setRank(1)
            .setTeamId("team1")
            .setScore(ClicsV1Proto.ScoreboardScore.newBuilder()
                .setNumSolved(1).setTotalTime(42).build())
            .addProblems(ClicsV1Proto.ScoreboardProblem.newBuilder()
                .setProblemId("A")
                .setNumJudged(1)
                .setSolved(true)
                .setTime(42)
                .build())
            .addProblems(ClicsV1Proto.ScoreboardProblem.newBuilder()
                .setProblemId("B")
                .setNumJudged(2)
                .setSolved(false)
                .build())
            .build())
        .build();
  }

  private static ClicsContest sampleV2026Contest() {
    return ClicsContest.newBuilder()
        .setContest(Contest.newBuilder()
            .setId("nwerc2025")
            .setName("NWERC 2025")
            .setContestDuration(Durations.fromHours(5))
            .setPenaltyTime(Durations.fromMinutes(20))
            .build())
        .putProblems("A", Problem.newBuilder().setId("A").setLabel("A").setName("Alpha").build())
        .putProblems("B", Problem.newBuilder().setId("B").setLabel("B").setName("Beta").build())
        .setScoreboard(Scoreboard.newBuilder()
            .addRows(ScoreboardRow.newBuilder()
                .setRank(1)
                .setTeamId("team1")
                .setScore(ScoreboardScore.newBuilder()
                    .setNumSolved(1).setTotalTime(Durations.fromMinutes(42)).build())
                .addProblems(ScoreboardProblem.newBuilder()
                    .setProblemId("A")
                    .setNumJudged(1)
                    .setSolved(true)
                    .setTime(Durations.fromMinutes(42))
                    .build())
                .addProblems(ScoreboardProblem.newBuilder()
                    .setProblemId("B")
                    .setNumJudged(2)
                    .setSolved(false)
                    .build())
                .build())
            .build())
        .build();
  }

  @Test
  public void roundTripBinaryV2026Container() throws Exception {
    ClicsContest original = sampleV2026Contest();
    ByteArrayOutputStream out = new ByteArrayOutputStream();
    ContestStorage.write(original, out);
    byte[] bytes = out.toByteArray();

    ClicsContainer container = ClicsContainer.parseFrom(bytes);
    assertThat(container.getContestCase()).isEqualTo(ClicsContainer.ContestCase.CLICS_V2026_01);

    ClicsContest loaded = ContestStorage.read(new ByteArrayInputStream(bytes));
    assertThat(loaded).isEqualTo(original);
  }

  @Test
  public void roundTripTextV2026Container() throws Exception {
    ClicsContest original = sampleV2026Contest();
    StringBuilder out = new StringBuilder();
    ContestStorage.writeText(original, out);

    assertThat(out.toString()).contains("clics_v2026_01");
    ClicsContest loaded = ContestStorage.read(
        new ByteArrayInputStream(out.toString().getBytes(StandardCharsets.UTF_8)),
        /* isTextFormat= */ true);
    assertThat(loaded).isEqualTo(original);
  }

  @Test
  public void readBinaryV1Container_upgradesToV2026() throws Exception {
    ClicsContainer v1Container = ClicsContainer.newBuilder()
        .setClicsV1(sampleV1Contest())
        .build();

    ClicsContest loaded = ContestStorage.read(new ByteArrayInputStream(v1Container.toByteArray()));
    assertThat(loaded).isEqualTo(sampleV2026Contest());
  }

  @Test
  public void readTextV1Container_upgradesToV2026() throws Exception {
    ClicsContainer v1Container = ClicsContainer.newBuilder()
        .setClicsV1(sampleV1Contest())
        .build();
    String text = TextFormat.printer().printToString(v1Container);

    ClicsContest loaded = ContestStorage.read(
        new ByteArrayInputStream(text.getBytes(StandardCharsets.UTF_8)),
        /* isTextFormat= */ true);
    assertThat(loaded).isEqualTo(sampleV2026Contest());
  }

  @Test
  public void readLegacyRawBinaryV1Contest_upgradesToV2026() throws Exception {
    byte[] legacyBytes = sampleV1Contest().toByteArray();

    ClicsContest loaded = ContestStorage.read(new ByteArrayInputStream(legacyBytes));
    assertThat(loaded).isEqualTo(sampleV2026Contest());
  }

  @Test
  public void readLegacyRawTextV1Contest_upgradesToV2026() throws Exception {
    String legacyText = TextFormat.printer().printToString(sampleV1Contest());

    ClicsContest loaded = ContestStorage.read(
        new ByteArrayInputStream(legacyText.getBytes(StandardCharsets.UTF_8)),
        /* isTextFormat= */ true);
    assertThat(loaded).isEqualTo(sampleV2026Contest());
  }

  @Test
  public void readEmptyInput() throws Exception {
    assertThat(ContestStorage.read(new ByteArrayInputStream(new byte[0])))
        .isEqualTo(ClicsContest.getDefaultInstance());
    assertThat(ContestStorage.read(new ByteArrayInputStream(new byte[0]), true))
        .isEqualTo(ClicsContest.getDefaultInstance());
  }
}
