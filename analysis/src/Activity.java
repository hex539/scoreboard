package me.hex539.analysis;

import com.google.protobuf.Timestamp;
import com.google.protobuf.util.Durations;
import com.google.protobuf.util.Timestamps;
import edu.clics.proto.ClicsProto.*;
import java.io.FileOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.OutputStream;
import java.util.function.Function;
import java.util.stream.Collectors;
import java.util.stream.LongStream;
import java.util.stream.Stream;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import me.hex539.contest.ContestConfig;
import me.hex539.contest.ContestDownloader;
import me.hex539.contest.MissingJudgements;
import me.hex539.contest.ScoreboardModelImpl;
import org.jtwig.environment.EnvironmentConfiguration;
import org.jtwig.environment.EnvironmentConfigurationBuilder;
import org.jtwig.JtwigModel;
import org.jtwig.JtwigTemplate;

public class Activity {
  private static Invocation invocation;

  public static void main(String[] args) throws Exception {
    invocation = Invocation.parseFrom(args);
    final ContestConfig.Source source = Analyser.getSource(invocation);

    final Set<String> problemLabels;
    if (invocation.getProblems() != null) {
      problemLabels = Arrays.stream(invocation.getProblems().split(","))
          .collect(Collectors.toSet());
    } else {
      problemLabels = Collections.emptySet();
    }

    final long secondsPerBar = invocation.getSecondsPerBar();
    if (secondsPerBar <= 0) {
      System.err.println("--seconds_per_bar must be positive");
      System.exit(1);
      return;
    }

    draw(
        /* workingDirectory= */ new File(
            invocation.getActions() != null && invocation.getActions().size() > 0
                ? invocation.getActions().get(0)
                : "."),
        /* entireContest= */ new ContestDownloader(source).fetch(),
        /* problemLabels= */ problemLabels,
        /* applyFreeze= */ invocation.getApplyFreeze(),
        /* printSolvestats= */ invocation.getPrintSolvestats(),
        /* secondsPerBar= */ secondsPerBar);

    System.exit(0);
  }

