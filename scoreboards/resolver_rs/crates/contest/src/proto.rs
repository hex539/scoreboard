use anyhow::{Context, Result};
use prost::Message;
use prost_types::Duration;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[allow(dead_code)]
pub mod clics {
    include!(concat!(env!("OUT_DIR"), "/proto.clics.rs"));
    pub mod v1 {
        include!(concat!(env!("OUT_DIR"), "/proto.clics.v1.rs"));
    }
    pub mod v2026_01 {
        include!(concat!(env!("OUT_DIR"), "/proto.clics.v2026_01.rs"));
    }
}

pub use clics::v1;
pub use clics::v2026_01 as v2026;

pub fn minutes_duration(minutes: i64) -> Duration {
    Duration {
        seconds: minutes * 60,
        nanos: 0,
    }
}

pub fn load_contest(path: &Path) -> Result<v2026::ClicsContest> {
    let bytes = fs::read(path)
        .with_context(|| format!("failed to read contest file: {}", path.display()))?;
    decode_contest(&bytes)
}

pub fn encode_contest(contest: v2026::ClicsContest) -> Vec<u8> {
    let container = clics::ClicsContainer {
        contest: Some(clics::clics_container::Contest::ClicsV202601(contest)),
    };
    container.encode_to_vec()
}

pub fn decode_contest(bytes: &[u8]) -> Result<v2026::ClicsContest> {
    if bytes.is_empty() {
        return Ok(v2026::ClicsContest::default());
    }
    if let Ok(container) = clics::ClicsContainer::decode(bytes) {
        if let Some(payload) = container.contest {
            return Ok(match payload {
                clics::clics_container::Contest::ClicsV202601(c) => c,
                clics::clics_container::Contest::ClicsV1(c) => c.into(),
            });
        }
    }
    // Fall back to legacy raw CLICS v1 ClicsContest (fields 1-16, reserved in ClicsContainer).
    let legacy = v1::ClicsContest::decode(bytes)
        .context("failed to decode contest as ClicsContainer or legacy CLICS v1")?;
    Ok(legacy.into())
}

fn map_values<A, B>(map: HashMap<String, A>) -> HashMap<String, B>
where
    B: From<A>,
{
    map.into_iter().map(|(k, v)| (k, v.into())).collect()
}

fn map_vec<A, B>(items: Vec<A>) -> Vec<B>
where
    B: From<A>,
{
    items.into_iter().map(Into::into).collect()
}

impl From<v1::Media> for v2026::Media {
    fn from(m: v1::Media) -> Self {
        Self {
            href: m.href,
            mime: m.mime,
            width: m.width,
            height: m.height,
        }
    }
}

impl From<v1::Contest> for v2026::Contest {
    fn from(c: v1::Contest) -> Self {
        Self {
            id: c.id,
            name: c.name,
            formal_name: c.formal_name,
            start_time: c.start_time,
            contest_duration: c.contest_duration,
            scoreboard_freeze_duration: c.scoreboard_freeze_duration,
            penalty_time: (c.penalty_time != 0).then(|| minutes_duration(c.penalty_time)),
            banners: map_vec(c.banners),
            logos: map_vec(c.logos),
        }
    }
}

impl From<v1::JudgementType> for v2026::JudgementType {
    fn from(jt: v1::JudgementType) -> Self {
        Self {
            id: jt.id,
            name: jt.name,
            penalty: jt.penalty,
            solved: jt.solved,
        }
    }
}

impl From<v1::Language> for v2026::Language {
    fn from(l: v1::Language) -> Self {
        Self {
            id: l.id,
            name: l.name,
        }
    }
}

impl From<v1::Problem> for v2026::Problem {
    fn from(p: v1::Problem) -> Self {
        Self {
            id: p.id,
            label: p.label,
            name: p.name,
            ordinal: p.ordinal,
            rgb: p.rgb,
            color: p.color,
            time_limit: p.time_limit,
            test_data_count: p.test_data_count,
        }
    }
}

impl From<v1::Group> for v2026::Group {
    fn from(g: v1::Group) -> Self {
        Self {
            id: g.id,
            icpc_id: g.icpc_id,
            name: g.name,
            r#type: g.r#type,
            hidden: g.hidden,
        }
    }
}

impl From<v1::OrganizationLocation> for v2026::OrganizationLocation {
    fn from(l: v1::OrganizationLocation) -> Self {
        Self {
            latitude: l.latitude,
            longitude: l.longitude,
        }
    }
}

