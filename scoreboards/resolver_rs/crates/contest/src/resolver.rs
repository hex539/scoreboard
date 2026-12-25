use crate::dispatcher::{JudgementDispatcher, ModelEvent};
use crate::model::{
    duration_nanos, ensure_judgements, ProblemCell, ProblemId, ScoreboardModel, TeamId,
};
use crate::proto::v2026::{ClicsContest, Judgement, Submission};
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    Started,
    FocusedTeam,
    FocusedProblem,
    SolvedProblem,
    FailedProblem,
    FinalisedRank,
    Finished,
}

#[derive(Clone, Debug)]
pub enum ResolverEvent {
    FocusChanged {
        team: Option<TeamId>,
        problem: Option<ProblemId>,
    },
    ProblemScoreChanged {
        team: TeamId,
        problem: ProblemId,
        cell: ProblemCell,
    },
    /// 0-based ranks.
    TeamRankChanged {
        rank_from: usize,
        rank_to: usize,
    },
    /// 0-based rank finalised.
    TeamRankFinalised {
        rank: usize,
    },
    /// 0-based rank un-finalised on step-back.
    TeamRankUnfinalised {
        rank: usize,
    },
}

impl From<ModelEvent> for ResolverEvent {
    fn from(ev: ModelEvent) -> Self {
        match ev {
            ModelEvent::TeamRankChanged { rank_from, rank_to } => {
                Self::TeamRankChanged { rank_from, rank_to }
            }
            ModelEvent::ProblemScoreChanged {
                team,
                problem,
                cell,
            } => Self::ProblemScoreChanged {
                team,
                problem,
                cell,
            },
        }
    }
}

enum StepState {
    Start,
    SelectTeam,
    JudgeFocused {
        team: TeamId,
        problem: ProblemId,
        ordinal: i32,
        submissions: Vec<Submission>,
    },
    Done,
}

enum UndoEntry {
    FocusedTeam {
        prev_team: Option<TeamId>,
    },
    FocusedProblem {
        team: TeamId,
        ordinal: i32,
        submissions: Vec<Submission>,
    },
    JudgedProblem {
        team: TeamId,
        problem: ProblemId,
        ordinal: i32,
        submissions: Vec<Submission>,
        prev_verdicts: Vec<(String, Judgement)>,
    },
    FinalisedRank {
        rank: usize,
        prev_team: Option<TeamId>,
    },
    Finished {
        prev_team: Option<TeamId>,
    },
}

pub struct ResolverController {
    model: ScoreboardModel,
    dispatcher: JudgementDispatcher,
    judgements_by_sub: HashMap<String, Judgement>,
    pending_by_team: HashMap<TeamId, BTreeMap<i32, Vec<Submission>>>,
    /// 0-based rank currently being resolved (None when all ranks are finalised).
    current_rank: Option<usize>,
    prev_team: Option<TeamId>,
    state: StepState,
    history: Vec<UndoEntry>,
}

