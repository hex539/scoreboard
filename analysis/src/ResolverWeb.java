package me.hex539.analysis;

import com.google.protobuf.util.Durations;
import edu.clics.proto.ClicsProto.*;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import java.util.stream.Collectors;
import me.hex539.contest.ContestConfig;
import me.hex539.contest.ContestDownloader;
import me.hex539.contest.JudgementDispatcher;
import me.hex539.contest.MissingJudgements;
import me.hex539.contest.ScoreboardModelImpl;
import org.jtwig.JtwigModel;
import org.jtwig.JtwigTemplate;
import org.jtwig.environment.EnvironmentConfiguration;
import org.jtwig.environment.EnvironmentConfigurationBuilder;

public class ResolverWeb {
  private static Invocation invocation;

  public static void main(String[] args) throws Exception {
    invocation = Invocation.parseFrom(args);
    final ContestConfig.Source source = Analyser.getSource(invocation);
    draw(new ContestDownloader(source).fetch());
  }

  private static void draw(ClicsContest entireContest) throws Exception {
    entireContest = MissingJudgements.ensureJudgements(entireContest);

    ScoreboardModelImpl fullModel = ScoreboardModelImpl.newBuilder(entireContest)
        .filterGroups(ScoreboardModelImpl.groupPredicate(invocation.getGroups()))
        .filterTooLateSubmissions()
        .build();
    ScoreboardModelImpl model = ScoreboardModelImpl.newBuilder(entireContest)
        .filterGroups(ScoreboardModelImpl.groupPredicate(invocation.getGroups()))
        .withEmptyScoreboard()
        .filterSubmissions(x -> false)
        .build();
    JudgementDispatcher dispatcher = new JudgementDispatcher(model);
    dispatcher.observers.add(model);

    boolean hasFreeze = entireContest.getContest().hasScoreboardFreezeDuration();
    long contestDurationSeconds = entireContest.getContest().getContestDuration().getSeconds();
    long freezeDurationSeconds =
        hasFreeze ? entireContest.getContest().getScoreboardFreezeDuration().getSeconds() : 0;
    long freezeTimeSeconds = contestDurationSeconds - freezeDurationSeconds;

    List<Submission> sortedSubmissions = fullModel.getJudgeModel().getSubmissions().stream()
        .sorted(Comparator.comparingLong(s -> s.getContestTime().getSeconds()))
        .collect(Collectors.toList());

    final Map<String, Judgement> judgementsMap = fullModel.getJudgeModel().getJudgements()
        .stream()
        .collect(Collectors.toMap(
            Judgement::getSubmissionId,
            Function.identity(),
            (a, b) -> b));

    for (Submission submission : sortedSubmissions) {
      try {
        model.getSubmission(submission.getId());
      } catch (Exception e) {
        if (!dispatcher.notifySubmission(submission)) {
          continue;
        }
      }

      if (submission.getContestTime().getSeconds() < freezeTimeSeconds) {
        dispatcher.notifyJudgement(judgementsMap.get(submission.getId()));
      }
    }

    List<Problem> problems = model.getProblemsModel().getProblems();
    List<String> problemLabels = problems.stream()
        .map(Problem::getLabel)
        .collect(Collectors.toList());

    List<Map<String, Object>> serializedTeams = new ArrayList<>();
    for (Team team : model.getTeamsModel().getTeams()) {
      ScoreboardRow row = model.getRanklistModel().getRow(team);
      if (row == null) {
        continue;
      }
      String orgName = "";
      if (!team.getOrganizationId().isEmpty()) {
        try {
          orgName = model.getTeamsModel().getOrganization(team.getOrganizationId()).getName();
        } catch (Exception ignored) {
        }
      }

      Map<String, Object> teamMap = new HashMap<>();
      teamMap.put("id", team.getId());
      teamMap.put("name", team.getName());
      teamMap.put("org", orgName);
      teamMap.put("solved", row.getScore().getNumSolved());
      teamMap.put("penalty", Durations.toMinutes(row.getScore().getTotalTime()));

      List<Map<String, Object>> probsList = new ArrayList<>();
      for (Problem prob : problems) {
        ScoreboardProblem attempts = model.getRanklistModel().getAttempts(team, prob);
        ScoreboardProblem fullAttempts = fullModel.getRanklistModel().getAttempts(team, prob);

        boolean solved = attempts != null && attempts.getSolved();
        int judged = attempts != null ? attempts.getNumJudged() : 0;
        boolean pending = attempts != null && attempts.getNumPending() > 0;
        boolean willSolve = fullAttempts != null && fullAttempts.getSolved();
        long solveTime = fullAttempts != null ? Durations.toMinutes(fullAttempts.getTime()) : 0;
        int finalAttempts = fullAttempts != null ? fullAttempts.getNumJudged() : 0;

        Map<String, Object> probMap = new HashMap<>();
        probMap.put("empty", !solved && !pending && judged == 0 && !willSolve && finalAttempts == 0);
        probMap.put("solved", solved ? 1 : 0);
        probMap.put("attempts", judged);
        probMap.put("pending", pending ? 1 : 0);
        probMap.put("willSolve", willSolve ? 1 : 0);
        probMap.put("solveTime", solveTime);
        probMap.put("finalAttempts", finalAttempts);
        probsList.add(probMap);
      }
      teamMap.put("problems", probsList);
      serializedTeams.add(teamMap);
    }

    long penaltyMinutes = entireContest.getContest().hasPenaltyTime()
        ? Durations.toMinutes(entireContest.getContest().getPenaltyTime())
        : 20L;

    EnvironmentConfiguration configuration =
        EnvironmentConfigurationBuilder.configuration().build();
    JtwigTemplate template = JtwigTemplate.classpathTemplate(
        "/me/hex539/analysis/resolver.html.twig",
        configuration);

    template.render(
        JtwigModel.newModel()
            .with("teams", serializedTeams)
            .with("problems", problemLabels)
            .with("penaltyMinutes", penaltyMinutes)
            .with("contestName", entireContest.getContest().getName()),
        System.out);
  }
}
