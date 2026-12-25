package me.hex539.analysis;

import com.google.protobuf.util.Durations;
import edu.clics.proto.ClicsProto.*;
import java.time.Instant;
import java.time.ZoneOffset;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.Function;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import me.hex539.contest.ContestConfig;
import me.hex539.contest.ContestDownloader;
import me.hex539.contest.JudgementDispatcher;
import me.hex539.contest.MissingJudgements;
import me.hex539.contest.ScoreboardModelImpl;
import org.apache.commons.lang3.StringEscapeUtils;
import org.jtwig.JtwigModel;
import org.jtwig.JtwigTemplate;
import org.jtwig.environment.EnvironmentConfiguration;
import org.jtwig.environment.EnvironmentConfigurationBuilder;

public class ScoreboardWeb {
  private static final Pattern YEAR_PATTERN = Pattern.compile("\\b(20\\d{2})\\b");
  private static final Map<String, String> COUNTRY_NAMES = buildCountryNames();

  private static Invocation invocation;

  public static void main(String[] args) throws Exception {
    invocation = Invocation.parseFrom(args);
    final ContestConfig.Source source = Analyser.getSource(invocation);
    draw(new ContestDownloader(source).fetch());
  }

  private static void draw(ClicsContest entireContest) throws Exception {
    entireContest = MissingJudgements.ensureJudgements(entireContest);

    ScoreboardModelImpl model = ScoreboardModelImpl.newBuilder(entireContest)
        .filterGroups(ScoreboardModelImpl.groupPredicate(invocation.getGroups()))
        .filterTooLateSubmissions()
        .build();

    if (invocation.getApplyFreeze()
        && entireContest.getContest().hasScoreboardFreezeDuration()) {
      model = buildFrozenModel(entireContest, model);
    }

    final List<Problem> problems = model.getProblemsModel().getProblems();
    final List<ScoreboardRow> rows = model.getRanklistModel().getRows();

    // Find first-to-solve team and earliest solve time for each problem.
    final Map<String, Long> firstSolveMinutes = new HashMap<>();
    final Map<String, String> firstSolveTeam = new HashMap<>();
    final Map<String, Long> firstSolveNanos = new HashMap<>();

    // Prefer exact submission timestamps when judgements are present.
    final Map<String, Judgement> judgementsBySub = model.getJudgeModel().getJudgements().stream()
        .collect(Collectors.toMap(Judgement::getSubmissionId, Function.identity(), (a, b) -> b));
    for (Submission sub : model.getJudgeModel().getSubmissions()) {
      Judgement j = judgementsBySub.get(sub.getId());
      if (j == null || j.getJudgementTypeId().isEmpty()) {
        continue;
      }
      JudgementType jt = model.getJudgeModel().getJudgementType(j.getJudgementTypeId());
      if (!jt.getSolved()) {
        continue;
      }
      long nanos = Durations.toNanos(sub.getContestTime());
      String pid = sub.getProblemId();
      if (!firstSolveNanos.containsKey(pid) || nanos < firstSolveNanos.get(pid)) {
        firstSolveNanos.put(pid, nanos);
        firstSolveTeam.put(pid, sub.getTeamId());
        firstSolveMinutes.put(pid, Durations.toMinutes(sub.getContestTime()));
      }
    }
    // Fall back to scoreboard solve times if submissions/judgements were missing.
    for (ScoreboardRow row : rows) {
      for (Problem prob : problems) {
        String pid = prob.getId();
        if (firstSolveNanos.containsKey(pid)) {
          continue;
        }
        ScoreboardProblem sp = model.getRanklistModel().getAttempts(
            model.getTeamsModel().getTeam(row.getTeamId()), prob);
        if (sp != null && sp.getSolved()) {
          long mins = Durations.toMinutes(sp.getTime());
          if (!firstSolveMinutes.containsKey(pid) || mins < firstSolveMinutes.get(pid)) {
            firstSolveMinutes.put(pid, mins);
            firstSolveTeam.put(pid, row.getTeamId());
          }
        }
      }
    }

    // Build team rows and accumulate summary statistics.
    final Map<String, Long> acceptedPerProblem = new HashMap<>();
    final Map<String, Long> rejectedPerProblem = new HashMap<>();
    final Map<String, Long> pendingPerProblem = new HashMap<>();
    long totalSolved = 0;

    final List<Map<String, Object>> serializedRows = new ArrayList<>();
    long prevSolved = -1;
    long prevPenalty = -1;
    for (int i = 0; i < rows.size(); i++) {
      ScoreboardRow row = rows.get(i);
      Team team = model.getTeamsModel().getTeam(row.getTeamId());

      String orgName = "";
      String country = "";
      if (!team.getOrganizationId().isEmpty()) {
        try {
          Organization org = model.getTeamsModel().getOrganization(team.getOrganizationId());
          orgName = org.getName();
          country = org.getCountry();
        } catch (Exception ignored) {
        }
      }

      long solved = row.getScore().getNumSolved();
      long penalty = Durations.toMinutes(row.getScore().getTotalTime());
      boolean tied = (i > 0 && solved == prevSolved && penalty == prevPenalty);
      prevSolved = solved;
      prevPenalty = penalty;
      totalSolved += solved;

      Map<String, Object> rowMap = new HashMap<>();
      rowMap.put("id", team.getId());
      rowMap.put("name", team.getName());
      rowMap.put("organization", orgName);
      rowMap.put("country", country);
      rowMap.put("countryName", COUNTRY_NAMES.getOrDefault(country.toUpperCase(Locale.ROOT), country));
      rowMap.put("rank", tied ? "" : Long.toString(i + 1));
      rowMap.put("first", i == 0);
      rowMap.put("solved", solved);
      rowMap.put("penalty", penalty);

      List<Map<String, Object>> cells = new ArrayList<>();
      for (Problem prob : problems) {
        ScoreboardProblem sp = model.getRanklistModel().getAttempts(team, prob);
        boolean isSolved = sp != null && sp.getSolved();
        int judged = sp != null ? sp.getNumJudged() : 0;
        int pending = sp != null ? sp.getNumPending() : 0;
        long solveTime = isSolved ? Durations.toMinutes(sp.getTime()) : 0;
        boolean isFirst = isSolved && team.getId().equals(firstSolveTeam.get(prob.getId()));

        if (isSolved) {
          acceptedPerProblem.merge(prob.getId(), 1L, Long::sum);
          rejectedPerProblem.merge(prob.getId(), (long) Math.max(0, judged - 1), Long::sum);
        } else {
          rejectedPerProblem.merge(prob.getId(), (long) judged, Long::sum);
        }
        pendingPerProblem.merge(prob.getId(), (long) pending, Long::sum);

        Map<String, Object> cell = new HashMap<>();
        cell.put("solved", isSolved);
        cell.put("first", isFirst);
        cell.put("pending", pending > 0);
        cell.put("incorrect", !isSolved && pending == 0 && judged > 0);
        cell.put("time", solveTime);
        cell.put("triesLabel", formatTries(judged, pending));
        cells.add(cell);
      }
      rowMap.put("problems", cells);
      serializedRows.add(rowMap);
    }

    final List<Map<String, Object>> serializedProblems = new ArrayList<>();
    for (Problem prob : problems) {
      String rgb = normaliseRgb(prob.getRgb());
      Map<String, Object> probMap = new HashMap<>();
      probMap.put("id", prob.getId());
      probMap.put("label", prob.getLabel().toLowerCase(Locale.ROOT));
      probMap.put("name", prob.getName());
      probMap.put("rgb", rgb);
      probMap.put("borderRgb", darkenRgb(rgb, 0x40));
      probMap.put("textColor", isDark(rgb) ? "#ffffff" : "#000000");
      probMap.put("accepted", acceptedPerProblem.getOrDefault(prob.getId(), 0L));
      probMap.put("rejected", rejectedPerProblem.getOrDefault(prob.getId(), 0L));
      probMap.put("pending", pendingPerProblem.getOrDefault(prob.getId(), 0L));
      Long firstMin = firstSolveMinutes.get(prob.getId());
      probMap.put("firstSolved", firstMin != null ? firstMin + "min" : "n/a");
      serializedProblems.add(probMap);
    }

    final Contest contest = entireContest.getContest();
    final Integer year = extractYear(contest);

    EnvironmentConfiguration configuration =
        EnvironmentConfigurationBuilder.configuration()
            .escape()
                .withInitialEngine("html")
                .withDefaultEngine("html")
                .engines().add("html", StringEscapeUtils::escapeHtml4).and()
                .and()
            .build();
    JtwigTemplate template = JtwigTemplate.classpathTemplate(
        "/me/hex539/analysis/scoreboard.html.twig",
        configuration);

    JtwigModel jtwigModel = JtwigModel.newModel()
        .with("contestName", contest.getName())
        .with("statusText", invocation.getApplyFreeze() ? "frozen standings" : "final standings")
        .with("problems", serializedProblems)
        .with("rows", serializedRows)
        .with("totalSolved", totalSolved)
        .with("hasYear", year != null)
        .with("prevYear", year != null ? year - 1 : 0)
        .with("nextYear", year != null ? year + 1 : 0);

    template.render(jtwigModel, System.out);
  }