impl From<v1::Organization> for v2026::Organization {
    fn from(o: v1::Organization) -> Self {
        Self {
            id: o.id,
            icpc_id: o.icpc_id,
            name: o.name,
            formal_name: o.formal_name,
            country: o.country,
            url: o.url,
            social_media_tag: o.social_media_tag,
            location: o.location.map(Into::into),
            logos: map_vec(o.logos),
        }
    }
}

impl From<v1::TeamLocation> for v2026::TeamLocation {
    fn from(l: v1::TeamLocation) -> Self {
        Self {
            x: l.x,
            y: l.y,
            rotation: l.rotation,
        }
    }
}

impl From<v1::Team> for v2026::Team {
    fn from(t: v1::Team) -> Self {
        Self {
            id: t.id,
            icpc_id: t.icpc_id,
            name: t.name,
            organization_id: t.organization_id,
            group_ids: t.group_ids,
            location: t.location.map(Into::into),
            photos: map_vec(t.photos),
            videos: map_vec(t.videos),
            desktop_stream: map_vec(t.desktop_stream),
            webcam_stream: map_vec(t.webcam_stream),
            hidden: false,
            enabled: None,
        }
    }
}

impl From<v1::TeamMember> for v2026::TeamMember {
    fn from(m: v1::TeamMember) -> Self {
        Self {
            id: m.id,
            icpc_id: m.icpc_id,
            team_id: m.team_id,
            first_name: m.first_name,
            last_name: m.last_name,
            sex: m.sex,
            role: m.role,
            photos: map_vec(m.photos),
        }
    }
}

impl From<v1::ContestState> for v2026::ContestState {
    fn from(s: v1::ContestState) -> Self {
        Self {
            started: s.started,
            frozen: s.frozen,
            ended: s.ended,
            thawed: s.thawed,
            finalized: s.finalized,
        }
    }
}

impl From<v1::Submission> for v2026::Submission {
    fn from(s: v1::Submission) -> Self {
        Self {
            id: s.id,
            language_id: s.language_id,
            problem_id: s.problem_id,
            team_id: s.team_id,
            time: s.time,
            contest_time: s.contest_time,
            entry_point: s.entry_point,
            files: map_vec(s.files),
            reaction_video: map_vec(s.reaction_video),
        }
    }
}

impl From<v1::Judgement> for v2026::Judgement {
    fn from(j: v1::Judgement) -> Self {
        Self {
            id: j.id,
            submission_id: j.submission_id,
            judgement_type_id: j.judgement_type_id,
            start_time: j.start_time,
            start_contest_time: j.start_contest_time,
            end_time: j.end_time,
            end_contest_time: j.end_contest_time,
            max_run_time: j.max_run_time,
        }
    }
}

impl From<v1::Run> for v2026::Run {
    fn from(r: v1::Run) -> Self {
        Self {
            id: r.id,
            judgement_id: r.judgement_id,
            ordinal: r.ordinal,
            judgement_type_id: r.judgement_type_id,
            time: r.time,
            contest_time: r.contest_time,
            run_time: r.run_time,
        }
    }
}

impl From<v1::Clarification> for v2026::Clarification {
    fn from(c: v1::Clarification) -> Self {
        Self {
            id: c.id,
            from_team_id: c.from_team_id,
            to_team_id: c.to_team_id,
            reply_to_id: c.reply_to_id,
            problem_id: c.problem_id,
            text: c.text,
            time: c.time,
            contest_time: c.contest_time,
        }
    }
}

impl From<v1::Award> for v2026::Award {
    fn from(a: v1::Award) -> Self {
        Self {
            id: a.id,
            citation: a.citation,
            team_ids: a.team_ids,
        }
    }
}

impl From<v1::ScoreboardProblem> for v2026::ScoreboardProblem {
    fn from(p: v1::ScoreboardProblem) -> Self {
        Self {
            problem_id: p.problem_id,
            num_judged: p.num_judged,
            num_pending: p.num_pending,
            solved: p.solved,
            time: (p.solved || p.time != 0).then(|| minutes_duration(p.time)),
        }
    }
}

impl From<v1::ScoreboardScore> for v2026::ScoreboardScore {
    fn from(s: v1::ScoreboardScore) -> Self {
        Self {
            num_solved: s.num_solved,
            total_time: Some(minutes_duration(s.total_time)),
        }
    }
}

