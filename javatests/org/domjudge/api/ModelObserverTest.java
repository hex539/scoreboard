package org.domjudge.api;

import com.google.protobuf.BoolValue;
import com.google.protobuf.util.Durations;
import edu.clics.proto.ClicsProto.*;
import java.util.ArrayList;
import java.util.Collections;
import java.util.stream.Collectors;
import java.util.List;
import me.hex539.contest.ScoreboardModel;
import me.hex539.contest.ScoreboardModelImpl;
import me.hex539.contest.JudgementDispatcher;
import me.hex539.testing.utils.MockScoreboardModel;
import org.junit.Test;

import static com.google.common.truth.Truth.*;
import static org.domjudge.api.SubmitInfo.submission;
import static org.mockito.Mockito.*;

public class ModelObserverTest {
  @Test
  public void observeRankChange() {
    ScoreboardModel.Observer observer = mock(ScoreboardModel.Observer.class);

    ScoreboardModelImpl model = ScoreboardModelImpl.newBuilder(
        ClicsContest.newBuilder().build(),
        new MockScoreboardModel.Builder()
            .setProblems(     "A", "B", "C")
            .addRow("Team 1", "+", " ", "+")
            .addRow("Team 2", " ", "+", " ")
            .addRow("Team 3", " ", " ", " ")
            .build()).build();
    JudgementDispatcher dispatcher = new JudgementDispatcher(model);

    dispatcher.observers.add(model);
    dispatcher.observers.add(observer);

    final Team team2 = model.getTeamsModel().getTeam("Team 2");

    // Initially we'll have the submissions+judgements from the mock.
    assertThat(model.getJudgeModel().getSubmissions()).hasSize(3);
    assertThat(model.getJudgeModel().getJudgements()).hasSize(3);

    // Submit problem C for team 2.
    SubmitInfo s = submission(dispatcher, model, "Team 2", "C", 2).submit();
    verify(observer).onProblemScoreChanged(
        eq(team2),
        eq(ScoreboardProblem.newBuilder()
            .setProblemId("C")
            .setNumJudged(0)
            .setNumPending(1)
            .setSolved(false)
            .build()));
    assertThat(model.getJudgeModel().getSubmissions()).hasSize(4);
    assertThat(model.getJudgeModel().getJudgements()).hasSize(3);

    // Judge the problem.
    s.judge("correct");
    verify(observer).onProblemScoreChanged(
        eq(team2),
        eq(ScoreboardProblem.newBuilder()
            .setProblemId("C")
            .setNumJudged(1)
            .setNumPending(0)
            .setSolved(true)
            .setTime(Durations.fromMinutes(2))
            .build()));
    assertThat(model.getJudgeModel().getJudgements()).hasSize(4);
  }

  @Test
  public void increaseTeamRank() {
    ScoreboardModel.Observer observer = mock(ScoreboardModel.Observer.class);

    ScoreboardModelImpl model = ScoreboardModelImpl.newBuilder(
        ClicsContest.newBuilder().build(),
        new MockScoreboardModel.Builder()
            .setProblems(     "A", "B", "C")
            .addRow("Team 1", " ", "+", " ")
            .addRow("Team 2", " ", " ", " ")
            .addRow("Team 3", " ", " ", " ")
            .addRow("Team 4", " ", " ", " ")
            .addRow("Team 5", " ", " ", " ")
            .addRow("Team 6", " ", " ", " ")
            .build()).build();
    JudgementDispatcher dispatcher = new JudgementDispatcher(model);

    for (ScoreboardRow row : model.getRanklistModel().getRows()) {
      System.err.println("  " + row.getTeamId() + ":\n    " + row.getScore());
    }

    dispatcher.observers.add(model);
    dispatcher.observers.add(observer);

    final Team team5 = model.getTeamsModel().getTeam("Team 5");
    submission(dispatcher, model, "Team 5", "A", 101).submit().judge("correct");

    verify(observer).onTeamRankChanged(eq(team5), eq(5), eq(2));
    assertThat(getRankList(model))
        .containsExactly("Team 1", "Team 5", "Team 2", "Team 3", "Team 4", "Team 6")
        .inOrder();

    submission(dispatcher, model, "Team 5", "C", 100).submit().judge("correct");
    verify(observer).onTeamRankChanged(eq(team5), eq(2), eq(1));
    assertThat(getRankList(model))
        .containsExactly("Team 5", "Team 1", "Team 2", "Team 3", "Team 4", "Team 6")
        .inOrder();
  }