impl ResolverController {
    pub fn new(
        contest: ClicsContest,
        groups_spec: Option<&str>,
        show_compile_errors: bool,
    ) -> Self {
        let contest = ensure_judgements(contest);
        let mut model = ScoreboardModel::from_contest(&contest, groups_spec);
        let mut dispatcher = JudgementDispatcher::new(show_compile_errors);

        let end_nanos = contest
            .contest
            .as_ref()
            .and_then(|c| c.contest_duration.as_ref())
            .map(|d| duration_nanos(Some(d)));
        let freeze_nanos = match (
            end_nanos,
            contest
                .contest
                .as_ref()
                .and_then(|c| c.scoreboard_freeze_duration.as_ref()),
        ) {
            (Some(end), Some(freeze)) => Some(end - duration_nanos(Some(freeze))),
            _ => None,
        };

        let mut all_subs: Vec<Submission> = contest
            .submissions
            .values()
            .filter(|s| {
                model.team_id(&s.team_id).is_some() && model.problem_id(&s.problem_id).is_some()
            })
            .filter(|s| end_nanos.is_none_or(|end| duration_nanos(s.contest_time.as_ref()) < end))
            .cloned()
            .collect();
        all_subs.sort_by_key(|s| duration_nanos(s.contest_time.as_ref()));

        // Sort judgements by end time so rejudges deterministically overwrite earlier verdicts.
        let mut all_judgements: Vec<&Judgement> = contest.judgements.values().collect();
        all_judgements.sort_by_key(|j| duration_nanos(j.end_contest_time.as_ref()));
        let judgements_by_sub: HashMap<String, Judgement> = all_judgements
            .into_iter()
            .map(|j| (j.submission_id.clone(), j.clone()))
            .collect();

        let mut pre_freeze = Vec::new();
        let mut post_freeze = Vec::new();
        let mut ignored = Vec::new();
        for sub in all_subs {
            let is_pre = freeze_nanos
                .is_none_or(|freeze| duration_nanos(sub.contest_time.as_ref()) < freeze);
            if dispatcher.notify_submission(&mut model, sub.clone(), &mut ignored) {
                if is_pre {
                    pre_freeze.push(sub);
                } else {
                    post_freeze.push(sub);
                }
            }
        }

        for sub in &pre_freeze {
            if let Some(j) = judgements_by_sub.get(&sub.id) {
                dispatcher.notify_judgement(&mut model, j.clone(), &mut ignored);
            }
        }

        let mut pending_by_team: HashMap<TeamId, BTreeMap<i32, Vec<Submission>>> = HashMap::new();
        for sub in post_freeze {
            let (Some(team), Some(problem)) =
                (model.team_id(&sub.team_id), model.problem_id(&sub.problem_id))
            else {
                continue;
            };
            if !model.row(team).problems[problem.0].solved {
                let ordinal = model.problem(problem).ordinal;
                pending_by_team
                    .entry(team)
                    .or_default()
                    .entry(ordinal)
                    .or_default()
                    .push(sub);
            }
        }

        let current_rank = model.rows.len().checked_sub(1);
        Self {
            model,
            dispatcher,
            judgements_by_sub,
            pending_by_team,
            current_rank,
            prev_team: None,
            state: StepState::Start,
            history: Vec::new(),
        }
    }

    pub fn model(&self) -> &ScoreboardModel {
        &self.model
    }

    pub fn is_finished(&self) -> bool {
        matches!(self.state, StepState::Done)
    }

    pub fn advance(&mut self) -> (Resolution, Vec<ResolverEvent>) {
        let mut events = Vec::new();
        let state = std::mem::replace(&mut self.state, StepState::Done);

        match state {
            StepState::Start => {
                self.state = if self.current_rank.is_some() {
                    StepState::SelectTeam
                } else {
                    StepState::Done
                };
                (Resolution::Started, events)
            }
            StepState::SelectTeam => {
                let Some(rank) = self.current_rank else {
                    self.history.push(UndoEntry::Finished {
                        prev_team: self.prev_team,
                    });
                    self.prev_team = None;
                    events.push(ResolverEvent::FocusChanged {
                        team: None,
                        problem: None,
                    });
                    self.state = StepState::Done;
                    return (Resolution::Finished, events);
                };

                let team = self.model.rows[rank].id;
                if self.prev_team != Some(team) {
                    self.history.push(UndoEntry::FocusedTeam {
                        prev_team: self.prev_team,
                    });
                    self.prev_team = Some(team);
                    events.push(ResolverEvent::FocusChanged {
                        team: Some(team),
                        problem: None,
                    });
                    self.state = StepState::SelectTeam;
                    return (Resolution::FocusedTeam, events);
                }

                let next_pending = self.pending_by_team.get_mut(&team).and_then(|map| {
                    let ordinal = *map.keys().next()?;
                    let subs = map.remove(&ordinal)?;
                    Some((ordinal, subs, map.is_empty()))
                });

                if let Some((ordinal, subs, now_empty)) = next_pending {
                    if now_empty {
                        self.pending_by_team.remove(&team);
                    }
                    let problem = self
                        .model
                        .problem_id(&subs[0].problem_id)
                        .expect("valid problem id");
                    self.history.push(UndoEntry::FocusedProblem {
                        team,
                        ordinal,
                        submissions: subs.clone(),
                    });
                    events.push(ResolverEvent::FocusChanged {
                        team: Some(team),
                        problem: Some(problem),
                    });
                    self.state = StepState::JudgeFocused {
                        team,
                        problem,
                        ordinal,
                        submissions: subs,
                    };
                    (Resolution::FocusedProblem, events)
                } else {
                    self.history.push(UndoEntry::FinalisedRank {
                        rank,
                        prev_team: self.prev_team,
                    });
                    self.current_rank = rank.checked_sub(1);
                    events.push(ResolverEvent::TeamRankFinalised { rank });
                    self.state = StepState::SelectTeam;
                    (Resolution::FinalisedRank, events)
                }
            }
            StepState::JudgeFocused {
                team,
                problem,
                ordinal,
                submissions,
            } => {
                let prev_verdicts = self.dispatcher.verdicts_snapshot(team, problem);
                let mut solved = false;
                let mut model_events = Vec::new();
                for sub in &submissions {
                    if let Some(j) = self.judgements_by_sub.get(&sub.id) {
                        if let Some(cell) = self.dispatcher.notify_judgement(
                            &mut self.model,
                            j.clone(),
                            &mut model_events,
                        ) {
                            if cell.solved {
                                solved = true;
                            }
                        }
                    }
                }
                self.history.push(UndoEntry::JudgedProblem {
                    team,
                    problem,
                    ordinal,
                    submissions,
                    prev_verdicts,
                });
                events.extend(model_events.into_iter().map(ResolverEvent::from));
                self.state = StepState::SelectTeam;
                (
                    if solved {
                        Resolution::SolvedProblem
                    } else {
                        Resolution::FailedProblem
                    },
                    events,
                )
            }
            StepState::Done => (Resolution::Finished, events),
        }
    }

