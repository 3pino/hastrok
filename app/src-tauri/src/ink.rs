//! Handwriting as `lib/ink.ts` hands it over, for the recognisers of the desktop.

use serde::Deserialize;

/// One run of writing.
#[derive(Deserialize)]
pub struct Line {
    /// px; no less than the size of a character. The system's recogniser on Windows does without it
    #[cfg_attr(windows, allow(dead_code))]
    pub height: f64,
    /// x, y and ms of each point, px from the top left of the run
    strokes: Vec<Vec<f64>>,
}

pub type Stroke = Vec<(f64, f64)>;

impl Line {
    pub fn strokes(&self) -> Vec<Stroke> {
        self.strokes
            .iter()
            .map(|points| {
                points
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|p| (p[0], p[1]))
                    .collect()
            })
            .filter(|stroke: &Stroke| !stroke.is_empty())
            .collect()
    }
}

/// Adds what was read next, keeping two Latin words apart.
pub fn append(text: &mut String, more: &str) {
    if text.ends_with(|c: char| c.is_ascii_alphanumeric())
        && more.starts_with(|c: char| c.is_ascii_alphanumeric())
    {
        text.push(' ');
    }
    text.push_str(more);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_latin_words_apart_and_nothing_else() {
        let mut text = String::new();
        for part in ["Tail", "scale", "の", "代替"] {
            append(&mut text, part);
        }
        assert_eq!(text, "Tail scaleの代替");
    }
}
