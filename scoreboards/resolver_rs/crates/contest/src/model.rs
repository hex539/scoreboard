use crate::proto::v2026::{
    ClicsContest, Judgement, JudgementType, Problem, Submission, Team,
};
use prost_types::Duration;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TeamId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProblemId(pub usize);

pub fn duration_nanos(d: Option<&Duration>) -> i128 {
    match d {
        Some(d) => (d.seconds as i128) * 1_000_000_000 + (d.nanos as i128),
        None => 0,
    }
}

pub fn duration_minutes(d: Option<&Duration>) -> i64 {
    d.map(|d| d.seconds / 60).unwrap_or(0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProblemCell {
    pub num_judged: u32,
    pub num_pending: u32,
    pub solved: bool,
    pub solve_time_mins: i64,
}

#[derive(Clone, Debug)]
pub struct TeamRow {
    pub id: TeamId,
    pub raw_id: String,
    pub team_name: String,
    pub team_name_upper: String,
    pub org_name: String,
    pub visible: bool,
    /// 0-based rank in the sorted scoreboard (`0` is 1st place).
    pub rank: usize,
    pub num_solved: u32,
    pub total_time_mins: i64,
    pub problems: Vec<ProblemCell>,
    /// Cached sorted solve times (ascending) for allocation-free ICPC tie-breaking.
    solved_times: Vec<i64>,
}

impl TeamRow {
    fn new(
        id: TeamId,
        raw_id: String,
        team_name: String,
        org_name: String,
        visible: bool,
        num_problems: usize,
    ) -> Self {
        Self {
            id,
            raw_id,
            team_name_upper: team_name.to_uppercase(),
            team_name,
            org_name,
            visible,
            rank: 0,
            num_solved: 0,
            total_time_mins: 0,
            problems: vec![ProblemCell::default(); num_problems],
            solved_times: Vec::new(),
        }
    }

    pub fn recompute_score(&mut self, penalty_mins: i64) {
        self.num_solved = 0;
        self.total_time_mins = 0;
        self.solved_times.clear();
        for cell in &self.problems {
            if cell.solved {
                self.num_solved += 1;
                let wrong = cell.num_judged.saturating_sub(1) as i64;
                self.total_time_mins += cell.solve_time_mins + wrong * penalty_mins;
                self.solved_times.push(cell.solve_time_mins);
            }
        }
        self.solved_times.sort_unstable();
    }

    /// Official ICPC rank ordering (mirrors `Comparators.RowComparator`).
    pub fn cmp_rank(&self, other: &Self) -> Ordering {
        if self.id == other.id {
            return Ordering::Equal;
        }
        self.visible
            .cmp(&other.visible)
            .then_with(|| other.num_solved.cmp(&self.num_solved))
            .then_with(|| self.total_time_mins.cmp(&other.total_time_mins))
            .then_with(|| {
                for (a, b) in self.solved_times.iter().rev().zip(other.solved_times.iter().rev()) {
                    let ord = a.cmp(b);
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
                Ordering::Equal
            })
            .then_with(|| self.team_name_upper.cmp(&other.team_name_upper))
            .then_with(|| self.team_name.cmp(&other.team_name))
    }
}

pub struct ScoreboardModel {
    pub title: String,
    pub problems: Vec<Problem>,
    pub rows: Vec<TeamRow>,
    pub judgement_types: HashMap<String, JudgementType>,
    pub penalty_mins: i64,
    problem_by_str: HashMap<String, ProblemId>,
    team_by_str: HashMap<String, TeamId>,
    /// Maps `TeamId(i)` -> current 0-based index in `rows`.
    team_pos: Vec<usize>,
}

impl ScoreboardModel {
    pub fn from_contest(contest: &ClicsContest, groups_spec: Option<&str>) -> Self {
        let allowed_groups = filter_groups(contest, groups_spec);
        let mut problems: Vec<Problem> = contest.problems.values().cloned().collect();
        problems.sort_by_key(|p| p.ordinal);

        let problem_by_str: HashMap<String, ProblemId> = problems
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.clone(), ProblemId(i)))
            .collect();

        let mut rows: Vec<TeamRow> = contest
            .teams
            .values()
            .filter(|t| team_included(t, &allowed_groups))
            .enumerate()
            .map(|(i, t)| {
                let org_name = contest
                    .organizations
                    .get(&t.organization_id)
                    .map(|o| o.name.clone())
                    .unwrap_or_default();
                let visible = is_visible_team(t, contest, &allowed_groups);
                TeamRow::new(
                    TeamId(i),
                    t.id.clone(),
                    t.name.clone(),
                    org_name,
                    visible,
                    problems.len(),
                )
            })
            .collect();

        rows.sort_by(TeamRow::cmp_rank);

        let mut team_by_str = HashMap::with_capacity(rows.len());
        let mut team_pos = vec![0; rows.len()];
        for (rank, row) in rows.iter_mut().enumerate() {
            row.rank = rank;
            team_by_str.insert(row.raw_id.clone(), row.id);
            team_pos[row.id.0] = rank;
        }

        let title = contest
            .contest
            .as_ref()
            .map(|c| {
                if !c.name.is_empty() {
                    c.name.clone()
                } else {
                    c.formal_name.clone()
                }
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Resolver".to_string());

        let penalty_mins = contest
            .contest
            .as_ref()
            .map(|c| duration_minutes(c.penalty_time.as_ref()))
            .unwrap_or(0);

        Self {
            title,
            problems,
            rows,
            judgement_types: contest.judgement_types.clone(),
            penalty_mins,
            problem_by_str,
            team_by_str,
            team_pos,
        }
    }

    pub fn team_id(&self, raw_id: &str) -> Option<TeamId> {
        self.team_by_str.get(raw_id).copied()
    }

    pub fn problem_id(&self, raw_id: &str) -> Option<ProblemId> {
        self.problem_by_str.get(raw_id).copied()
    }

    pub fn row(&self, team: TeamId) -> &TeamRow {
        &self.rows[self.team_pos[team.0]]
    }

    pub fn problem(&self, problem: ProblemId) -> &Problem {
        &self.problems[problem.0]
    }

    /// Updates a single team's cell and repositions it in the sorted ranklist in O(N)
    /// without re-sorting the whole table.
    /// Returns `(cell_changed, Some((old_rank, new_rank)))` using 0-based ranks.
    pub fn update_cell(
        &mut self,
        team: TeamId,
        problem: ProblemId,
        new_cell: ProblemCell,
    ) -> (bool, Option<(usize, usize)>) {
        let cur_rank = self.team_pos[team.0];
        if self.rows[cur_rank].problems[problem.0] == new_cell {
            return (false, None);
        }

        let old_solved = self.rows[cur_rank].num_solved;
        let old_time = self.rows[cur_rank].total_time_mins;
        let old_cell_solved = self.rows[cur_rank].problems[problem.0].solved;

        self.rows[cur_rank].problems[problem.0] = new_cell;
        self.rows[cur_rank].recompute_score(self.penalty_mins);

        let needs_resort = self.rows[cur_rank].num_solved != old_solved
            || self.rows[cur_rank].total_time_mins != old_time
            || self.rows[cur_rank].problems[problem.0].solved != old_cell_solved;

        if !needs_resort {
            return (true, None);
        }

        let row = self.rows.remove(cur_rank);
        let new_rank = self
            .rows
            .binary_search_by(|other| other.cmp_rank(&row))
            .unwrap_or_else(|i| i);
        self.rows.insert(new_rank, row);

        let lo = cur_rank.min(new_rank);
        let hi = cur_rank.max(new_rank);
        for rank in lo..=hi {
            self.rows[rank].rank = rank;
            self.team_pos[self.rows[rank].id.0] = rank;
        }

        (true, (new_rank != cur_rank).then_some((cur_rank, new_rank)))
    }
}

pub fn filter_groups(contest: &ClicsContest, groups_spec: Option<&str>) -> HashSet<String> {
    match groups_spec {
        Some(spec) => {
            let wanted: HashSet<&str> = spec
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            contest
                .groups
                .values()
                .filter(|g| wanted.contains(g.id.as_str()) || wanted.contains(g.name.as_str()))
                .map(|g| g.id.clone())
                .collect()
        }
        None => contest
            .groups
            .values()
            .filter(|g| !g.hidden)
            .map(|g| g.id.clone())
            .collect(),
    }
}

pub fn team_included(team: &Team, allowed_groups: &HashSet<String>) -> bool {
    !team.hidden
        && team.enabled != Some(false)
        && team.group_ids.iter().any(|g| allowed_groups.contains(g))
}

fn is_visible_team(team: &Team, contest: &ClicsContest, allowed_groups: &HashSet<String>) -> bool {
    team.group_ids
        .iter()
        .filter(|gid| allowed_groups.contains(*gid))
        .filter_map(|gid| contest.groups.get(gid))
        .all(|g| !g.hidden)
}

/// Mirrors `MissingJudgements.ensureJudgements` for public snapshots without judgements.
pub fn ensure_judgements(mut contest: ClicsContest) -> ClicsContest {
    if !contest.judgements.is_empty() || contest.submissions.is_empty() {
        return contest;
    }

    let mut all_subs: Vec<&Submission> = contest.submissions.values().collect();
    all_subs.sort_by_key(|s| duration_nanos(s.contest_time.as_ref()));

    let mut subs_by_team_prob: HashMap<&str, HashMap<&str, Vec<&Submission>>> = HashMap::new();
    for sub in all_subs {
        subs_by_team_prob
            .entry(sub.team_id.as_str())
            .or_default()
            .entry(sub.problem_id.as_str())
            .or_default()
            .push(sub);
    }

    let lookup_jt = |key: &str| {
        contest
            .judgement_types
            .get(key)
            .map(|j| j.id.clone())
            .unwrap_or_else(|| key.to_string())
    };
    let (wa_id, ac_id, ce_id) = (lookup_jt("WA"), lookup_jt("AC"), lookup_jt("CE"));

    let mut invented = HashMap::new();
    if let Some(sb) = &contest.scoreboard {
        for row in &sb.rows {
            for prob in &row.problems {
                let mut failed = prob.num_judged.saturating_sub(u32::from(prob.solved));
                let Some(subs) = subs_by_team_prob
                    .get(row.team_id.as_str())
                    .and_then(|m| m.get(prob.problem_id.as_str()))
                else {
                    continue;
                };
                for sub in subs {
                    let jt_id = if failed > 0 {
                        failed -= 1;
                        wa_id.clone()
                    } else if prob.solved
                        && duration_minutes(prob.time.as_ref())
                            == duration_minutes(sub.contest_time.as_ref())
                    {
                        ac_id.clone()
                    } else {
                        ce_id.clone()
                    };
                    let id = format!("j{:x}", invented.len() + 1);
                    invented.insert(
                        id.clone(),
                        Judgement {
                            id,
                            submission_id: sub.id.clone(),
                            judgement_type_id: jt_id,
                            start_time: sub.time,
                            start_contest_time: sub.contest_time,
                            end_time: sub.time,
                            end_contest_time: sub.contest_time,
                            max_run_time: 0.0,
                        },
                    );
                }
            }
        }
    }
    contest.judgements = invented;
    contest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::v2026::{Group, Scoreboard, ScoreboardProblem, ScoreboardRow};

    #[test]
    fn filters_groups_by_id_and_name_and_excludes_disabled_hidden_teams() {
        let mut contest = ClicsContest::default();
        contest.groups.insert(
            "g1".into(),
            Group {
                id: "g1".into(),
                name: "ICPC".into(),
                ..Default::default()
            },
        );
        contest.groups.insert(
            "g2".into(),
            Group {
                id: "g2".into(),
                name: "Hidden".into(),
                hidden: true,
                ..Default::default()
            },
        );
        for (id, name, groups, hidden, enabled) in [
            ("t1", "Normal", vec!["g1"], false, None),
            ("t2", "Enabled", vec!["g1"], false, Some(true)),
            ("t3", "Disabled", vec!["g1"], false, Some(false)),
            ("t4", "HiddenTeam", vec!["g1"], true, None),
            ("t5", "HiddenGroup", vec!["g2"], false, None),
        ] {
            contest.teams.insert(
                id.into(),
                Team {
                    id: id.into(),
                    name: name.into(),
                    group_ids: groups.into_iter().map(String::from).collect(),
                    hidden,
                    enabled,
                    ..Default::default()
                },
            );
        }

        let default_model = ScoreboardModel::from_contest(&contest, None);
        let names: Vec<&str> = default_model.rows.iter().map(|r| r.team_name.as_str()).collect();
        assert_eq!(names, vec!["Enabled", "Normal"]);

        let by_name = ScoreboardModel::from_contest(&contest, Some("Hidden"));
        let hidden_names: Vec<&str> = by_name.rows.iter().map(|r| r.team_name.as_str()).collect();
        assert_eq!(hidden_names, vec!["HiddenGroup"]);
    }

    #[test]
    fn synthesizes_missing_judgements_from_scoreboard() {
        let mut contest = ClicsContest::default();
        for (id, secs) in [("s1", 600), ("s2", 1200), ("s3", 1800)] {
            contest.submissions.insert(
                id.into(),
                Submission {
                    id: id.into(),
                    team_id: "t1".into(),
                    problem_id: "p1".into(),
                    contest_time: Some(Duration {
                        seconds: secs,
                        nanos: 0,
                    }),
                    ..Default::default()
                },
            );
        }
        contest.scoreboard = Some(Scoreboard {
            rows: vec![ScoreboardRow {
                team_id: "t1".into(),
                problems: vec![ScoreboardProblem {
                    problem_id: "p1".into(),
                    num_judged: 2,
                    solved: true,
                    time: Some(Duration {
                        seconds: 1200,
                        nanos: 0,
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        });

        let enriched = ensure_judgements(contest);
        assert_eq!(enriched.judgements.len(), 3);
        let by_sub: HashMap<&str, &str> = enriched
            .judgements
            .values()
            .map(|j| (j.submission_id.as_str(), j.judgement_type_id.as_str()))
            .collect();
        assert_eq!(by_sub["s1"], "WA");
        assert_eq!(by_sub["s2"], "AC");
        assert_eq!(by_sub["s3"], "CE");
    }
}