  private static ScoreboardModelImpl buildFrozenModel(
      ClicsContest entireContest,
      ScoreboardModelImpl fullModel) {
    ScoreboardModelImpl model = ScoreboardModelImpl.newBuilder(entireContest)
        .filterGroups(ScoreboardModelImpl.groupPredicate(invocation.getGroups()))
        .withEmptyScoreboard()
        .filterSubmissions(x -> false)
        .build();
    JudgementDispatcher dispatcher = new JudgementDispatcher(model);
    dispatcher.observers.add(model);

    long contestDurationSeconds = entireContest.getContest().getContestDuration().getSeconds();
    long freezeDurationSeconds =
        entireContest.getContest().getScoreboardFreezeDuration().getSeconds();
    long freezeTimeSeconds = contestDurationSeconds - freezeDurationSeconds;

    List<Submission> sortedSubmissions = fullModel.getJudgeModel().getSubmissions().stream()
        .sorted(Comparator.comparingLong(s -> s.getContestTime().getSeconds()))
        .collect(Collectors.toList());
    Map<String, Judgement> judgementsMap = fullModel.getJudgeModel().getJudgements().stream()
        .collect(Collectors.toMap(Judgement::getSubmissionId, Function.identity(), (a, b) -> b));

    for (Submission submission : sortedSubmissions) {
      if (!dispatcher.notifySubmission(submission)) {
        continue;
      }
      if (submission.getContestTime().getSeconds() < freezeTimeSeconds) {
        dispatcher.notifyJudgement(judgementsMap.get(submission.getId()));
      }
    }
    return model;
  }

