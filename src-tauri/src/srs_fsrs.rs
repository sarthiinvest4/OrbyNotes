use chrono::{DateTime, Duration, FixedOffset, NaiveDateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

/// Pure-Rust deterministic FSRS-4.5 Spaced Repetition Scheduler.
/// Default 17 parameters for 90% target retention.
const W: [f64; 17] = [
    0.4, 0.6, 2.4, 5.8, 4.93, 0.94, 0.86, 0.01, 1.49, 0.14, 0.94, 2.18, 0.05, 0.34, 1.26, 0.29,
    2.61,
];

const REQUEST_RETENTION: f64 = 0.90;
const DECAY: f64 = -0.5;
const FACTOR: f64 = 19.0 / 81.0; // Guarantees R(S, S) = 0.90 exactly.
const MAX_INTERVAL_DAYS: i64 = 36500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FsrsRating {
    Again,
    Hard,
    Good,
    Easy,
}

impl FsrsRating {
    pub fn from_str(raw: &str) -> Result<Self, String> {
        match raw.trim().to_lowercase().as_str() {
            "again" => Ok(Self::Again),
            "hard" => Ok(Self::Hard),
            "good" => Ok(Self::Good),
            "easy" => Ok(Self::Easy),
            other => Err(format!(
                "Invalid review rating '{other}'. Expected again, hard, good, or easy."
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Again => "again",
            Self::Hard => "hard",
            Self::Good => "good",
            Self::Easy => "easy",
        }
    }

    fn grade(self) -> f64 {
        match self {
            Self::Again => 1.0,
            Self::Hard => 2.0,
            Self::Good => 3.0,
            Self::Easy => 4.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsrsCardSnapshot {
    pub state: String, // "new" | "learning" | "review" | "suspended"
    pub reps: i64,
    pub lapses: i64,
    pub difficulty: f64,
    pub stability: f64,
    pub interval_days: f64,
    pub last_reviewed_at: Option<String>,
    pub due_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsrsScheduleResult {
    pub prev_state: String,
    pub next_state: String,
    pub reps: i64,
    pub lapses: i64,
    pub prev_difficulty: f64,
    pub next_difficulty: f64,
    pub prev_stability: f64,
    pub next_stability: f64,
    pub elapsed_days: f64,
    pub scheduled_days: f64,
    pub next_due_at: String,
    pub reviewed_at: String,
}

pub fn compute_retrievability(elapsed_days: f64, stability: f64) -> f64 {
    if stability <= 0.0 || !stability.is_finite() {
        return 0.0;
    }
    let t = elapsed_days.max(0.0);
    (1.0 + FACTOR * t / stability).powf(DECAY).clamp(0.0, 1.0)
}

fn init_difficulty(grade: f64) -> f64 {
    (W[4] - (grade - 3.0) * W[5]).clamp(1.0, 10.0)
}

fn init_stability(rating: FsrsRating) -> f64 {
    let idx = match rating {
        FsrsRating::Again => 0,
        FsrsRating::Hard => 1,
        FsrsRating::Good => 2,
        FsrsRating::Easy => 3,
    };
    W[idx].max(0.1)
}

fn interval_from_stability(stability: f64) -> i64 {
    let raw = (stability / FACTOR) * (REQUEST_RETENTION.powf(1.0 / DECAY) - 1.0);
    (raw.round() as i64).clamp(1, MAX_INTERVAL_DAYS)
}

/// Deterministic FSRS-4.5 review scheduler.
/// Handles new cards, learning re-steps, missed reviews (`elapsed_days > scheduled_days`),
/// and rejects suspended cards without altering their state.
pub fn schedule_review_at(
    card: &FsrsCardSnapshot,
    rating: FsrsRating,
    now_utc: DateTime<Utc>,
) -> Result<FsrsScheduleResult, String> {
    if card.state == "suspended" {
        return Err("Suspended cards cannot be reviewed until unsuspended.".to_string());
    }

    let grade = rating.grade();
    let prev_state = card.state.clone();
    let prev_difficulty = if card.difficulty > 0.0 && card.difficulty.is_finite() {
        card.difficulty.clamp(1.0, 10.0)
    } else {
        5.0
    };
    let prev_stability = if card.stability > 0.0 && card.stability.is_finite() {
        card.stability
    } else {
        0.0
    };

    let elapsed_days = match card
        .last_reviewed_at
        .as_deref()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
    {
        Some(prev_dt) => {
            let secs = (now_utc - prev_dt.with_timezone(&Utc)).num_seconds().max(0) as f64;
            secs / 86400.0
        }
        None => 0.0,
    };

    let is_initial = card.reps == 0 || prev_state == "new" || prev_stability <= 0.0;

    let (next_stability, next_difficulty, next_state, next_lapses, scheduled_days, next_due_at) =
        if is_initial {
            let s0 = init_stability(rating);
            let d0 = init_difficulty(grade);
            match rating {
                FsrsRating::Again => (
                    s0,
                    d0,
                    "learning".to_string(),
                    card.lapses + 1,
                    0.0,
                    now_utc + Duration::minutes(10),
                ),
                FsrsRating::Hard => (
                    s0,
                    d0,
                    "learning".to_string(),
                    card.lapses,
                    0.25,
                    now_utc + Duration::hours(6),
                ),
                FsrsRating::Good => {
                    let days = interval_from_stability(s0).max(1);
                    (
                        s0,
                        d0,
                        "review".to_string(),
                        card.lapses,
                        days as f64,
                        now_utc + Duration::days(days),
                    )
                }
                FsrsRating::Easy => {
                    let days = interval_from_stability(s0).max(3);
                    (
                        s0,
                        d0,
                        "review".to_string(),
                        card.lapses,
                        days as f64,
                        now_utc + Duration::days(days),
                    )
                }
            }
        } else {
            let r = compute_retrievability(elapsed_days, prev_stability);
            let next_d_raw = prev_difficulty - W[6] * (grade - 3.0);
            let next_d = (W[7] * init_difficulty(4.0) + (1.0 - W[7]) * next_d_raw).clamp(1.0, 10.0);

            if rating == FsrsRating::Again {
                let lapse_s = (W[11]
                    * next_d.powf(-W[12])
                    * ((prev_stability + 1.0).powf(W[13]) - 1.0)
                    * (W[14] * (1.0 - r)).exp())
                .clamp(0.1, prev_stability.max(0.1));
                (
                    lapse_s,
                    next_d,
                    "learning".to_string(),
                    card.lapses + 1,
                    0.0,
                    now_utc + Duration::minutes(10),
                )
            } else {
                let hard_penalty = if rating == FsrsRating::Hard {
                    W[15]
                } else {
                    1.0
                };
                let easy_bonus = if rating == FsrsRating::Easy {
                    W[16]
                } else {
                    1.0
                };
                let recall_factor = 1.0
                    + (W[8]).exp()
                        * (11.0 - next_d)
                        * prev_stability.powf(-W[9])
                        * ((W[10] * (1.0 - r)).exp() - 1.0)
                        * hard_penalty
                        * easy_bonus;
                let mut next_s = (prev_stability * recall_factor)
                    .clamp(prev_stability.max(0.1), MAX_INTERVAL_DAYS as f64);

                let base_days = interval_from_stability(next_s);
                let prev_days = card.interval_days.round() as i64;
                let days = match rating {
                    FsrsRating::Hard => base_days.max(1).min((prev_days.max(1) as f64 * 1.5).ceil() as i64),
                    FsrsRating::Good => base_days.max(prev_days + 1),
                    FsrsRating::Easy => {
                        let good_est = interval_from_stability(prev_stability * (1.0 + (W[8]).exp() * (11.0 - next_d) * prev_stability.powf(-W[9]) * ((W[10] * (1.0 - r)).exp() - 1.0)));
                        base_days.max(good_est + 1).max(prev_days + 2)
                    }
                    FsrsRating::Again => 1,
                }
                .clamp(1, MAX_INTERVAL_DAYS);

                // Keep stability consistent with clamped minimum spacing if first step from learning
                if !next_s.is_finite() {
                    next_s = days as f64;
                }

                (
                    next_s,
                    next_d,
                    "review".to_string(),
                    card.lapses,
                    days as f64,
                    now_utc + Duration::days(days),
                )
            }
        };

    Ok(FsrsScheduleResult {
        prev_state,
        next_state,
        reps: card.reps + 1,
        lapses: next_lapses,
        prev_difficulty: (prev_difficulty * 1000.0).round() / 1000.0,
        next_difficulty: (next_difficulty * 1000.0).round() / 1000.0,
        prev_stability: (prev_stability * 1000.0).round() / 1000.0,
        next_stability: (next_stability * 1000.0).round() / 1000.0,
        elapsed_days: (elapsed_days * 1000.0).round() / 1000.0,
        scheduled_days: (scheduled_days * 1000.0).round() / 1000.0,
        next_due_at: next_due_at.to_rfc3339(),
        reviewed_at: now_utc.to_rfc3339(),
    })
}

/// Convert a UTC instant into [local_day_start_utc, local_day_end_utc) using the caller's
/// timezone offset east of UTC in minutes (e.g., +330 for IST UTC+05:30).
pub fn local_day_bounds_utc(
    now_utc: DateTime<Utc>,
    east_offset_minutes: i32,
) -> (DateTime<Utc>, DateTime<Utc>, String) {
    let clamped = east_offset_minutes.clamp(-14 * 60, 14 * 60);
    let offset = FixedOffset::east_opt(clamped * 60)
        .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
    let local_now = now_utc.with_timezone(&offset);
    let local_date = local_now.date_naive();
    let start_naive: NaiveDateTime = local_date.and_hms_opt(0, 0, 0).unwrap();
    let start_local = offset
        .from_local_datetime(&start_naive)
        .single()
        .unwrap_or(local_now);
    let start_utc = start_local.with_timezone(&Utc);
    let end_utc = start_utc + Duration::days(1);
    (start_utc, end_utc, local_date.format("%Y-%m-%d").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_new_card(now: DateTime<Utc>) -> FsrsCardSnapshot {
        FsrsCardSnapshot {
            state: "new".to_string(),
            reps: 0,
            lapses: 0,
            difficulty: 5.0,
            stability: 0.0,
            interval_days: 0.0,
            last_reviewed_at: None,
            due_at: now.to_rfc3339(),
        }
    }

    #[test]
    fn test_fsrs_all_four_ratings_deterministic() {
        let now = DateTime::parse_from_rfc3339("2026-12-24T04:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let card = sample_new_card(now);

        let again = schedule_review_at(&card, FsrsRating::Again, now).unwrap();
        let hard = schedule_review_at(&card, FsrsRating::Hard, now).unwrap();
        let good = schedule_review_at(&card, FsrsRating::Good, now).unwrap();
        let easy = schedule_review_at(&card, FsrsRating::Easy, now).unwrap();

        assert_eq!(again.next_state, "learning");
        assert_eq!(again.lapses, 1);
        assert_eq!(hard.next_state, "learning");
        assert_eq!(good.next_state, "review");
        assert_eq!(easy.next_state, "review");

        assert!(again.scheduled_days < hard.scheduled_days);
        assert!(hard.scheduled_days < good.scheduled_days);
        assert!(good.scheduled_days < easy.scheduled_days);

        // Determinism check
        let good2 = schedule_review_at(&card, FsrsRating::Good, now).unwrap();
        assert_eq!(good.next_due_at, good2.next_due_at);
        assert_eq!(good.next_stability, good2.next_stability);
    }

    #[test]
    fn test_fsrs_missed_review_handles_long_elapsed_safely() {
        let t0 = DateTime::parse_from_rfc3339("2026-12-01T09:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let first = schedule_review_at(&sample_new_card(t0), FsrsRating::Good, t0).unwrap();
        let after_first = FsrsCardSnapshot {
            state: first.next_state.clone(),
            reps: first.reps,
            lapses: first.lapses,
            difficulty: first.next_difficulty,
            stability: first.next_stability,
            interval_days: first.scheduled_days,
            last_reviewed_at: Some(first.reviewed_at.clone()),
            due_at: first.next_due_at.clone(),
        };

        // Review 15 days later instead of scheduled 2 days later
        let t_late = t0 + Duration::days(15);
        let missed_good = schedule_review_at(&after_first, FsrsRating::Good, t_late).unwrap();
        assert_eq!(missed_good.next_state, "review");
        assert!(missed_good.elapsed_days >= 14.9);
        assert!(missed_good.next_stability > after_first.stability);
        assert!(missed_good.scheduled_days >= 3.0);
        assert!(missed_good.next_stability.is_finite());

        // Lapse drops back to learning without corrupting lapses or producing negative intervals
        let missed_again = schedule_review_at(&after_first, FsrsRating::Again, t_late).unwrap();
        assert_eq!(missed_again.next_state, "learning");
        assert_eq!(missed_again.lapses, 1);
        assert!(missed_again.next_stability >= 0.1);
    }

    #[test]
    fn test_suspended_card_rejected() {
        let now = Utc::now();
        let mut card = sample_new_card(now);
        card.state = "suspended".to_string();
        assert!(schedule_review_at(&card, FsrsRating::Good, now).is_err());
    }

    #[test]
    fn test_local_timezone_day_boundary() {
        // 2026-12-23 19:00:00Z is 2026-12-24 00:30:00+05:30 in IST (+330 mins)
        let utc_instant = DateTime::parse_from_rfc3339("2026-12-23T19:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let (start_utc, end_utc, local_date) = local_day_bounds_utc(utc_instant, 330);
        assert_eq!(local_date, "2026-12-24");
        assert_eq!(start_utc.to_rfc3339(), "2026-12-23T18:30:00+00:00");
        assert_eq!(end_utc.to_rfc3339(), "2026-12-24T18:30:00+00:00");
    }
}
