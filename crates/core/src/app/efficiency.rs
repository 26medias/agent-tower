//! The check tasks of the Efficiency Officer (W spec C.5, plan W1.14, test E-1).
//!
//! The app gives the Efficiency Officer (slug `efficiency-officer`) a check task when:
//! - a task has had no event for `stuck_hours` hours of floor activity (cause `stuck`);
//! - a message waits more than `waiting_minutes` minutes while its target is idle or has no
//!   session (cause `waiting`);
//! - a task starts its `repair_rounds`th repair round: a send-back from `review` to `in_progress`
//!   (cause `repair`);
//! - a loop signal of W spec A.8 (cause `loop`, made in `bus.rs`).
//!
//! The numbers are the table `[efficiency]` of `floor.toml` (`store::Efficiency`). A value of 0
//! turns that trigger off.
//!
//! The rules against too many tasks:
//! - The table `efficiency_checks` keeps one row for each cause and key. The key names the
//!   stall: a task and its last event, a pair and its oldest waiting message, a task and its
//!   round, a pair and its hour. So a sweep never makes a second check task for the same stall,
//!   and a new stall of the same task makes a new one.
//! - At most `daily_limit` check tasks in 24 hours for each floor (one project before Part B).
//!
//! "Floor activity": the time of a stall counts only while the floor has a live session in this
//! run of the app. A night with the app closed is not a stall. The first sweep that sees a live
//! session starts the count (`FloorHandle::active_since`).
//!
//! The floor watcher calls the sweep at most every `TowerConfig::efficiency_sweep`. The tasks of
//! the Efficiency Officer itself and the messages to it start no check.

use super::bus::EFFICIENCY_OFFICER;
use super::live::locked;
use super::{FloorHandle, OPERATOR, TowerCore, now_ms};
use crate::model::Employee;
use crate::status::Status;
use crate::store::{Efficiency, TaskStatus};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// The window of `daily_limit`.
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// One check task to make.
struct Check {
    cause: &'static str,
    key: String,
    title: String,
    text: String,
}

/// The end of the text of each check task.
const CHECK_END: &str = "Read the task, its report, the session log and .swarm/state/floor.db (read-only). Say why it happens and what must change, in the report format of your role. Do not do the work and do not stop a session: report to the ceo.";

impl TowerCore {
    /// One sweep of each open floor (W spec C.5). The floor watcher calls it; a test calls it by
    /// hand.
    pub fn efficiency_sweep(&self) {
        let floors: Vec<Arc<FloorHandle>> = locked(&self.floors).values().cloned().collect();
        for floor in floors {
            if self.closed.load(Ordering::SeqCst) {
                return;
            }
            if floor.stale.load(Ordering::SeqCst) || floor.announced_gone.load(Ordering::SeqCst) {
                continue;
            }
            self.sweep_floor(&floor);
        }
    }

    /// The sweep of the floor watcher: at most one each `TowerConfig::efficiency_sweep`.
    pub(super) fn efficiency_sweep_due(&self) {
        {
            let mut last = locked(&self.last_sweep);
            if last.is_some_and(|at| at.elapsed() < self.efficiency_every) {
                return;
            }
            *last = Some(std::time::Instant::now());
        }
        self.efficiency_sweep();
    }

    fn sweep_floor(&self, floor: &Arc<FloorHandle>) {
        let now = now_ms();
        let live_any = locked(&self.registry)
            .live
            .values()
            .any(|live| live.path == floor.path && !live.exited());
        let active_since = {
            let mut since = locked(&floor.active_since);
            if live_any {
                Some(*since.get_or_insert(now))
            } else {
                *since = None;
                None
            }
        };
        let (settings, team) = {
            let store = locked(&floor.store);
            let team = store
                .read_employees()
                .map(|loaded| loaded.employees)
                .unwrap_or_default();
            (store.efficiency(), team)
        };
        if settings.daily_limit == 0 || !team.iter().any(|e| e.slug == EFFICIENCY_OFFICER) {
            return;
        }
        let checks = match self.find_checks(floor, &team, &settings, active_since, now) {
            Ok(checks) => checks,
            Err(error) => {
                super::live::warn(&format!("efficiency sweep: {error}"));
                return;
            }
        };
        for check in checks {
            self.efficiency_check(
                floor,
                &team,
                check.cause,
                &check.key,
                &check.title,
                &check.text,
            );
        }
    }

