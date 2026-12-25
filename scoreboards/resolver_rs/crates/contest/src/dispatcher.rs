use crate::model::{duration_minutes, ProblemCell, ProblemId, ScoreboardModel, TeamId};
use crate::proto::v2026::{Judgement, Submission};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelEvent {
    /// Emitted before `ProblemScoreChanged` so UI animations register the rank move first.
    TeamRankChanged {
        rank_from: usize,
        rank_to: usize,
    },
    ProblemScoreChanged {
        team: TeamId,
        problem: ProblemId,
        cell: ProblemCell,
    },
}

pub struct JudgementDispatcher {
    show_compile_errors: bool,
    submission_order: HashMap<String, usize>,
    submissions_by_id: HashMap<String, Submission>,
    judgements_by_sub: HashMap<String, Judgement>,
    team_submissions: HashMap<(TeamId, ProblemId), Vec<String>>,
    team_verdicts: HashMap<(TeamId, ProblemId), Vec<String>>,
}

impl JudgementDispatcher {
    pub fn new(show_compile_errors: bool) -> Self {
        Self {
            show_compile_errors,
            submission_order: HashMap::new(),
            submissions_by_id: HashMap::new(),
            judgements_by_sub: HashMap::new(),
            team_submissions: HashMap::new(),
            team_verdicts: HashMap::new(),
        }
    }

    pub fn notify_submission(
        &mut self,
        model: &mut ScoreboardModel,
        submission: Submission,
        events: &mut Vec<ModelEvent>,
    ) -> bool {
        if self.submission_order.contains_key(&submission.id) {
            return false;
        }
        let Some(team) = model.team_id(&submission.team_id) else {
            return false;
        };
        let Some(problem) = model.problem_id(&submission.problem_id) else {
            return false;
        };

        let order = self.submission_order.len();
        self.submission_order.insert(submission.id.clone(), order);

        let sub_id = submission.id.clone();
        self.submissions_by_id.insert(sub_id.clone(), submission);
        self.team_submissions
            .entry((team, problem))
            .or_default()
            .push(sub_id);

        self.recompute(model, team, problem, events);
        true
    }

    pub fn notify_judgement(
        &mut self,
        model: &mut ScoreboardModel,
        judgement: Judgement,
        events: &mut Vec<ModelEvent>,
    ) -> Option<ProblemCell> {
        if judgement.judgement_type_id.is_empty()
            || !model.judgement_types.contains_key(&judgement.judgement_type_id)
        {
            return None;
        }
        let sub = self.submissions_by_id.get(&judgement.submission_id)?;
        let team = model.team_id(&sub.team_id)?;
        let problem = model.problem_id(&sub.problem_id)?;
        let sub_id = judgement.submission_id.clone();

        self.judgements_by_sub.insert(sub_id.clone(), judgement);
        let verdicts = self.team_verdicts.entry((team, problem)).or_default();
        if !verdicts.iter().any(|id| id == &sub_id) {
            verdicts.push(sub_id);
        }
        verdicts.sort_by_key(|id| self.submission_order.get(id).copied().unwrap_or(usize::MAX));

        Some(self.recompute(model, team, problem, events))
    }

