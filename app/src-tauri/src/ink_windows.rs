//! Handwriting to text on Windows: the system's own recogniser, which takes the strokes themselves. Its Japanese one
//! is an optional part of Windows that comes with the Japanese language.

use serde_json::Value;
use tauri::AppHandle;
use windows::{
    Foundation::Point,
    UI::Input::Inking::{
        InkRecognitionTarget, InkRecognizerContainer, InkStrokeBuilder, InkStrokeContainer,
    },
};
use windows_collections::IIterable;

use crate::ink::{append, Line};

/// Nothing is downloaded: the system has it or not.
pub fn ink_ready(_app: &AppHandle) -> Result<bool, String> {
    Ok(true)
}

pub async fn ink_prepare(_app: &AppHandle) -> Result<(), String> {
    Ok(())
}

/// A string for each run of `lines`.
pub fn ink_read(_app: &AppHandle, lines: Value, _before: String) -> Result<Vec<String>, String> {
    let lines: Vec<Line> = serde_json::from_value(lines).map_err(|e| e.to_string())?;
    read(&lines)
}

fn said(error: windows::core::Error) -> String {
    error.to_string()
}

fn read(lines: &[Line]) -> Result<Vec<String>, String> {
    let recognizer = japanese()
        .map_err(said)?
        .ok_or("Windows has no Japanese handwriting recognizer (Language.Handwriting~~~ja-JP)")?;
    lines
        .iter()
        .map(|line| read_line(&recognizer, line).map_err(said))
        .collect()
}

/// `None` when the system has no recogniser for Japanese.
fn japanese() -> windows::core::Result<Option<InkRecognizerContainer>> {
    let container = InkRecognizerContainer::new()?;
    for recognizer in container.GetRecognizers()? {
        // Named in the language the system shows
        let name = recognizer.Name()?.to_string();
        if name.contains("日本") || name.contains("Japanese") {
            container.SetDefaultRecognizer(&recognizer)?;
            return Ok(Some(container));
        }
    }
    Ok(None)
}

fn read_line(recognizer: &InkRecognizerContainer, line: &Line) -> windows::core::Result<String> {
    let builder = InkStrokeBuilder::new()?;
    let ink = InkStrokeContainer::new()?;
    for stroke in line.strokes() {
        let points: Vec<Point> = stroke
            .iter()
            .map(|&(x, y)| Point {
                X: x as f32,
                Y: y as f32,
            })
            .collect();
        ink.AddStroke(&builder.CreateStroke(&IIterable::from(points))?)?;
    }
    let found = recognizer
        .RecognizeAsync(&ink, InkRecognitionTarget::All)?
        .join()?;
    // One result for each part the recogniser made, in no order that is promised
    let mut parts = Vec::new();
    for result in found {
        let candidates = result.GetTextCandidates()?;
        if candidates.Size()? > 0 {
            parts.push((result.BoundingRect()?.X, candidates.GetAt(0)?.to_string()));
        }
    }
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut text = String::new();
    for (_, part) in parts {
        append(&mut text, &part);
    }
    Ok(text)
}
