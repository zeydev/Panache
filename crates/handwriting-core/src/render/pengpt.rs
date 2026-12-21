//! Fork: PenGPT stroke bank for prose words.
//!
//! The bank maps a surface word (with trailing punctuation as written)
//! to real PenGPT stroke polylines in pen units, plus advance width in
//! the same units. `Glyphs` intercepts Latin prose words and draws
//! them through the existing round-nib stroke rasterizer, so Panache
//! keeps its ruling projection, pagination, and ink finish while the
//! handwriting is Zachary's actual PenGPT strokes.
//!
//! Pen-unit -> pixel mapping: coordinate `u` maps to `u * size * K`
//! where K calibrates pen x-height (~0.12 units) to font_size pixels.
//! With font_size 34 and K chosen so x-height lands at ~0.55 * size,
//! K = 0.55 / 0.12 ~= 4.6. Callers may tune via `scale` in the bank.

use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct PengptWord {
    /// Stroke polylines in pen units, absolute (already sheared).
    pub strokes: Vec<Vec<(f32, f32)>>,
    /// Ink-box width in pen units (x1 - x0).
    pub advance: f32,
    /// Ink-box left edge in pen units.
    pub x0: f32,
    /// Ink-box top edge in pen units (min y).
    pub y0: f32,
    /// Baseline y in pen units (0 in PenGPT write space).
    pub baseline_y: f32,
    /// Deepest ink y in pen units (descender/comma depth, > baseline).
    pub y1: f32,
}

#[derive(Debug, Clone, Default)]
pub struct PengptBank {
    pub words: HashMap<String, PengptWord>,
    /// Pen-unit scale factor per font_size pixel.
    pub k: f32,
}

impl PengptBank {
    pub fn load<P: AsRef<Path>>(path: P) -> crate::Result<Self> {
        let text = std::fs::read_to_string(path).map_err(|e| {
            crate::Error::new("pengpt_bank", format!("read bank: {e}"))
        })?;
        Self::from_json(&text)
    }

    pub fn from_json(text: &str) -> crate::Result<Self> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| {
            crate::Error::new("pengpt_bank", format!("parse bank: {e}"))
        })?;
        let obj = v.as_object().ok_or_else(|| {
            crate::Error::new("pengpt_bank", "bank root is not an object")
        })?;
        let mut words = HashMap::new();
        for (_key, entry) in obj {
            let Some(word) = entry.get("word").and_then(|w| w.as_str()) else {
                continue;
            };
            let Some(strokes_v) = entry.get("strokes").and_then(|s| s.as_array()) else {
                continue;
            };
            let mut strokes: Vec<Vec<(f32, f32)>> = Vec::new();
            for poly in strokes_v {
                let Some(pts) = poly.as_array() else { continue };
                let mut line = Vec::new();
                for pt in pts {
                    let arr = pt.as_array();
                    if let Some(arr) = arr {
                        if arr.len() >= 2 {
                            line.push((
                                arr[0].as_f64().unwrap_or(0.0) as f32,
                                arr[1].as_f64().unwrap_or(0.0) as f32,
                            ));
                        }
                    }
                }
                if line.len() >= 2 {
                    strokes.push(line);
                } else if line.len() == 1 {
                    // single-point tap: duplicate with tiny offset so the
                    // round-nib rasterizer draws a dot of nib width
                    let (x, y) = line[0];
                    strokes.push(vec![(x, y), (x + 0.01, y)]);
                }
            }
            let advance = entry
                .get("advance")
                .and_then(|a| a.as_f64())
                .unwrap_or(0.0) as f32;
            let x0 = entry.get("x0").and_then(|a| a.as_f64()).unwrap_or(0.0) as f32;
            let y0 = entry.get("y0").and_then(|a| a.as_f64()).unwrap_or(0.0) as f32;
            let baseline_y = entry
                .get("baseline_y")
                .and_then(|a| a.as_f64())
                .unwrap_or(0.0) as f32;
            let y1 = entry.get("y1").and_then(|a| a.as_f64()).unwrap_or(0.0) as f32;
            words.insert(
                word.to_string(),
                PengptWord {
                    strokes,
                    advance,
                    x0,
                    y0,
                    baseline_y,
                    y1,
                },
            );
        }
        if words.is_empty() {
            return Err(crate::Error::new(
                "pengpt_bank",
                "bank contains no usable words",
            ));
        }
        Ok(Self { words, k: 5.0 })
    }

    pub fn get(&self, word: &str) -> Option<&PengptWord> {
        self.words.get(word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bank_parses_minimal_word() {
        let json = r#"{"The#0":{"word":"The","strokes":[[[0,0],[0.1,-0.1]]],"advance":0.3,"x0":0.0,"y0":-0.15,"baseline_y":0.0}}"#;
        let bank = PengptBank::from_json(json).unwrap();
        let w = bank.get("The").unwrap();
        assert_eq!(w.strokes.len(), 1);
        assert!((w.advance - 0.3).abs() < 1e-6);
    }
}