    pub fn verdicts_snapshot(&self, team: TeamId, problem: ProblemId) -> Vec<(String, Judgement)> {
        self.team_verdicts
            .get(&(team, problem))
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| {
                        self.judgements_by_sub
                            .get(id)
                            .map(|j| (id.clone(), j.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn restore_verdicts(
        &mut self,
        model: &mut ScoreboardModel,
        team: TeamId,
        problem: ProblemId,
        snapshot: Vec<(String, Judgement)>,
        events: &mut Vec<ModelEvent>,
    ) {
        if let Some(prev_ids) = self.team_verdicts.remove(&(team, problem)) {
            for id in prev_ids {
                self.judgements_by_sub.remove(&id);
            }
        }
        if !snapshot.is_empty() {
            let mut ids = Vec::with_capacity(snapshot.len());
            for (id, j) in snapshot {
                self.judgements_by_sub.insert(id.clone(), j);
                ids.push(id);
            }
            self.team_verdicts.insert((team, problem), ids);
        }
        self.recompute(model, team, problem, events);
    }

    fn recompute(
        &self,
        model: &mut ScoreboardModel,
        team: TeamId,
        problem: ProblemId,
        events: &mut Vec<ModelEvent>,
    ) -> ProblemCell {
        let key = (team, problem);
        let total_subs = self.team_submissions.get(&key).map(Vec::len).unwrap_or(0);
        let verdict_ids = self.team_verdicts.get(&key).map(Vec::as_slice).unwrap_or(&[]);

        let cell = self.score_cell(model, verdict_ids, total_subs);
        let (changed, rank_move) = model.update_cell(team, problem, cell);
        if let Some((rank_from, rank_to)) = rank_move {
            events.push(ModelEvent::TeamRankChanged { rank_from, rank_to });
        }
        if changed {
            events.push(ModelEvent::ProblemScoreChanged {
                team,
                problem,
                cell,
            });
        }
        cell
    }

    fn score_cell(
        &self,
        model: &ScoreboardModel,
        verdict_sub_ids: &[String],
        total_submissions: usize,
    ) -> ProblemCell {
        let mut penalty_count: u32 = 0;
        let mut attempts_to_solve: u32 = 0;
        let mut solved_sub_id: Option<&str> = None;

        for sub_id in verdict_sub_ids {
            let Some(j) = self.judgements_by_sub.get(sub_id) else {
                continue;
            };
            let Some(jt) = model.judgement_types.get(&j.judgement_type_id) else {
                continue;
            };
            attempts_to_solve += 1;
            if jt.penalty {
                penalty_count += 1;
            }
            if jt.solved {
                solved_sub_id = Some(sub_id.as_str());
                break;
            }
        }

        if let Some(sub_id) = solved_sub_id {
            let solve_time_mins = self
                .submissions_by_id
                .get(sub_id)
                .map(|s| duration_minutes(s.contest_time.as_ref()))
                .unwrap_or(0);
            ProblemCell {
                num_judged: penalty_count + 1,
                num_pending: 0,
                solved: true,
                solve_time_mins,
            }
        } else {
            let num_judged = if attempts_to_solve == 0 {
                0
            } else {
                penalty_count.max(u32::from(self.show_compile_errors))
            };
            ProblemCell {
                num_judged,
                num_pending: total_submissions.saturating_sub(verdict_sub_ids.len()) as u32,
                solved: false,
                solve_time_mins: 0,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::v2026::{ClicsContest, Contest, Group, JudgementType, Problem, Team};
    use prost_types::Duration;

    fn sample_contest() -> ClicsContest {
        let mut c = ClicsContest {
            contest: Some(Contest {
                penalty_time: Some(Duration {
                    seconds: 20 * 60,
                    nanos: 0,
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        c.groups.insert("g1".into(), Group { id: "g1".into(), name: "ICPC".into(), ..Default::default() });
        c.problems.insert("p1".into(), Problem { id: "p1".into(), label: "A".into(), ordinal: 1, ..Default::default() });
        c.teams.insert("t1".into(), Team { id: "t1".into(), name: "Alpha".into(), group_ids: vec!["g1".into()], ..Default::default() });
        c.teams.insert("t2".into(), Team { id: "t2".into(), name: "Beta".into(), group_ids: vec!["g1".into()], ..Default::default() });
        c.judgement_types.insert("AC".into(), JudgementType { id: "AC".into(), solved: true, penalty: false, ..Default::default() });
        c.judgement_types.insert("WA".into(), JudgementType { id: "WA".into(), solved: false, penalty: true, ..Default::default() });
        c.judgement_types.insert("CE".into(), JudgementType { id: "CE".into(), solved: false, penalty: false, ..Default::default() });
        c
    }

    fn sub(id: &str, team: &str, mins: i64) -> Submission {
        Submission {
            id: id.into(),
            team_id: team.into(),
            problem_id: "p1".into(),
            contest_time: Some(Duration {
                seconds: mins * 60,
                nanos: 0,
            }),
            ..Default::default()
        }
    }

    fn judge(sub_id: &str, jt: &str) -> Judgement {
        Judgement {
            id: format!("j_{sub_id}_{jt}"),
            submission_id: sub_id.into(),
            judgement_type_id: jt.into(),
            ..Default::default()
        }
    }

    #[test]
    fn emits_rank_change_before_problem_score_change_and_ignores_post_ac() {
        let mut model = ScoreboardModel::from_contest(&sample_contest(), None);
        let mut disp = JudgementDispatcher::new(true);
        let mut events = Vec::new();

        disp.notify_submission(&mut model, sub("s1", "t2", 10), &mut events);
        disp.notify_submission(&mut model, sub("s2", "t2", 15), &mut events);
        disp.notify_submission(&mut model, sub("s3", "t2", 25), &mut events);
        events.clear();

        disp.notify_judgement(&mut model, judge("s1", "WA"), &mut events);
        events.clear();

        // Solving moves Beta from rank 1 -> rank 0; TeamRankChanged must precede ProblemScoreChanged.
        disp.notify_judgement(&mut model, judge("s2", "AC"), &mut events);
        assert!(matches!(events[0], ModelEvent::TeamRankChanged { rank_from: 1, rank_to: 0 }));
        assert!(matches!(events[1], ModelEvent::ProblemScoreChanged { .. }));

        // Post-AC judgement does not add penalty or change solve time.
        let t2 = model.team_id("t2").unwrap();
        disp.notify_judgement(&mut model, judge("s3", "WA"), &mut events);
        assert_eq!(model.row(t2).num_solved, 1);
        assert_eq!(model.row(t2).total_time_mins, 15 + 20);
    }

    #[test]
    fn rejudge_overwrites_previous_verdict_and_respects_show_compile_errors() {
        let contest = sample_contest();

        let mut model_hide = ScoreboardModel::from_contest(&contest, None);
        let mut disp_hide = JudgementDispatcher::new(false);
        let mut events = Vec::new();
        disp_hide.notify_submission(&mut model_hide, sub("s1", "t1", 5), &mut events);
        let cell = disp_hide.notify_judgement(&mut model_hide, judge("s1", "CE"), &mut events).unwrap();
        assert_eq!(cell.num_judged, 0);

        let mut model_show = ScoreboardModel::from_contest(&contest, None);
        let mut disp_show = JudgementDispatcher::new(true);
        disp_show.notify_submission(&mut model_show, sub("s1", "t1", 5), &mut events);
        let cell = disp_show.notify_judgement(&mut model_show, judge("s1", "CE"), &mut events).unwrap();
        assert_eq!(cell.num_judged, 1);
        assert!(!cell.solved);

        // Rejudge s1 from CE to AC.
        let cell = disp_show.notify_judgement(&mut model_show, judge("s1", "AC"), &mut events).unwrap();
        assert!(cell.solved);
        assert_eq!(cell.num_judged, 1);
        assert_eq!(cell.solve_time_mins, 5);
    }
}
