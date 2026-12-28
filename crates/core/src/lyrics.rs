//! Synced lyrics parser (LRC format, from LRCLIB).

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Timestamp in seconds from the start of the track.
    pub at: f64,
    pub text: String,
}

/// Parses an LRC string into timestamped lines sorted by time.
pub fn parse(lrc: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(after) = rest.strip_prefix('[') {
            let Some(end) = after.find(']') else { break };
            let tag = &after[..end];
            if let Some(t) = parse_time(tag) {
                times.push(t);
                rest = &after[end + 1..];
            } else {
                // Metadata tag such as [ar:...], [ti:...], [offset:...].
                times.clear();
                break;
            }
        }
        let text = rest.trim();
        if !text.is_empty() && !times.is_empty() {
            for at in times {
                out.push(Line { at, text: text.to_string() });
            }
        }
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

fn parse_time(tag: &str) -> Option<f64> {
    let (m, s) = tag.split_once(':')?;
    let min: f64 = m.trim().parse().ok()?;
    let sec: f64 = s.trim().parse().ok()?;
    if min < 0.0 || sec < 0.0 || sec >= 60.0 {
        return None;
    }
    Some(min * 60.0 + sec)
}

/// Returns the active lyric line at playback position `secs`.
pub fn at(lines: &[Line], secs: f64) -> Option<&str> {
    let idx = lines.partition_point(|l| l.at <= secs);
    idx.checked_sub(1).map(|i| lines[i].text.as_str())
}

/// Splits a long lyric line into balanced word-boundary chunks of at most `max_chars` characters,
/// returning the chunk matching elapsed playback time `secs` within the line's duration.
pub fn at_chunked(lines: &[Line], secs: f64, max_chars: usize) -> Option<&str> {
    let idx = lines.partition_point(|l| l.at <= secs).checked_sub(1)?;
    let line = &lines[idx];
    let text = line.text.as_str();
    let total_chars = text.chars().count();
    if max_chars == 0 || total_chars <= max_chars {
        return Some(text);
    }
    let chunks = split_chunks(text, max_chars);
    if chunks.len() <= 1 {
        return chunks.first().copied();
    }
    let next_at = lines.get(idx + 1).map_or(line.at + 4.0, |n| n.at);
    let dur = (next_at - line.at).clamp(0.5, 12.0);
    let elapsed = (secs - line.at).clamp(0.0, dur);
    let target = (elapsed / dur) * total_chars as f64;
    let mut acc = 0usize;
    for chunk in &chunks {
        acc += chunk.chars().count();
        if (acc as f64) >= target {
            return Some(chunk);
        }
    }
    chunks.last().copied()
}

fn split_chunks(text: &str, max_chars: usize) -> Vec<&str> {
    let total = text.chars().count();
    let parts = total.div_ceil(max_chars).max(1);
    let ideal = total.div_ceil(parts);
    let mut out = Vec::with_capacity(parts);
    let mut rest = text.trim();
    while !rest.is_empty() {
        let len = rest.chars().count();
        if len <= max_chars {
            out.push(rest);
            break;
        }
        let target = ideal.min(max_chars);
        let mut best_punct = None;
        let mut best_space = None;
        let mut last_space = None;
        let mut prev_ch = ' ';
        for (ci, (bi, ch)) in rest.char_indices().enumerate() {
            if ci > max_chars {
                break;
            }
            if ch.is_whitespace() && ci > 0 {
                last_space = Some(bi);
                if matches!(prev_ch, ',' | ';' | ':' | '—' | '–' | '-') && ci >= target / 2 && ci <= max_chars {
                    best_punct = Some(bi);
                }
                if best_space.is_none_or(|prev| {
                    let prev_ci = rest[..prev].chars().count();
                    ci.abs_diff(target) < prev_ci.abs_diff(target)
                }) {
                    best_space = Some(bi);
                }
            }
            prev_ch = ch;
        }
        let cut = best_punct.or(best_space).or(last_space).unwrap_or_else(|| rest.char_indices().nth(max_chars).map_or(rest.len(), |(bi, _)| bi));
        let (head, tail) = rest.split_at(cut);
        let head = head.trim();
        if !head.is_empty() {
            out.push(head);
        }
        rest = tail.trim();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_selects_synced_lines() {
        let lrc = "[ti:Song]\n[ar:Artist]\n[00:12.50]First line\n[00:20.00][00:40.00]Chorus\n[00:25.10]Second line\n[00:30.00]   \n";
        let lines = parse(lrc);
        assert_eq!(lines.len(), 4);
        assert_eq!(at(&lines, 5.0), None);
        assert_eq!(at(&lines, 12.5), Some("First line"));
        assert_eq!(at(&lines, 21.0), Some("Chorus"));
        assert_eq!(at(&lines, 26.0), Some("Second line"));
        assert_eq!(at(&lines, 45.0), Some("Chorus"));
    }

    #[test]
    fn splits_long_lines_into_timed_phrases() {
        let lrc = "[00:10.00]I'm feeling rough, I'm feeling raw, I'm in the prime of my life\n[00:16.00]Next\n";
        let lines = parse(lrc);
        let first = at_chunked(&lines, 10.5, 38).unwrap();
        let second = at_chunked(&lines, 15.0, 38).unwrap();
        assert!(first.chars().count() <= 38, "first={first}");
        assert!(second.chars().count() <= 38, "second={second}");
        assert_ne!(first, second);
        assert!(first.contains("feeling rough"));
        assert!(second.contains("prime of my life"));
    }
}
