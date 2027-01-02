//! Handwriting to text on Linux, and on a Windows without a Japanese recogniser of its own: the line recogniser of
//! NDLOCR-Lite (National Diet Library, CC BY 4.0), which reads a picture of a line, run by tract. Its files are
//! downloaded when first needed.

use std::{
    fmt::Display,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use tauri_kit::app_paths;
use tract_onnx::prelude::*;

use crate::ink::{append, Line, Stroke};

/// One commit, so that the files stay what was tried
const SOURCE: &str =
    "https://raw.githubusercontent.com/ndl-lab/ndlocr-lite/339d8e458774f8f63b833135df16ccae500eb04a/src";

struct File {
    /// Under `SOURCE`
    path: &'static str,
    sha256: &'static str,
}

/// For lines of up to 30 letters, 37 MB
const MODEL: File = File {
    path: "model/parseq-ndl-24x256-30-tiny-499epoch-261124.onnx",
    sha256: "063ec5b3201bce79d56c3ad73b5726cf76ec6a82f42e11a89466ae683755296c",
};
/// The letters the model knows
const LETTERS: File = File {
    path: "config/NDLmoji.yaml",
    sha256: "f6ad5a2de444b495155866af811cf1a98309dcae3225db802767ea531a2dc529",
};

impl File {
    fn at(&self, folder: &Path) -> PathBuf {
        folder.join(self.path.rsplit('/').next().unwrap_or(self.path))
    }
}

/// Of the picture the model takes, px
const WIDTH: usize = 256;
const HEIGHT: usize = 24;
/// Samples along each side of a pixel, for grey edges
const FINE: usize = 4;
/// Shares of the height of the writing: white around it and the width of its lines. These read real handwriting best
const MARGIN: f64 = 0.08;
const THICKNESS: f64 = 0.07;
/// Writing wider than this many of its heights is read in parts: the model misreads long lines
const LONGEST: f64 = 13.0;

struct Reader {
    model: Arc<TypedRunnableModel>,
    letters: Vec<char>,
}

static READER: Mutex<Option<Arc<Reader>>> = Mutex::new(None);

fn folder(app: &AppHandle) -> PathBuf {
    crate::models(app).join("ndlocr-lite")
}

fn said(error: impl Display) -> String {
    // With the causes
    format!("{error:#}")
}

/// Whether the files are on the device.
pub fn ink_ready(app: &AppHandle) -> Result<bool, String> {
    let folder = folder(app);
    Ok([MODEL, LETTERS]
        .iter()
        .all(|file| file.at(&folder).is_file()))
}

/// Download what is not there and load it. Waits for both.
pub async fn ink_prepare(app: &AppHandle) -> Result<(), String> {
    let folder = folder(app);
    app_paths::fs::ensure_dir(&folder).map_err(said)?;
    if !MODEL.at(&folder).is_file() {
        // Nearly all of what is downloaded, so its share is told as that of the whole
        download(&MODEL, &folder, |percent| {
            let _ = app.emit("ink-progress", percent);
        })
        .await?;
    }
    if !LETTERS.at(&folder).is_file() {
        download(&LETTERS, &folder, |_| {}).await?;
    }
    tauri::async_runtime::spawn_blocking(move || reader(&folder).map(drop))
        .await
        .map_err(said)?
}

async fn download(file: &File, folder: &Path, told: impl Fn(u64)) -> Result<(), String> {
    // As the app's update does it; an error only says that there is one already. rustls advises the other provider,
    // which would add a second one to the build
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    // Without these a network that answers nothing would leave the button waiting for ever
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(said)?;
    let mut response = client
        .get(format!("{SOURCE}/{}", file.path))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(said)?;
    let size = response.content_length().filter(|size| *size > 0);
    let mut bytes = Vec::new();
    let mut percent = 0;
    while let Some(chunk) = response.chunk().await.map_err(said)? {
        bytes.extend_from_slice(&chunk);
        let now = size.map_or(0, |size| bytes.len() as u64 * 100 / size);
        if now > percent {
            percent = now;
            told(percent);
        }
    }
    let found: String = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if found != file.sha256 {
        return Err(format!("{} is not the file expected", file.path));
    }
    // Whole or not at all: a file that is there is taken as good
    app_paths::fs::atomic_write(&file.at(folder), &bytes).map_err(said)
}

/// The loaded model; it takes some seconds the first time.
fn reader(folder: &Path) -> Result<Arc<Reader>, String> {
    // Held while loading, so that it is loaded once
    let mut loaded = READER.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(reader) = &*loaded {
        return Ok(reader.clone());
    }
    let list = fs::read_to_string(LETTERS.at(folder)).map_err(said)?;
    let reader = Arc::new(Reader {
        letters: letters(&list).ok_or("no list of letters")?,
        model: tract_onnx::onnx()
            .model_for_path(MODEL.at(folder))
            .and_then(|model| model.into_typed()?.into_decluttered()?.into_runnable())
            .map_err(said)?,
    });
    *loaded = Some(reader.clone());
    Ok(reader)
}

fn letters(yaml: &str) -> Option<Vec<char>> {
    // The list is one line, a string as JSON writes it
    let list = yaml
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("charset_train: "))?;
    Some(serde_json::from_str::<String>(list).ok()?.chars().collect())
}

