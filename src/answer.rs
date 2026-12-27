//! Keep the mathematical answer to the original task separate from the
//! numbers for the current slider positions and the sampled parameter scan.
use crate::{geom::Row, scene::Scene};

pub fn original(s: &Scene) -> Option<&str> {
    if let Some(t) = s
        .answer_text
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        return Some(t);
    }
    s.proof.as_deref()?.lines().rev().find_map(|line| {
        let line = line.trim().trim_start_matches('*');
        let value = line
            .strip_prefix("Ответ:")
            .or_else(|| line.strip_prefix("ОТВЕТ:"))?;
        let text = value.trim().trim_matches('*').trim();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    })
}

pub fn summary(s: &Scene, rows: &[Row]) -> Option<(bool, String)> {
    if let Some(t) = original(s) {
        return Some((true, crate::latex::to_unicode(t)));
    }
    let parts: Vec<String> = rows
        .iter()
        .filter(|r| r.answer)
        .map(|r| {
            let value = if r.exact == "—" || r.exact.is_empty() {
                &r.approx
            } else {
                &r.exact
            };
            format!("{}  {}", r.name, value)
        })
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some((false, parts.join("\n")))
    }
}