  private static void draw(
      File workingDirectory,
      ClicsContest entireContest,
      Set<String> problemLabels,
      boolean applyFreeze,
      boolean printSolveStats,
      long secondsPerBar) throws Exception {
    entireContest = MissingJudgements.ensureJudgements(entireContest);

    final boolean drawActivity = true;
    final boolean drawLanguageStats = true;

    ScoreboardModelImpl fullModel = ScoreboardModelImpl.newBuilder(entireContest)
        .filterGroups(ScoreboardModelImpl.groupPredicate(invocation.getGroups()))
        .filterTooLateSubmissions()
        .build();

    Stream<Judgement> judgementsStream = fullModel.getJudgeModel().getJudgements().stream();
    if (applyFreeze && entireContest.getContest().hasScoreboardFreezeDuration()) {
      final Timestamp freezeTime = Timestamps.subtract(
          Timestamps.add(
              Timestamp.getDefaultInstance(),
              entireContest.getContest().getContestDuration()),
          entireContest.getContest().getScoreboardFreezeDuration());
      judgementsStream = judgementsStream
          .filter(j ->
              Durations.toNanos(
                  Timestamps.between(
                      freezeTime,
                      Timestamps.add(
                          Timestamp.getDefaultInstance(),
                          fullModel.getSubmission(j.getSubmissionId()).getContestTime()))) < 0);
    }
    final Map<String, Judgement> judgementsMap = judgementsStream
        .collect(Collectors.toMap(
            Judgement::getSubmissionId,
            Function.identity(),
            (a, b) -> b));

    final Map<String, SubmitStats> statsByProblem = new HashMap<>();
    for (String problemId : entireContest.getProblems().keySet()) {
      statsByProblem.put(problemId, new SubmitStats(entireContest.getContest(), secondsPerBar));
    }

    final Map<String, SubmitStats> statsByLanguage = new HashMap<>();
    for (String languageId : entireContest.getLanguages().keySet()) {
      statsByLanguage.put(languageId, new SubmitStats(entireContest.getContest(), secondsPerBar));
    }

    for (Submission s : fullModel.getJudgeModel().getSubmissions()) {
      final Judgement judgement = judgementsMap.get(s.getId());
      statsByProblem.get(s.getProblemId()).add(s, judgement, fullModel);
      statsByLanguage.get(s.getLanguageId()).add(s, judgement, fullModel);
    }

    final EnvironmentConfiguration configuration =
        EnvironmentConfigurationBuilder.configuration()
            .build();

    if (drawActivity) {
      JtwigTemplate template = JtwigTemplate.classpathTemplate(
          "/me/hex539/analysis/activity.tex.twig",
          configuration);

      final File activityDir = new File(workingDirectory, "activity");
      activityDir.mkdir();

      fullModel.getProblemsModel().getProblems().stream().parallel().forEach(problem -> {
        final File file = new File(activityDir, problem.getLabel() + ".tex");
        final SubmitStats stats = statsByProblem.get(problem.getId()).crop();

        try (final OutputStream outputStream = new FileOutputStream(file)) {
          saveActivityChart(stats, template, outputStream);
        } catch (IOException e) {
          System.err.println("Error writing to: " + file.getPath());
          return;
        }

        if (!printSolveStats) {
          System.err.println("Saved file: " + file.getPath());
        }
      });
    }

    if (printSolveStats) {
      System.out.printf("\\providecommand{\\printfirstsolve}[2]{Solved at #2 by \\textbf{#1}}\n");
      System.out.printf("\\providecommand{\\notsolved}{Not solved}\n");
      fullModel.getProblemsModel().getProblems().stream().forEach(problem -> {
        final SubmitStats stats = statsByProblem.get(problem.getId()).crop();
        System.out.printf(
            "\\providecommand{\\solvestats%s}{\\printsolvestats{%d}{%d}{%d}}\n",
            problem.getLabel(),
            stats.totalAttempts,
            stats.totalAccepted,
            stats.totalPending);
        if (stats.firstSolveAt != -1) {
          System.out.printf(
              "%% \\providecommand{\\firstsolve%s}{\\printfirstsolve{%s}{%02d:%02d:%02d}}\n",
              problem.getLabel(),
              stats.firstSolveBy.getName(),
              (stats.firstSolveAt / 3600),
              (stats.firstSolveAt / 60) % 60,
              (stats.firstSolveAt) % 60);
        } else {
          System.out.printf(
              "\\providecommand{\\firstsolve%s}{\\notsolved}\n",
              problem.getLabel());
        }
      });
    }

    if (drawLanguageStats) {
      final File file = new File(workingDirectory, "language_stats.tex");
      try (final OutputStream outputStream = new FileOutputStream(file)) {
        final List<Map.Entry<String, Language>> langs = entireContest.getLanguages().entrySet().stream()
            .sorted(Comparator.comparing(e -> e.getValue().getName()))
            .collect(Collectors.toList());
        saveLanguagesChart(
            langs.stream().map(Map.Entry<String, Language>::getValue).collect(Collectors.toList()),
            langs.stream().map(e -> statsByLanguage.get(e.getKey())).collect(Collectors.toList()),
            JtwigTemplate.classpathTemplate(
                "/me/hex539/analysis/language_stats.tex.twig",
                configuration),
            outputStream);
      }
      if (!printSolveStats) {
        System.err.println("Saved file: " + file.getPath());
      }
    }
  }

  private static void saveActivityChart(
      SubmitStats stats,
      JtwigTemplate template,
      OutputStream outputStream) {
    template.render(
        JtwigModel.newModel()
            .with("pending", LongStream.of(stats.pending).boxed().collect(Collectors.toList()))
            .with("accepted", LongStream.of(stats.accepted).boxed().collect(Collectors.toList()))
            .with("wronganswer", LongStream.of(stats.wrongAnswer).boxed().collect(Collectors.toList()))
            .with("timelimit", LongStream.of(stats.timeLimit).boxed().collect(Collectors.toList()))
            .with("failed", LongStream.of(stats.otherFailed).boxed().collect(Collectors.toList())),
        outputStream);
  }

  private static void saveLanguagesChart(
      List<Language> languages,
      List<SubmitStats> languageStats,
      JtwigTemplate template,
      OutputStream outputStream) {
    template.render(
        JtwigModel.newModel()
            .with("languages", languages)
            .with("stats", languageStats),
        outputStream);
  }
}
