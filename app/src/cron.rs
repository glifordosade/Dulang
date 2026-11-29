use chrono::{Datelike, Duration as ChronoDuration, Local, Timelike};
use serde::Serialize;
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CronValidation {
    pub valid: bool,
    pub summary: String,
    pub next_runs: Vec<String>,
}

pub fn validate_and_preview(expr: &str) -> CronValidation {
    let fields: Vec<&str> = expr.split_whitespace().collect();
    if fields.len() != 5 {
        return CronValidation {
            valid: false,
            summary: "Expected 5 fields: minute hour day month weekday".to_string(),
            next_runs: vec![],
        };
    }

    let mins = parse_field(fields[0], 0, 59);
    let hours = parse_field(fields[1], 0, 23);
    let days = parse_field(fields[2], 1, 31);
    let months = parse_field(fields[3], 1, 12);
    let weekdays = parse_field(fields[4], 0, 7);

    let (Some(mins), Some(hours), Some(days), Some(months), Some(weekdays)) =
        (mins, hours, days, months, weekdays)
    else {
        return CronValidation {
            valid: false,
            summary: "Invalid numeric range or step in cron expression".to_string(),
            next_runs: vec![],
        };
    };

    let weekdays_norm: Vec<u32> = weekdays
        .into_iter()
        .map(|w| if w == 7 { 0 } else { w })
        .collect();

    let mut next_runs = Vec::new();
    let now = Local::now();
    let mut cursor = now + ChronoDuration::minutes(1);
    cursor = cursor
        .with_second(0)
        .and_then(|d| d.with_nanosecond(0))
        .unwrap_or(cursor);

    // Search up to 35 days ahead for the next 5 matching triggers
    let max_steps = 35 * 24 * 60;
    for _ in 0..max_steps {
        let m = cursor.minute();
        let h = cursor.hour();
        let dom = cursor.day();
        let mon = cursor.month();
        let dow = cursor.weekday().num_days_from_sunday();

        if mins.contains(&m)
            && hours.contains(&h)
            && days.contains(&dom)
            && months.contains(&mon)
            && weekdays_norm.contains(&dow)
        {
            next_runs.push(cursor.format("%Y-%m-%d %H:%M:00").to_string());
            if next_runs.len() >= 5 {
                break;
            }
        }
        cursor += ChronoDuration::minutes(1);
    }

    CronValidation {
        valid: true,
        summary: describe_schedule(expr),
        next_runs,
    }
}

fn parse_field(field: &str, min: u32, max: u32) -> Option<Vec<u32>> {
    let mut result = Vec::new();
    for part in field.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return None;
        }
        let (range_part, step) = if let Some((l, r)) = part.split_once('/') {
            let step_val: u32 = r.parse().ok()?;
            if step_val == 0 {
                return None;
            }
            (l, step_val)
        } else {
            (part, 1)
        };

        if range_part == "*" {
            let mut v = min;
            while v <= max {
                result.push(v);
                v += step;
            }
        } else if let Some((a, b)) = range_part.split_once('-') {
            let start: u32 = a.parse().ok()?;
            let end: u32 = b.parse().ok()?;
            if start < min || end > max || start > end {
                return None;
            }
            let mut v = start;
            while v <= end {
                result.push(v);
                v += step;
            }
        } else {
            let val: u32 = range_part.parse().ok()?;
            if val < min || val > max {
                return None;
            }
            if step == 1 {
                result.push(val);
            } else {
                let mut v = val;
                while v <= max {
                    result.push(v);
                    v += step;
                }
            }
        }
    }
    if result.is_empty() {
        None
    } else {
        Some(result)
    }
}

fn describe_schedule(expr: &str) -> String {
    match expr.trim() {
        "* * * * *" => "Every minute".to_string(),
        "*/5 * * * *" => "Every 5 minutes".to_string(),
        "*/15 * * * *" => "Every 15 minutes".to_string(),
        "0 * * * *" => "Every hour at minute 0".to_string(),
        "0 0 * * *" => "Daily at 00:00".to_string(),
        "0 0 * * 0" => "Weekly on Sunday at 00:00".to_string(),
        "0 0 1 * *" => "Monthly on day 1 at 00:00".to_string(),
        other => format!("Valid schedule: {other}"),
    }
}

pub fn run_shell_command(command: &str) -> (bool, String) {
    match Command::new("sh").args(["-c", command]).output() {
        Ok(out) => {
            let mut combined = String::from_utf8_lossy(&out.stdout).to_string();
            let err = String::from_utf8_lossy(&out.stderr);
            if !err.trim().is_empty() {
                if !combined.is_empty() {
                    combined.push('\n');
                }
                combined.push_str(&err);
            }
            if combined.trim().is_empty() {
                combined = if out.status.success() {
                    "Completed with exit code 0".to_string()
                } else {
                    format!("Exited with status {}", out.status)
                };
            }
            (out.status.success(), combined.trim().to_string())
        }
        Err(e) => (false, format!("Failed to execute command: {e}")),
    }
}