/// A string for each run of `lines`; what they go after is of no use to this model.
pub fn ink_read(app: &AppHandle, lines: Value, _before: String) -> Result<Vec<String>, String> {
    let lines: Vec<Line> = serde_json::from_value(lines).map_err(said)?;
    let reader = reader(&folder(app))?;
    lines.iter().map(|line| reader.line(line)).collect()
}

impl Reader {
    fn line(&self, line: &Line) -> Result<String, String> {
        let strokes = line.strokes();
        if strokes.is_empty() {
            return Ok(String::new());
        }
        let (high, low) = extent(&strokes, |p| p.1);
        // The writing in the middle of its height, which for a flat stroke is that of a character
        let top = (high + low - line.height) / 2.0;
        let mut text = String::new();
        for part in parts(strokes, line.height * LONGEST) {
            append(&mut text, &self.picture(&draw(&part, top, line.height))?);
        }
        Ok(tidy(text))
    }

    /// `ink` is `HEIGHT` rows of `WIDTH`, from 0 for paper to 1.
    fn picture(&self, ink: &[f32]) -> Result<String, String> {
        // Black on white in -1 to 1, the same in the three colours
        let data: Vec<f32> = ink
            .iter()
            .map(|ink| 1.0 - 2.0 * ink)
            .collect::<Vec<_>>()
            .repeat(3);
        let input = Tensor::from_shape(&[1, 3, HEIGHT, WIDTH], &data).map_err(said)?;
        let output = self.model.run(tvec!(input.into())).map_err(said)?;
        let scores = output[0].to_plain_array_view::<f32>().map_err(said)?;
        let mut text = String::new();
        // A row of scores for each place: 0 ends the line, then the letters
        for row in scores.rows() {
            let best = row
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map_or(0, |(i, _)| i);
            if best == 0 {
                break;
            }
            text.extend(self.letters.get(best - 1));
        }
        Ok(text)
    }
}

/// The model puts spaces by Japanese punctuation.
fn tidy(mut text: String) -> String {
    for mark in ['、', '。'] {
        text = text
            .replace(&format!(" {mark}"), &mark.to_string())
            .replace(&format!("{mark} "), &mark.to_string());
    }
    text
}

/// The least and the most of one coordinate of the points.
fn extent(strokes: &[Stroke], of: fn(&(f64, f64)) -> f64) -> (f64, f64) {
    strokes
        .iter()
        .flatten()
        .map(of)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), v| {
            (least.min(v), most.max(v))
        })
}

/// Cut at a gap near the middle, until no part is wider than `most` or has no gap.
fn parts(strokes: Vec<Stroke>, most: f64) -> Vec<Vec<Stroke>> {
    let (left, right) = extent(&strokes, |p| p.0);
    if right - left <= most {
        return vec![strokes];
    }
    let across = |stroke: &Stroke| extent(std::slice::from_ref(stroke), |p| p.0);
    let mut spans: Vec<(f64, f64)> = strokes.iter().map(across).collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut reach = spans[0].1;
    // Where to cut and how good that is: a wide gap, and near the middle
    let mut best: Option<(f64, f64)> = None;
    for &(from, to) in &spans[1..] {
        if from > reach {
            let at = (from + reach) / 2.0;
            let value = (from - reach) - (at - (left + right) / 2.0).abs() * 0.15;
            if best.is_none_or(|(_, good)| value > good) {
                best = Some((at, value));
            }
        }
        reach = reach.max(to);
    }
    let Some((at, _)) = best else {
        return vec![strokes];
    };
    let (near, far): (Vec<Stroke>, Vec<Stroke>) = strokes.into_iter().partition(|stroke| {
        let (from, to) = across(stroke);
        (from + to) / 2.0 < at
    });
    let mut found = parts(near, most);
    found.extend(parts(far, most));
    found
}

