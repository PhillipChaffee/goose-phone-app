#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Repeat {
    Hourly,
    Daily,
    Weekdays,
    Weekly,
    Monthly,
}

impl Repeat {
    pub(crate) const ALL: [Self; 5] = [
        Self::Hourly,
        Self::Daily,
        Self::Weekdays,
        Self::Weekly,
        Self::Monthly,
    ];

    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Hourly => "hourly",
            Self::Daily => "daily",
            Self::Weekdays => "weekdays",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Hourly => "Every hour",
            Self::Daily => "Every day",
            Self::Weekdays => "Every weekday",
            Self::Weekly => "Every week",
            Self::Monthly => "Every month",
        }
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Schedule {
    pub repeat: Repeat,
    pub weekday: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            repeat: Repeat::Weekdays,
            weekday: 1,
            day: 1,
            hour: 9,
            minute: 0,
        }
    }
}

pub(crate) const MINUTES: [u8; 12] = [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55];

enum Dow {
    Any,
    MonToFri,
    One(u8),
}

pub(crate) fn parse(cron: &str) -> Option<Schedule> {
    let fields: Vec<&str> = cron.split_whitespace().collect();
    let (second, minute, hour, day, month, weekday) = match *fields.as_slice() {
        [minute, hour, day, month, weekday] => ("0", minute, hour, day, month, weekday),
        [second, minute, hour, day, month, weekday] => (second, minute, hour, day, month, weekday),
        _ => return None,
    };
    if second != "0" || month != "*" {
        return None;
    }

    let minute = number(minute, 0, 59)?;
    if minute % 5 != 0 {
        return None;
    }
    let hour = if hour == "*" {
        None
    } else {
        Some(number(hour, 0, 23)?)
    };
    let day = if day == "*" {
        None
    } else {
        Some(number(day, 1, 31)?)
    };
    let weekday = match weekday {
        "*" => Dow::Any,
        "1-5" => Dow::MonToFri,
        other => Dow::One(number(other, 0, 7)? % 7),
    };

    let base = Schedule {
        minute,
        ..Schedule::default()
    };
    match (hour, day, weekday) {
        (None, None, Dow::Any) => Some(Schedule {
            repeat: Repeat::Hourly,
            ..base
        }),
        (Some(hour), None, Dow::Any) => Some(Schedule {
            repeat: Repeat::Daily,
            hour,
            ..base
        }),
        (Some(hour), None, Dow::MonToFri) => Some(Schedule {
            repeat: Repeat::Weekdays,
            hour,
            ..base
        }),
        (Some(hour), None, Dow::One(weekday)) => Some(Schedule {
            repeat: Repeat::Weekly,
            weekday,
            hour,
            ..base
        }),
        (Some(hour), Some(day), Dow::Any) => Some(Schedule {
            repeat: Repeat::Monthly,
            day,
            hour,
            ..base
        }),
        _ => None,
    }
}

pub(crate) fn build(schedule: Schedule) -> String {
    let Schedule {
        repeat,
        weekday,
        day,
        hour,
        minute,
    } = schedule;
    match repeat {
        Repeat::Hourly => format!("0 {minute} * * * *"),
        Repeat::Daily => format!("0 {minute} {hour} * * *"),
        Repeat::Weekdays => format!("0 {minute} {hour} * * 1-5"),
        Repeat::Weekly => format!("0 {minute} {hour} * * {weekday}"),
        Repeat::Monthly => format!("0 {minute} {hour} {day} * *"),
    }
}

pub(crate) fn describe(schedule: Schedule) -> String {
    let at = clock(schedule.hour, schedule.minute);
    match schedule.repeat {
        Repeat::Hourly if schedule.minute == 0 => "Runs every hour, on the hour".to_owned(),
        Repeat::Hourly => format!("Runs every hour at {}", minute_label(schedule.minute)),
        Repeat::Daily => format!("Runs every day at {at}"),
        Repeat::Weekdays => format!("Runs every weekday at {at}"),
        Repeat::Weekly => format!("Runs every {} at {at}", weekday_name(schedule.weekday)),
        Repeat::Monthly => format!(
            "Runs on the {} of every month at {at}",
            ordinal(schedule.day)
        ),
    }
}

pub(crate) fn summary(cron: &str) -> String {
    parse(cron).map_or_else(|| "Runs on a schedule".to_owned(), describe)
}

pub(crate) fn clock(hour: u8, minute: u8) -> String {
    let (hour, meridiem) = twelve_hour(hour);
    format!("{hour}:{minute:02} {meridiem}")
}

pub(crate) fn hour_label(hour: u8) -> String {
    let (hour, meridiem) = twelve_hour(hour);
    format!("{hour} {meridiem}")
}

pub(crate) fn minute_label(minute: u8) -> String {
    format!(":{minute:02}")
}

pub(crate) fn weekday_name(weekday: u8) -> &'static str {
    const NAMES: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    NAMES.get(usize::from(weekday)).copied().unwrap_or("Sunday")
}

pub(crate) fn ordinal(day: u8) -> String {
    let suffix = match (day % 10, day % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{day}{suffix}")
}

const fn twelve_hour(hour: u8) -> (u8, &'static str) {
    match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour.saturating_sub(12), "PM"),
    }
}

fn number(field: &str, min: u8, max: u8) -> Option<u8> {
    let value: u8 = field.parse().ok()?;
    (min..=max).contains(&value).then_some(value)
}

#[cfg(test)]
mod tests;