impl From<v1::ScoreboardRow> for v2026::ScoreboardRow {
    fn from(r: v1::ScoreboardRow) -> Self {
        Self {
            rank: r.rank,
            team_id: r.team_id,
            score: r.score.map(Into::into),
            problems: map_vec(r.problems),
        }
    }
}

impl From<v1::EventFeedItem> for v2026::EventFeedItem {
    fn from(e: v1::EventFeedItem) -> Self {
        use v1::event_feed_item::Data as V1Data;
        use v2026::event_feed_item::Data as V2Data;
        Self {
            id: e.id,
            r#type: e.r#type,
            operation: e.operation,
            time: e.time,
            data: e.data.map(|d| match d {
                V1Data::ContestData(v) => V2Data::ContestData(v.into()),
                V1Data::JudgementTypeData(v) => V2Data::JudgementTypeData(v.into()),
                V1Data::LanguageData(v) => V2Data::LanguageData(v.into()),
                V1Data::ProblemData(v) => V2Data::ProblemData(v.into()),
                V1Data::GroupData(v) => V2Data::GroupData(v.into()),
                V1Data::OrganizationData(v) => V2Data::OrganizationData(v.into()),
                V1Data::TeamData(v) => V2Data::TeamData(v.into()),
                V1Data::TeamMemberData(v) => V2Data::TeamMemberData(v.into()),
                V1Data::StateData(v) => V2Data::StateData(v.into()),
                V1Data::SubmissionData(v) => V2Data::SubmissionData(v.into()),
                V1Data::JudgementData(v) => V2Data::JudgementData(v.into()),
                V1Data::RunData(v) => V2Data::RunData(v.into()),
                V1Data::ClarificationData(v) => V2Data::ClarificationData(v.into()),
                V1Data::AwardData(v) => V2Data::AwardData(v.into()),
            }),
        }
    }
}

impl From<v1::ClicsContest> for v2026::ClicsContest {
    fn from(c: v1::ClicsContest) -> Self {
        let scoreboard = (!c.scoreboard.is_empty()).then(|| v2026::Scoreboard {
            time: None,
            contest_time: None,
            rows: map_vec(c.scoreboard),
        });
        #[allow(deprecated)]
        Self {
            contest: c.contest.map(Into::into),
            state: c.state.map(Into::into),
            scoreboard,
            event_feed: map_vec(c.event_feed),
            judgement_types: map_values(c.judgement_types),
            languages: map_values(c.languages),
            problems: map_values(c.problems),
            groups: map_values(c.groups),
            organizations: map_values(c.organizations),
            teams: map_values(c.teams),
            team_members: map_values(c.team_members),
            submissions: map_values(c.submissions),
            judgements: map_values(c.judgements),
            runs: map_values(c.runs),
            clarifications: map_values(c.clarifications),
            awards: map_values(c.awards),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_v1() -> v1::ClicsContest {
        v1::ClicsContest {
            contest: Some(v1::Contest {
                id: "c1".into(),
                name: "Test".into(),
                penalty_time: 20,
                ..Default::default()
            }),
            scoreboard: vec![v1::ScoreboardRow {
                rank: 1,
                team_id: "t1".into(),
                score: Some(v1::ScoreboardScore {
                    num_solved: 1,
                    total_time: 42,
                }),
                problems: vec![v1::ScoreboardProblem {
                    problem_id: "A".into(),
                    num_judged: 1,
                    num_pending: 0,
                    solved: true,
                    time: 42,
                }],
            }],
            ..Default::default()
        }
    }

    #[test]
    fn round_trips_v2026_container() {
        let orig: v2026::ClicsContest = sample_v1().into();
        let bytes = encode_contest(orig.clone());
        assert_eq!(decode_contest(&bytes).unwrap(), orig);
    }

    #[test]
    fn decodes_v1_container_and_legacy_raw_v1() {
        let v1_msg = sample_v1();
        let expected: v2026::ClicsContest = v1_msg.clone().into();

        let wrapped = clics::ClicsContainer {
            contest: Some(clics::clics_container::Contest::ClicsV1(v1_msg.clone())),
        }
        .encode_to_vec();
        assert_eq!(decode_contest(&wrapped).unwrap(), expected);

        let raw = v1_msg.encode_to_vec();
        assert_eq!(decode_contest(&raw).unwrap(), expected);
    }

    #[test]
    fn decodes_empty_input() {
        assert_eq!(decode_contest(&[]).unwrap(), v2026::ClicsContest::default());
    }
}