  @Test
  public void decreaseTeamRank() {
    ScoreboardModel.Observer observer = mock(ScoreboardModel.Observer.class);

    ScoreboardModelImpl model = ScoreboardModelImpl.newBuilder(
        ClicsContest.newBuilder().build(),
        new MockScoreboardModel.Builder()
            .setProblems(     "A", "B", "C")
            .addRow("Team 1", "+", "+", "+")
            .addRow("Team 2", "+", "+", " ")
            .addRow("Team 3", " ", "+", "+")
            .addRow("Team 4", "+", " ", "+")
            .addRow("Team 5", " ", " ", "+")
            .addRow("Team 6", " ", " ", " ")
            .build()).build();
    JudgementDispatcher dispatcher = new JudgementDispatcher(model);

    dispatcher.observers.add(model);
    dispatcher.observers.add(observer);
    final Team team2 = model.getTeamsModel().getTeam("Team 2");

    // Rejudge from 2 to 1 correct answers.
    submission(dispatcher, model, "ms4").judge("incorrect");
    verify(observer).onTeamRankChanged(eq(team2), eq(2), eq(4));

    // Rejudge down to 0 correct answers.
    submission(dispatcher, model, "ms5").judge("incorrect");
    verify(observer).onTeamRankChanged(eq(team2), eq(4), eq(5));

    assertThat(getRankList(model))
        .containsExactly("Team 1", "Team 3", "Team 4", "Team 5", "Team 2", "Team 6")
        .inOrder();
  }

  @Test
  public void sparseAndUnorderedScoreboardRowsAreNormalized() {
    ClicsContest contest = ClicsContest.newBuilder()
        .putGroups("g1", Group.newBuilder().setId("g1").setName("Main").build())
        .putProblems("pA", Problem.newBuilder().setId("pA").setLabel("A").setOrdinal(0).build())
        .putProblems("pB", Problem.newBuilder().setId("pB").setLabel("B").setOrdinal(1).build())
        .putProblems("pC", Problem.newBuilder().setId("pC").setLabel("C").setOrdinal(2).build())
        .putTeams("t1", Team.newBuilder().setId("t1").setName("Team 1").addGroupIds("g1").build())
        .putTeams("t2", Team.newBuilder().setId("t2").setName("Team 2").addGroupIds("g1").build())
        .putJudgementTypes("AC", JudgementType.newBuilder().setId("AC").setSolved(true).build())
        .setScoreboard(Scoreboard.newBuilder()
            // t1 has only problem C (missing A and B).
            .addRows(ScoreboardRow.newBuilder()
                .setRank(1)
                .setTeamId("t1")
                .setScore(ScoreboardScore.newBuilder()
                    .setNumSolved(1).setTotalTime(Durations.fromMinutes(30)).build())
                .addProblems(ScoreboardProblem.newBuilder()
                    .setProblemId("pC").setNumJudged(1).setSolved(true)
                    .setTime(Durations.fromMinutes(30)).build())
                .build())
            // t2 has problems in reverse order (C, A) and omits B.
            .addRows(ScoreboardRow.newBuilder()
                .setRank(2)
                .setTeamId("t2")
                .setScore(ScoreboardScore.newBuilder()
                    .setNumSolved(0).setTotalTime(Durations.ZERO).build())
                .addProblems(ScoreboardProblem.newBuilder()
                    .setProblemId("pC").setNumJudged(2).setSolved(false).build())
                .addProblems(ScoreboardProblem.newBuilder()
                    .setProblemId("pA").setNumJudged(1).setSolved(false).build())
                .build())
            .build())
        .build();

    ScoreboardModelImpl model = ScoreboardModelImpl.newBuilder(contest).build();
    Team t1 = model.getTeamsModel().getTeam("t1");
    Team t2 = model.getTeamsModel().getTeam("t2");
    Problem pA = model.getProblemsModel().getProblem("pA");
    Problem pB = model.getProblemsModel().getProblem("pB");
    Problem pC = model.getProblemsModel().getProblem("pC");

    assertThat(model.getRanklistModel().getAttempts(t1, pA).getProblemId()).isEqualTo("pA");
    assertThat(model.getRanklistModel().getAttempts(t1, pA).getNumJudged()).isEqualTo(0);
    assertThat(model.getRanklistModel().getAttempts(t1, pB).getProblemId()).isEqualTo("pB");
    assertThat(model.getRanklistModel().getAttempts(t1, pC).getSolved()).isTrue();

    assertThat(model.getRanklistModel().getAttempts(t2, pA).getNumJudged()).isEqualTo(1);
    assertThat(model.getRanklistModel().getAttempts(t2, pB).getNumJudged()).isEqualTo(0);
    assertThat(model.getRanklistModel().getAttempts(t2, pC).getNumJudged()).isEqualTo(2);

    // Updating a previously omitted problem should succeed without IndexOutOfBoundsException.
    JudgementDispatcher dispatcher = new JudgementDispatcher(model);
    dispatcher.observers.add(model);
    submission(dispatcher, model, "t1", "pB", 45).submit().judge("AC");
    assertThat(model.getRanklistModel().getAttempts(t1, pB).getSolved()).isTrue();
    assertThat(model.getRanklistModel().getScore(t1).getNumSolved()).isEqualTo(2);
  }

