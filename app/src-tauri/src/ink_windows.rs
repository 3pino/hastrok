//! Handwriting to text on Windows: the system's own recogniser, which takes the strokes themselves. Its Japanese one
//! is an optional part of Windows. Adding that takes an administrator, Windows Update and minutes, so a system without
//! it reads as Linux does (`ink_ndl`).

use serde_json::Value;
use tauri::AppHandle;
use windows::{
    Foundation::Point,
    UI::Input::Inking::{
        InkRecognitionTarget, InkRecognizerContainer, InkStrokeBuilder, InkStrokeContainer,
    },
};
use windows_collections::IIterable;

use crate::{
    ink::{append, Line},
    ink_ndl,
};

/// Whether reading needs no download.
pub fn ink_ready(app: &AppHandle) -> Result<bool, String> {
    Ok(system().is_some() || ink_ndl::ink_ready(app)?)
}

pub async fn ink_prepare(app: &AppHandle) -> Result<(), String> {
    if system().is_some() {
        return Ok(());
    }
    ink_ndl::ink_prepare(app).await
}

/// A string for each run of `lines`.
pub fn ink_read(app: &AppHandle, lines: Value, before: String) -> Result<Vec<String>, String> {
    // Asked each time: the system's may be added while the app runs
    let Some(recognizer) = system() else {
        return ink_ndl::ink_read(app, lines, before);
    };
    let lines: Vec<Line> = serde_json::from_value(lines).map_err(|e| e.to_string())?;
    lines
        .iter()
        .map(|line| read_line(&recognizer, line).map_err(said))
        .collect()
}

fn said(error: windows::core::Error) -> String {
    error.to_string()
}

/// The system's recogniser for Japanese, when it has one that can be used.
fn system() -> Option<InkRecognizerContainer> {
    japanese().unwrap_or_else(|error| {
        eprintln!("no handwriting recognizer of the system: {error}");
        None
    })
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
