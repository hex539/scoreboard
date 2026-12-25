package me.hex539.interop;

import com.google.protobuf.util.Durations;
import edu.clics.proto.ClicsProto;
import edu.clics.proto.v1.ClicsV1Proto;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import java.util.stream.Collectors;

/**
 * Upgrades legacy CLICS v1 protos (with integer-minute penalty/solve times) to CLICS 2026-01
 * protos (with {@link com.google.protobuf.Duration} fields).
 */
public final class ClicsUpgrader {
  private ClicsUpgrader() {}

  public static ClicsProto.ClicsContest toV2026(ClicsV1Proto.ClicsContest v1) {
    ClicsProto.ClicsContest.Builder b = ClicsProto.ClicsContest.newBuilder();
    if (v1.hasContest()) {
      b.setContest(toV2026(v1.getContest()));
    }
    if (v1.hasState()) {
      b.setState(toV2026(v1.getState()));
    }
    if (!v1.getScoreboardList().isEmpty()) {
      b.setScoreboard(ClicsProto.Scoreboard.newBuilder()
          .addAllRows(mapList(v1.getScoreboardList(), ClicsUpgrader::toV2026))
          .build());
    }
    b.addAllEventFeed(mapList(v1.getEventFeedList(), ClicsUpgrader::toV2026));
    b.putAllJudgementTypes(mapValues(v1.getJudgementTypesMap(), ClicsUpgrader::toV2026));
    b.putAllLanguages(mapValues(v1.getLanguagesMap(), ClicsUpgrader::toV2026));
    b.putAllProblems(mapValues(v1.getProblemsMap(), ClicsUpgrader::toV2026));
    b.putAllGroups(mapValues(v1.getGroupsMap(), ClicsUpgrader::toV2026));
    b.putAllOrganizations(mapValues(v1.getOrganizationsMap(), ClicsUpgrader::toV2026));
    b.putAllTeams(mapValues(v1.getTeamsMap(), ClicsUpgrader::toV2026));
    b.putAllTeamMembers(mapValues(v1.getTeamMembersMap(), ClicsUpgrader::toV2026));
    b.putAllSubmissions(mapValues(v1.getSubmissionsMap(), ClicsUpgrader::toV2026));
    b.putAllJudgements(mapValues(v1.getJudgementsMap(), ClicsUpgrader::toV2026));
    b.putAllRuns(mapValues(v1.getRunsMap(), ClicsUpgrader::toV2026));
    b.putAllClarifications(mapValues(v1.getClarificationsMap(), ClicsUpgrader::toV2026));
    b.putAllAwards(mapValues(v1.getAwardsMap(), ClicsUpgrader::toV2026));
    return b.build();
  }

  public static ClicsProto.Contest toV2026(ClicsV1Proto.Contest v1) {
    ClicsProto.Contest.Builder b = ClicsProto.Contest.newBuilder()
        .setId(v1.getId())
        .setName(v1.getName())
        .setFormalName(v1.getFormalName())
        .addAllBanners(mapList(v1.getBannersList(), ClicsUpgrader::toV2026))
        .addAllLogos(mapList(v1.getLogosList(), ClicsUpgrader::toV2026));
    if (v1.hasStartTime()) {
      b.setStartTime(v1.getStartTime());
    }
    if (v1.hasContestDuration()) {
      b.setContestDuration(v1.getContestDuration());
    }
    if (v1.hasScoreboardFreezeDuration()) {
      b.setScoreboardFreezeDuration(v1.getScoreboardFreezeDuration());
    }
    if (v1.getPenaltyTime() != 0) {
      b.setPenaltyTime(Durations.fromMinutes(v1.getPenaltyTime()));
    }
    return b.build();
  }

  public static ClicsProto.JudgementType toV2026(ClicsV1Proto.JudgementType v1) {
    return ClicsProto.JudgementType.newBuilder()
        .setId(v1.getId())
        .setName(v1.getName())
        .setPenalty(v1.getPenalty())
        .setSolved(v1.getSolved())
        .build();
  }