  @Test
  public void disabledAndHiddenTeamsAreFilteredOut() {
    ClicsContest contest = ClicsContest.newBuilder()
        .putGroups("g1", Group.newBuilder().setId("g1").setName("Main").build())
        .putTeams("t_default", Team.newBuilder()
            .setId("t_default").setName("Default").addGroupIds("g1").build())
        .putTeams("t_enabled", Team.newBuilder()
            .setId("t_enabled").setName("Enabled").addGroupIds("g1")
            .setEnabled(BoolValue.of(true)).build())
        .putTeams("t_disabled", Team.newBuilder()
            .setId("t_disabled").setName("Disabled").addGroupIds("g1")
            .setEnabled(BoolValue.of(false)).build())
        .putTeams("t_hidden", Team.newBuilder()
            .setId("t_hidden").setName("Hidden").addGroupIds("g1")
            .setHidden(true).build())
        .build();

    ScoreboardModelImpl model = ScoreboardModelImpl.newBuilder(contest).build();
    assertThat(getRankList(model)).containsExactly("Default", "Enabled");
  }

  @Test
  public void groupFilterHandlesMultiGroupTeamsByIdAndName() {
    ClicsContest contest = ClicsContest.newBuilder()
        .putGroups("all", Group.newBuilder().setId("all").setName("All").build())
        .putGroups("icpc", Group.newBuilder().setId("icpc").setName("ICPC Eligible").build())
        .putGroups("site-a", Group.newBuilder().setId("site-a").setName("Site A").build())
        .putTeams("t1", Team.newBuilder()
            .setId("t1").setName("T1").addGroupIds("all").addGroupIds("icpc").build())
        .putTeams("t2", Team.newBuilder()
            .setId("t2").setName("T2").addGroupIds("all").addGroupIds("site-a").build())
        .build();

    ScoreboardModelImpl byId = ScoreboardModelImpl.newBuilder(contest)
        .filterGroups(ScoreboardModelImpl.groupPredicate("icpc"))
        .build();
    assertThat(getRankList(byId)).containsExactly("T1");

    ScoreboardModelImpl byName = ScoreboardModelImpl.newBuilder(contest)
        .filterGroups(ScoreboardModelImpl.groupPredicate("Site A"))
        .build();
    assertThat(getRankList(byName)).containsExactly("T2");

    ScoreboardModelImpl multi = ScoreboardModelImpl.newBuilder(contest)
        .filterGroups(ScoreboardModelImpl.groupPredicate("icpc, Site A"))
        .build();
    assertThat(getRankList(multi)).containsExactly("T1", "T2");
  }

  private static List<String> getRankList(ScoreboardModel model) {
    final List<ScoreboardRow> rows = new ArrayList<>(model.getRanklistModel().getRows());
    Collections.sort(rows, (a, b) -> Long.compare(a.getRank(), b.getRank()));
    return rows
        .stream()
        .map(ScoreboardRow::getTeamId)
        .map(model.getTeamsModel()::getTeam)
        .map(Team::getName)
        .collect(Collectors.toList());
  }
}