    /// Rewinds a single `advance()` transition and returns the inverse UI events.
    pub fn step_back(&mut self) -> Option<(Resolution, Vec<ResolverEvent>)> {
        let entry = self.history.pop()?;
        let mut events = Vec::new();
        match entry {
            UndoEntry::FocusedTeam { prev_team } => {
                self.prev_team = prev_team;
                self.state = StepState::SelectTeam;
                events.push(ResolverEvent::FocusChanged {
                    team: prev_team,
                    problem: None,
                });
                Some((Resolution::FocusedTeam, events))
            }
            UndoEntry::FocusedProblem {
                team,
                ordinal,
                submissions,
            } => {
                self.pending_by_team
                    .entry(team)
                    .or_default()
                    .insert(ordinal, submissions);
                self.state = StepState::SelectTeam;
                events.push(ResolverEvent::FocusChanged {
                    team: Some(team),
                    problem: None,
                });
                Some((Resolution::FocusedProblem, events))
            }
            UndoEntry::JudgedProblem {
                team,
                problem,
                ordinal,
                submissions,
                prev_verdicts,
            } => {
                let mut model_events = Vec::new();
                self.dispatcher.restore_verdicts(
                    &mut self.model,
                    team,
                    problem,
                    prev_verdicts,
                    &mut model_events,
                );
                events.extend(model_events.into_iter().map(ResolverEvent::from));
                events.push(ResolverEvent::FocusChanged {
                    team: Some(team),
                    problem: Some(problem),
                });
                self.state = StepState::JudgeFocused {
                    team,
                    problem,
                    ordinal,
                    submissions,
                };
                Some((Resolution::SolvedProblem, events))
            }
            UndoEntry::FinalisedRank { rank, prev_team } => {
                self.current_rank = Some(rank);
                self.prev_team = prev_team;
                self.state = StepState::SelectTeam;
                events.push(ResolverEvent::TeamRankUnfinalised { rank });
                Some((Resolution::FinalisedRank, events))
            }
            UndoEntry::Finished { prev_team } => {
                self.prev_team = prev_team;
                self.state = StepState::SelectTeam;
                events.push(ResolverEvent::FocusChanged {
                    team: prev_team,
                    problem: None,
                });
                Some((Resolution::Finished, events))
            }
        }
    }
}

pub struct AutoController {
    next_deadline: Option<Instant>,
}

impl AutoController {
    pub fn new(resolver: &mut ResolverController) -> Self {
        let (res, _) = resolver.advance();
        assert_eq!(res, Resolution::Started);
        Self {
            next_deadline: None,
        }
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.next_deadline
    }

    pub fn trigger_advance(
        &mut self,
        resolver: &mut ResolverController,
        now: Instant,
    ) -> Vec<ResolverEvent> {
        self.next_deadline = None;
        self.step(resolver, now)
    }

    pub fn trigger_back(&mut self, resolver: &mut ResolverController) -> Vec<ResolverEvent> {
        self.next_deadline = None;
        let mut all_events = Vec::new();
        while let Some((res, events)) = resolver.step_back() {
            all_events.extend(events);
            if res != Resolution::FinalisedRank {
                break;
            }
        }
        all_events
    }

    pub fn tick(
        &mut self,
        resolver: &mut ResolverController,
        now: Instant,
    ) -> Vec<ResolverEvent> {
        if self.next_deadline.is_some_and(|at| now >= at) {
            self.next_deadline = None;
            return self.step(resolver, now);
        }
        Vec::new()
    }