  public static ClicsProto.Language toV2026(ClicsV1Proto.Language v1) {
    return ClicsProto.Language.newBuilder()
        .setId(v1.getId())
        .setName(v1.getName())
        .build();
  }

  public static ClicsProto.Problem toV2026(ClicsV1Proto.Problem v1) {
    return ClicsProto.Problem.newBuilder()
        .setId(v1.getId())
        .setLabel(v1.getLabel())
        .setName(v1.getName())
        .setOrdinal(v1.getOrdinal())
        .setRgb(v1.getRgb())
        .setColor(v1.getColor())
        .setTimeLimit(v1.getTimeLimit())
        .setTestDataCount(v1.getTestDataCount())
        .build();
  }

  public static ClicsProto.Group toV2026(ClicsV1Proto.Group v1) {
    return ClicsProto.Group.newBuilder()
        .setId(v1.getId())
        .setIcpcId(v1.getIcpcId())
        .setName(v1.getName())
        .setType(v1.getType())
        .setHidden(v1.getHidden())
        .build();
  }

  public static ClicsProto.Organization toV2026(ClicsV1Proto.Organization v1) {
    ClicsProto.Organization.Builder b = ClicsProto.Organization.newBuilder()
        .setId(v1.getId())
        .setIcpcId(v1.getIcpcId())
        .setName(v1.getName())
        .setFormalName(v1.getFormalName())
        .setCountry(v1.getCountry())
        .setUrl(v1.getUrl())
        .setSocialMediaTag(v1.getSocialMediaTag())
        .addAllLogos(mapList(v1.getLogosList(), ClicsUpgrader::toV2026));
    if (v1.hasLocation()) {
      b.setLocation(ClicsProto.OrganizationLocation.newBuilder()
          .setLatitude(v1.getLocation().getLatitude())
          .setLongitude(v1.getLocation().getLongitude())
          .build());
    }
    return b.build();
  }

  public static ClicsProto.Team toV2026(ClicsV1Proto.Team v1) {
    ClicsProto.Team.Builder b = ClicsProto.Team.newBuilder()
        .setId(v1.getId())
        .setIcpcId(v1.getIcpcId())
        .setName(v1.getName())
        .setOrganizationId(v1.getOrganizationId())
        .addAllGroupIds(v1.getGroupIdsList())
        .addAllPhotos(mapList(v1.getPhotosList(), ClicsUpgrader::toV2026))
        .addAllVideos(mapList(v1.getVideosList(), ClicsUpgrader::toV2026))
        .addAllDesktopStream(mapList(v1.getDesktopStreamList(), ClicsUpgrader::toV2026))
        .addAllWebcamStream(mapList(v1.getWebcamStreamList(), ClicsUpgrader::toV2026));
    if (v1.hasLocation()) {
      b.setLocation(ClicsProto.TeamLocation.newBuilder()
          .setX(v1.getLocation().getX())
          .setY(v1.getLocation().getY())
          .setRotation(v1.getLocation().getRotation())
          .build());
    }
    return b.build();
  }

  public static ClicsProto.TeamMember toV2026(ClicsV1Proto.TeamMember v1) {
    return ClicsProto.TeamMember.newBuilder()
        .setId(v1.getId())
        .setIcpcId(v1.getIcpcId())
        .setTeamId(v1.getTeamId())
        .setFirstName(v1.getFirstName())
        .setLastName(v1.getLastName())
        .setSex(v1.getSex())
        .setRole(v1.getRole())
        .addAllPhotos(mapList(v1.getPhotosList(), ClicsUpgrader::toV2026))
        .build();
  }

