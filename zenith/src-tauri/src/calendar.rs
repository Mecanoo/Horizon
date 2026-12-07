use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct CalendarSource {
    pub id: String,
    pub name: String,
    pub url: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarEvent {
    pub id: String,
    pub calendar_id: String,
    pub calendar_name: String,
    pub color: String,
    pub title: String,
    pub date: String,               // YYYY-MM-DD
    pub start_time: Option<String>, // HH:MM (None if all-day)
    pub end_time: Option<String>,
    pub all_day: bool,
    pub location: Option<String>,
}

fn unfold_ics(raw: &str) -> Vec<String> {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<String> = Vec::new();
    for line in normalized.split('\n') {
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(last) = lines.last_mut() {
                last.push_str(rest);
            }
        } else {
            lines.push(line.to_string());
        }
    }
    lines
}

fn unescape_ics_text(s: &str) -> String {
    s.replace("\\n", " ")
        .replace("\\N", " ")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
        .trim()
        .to_string()
}

/// Parses an ICS date/datetime value like `20261205`, `20261205T143000Z`, or `20261205T143000`.
/// Returns `(YYYY-MM-DD, Option<HH:MM>, all_day)`.
fn parse_ics_datetime(val: &str) -> Option<(String, Option<String>, bool)> {
    let v = val.trim();
    if v.len() < 8 {
        return None;
    }
    let year = &v[0..4];
    let month = &v[4..6];
    let day = &v[6..8];
    if !year.chars().all(|c| c.is_ascii_digit())
        || !month.chars().all(|c| c.is_ascii_digit())
        || !day.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let date = format!("{}-{}-{}", year, month, day);

    if v.len() >= 15 && v.as_bytes()[8] == b'T' {
        let hh = &v[9..11];
        let mm = &v[11..13];
        if hh.chars().all(|c| c.is_ascii_digit()) && mm.chars().all(|c| c.is_ascii_digit()) {
            return Some((date, Some(format!("{}:{}", hh, mm)), false));
        }
    }

    Some((date, None, true))
}

fn parse_ics_events(raw: &str, source: &CalendarSource) -> Vec<CalendarEvent> {
    let lines = unfold_ics(raw);
    let mut events = Vec::new();

    let mut in_event = false;
    let mut uid = String::new();
    let mut summary = String::new();
    let mut dtstart = String::new();
    let mut dtend = String::new();
    let mut location = String::new();

    for line in lines {
        if line == "BEGIN:VEVENT" {
            in_event = true;
            uid.clear();
            summary.clear();
            dtstart.clear();
            dtend.clear();
            location.clear();
            continue;
        }
        if line == "END:VEVENT" {
            if in_event {
                if let Some((date, start_time, all_day)) = parse_ics_datetime(&dtstart) {
                    let end_time = parse_ics_datetime(&dtend).and_then(|(_, t, _)| t);
                    let title = if summary.is_empty() {
                        "(Sin título)".to_string()
                    } else {
                        unescape_ics_text(&summary)
                    };
                    let id = if uid.is_empty() {
                        format!("{}-{}-{}", source.id, date, events.len())
                    } else {
                        format!("{}-{}", source.id, uid)
                    };
                    events.push(CalendarEvent {
                        id,
                        calendar_id: source.id.clone(),
                        calendar_name: source.name.clone(),
                        color: source.color.clone(),
                        title,
                        date,
                        start_time,
                        end_time,
                        all_day,
                        location: if location.is_empty() {
                            None
                        } else {
                            Some(unescape_ics_text(&location))
                        },
                    });
                }
            }
            in_event = false;
            continue;
        }

        if !in_event {
            continue;
        }

        if let Some((prop, val)) = line.split_once(':') {
            let prop_name = prop.split(';').next().unwrap_or(prop).to_ascii_uppercase();
            match prop_name.as_str() {
                "UID" => uid = val.trim().to_string(),
                "SUMMARY" => summary = val.to_string(),
                "DTSTART" => dtstart = val.trim().to_string(),
                "DTEND" => dtend = val.trim().to_string(),
                "LOCATION" => location = val.to_string(),
                _ => {}
            }
        }
    }

    events
}

#[tauri::command]
pub async fn fetch_calendar_events(
    sources: Vec<CalendarSource>,
) -> Result<Vec<CalendarEvent>, String> {
    let client = reqwest::Client::builder()
        .user_agent("freeNusa/0.1.0")
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;

    let mut all_events = Vec::new();
    let mut errors = Vec::new();

    for source in sources {
        let url = source.url.trim();
        if url.is_empty() {
            continue;
        }
        let normalized_url = if let Some(rest) = url.strip_prefix("webcal://") {
            format!("https://{}", rest)
        } else {
            url.to_string()
        };

        match client.get(&normalized_url).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(text) = resp.text().await {
                    let parsed = parse_ics_events(&text, &source);
                    all_events.extend(parsed);
                }
            }
            Ok(resp) => {
                let code = resp.status().as_u16();
                if code == 404 && normalized_url.contains("calendar.google.com") {
                    if normalized_url.contains("/public/") {
                        errors.push(format!(
                            "{} (HTTP 404: estás usando el enlace público en un calendario privado; copia la 'Dirección secreta en formato iCal' /private-.../basic.ics)",
                            source.name
                        ));
                    } else {
                        errors.push(format!(
                            "{} (HTTP 404: asegúrate de copiar la 'Dirección secreta en formato iCal' completa acabada en /basic.ics)",
                            source.name
                        ));
                    }
                } else {
                    errors.push(format!("{} (HTTP {})", source.name, code));
                }
            }
            Err(e) => {
                errors.push(format!("{} ({})", source.name, e));
            }
        }
    }

    if all_events.is_empty() && !errors.is_empty() {
        return Err(format!("No se pudo sincronizar: {}", errors.join(", ")));
    }

    all_events.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| a.all_day.cmp(&b.all_day).reverse())
            .then_with(|| a.start_time.cmp(&b.start_time))
    });

    Ok(all_events)
}