    fn step(&mut self, resolver: &mut ResolverController, now: Instant) -> Vec<ResolverEvent> {
        let mut all_events = Vec::new();
        loop {
            let (res, events) = resolver.advance();
            all_events.extend(events);
            match res {
                Resolution::FinalisedRank => continue,
                Resolution::FailedProblem | Resolution::FocusedTeam => {
                    self.next_deadline = Some(now + Duration::from_millis(200));
                    break;
                }
                Resolution::SolvedProblem => {
                    self.next_deadline = Some(now + Duration::from_millis(1000));
                    break;
                }
                Resolution::FocusedProblem => {
                    self.next_deadline = Some(now + Duration::from_millis(1200));
                    break;
                }
                Resolution::Started | Resolution::Finished => break,
            }
        }
        all_events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{duration_minutes, filter_groups, team_included};
    use crate::proto::load_contest;
    use std::path::PathBuf;

    fn test_contest_path(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../javatests/resources/contests")
            .join(name)
    }

    fn assert_matches_archived_scoreboard(
        contest_file: &str,
        group: Option<&str>,
        ce_penalty: bool,
        expected_count: usize,
    ) {
        let mut contest = load_contest(&test_contest_path(contest_file)).unwrap();
        if ce_penalty {
            if let Some(ce) = contest.judgement_types.get_mut("CE") {
                ce.penalty = true;
            }
        }
        let allowed_groups = filter_groups(&contest, group);
        let expected_rows: Vec<_> = contest
            .scoreboard
            .clone()
            .unwrap()
            .rows
            .into_iter()
            .filter(|r| {
                contest
                    .teams
                    .get(&r.team_id)
                    .map(|t| team_included(t, &allowed_groups))
                    .unwrap_or(false)
            })
            .collect();

        let mut controller = ResolverController::new(contest, group, false);
        while !controller.is_finished() {
            controller.advance();
        }

        let model = controller.model();
        assert_eq!(model.rows.len(), expected_count);
        assert_eq!(model.rows.len(), expected_rows.len());
        for (i, (actual, expected)) in model.rows.iter().zip(expected_rows.iter()).enumerate() {
            assert_eq!(actual.raw_id, expected.team_id, "rank {} mismatch", i + 1);
            let exp_score = expected.score.as_ref().unwrap();
            assert_eq!(actual.num_solved, exp_score.num_solved, "team {}", actual.raw_id);
            assert_eq!(
                actual.total_time_mins,
                duration_minutes(exp_score.total_time.as_ref()),
                "team {}",
                actual.raw_id
            );
        }
    }

    #[test]
    fn resolves_nwerc_2007() {
        assert_matches_archived_scoreboard("nwerc2007.pb", Some("1"), true, 51);
    }

    #[test]
    fn resolves_nwerc_2017() {
        assert_matches_archived_scoreboard("nwerc2017.pb", Some("12890"), false, 120);
    }

    #[test]
    fn resolves_nwerc_2018() {
        assert_matches_archived_scoreboard("nwerc2018.pb", None, false, 122);
    }

    #[test]
    fn step_back_restores_frozen_scoreboard_and_replays_identically() {
        let contest = load_contest(&test_contest_path("nwerc2018.pb")).unwrap();
        let mut controller = ResolverController::new(contest, None, false);
        let frozen_ranks: Vec<(String, u32, i64)> = controller
            .model()
            .rows
            .iter()
            .map(|r| (r.raw_id.clone(), r.num_solved, r.total_time_mins))
            .collect();

        while !controller.is_finished() {
            controller.advance();
        }
        let final_ranks: Vec<(String, u32, i64)> = controller
            .model()
            .rows
            .iter()
            .map(|r| (r.raw_id.clone(), r.num_solved, r.total_time_mins))
            .collect();
        assert_ne!(frozen_ranks, final_ranks);

        while controller.step_back().is_some() {}
        let rewound_ranks: Vec<(String, u32, i64)> = controller
            .model()
            .rows
            .iter()
            .map(|r| (r.raw_id.clone(), r.num_solved, r.total_time_mins))
            .collect();
        assert_eq!(rewound_ranks, frozen_ranks);

        // Re-advancing must yield the exact same final scoreboard.
        while !controller.is_finished() {
            controller.advance();
        }
        let replayed_ranks: Vec<(String, u32, i64)> = controller
            .model()
            .rows
            .iter()
            .map(|r| (r.raw_id.clone(), r.num_solved, r.total_time_mins))
            .collect();
        assert_eq!(replayed_ranks, final_ranks);
    }
}