  public static ClicsProto.ContestState toV2026(ClicsV1Proto.ContestState v1) {
    ClicsProto.ContestState.Builder b = ClicsProto.ContestState.newBuilder();
    if (v1.hasStarted()) {
      b.setStarted(v1.getStarted());
    }
    if (v1.hasFrozen()) {
      b.setFrozen(v1.getFrozen());
    }
    if (v1.hasEnded()) {
      b.setEnded(v1.getEnded());
    }
    if (v1.hasThawed()) {
      b.setThawed(v1.getThawed());
    }
    if (v1.hasFinalized()) {
      b.setFinalized(v1.getFinalized());
    }
    return b.build();
  }

  public static ClicsProto.Submission toV2026(ClicsV1Proto.Submission v1) {
    ClicsProto.Submission.Builder b = ClicsProto.Submission.newBuilder()
        .setId(v1.getId())
        .setLanguageId(v1.getLanguageId())
        .setProblemId(v1.getProblemId())
        .setTeamId(v1.getTeamId())
        .setEntryPoint(v1.getEntryPoint())
        .addAllFiles(mapList(v1.getFilesList(), ClicsUpgrader::toV2026))
        .addAllReactionVideo(mapList(v1.getReactionVideoList(), ClicsUpgrader::toV2026));
    if (v1.hasTime()) {
      b.setTime(v1.getTime());
    }
    if (v1.hasContestTime()) {
      b.setContestTime(v1.getContestTime());
    }
    return b.build();
  }

  public static ClicsProto.Judgement toV2026(ClicsV1Proto.Judgement v1) {
    ClicsProto.Judgement.Builder b = ClicsProto.Judgement.newBuilder()
        .setId(v1.getId())
        .setSubmissionId(v1.getSubmissionId())
        .setJudgementTypeId(v1.getJudgementTypeId())
        .setMaxRunTime(v1.getMaxRunTime());
    if (v1.hasStartTime()) {
      b.setStartTime(v1.getStartTime());
    }
    if (v1.hasStartContestTime()) {
      b.setStartContestTime(v1.getStartContestTime());
    }
    if (v1.hasEndTime()) {
      b.setEndTime(v1.getEndTime());
    }
    if (v1.hasEndContestTime()) {
      b.setEndContestTime(v1.getEndContestTime());
    }
    return b.build();
  }

  public static ClicsProto.Run toV2026(ClicsV1Proto.Run v1) {
    ClicsProto.Run.Builder b = ClicsProto.Run.newBuilder()
        .setId(v1.getId())
        .setJudgementId(v1.getJudgementId())
        .setOrdinal(v1.getOrdinal())
        .setJudgementTypeId(v1.getJudgementTypeId())
        .setRunTime(v1.getRunTime());
    if (v1.hasTime()) {
      b.setTime(v1.getTime());
    }
    if (v1.hasContestTime()) {
      b.setContestTime(v1.getContestTime());
    }
    return b.build();
  }

  public static ClicsProto.Clarification toV2026(ClicsV1Proto.Clarification v1) {
    ClicsProto.Clarification.Builder b = ClicsProto.Clarification.newBuilder()
        .setId(v1.getId())
        .setFromTeamId(v1.getFromTeamId())
        .setToTeamId(v1.getToTeamId())
        .setReplyToId(v1.getReplyToId())
        .setProblemId(v1.getProblemId())
        .setText(v1.getText());
    if (v1.hasTime()) {
      b.setTime(v1.getTime());
    }
    if (v1.hasContestTime()) {
      b.setContestTime(v1.getContestTime());
    }
    return b.build();
  }

  public static ClicsProto.Award toV2026(ClicsV1Proto.Award v1) {
    return ClicsProto.Award.newBuilder()
        .setId(v1.getId())
        .setCitation(v1.getCitation())
        .addAllTeamIds(v1.getTeamIdsList())
        .build();
  }

  public static ClicsProto.ScoreboardRow toV2026(ClicsV1Proto.ScoreboardRow v1) {
    ClicsProto.ScoreboardRow.Builder b = ClicsProto.ScoreboardRow.newBuilder()
        .setRank(v1.getRank())
        .setTeamId(v1.getTeamId())
        .addAllProblems(mapList(v1.getProblemsList(), ClicsUpgrader::toV2026));
    if (v1.hasScore()) {
      b.setScore(toV2026(v1.getScore()));
    }
    return b.build();
  }