/// The picture of `strokes` as the model takes it: their width and `height` from `top`, with the margin, stretched to
/// fill it. Lines are as wide every way before the stretching.
fn draw(strokes: &[Stroke], top: f64, height: f64) -> Vec<f32> {
    const COLUMNS: usize = WIDTH * FINE;
    const ROWS: usize = HEIGHT * FINE;
    let (left, right) = extent(strokes, |p| p.0);
    let margin = MARGIN * height;
    let (x0, y0) = (left - margin, top - margin);
    // Of the paper, for each sample
    let sx = (right - left + 2.0 * margin) / COLUMNS as f64;
    let sy = (height + 2.0 * margin) / ROWS as f64;
    let radius = (THICKNESS * height / 2.0).max(0.01);
    let mut marked = vec![false; COLUMNS * ROWS];
    for stroke in strokes {
        // A dot is a stroke of one point
        let last = stroke.len().saturating_sub(1).max(1);
        for i in 0..last {
            let (ax, ay) = stroke[i];
            let (bx, by) = stroke[(i + 1).min(stroke.len() - 1)];
            let from =
                |least: f64, start: f64, step: f64| ((least - radius - start) / step) as usize;
            let to = |most: f64, start: f64, step: f64, end: usize| {
                (((most + radius - start) / step) as usize + 2).min(end)
            };
            let (dx, dy) = (bx - ax, by - ay);
            let length = (dx * dx + dy * dy).max(1e-9);
            for row in from(ay.min(by), y0, sy)..to(ay.max(by), y0, sy, ROWS) {
                let y = y0 + (row as f64 + 0.5) * sy;
                for column in from(ax.min(bx), x0, sx)..to(ax.max(bx), x0, sx, COLUMNS) {
                    let x = x0 + (column as f64 + 0.5) * sx;
                    let t = (((x - ax) * dx + (y - ay) * dy) / length).clamp(0.0, 1.0);
                    if (x - ax - t * dx).hypot(y - ay - t * dy) <= radius {
                        marked[row * COLUMNS + column] = true;
                    }
                }
            }
        }
    }
    (0..WIDTH * HEIGHT)
        .map(|pixel| {
            let (x, y) = (pixel % WIDTH * FINE, pixel / WIDTH * FINE);
            let count: usize = (y..y + FINE)
                .map(|row| {
                    marked[row * COLUMNS + x..row * COLUMNS + x + FINE]
                        .iter()
                        .filter(|m| **m)
                        .count()
                })
                .sum();
            count as f32 / (FINE * FINE) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list_of_letters() {
        let yaml = "model:\n  charset_test: \"x\"\n  charset_train: \" \\\"\\\\あ\"\n";
        assert_eq!(letters(yaml), Some(vec![' ', '"', '\\', 'あ']));
    }

    #[test]
    fn cuts_long_writing_at_the_gap_near_the_middle() {
        let upright = |x: f64| vec![(x, 0.0), (x, 10.0)];
        let strokes: Vec<Stroke> = [0.0, 30.0, 40.0, 70.0, 90.0].map(upright).to_vec();
        let lefts = |most| -> Vec<f64> {
            parts(strokes.clone(), most)
                .iter()
                .map(|part| extent(part, |p| p.0).0)
                .collect()
        };
        assert_eq!(lefts(100.0), [0.0]);
        assert_eq!(lefts(60.0), [0.0, 70.0]);
    }

    #[test]
    fn draws_the_writing_over_the_whole_picture() {
        // Level across the middle of its height
        let ink = draw(&[vec![(0.0, 50.0), (200.0, 50.0)]], 0.0, 100.0);
        let row = |y: usize| ink[y * WIDTH + WIDTH / 2];
        assert!(row(HEIGHT / 2) > 0.4 || row(HEIGHT / 2 - 1) > 0.4);
        assert_eq!((row(0), row(HEIGHT - 1)), (0.0, 0.0));
        // White at the sides, as wide as the margin
        assert_eq!(ink[HEIGHT / 2 * WIDTH], 0.0);
    }
}