  private static String formatTries(int judged, int pending) {
    if (pending > 0 && judged > 0) {
      return judged + " + " + pending + " tries";
    }
    int count = pending > 0 ? pending : judged;
    return count + (count == 1 ? " try" : " tries");
  }

  private static Integer extractYear(Contest contest) {
    Matcher m = YEAR_PATTERN.matcher(contest.getName());
    if (m.find()) {
      return Integer.parseInt(m.group(1));
    }
    if (contest.hasStartTime() && contest.getStartTime().getSeconds() > 0) {
      return Instant.ofEpochSecond(contest.getStartTime().getSeconds())
          .atZone(ZoneOffset.UTC)
          .getYear();
    }
    return null;
  }

  private static String normaliseRgb(String rgb) {
    if (rgb == null || rgb.isEmpty()) {
      return "#cccccc";
    }
    String hex = rgb.startsWith("#") ? rgb.substring(1) : rgb;
    if (hex.length() == 3) {
      return String.format(
          "#%c%c%c%c%c%c",
          hex.charAt(0), hex.charAt(0),
          hex.charAt(1), hex.charAt(1),
          hex.charAt(2), hex.charAt(2)).toLowerCase(Locale.ROOT);
    }
    if (hex.length() == 6) {
      return "#" + hex.toLowerCase(Locale.ROOT);
    }
    return "#cccccc";
  }

  private static int[] parseRgb(String rgb) {
    String hex = normaliseRgb(rgb).substring(1);
    return new int[] {
        Integer.parseInt(hex.substring(0, 2), 16),
        Integer.parseInt(hex.substring(2, 4), 16),
        Integer.parseInt(hex.substring(4, 6), 16),
    };
  }

  private static String darkenRgb(String rgb, int amount) {
    int[] c = parseRgb(rgb);
    return String.format(
        "#%02x%02x%02x",
        Math.max(0, c[0] - amount),
        Math.max(0, c[1] - amount),
        Math.max(0, c[2] - amount));
  }

  private static boolean isDark(String rgb) {
    int[] c = parseRgb(rgb);
    return (c[0] + c[1] * 3 + c[2] * 2) < 0x300;
  }

  private static Map<String, String> buildCountryNames() {
    Map<String, String> names = new HashMap<>();
    for (String iso2 : Locale.getISOCountries()) {
      Locale locale = new Locale("", iso2);
      try {
        names.put(locale.getISO3Country().toUpperCase(Locale.ROOT), locale.getDisplayCountry(Locale.ENGLISH));
      } catch (Exception ignored) {
      }
    }
    return names;
  }
}