  public static ClicsProto.ScoreboardScore toV2026(ClicsV1Proto.ScoreboardScore v1) {
    return ClicsProto.ScoreboardScore.newBuilder()
        .setNumSolved(v1.getNumSolved())
        .setTotalTime(Durations.fromMinutes(v1.getTotalTime()))
        .build();
  }

  public static ClicsProto.ScoreboardProblem toV2026(ClicsV1Proto.ScoreboardProblem v1) {
    ClicsProto.ScoreboardProblem.Builder b = ClicsProto.ScoreboardProblem.newBuilder()
        .setProblemId(v1.getProblemId())
        .setNumJudged(v1.getNumJudged())
        .setNumPending(v1.getNumPending())
        .setSolved(v1.getSolved());
    if (v1.getSolved() || v1.getTime() != 0) {
      b.setTime(Durations.fromMinutes(v1.getTime()));
    }
    return b.build();
  }

  public static ClicsProto.EventFeedItem toV2026(ClicsV1Proto.EventFeedItem v1) {
    ClicsProto.EventFeedItem.Builder b = ClicsProto.EventFeedItem.newBuilder()
        .setId(v1.getId())
        .setTypeValue(v1.getTypeValue())
        .setOperationValue(v1.getOperationValue());
    if (v1.hasTime()) {
      b.setTime(v1.getTime());
    }
    switch (v1.getDataCase()) {
      case CONTEST_DATA:
        b.setContestData(toV2026(v1.getContestData()));
        break;
      case JUDGEMENT_TYPE_DATA:
        b.setJudgementTypeData(toV2026(v1.getJudgementTypeData()));
        break;
      case LANGUAGE_DATA:
        b.setLanguageData(toV2026(v1.getLanguageData()));
        break;
      case PROBLEM_DATA:
        b.setProblemData(toV2026(v1.getProblemData()));
        break;
      case GROUP_DATA:
        b.setGroupData(toV2026(v1.getGroupData()));
        break;
      case ORGANIZATION_DATA:
        b.setOrganizationData(toV2026(v1.getOrganizationData()));
        break;
      case TEAM_DATA:
        b.setTeamData(toV2026(v1.getTeamData()));
        break;
      case TEAM_MEMBER_DATA:
        b.setTeamMemberData(toV2026(v1.getTeamMemberData()));
        break;
      case STATE_DATA:
        b.setStateData(toV2026(v1.getStateData()));
        break;
      case SUBMISSION_DATA:
        b.setSubmissionData(toV2026(v1.getSubmissionData()));
        break;
      case JUDGEMENT_DATA:
        b.setJudgementData(toV2026(v1.getJudgementData()));
        break;
      case RUN_DATA:
        b.setRunData(toV2026(v1.getRunData()));
        break;
      case CLARIFICATION_DATA:
        b.setClarificationData(toV2026(v1.getClarificationData()));
        break;
      case AWARD_DATA:
        b.setAwardData(toV2026(v1.getAwardData()));
        break;
      case DATA_NOT_SET:
        break;
    }
    return b.build();
  }

  public static ClicsProto.Media toV2026(ClicsV1Proto.Media v1) {
    return ClicsProto.Media.newBuilder()
        .setHref(v1.getHref())
        .setMime(v1.getMime())
        .setWidth(v1.getWidth())
        .setHeight(v1.getHeight())
        .build();
  }

  private static <A, B> List<B> mapList(List<A> list, Function<A, B> fn) {
    return list.stream().map(fn).collect(Collectors.toList());
  }

  private static <K, A, B> Map<K, B> mapValues(Map<K, A> map, Function<A, B> fn) {
    return map.entrySet().stream()
        .collect(Collectors.toMap(Map.Entry::getKey, e -> fn.apply(e.getValue())));
  }
}