    /// The stalls of the floor now, as checks. The store decides later which are new.
    fn find_checks(
        &self,
        floor: &Arc<FloorHandle>,
        team: &[Employee],
        settings: &Efficiency,
        active_since: Option<i64>,
        now: i64,
    ) -> Result<Vec<Check>, crate::store::StoreError> {
        let name = |slug: &str| {
            team.iter()
                .find(|e| e.slug == slug)
                .map_or_else(|| slug.to_owned(), |e| e.name.clone())
        };
        let mut checks = Vec::new();
        let (tasks, events, waiting) = {
            let store = locked(&floor.store);
            let db = store.db();
            let tasks: Vec<_> = db
                .list_tasks(None, None)?
                .into_iter()
                .filter(|task| task.status != TaskStatus::Done)
                .filter(|task| {
                    task.assignee
                        .as_deref()
                        .is_some_and(|a| a != EFFICIENCY_OFFICER && a != OPERATOR)
                })
                .collect();
            let mut events = BTreeMap::new();
            for task in &tasks {
                events.insert(task.id, db.task_events(task.id)?);
            }
            let waiting = if settings.waiting_minutes > 0.0 {
                let limit = (settings.waiting_minutes * 60_000.0) as i64;
                db.waiting_messages_before(now - limit)?
            } else {
                Vec::new()
            };
            (tasks, events, waiting)
        };

        // A task with no event for `stuck_hours` hours of floor activity.
        if settings.stuck_hours > 0.0
            && let Some(since) = active_since
        {
            let limit = (settings.stuck_hours * 3_600_000.0) as i64;
            for task in &tasks {
                let (last_at, last_id) = events[&task.id]
                    .last()
                    .map_or((task.updated_at, 0), |event| (event.at, event.id));
                if now - last_at.max(since) < limit {
                    continue;
                }
                let assignee = name(task.assignee.as_deref().unwrap_or_default());
                checks.push(Check {
                    cause: "stuck",
                    key: format!("T-{}#{last_id}", task.id),
                    title: format!("Check a stuck task: T-{} {}", task.id, task.title),
                    text: format!(
                        "T-{} (\"{}\", status {}, assignee {assignee}) has had no event for more than {} hours of floor activity. {CHECK_END}",
                        task.id,
                        task.title,
                        task.status.as_str(),
                        settings.stuck_hours
                    ),
                });
            }
        }

        // A task that starts its `repair_rounds`th repair round.
        if settings.repair_rounds > 0 {
            for task in &tasks {
                let mut rounds = 0u32;
                let mut previous = "todo";
                for event in events[&task.id].iter().filter(|e| e.kind == "status") {
                    let value = event.value.as_deref().unwrap_or_default();
                    if previous == "review" && value == "in_progress" {
                        rounds += 1;
                    }
                    previous = value;
                }
                if rounds < settings.repair_rounds {
                    continue;
                }
                checks.push(Check {
                    cause: "repair",
                    key: format!("T-{}#{}", task.id, settings.repair_rounds),
                    title: format!("Check the repair rounds of T-{} {}", task.id, task.title),
                    text: format!(
                        "T-{} (\"{}\", assignee {}) went back from review to in_progress {rounds} times. It starts repair round {rounds}. {CHECK_END}",
                        task.id,
                        task.title,
                        name(task.assignee.as_deref().unwrap_or_default())
                    ),
                });
            }
        }

        // A message that waits while its target is idle or has no session. One check for each
        // pair, with the oldest waiting message as the key.
        let mut pairs: BTreeMap<(String, String), (i64, usize)> = BTreeMap::new();
        for message in &waiting {
            if message.to_slug == EFFICIENCY_OFFICER || message.to_slug == OPERATOR {
                continue;
            }
            let entry = pairs
                .entry((message.from_slug.clone(), message.to_slug.clone()))
                .or_insert((message.id, 0));
            entry.1 += 1;
        }
        for ((from, to), (oldest, count)) in pairs {
            let state = match self.live_of(&floor.path, &to) {
                None => "has no session",
                Some(live) if live.view().status == Status::Idle => "is idle",
                Some(_) => continue,
            };
            checks.push(Check {
                cause: "waiting",
                key: format!("{from}>{to}#{oldest}"),
                title: format!(
                    "Check a waiting message: {} to {}",
                    name(&from),
                    name(&to)
                ),
                text: format!(
                    "{count} message(s) from {} to {} wait for more than {} minutes, and {} {state}. The oldest is message {oldest} in floor.db. {CHECK_END}",
                    name(&from),
                    name(&to),
                    settings.waiting_minutes,
                    name(&to)
                ),
            });
        }
        Ok(checks)
    }

    /// Make one check task if the store takes the check: it is new for its cause and key, and the
    /// floor made fewer than `daily_limit` checks in 24 hours. The task goes to the Efficiency
    /// Officer when the team has one. Returns the task ID.
    pub(super) fn efficiency_check(
        &self,
        floor: &Arc<FloorHandle>,
        team: &[Employee],
        cause: &str,
        key: &str,
        title: &str,
        text: &str,
    ) -> Option<i64> {
        let now = now_ms();
        let taken = {
            let store = locked(&floor.store);
            let limit = i64::from(store.efficiency().daily_limit);
            store
                .db()
                .take_efficiency_check(cause, key, now - DAY_MS, limit, now)
        };
        match taken {
            Ok(true) => {}
            Ok(false) => return None,
            Err(error) => {
                super::live::warn(&format!(
                    "cannot store a check of the {cause} cause: {error}"
                ));
                return None;
            }
        }
        let assign = team.iter().any(|e| e.slug == EFFICIENCY_OFFICER);
        let id = self.create_check_task(floor, team, title, text, assign)?;
        if let Err(error) = locked(&floor.store)
            .db()
            .set_efficiency_check_task(cause, key, id)
        {
            super::live::warn(&format!("cannot store the check task T-{id}: {error}"));
        }
        Some(id)
    }
}
