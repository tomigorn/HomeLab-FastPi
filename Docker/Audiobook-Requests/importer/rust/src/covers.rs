//! Series covers: a series' line is the publisher most of its other volumes come from (each publisher has its own cover design).
//! A volume from another publisher gets the cover of the same book's edition in that line; when there is none, the available cover most
//! similar to the line's covers (colour layout + shape), and only when that is clearly closer than its own.
use crate::catchup::publisher_key;
use crate::owned::{same_book, Wanted};
use crate::ranking::norm_name;
use image::imageops::{self, FilterType};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Features {
    grid: [f32; 48],
    hash: u64,
}

/// Colour layout (4×4 cells, mean RGB) and a difference hash (9×8 grey) of a cover; None when the bytes are no image.
pub fn features(bytes: &[u8]) -> Option<Features> {
    let img = image::load_from_memory(bytes).ok()?;
    let small = imageops::thumbnail(&img.to_rgb8(), 4, 4);
    let mut grid = [0f32; 48];
    for (i, p) in small.pixels().enumerate().take(16) {
        for c in 0..3 {
            grid[i * 3 + c] = f32::from(p[c]);
        }
    }
    let grey = imageops::resize(&img.to_luma8(), 9, 8, FilterType::Triangle);
    let mut hash = 0u64;
    for y in 0..8 {
        for x in 0..8 {
            hash = (hash << 1) | u64::from(grey.get_pixel(x, y)[0] > grey.get_pixel(x + 1, y)[0]);
        }
    }
    Some(Features { grid, hash })
}

/// 0 = same picture, 1 = nothing alike: half colour layout, half shape.
pub fn distance(a: &Features, b: &Features) -> f64 {
    let colour = a.grid.iter().zip(&b.grid).map(|(x, y)| f64::from((x - y).abs())).sum::<f64>() / (48.0 * 255.0);
    let shape = f64::from((a.hash ^ b.hash).count_ones()) / 64.0;
    0.5 * colour + 0.5 * shape
}

fn mean_distance(f: &Features, line: &[Features]) -> f64 {
    line.iter().map(|l| distance(f, l)).sum::<f64>() / line.len() as f64
}

/// The series line: the publisher (key) of most other volumes; a tie goes to the publisher of the lowest volume number. None without publishers.
pub fn series_line(volumes: &[(String, f64)]) -> Option<String> {
    let mut count: HashMap<String, (usize, f64)> = HashMap::new();
    for (publisher, seq) in volumes {
        let key = publisher_key(publisher);
        if key.is_empty() {
            continue;
        }
        let e = count.entry(key).or_insert((0, f64::INFINITY));
        e.0 += 1;
        e.1 = e.1.min(*seq);
    }
    count.into_iter().max_by(|a, b| a.1 .0.cmp(&b.1 .0).then(b.1 .1.total_cmp(&a.1 .1))).map(|(k, _)| k)
}

/// A cover must be clearly closer to the line than the volume's own (distance at least this much smaller): near-equal is noise.
pub const MARGIN: f64 = 0.05;

#[derive(Clone, Debug)]
pub struct Candidate {
    pub asin: String,
    pub publisher: String,
    pub url: String,
    pub big: String,
    pub ours_narrator: bool,
    pub features: Option<Features>,
}

/// Other Audible editions whose cover may stand in for ours: the same book (title + author), language and format (abridged or not), not our
/// own ASIN, with a cover image on Amazon's image host (`AUDIBLE_IMAGES`); `ours_narrator` when read by our narrator.
pub fn candidates(item: &Value, lang: &str, products: &[Value], image_host: &str) -> Vec<Candidate> {
    let m = item.pointer("/media/metadata").unwrap_or(&Value::Null);
    let own_asin = m.get("asin").and_then(Value::as_str).unwrap_or("");
    let ours: Vec<String> = m.get("narratorName").and_then(Value::as_str).unwrap_or("").split(", ").map(norm_name).filter(|n| !n.is_empty()).collect();
    let abridged = crate::catchup::abridged_item(item);
    let amazon = |u: &str| !image_host.is_empty() && u.starts_with(image_host);
    let mut out: Vec<Candidate> = vec![];
    for p in products {
        let asin = p.get("asin").and_then(Value::as_str).unwrap_or("").to_string();
        let same = Wanted::from_product(p).is_some_and(|w| w.language == lang && same_book(&w, item));
        let Some(small) = p.pointer("/product_images/500").and_then(Value::as_str).filter(|u| amazon(u)) else { continue };
        if !same || crate::catchup::abridged_product(p) != abridged || asin.is_empty() || asin == own_asin || out.iter().any(|c| c.asin == asin) {
            continue;
        }
        let big = p.pointer("/product_images/1024").and_then(Value::as_str).filter(|u| amazon(u)).unwrap_or(small).to_string();
        let ours_narrator = crate::ranking::names(p.get("narrators")).iter().any(|n| ours.contains(&norm_name(n)));
        out.push(Candidate { asin, publisher: p.get("publisher_name").and_then(Value::as_str).unwrap_or("").to_string(), url: small.to_string(), big, ours_narrator, features: None });
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Keep(String),
    Switch { index: usize, reason: String },
}

/// The cover for one volume: `own` = its publisher and cover features, `line_covers` = covers of the other volumes in the line,
/// `candidates` = other Audible editions of the same book (same language).
pub fn choose(own_publisher: &str, own: Option<&Features>, line: Option<&str>, line_covers: &[Features], candidates: &[Candidate]) -> Choice {
    let Some(line) = line else { return Choice::Keep("no series line: the other volumes have no publisher".into()) };
    if publisher_key(own_publisher) == line {
        return Choice::Keep(format!("fits the series line ({line})"));
    }
    let scored = |c: &Candidate| c.features.as_ref().map(|f| if line_covers.is_empty() { 0.0 } else { mean_distance(f, line_covers) });
    // our narrator's editions first: the cover then also names the right reader
    let narrated = candidates.iter().any(|c| c.ours_narrator && c.features.is_some());
    let pool = |c: &Candidate| !narrated || c.ours_narrator;
    let same_line = candidates
        .iter()
        .enumerate()
        .filter(|(_, c)| publisher_key(&c.publisher) == line && pool(c))
        .filter_map(|(i, c)| scored(c).map(|d| (i, d)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let same_line = same_line.or_else(|| {
        candidates.iter().enumerate().filter(|(_, c)| publisher_key(&c.publisher) == line).filter_map(|(i, c)| scored(c).map(|d| (i, d))).min_by(|a, b| a.1.total_cmp(&b.1))
    });
    if let Some((index, _)) = same_line {
        return Choice::Switch { index, reason: format!("edition of the series line ({line})") };
    }
    if line_covers.is_empty() {
        return Choice::Keep("no edition of the series line, and no line cover to compare with".into());
    }
    let own_d = own.map(|f| mean_distance(f, line_covers)).unwrap_or(f64::INFINITY);
    let best = candidates.iter().enumerate().filter_map(|(i, c)| c.features.as_ref().map(|f| (i, mean_distance(f, line_covers)))).min_by(|a, b| a.1.total_cmp(&b.1));
    match best {
        Some((index, d)) if d + MARGIN < own_d => Choice::Switch { index, reason: format!("most similar to the series line ({d:.2} vs own {own_d:.2})") },
        _ => Choice::Keep("own cover is already the most similar".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    /// A test cover: background colour with a block of another colour at the top (left or right half).
    fn cover(bg: [u8; 3], block: [u8; 3], left: bool) -> Vec<u8> {
        let img = ImageBuffer::from_fn(60, 90, |x, y| if y < 30 && (x < 30) == left { Rgb(block) } else { Rgb(bg) });
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn f(bg: [u8; 3], block: [u8; 3], left: bool) -> Features {
        features(&cover(bg, block, left)).unwrap()
    }

    fn cand(asin: &str, publisher: &str, feat: Option<Features>) -> Candidate {
        Candidate { asin: asin.into(), publisher: publisher.into(), url: format!("https://m.media-amazon.com/{asin}.jpg"), big: String::new(), ours_narrator: false, features: feat }
    }

    fn item(title: &str, author: &str, narrator: &str, abridged: bool, asin: &str) -> Value {
        serde_json::json!({"id": "li", "media": {"metadata": {"title": title, "authorName": author, "narratorName": narrator, "abridged": abridged, "asin": asin, "language": "English"}}})
    }

    fn product(asin: &str, title: &str, author: &str, narrator: &str, format: &str, publisher: &str) -> Value {
        serde_json::json!({"asin": asin, "title": title, "authors": [{"name": author}], "narrators": [{"name": narrator}], "format_type": format, "language": "english",
            "publisher_name": publisher, "product_images": {"500": format!("https://m.media-amazon.com/images/I/{asin}._SL500_.jpg"), "1024": format!("https://m.media-amazon.com/images/I/{asin}._SL1024_.jpg")}})
    }

    #[test]
    fn worth_dying_for_never_gets_the_abridged_penguin_cover() {
        let ours = item("Worth Dying For", "Lee Child", "Jeff Harding", false, "B004EJXLV8");
        let found = vec![product("B004EXJ5GE", "Worth Dying For", "Lee Child", "Kerry Shale", "abridged", "Penguin Audio"),
                         product("B004EJXLV8", "Worth Dying For", "Lee Child", "Jeff Harding", "unabridged", "Transworld Digital"),
                         product("U1", "Worth Dying For", "Lee Child", "Dick Hill", "unabridged", "Penguin Audio"),
                         product("U2", "Worth Dying For", "Lee Child", "Jeff Harding", "unabridged", "Penguin Audio"),
                         product("X", "Worth Dying For", "Somebody", "Jeff Harding", "unabridged", "Penguin Audio")];
        let c = candidates(&ours, "EN", &found, "https://m.media-amazon.com/");
        assert_eq!(c.iter().map(|c| c.asin.as_str()).collect::<Vec<_>>(), ["U1", "U2"]);
        assert_eq!(c.iter().map(|c| c.ours_narrator).collect::<Vec<_>>(), [false, true]);
        assert_eq!(c[1].big, "https://m.media-amazon.com/images/I/U2._SL1024_.jpg");
        let line = vec![f([200, 20, 20], [250, 250, 250], true)];
        let mut scored = c.clone();
        scored[0].features = Some(f([200, 20, 20], [250, 250, 250], true));
        scored[1].features = Some(f([20, 200, 20], [0, 0, 0], false));
        assert!(matches!(choose("Transworld Digital", None, Some("penguin"), &line, &scored), Choice::Switch { index: 1, .. }), "our narrator's line edition first");
    }

    #[test]
    fn the_wee_free_men_never_gets_the_abridged_cover() {
        let ours = item("The Wee Free Men", "Terry Pratchett", "", false, "");
        let found = vec![product("B004EXEWAS", "The Wee Free Men", "Terry Pratchett", "Tony Robinson", "abridged", "Penguin Audio")];
        assert!(candidates(&ours, "EN", &found, "https://m.media-amazon.com/").is_empty());
    }

    #[test]
    fn covers_only_from_amazons_image_host() {
        let ours = item("T", "A", "", false, "");
        let mut p = product("B1", "T", "A", "N", "unabridged", "P");
        p["product_images"] = serde_json::json!({"500": "http://10.0.0.1/x.jpg"});
        assert!(candidates(&ours, "EN", &[p], "https://m.media-amazon.com/").is_empty());
    }

    #[test]
    fn similar_covers_are_closer() {
        let red = f([200, 20, 20], [250, 250, 250], true);
        assert_eq!(distance(&red, &red), 0.0);
        let red_right = f([200, 20, 20], [250, 250, 250], false);
        let blue = f([20, 20, 200], [0, 0, 0], false);
        assert!(distance(&red, &red_right) < distance(&red, &blue));
        assert!(distance(&red, &blue) <= 1.0);
        assert!(features(b"not an image").is_none());
    }

    #[test]
    fn line_is_the_majority_publisher_ties_to_the_first_volume() {
        let v = |p: &str, s: f64| (p.to_string(), s);
        assert_eq!(series_line(&[v("Penguin Audio", 1.0), v("Transworld Digital", 2.0), v("Penguin", 3.0)]).as_deref(), Some("penguin"));
        assert_eq!(series_line(&[v("Orion", 2.0), v("Gollancz", 1.0)]).as_deref(), Some("gollancz"));
        assert_eq!(series_line(&[v("", 1.0)]), None);
        assert_eq!(series_line(&[]), None);
    }

    #[test]
    fn a_volume_of_the_line_keeps_its_cover() {
        let c = choose("Penguin Audio", None, Some("penguin"), &[], &[cand("B1", "Transworld", None)]);
        assert!(matches!(c, Choice::Keep(r) if r.contains("fits")));
        assert!(matches!(choose("X", None, None, &[], &[]), Choice::Keep(r) if r.contains("no series line")));
    }

    #[test]
    fn a_misfit_takes_the_lines_edition_of_the_same_book() {
        let line = vec![f([200, 20, 20], [250, 250, 250], true)];
        let cands = vec![cand("B1", "Brilliance Audio", Some(f([200, 20, 20], [250, 250, 250], true))), cand("B2", "Penguin Audio", Some(f([20, 200, 20], [0, 0, 0], false)))];
        assert_eq!(choose("Transworld Digital", None, Some("penguin"), &line, &cands), Choice::Switch { index: 1, reason: "edition of the series line (penguin)".into() });
    }

    #[test]
    fn without_a_line_edition_the_most_similar_cover_wins_only_when_closer_than_its_own() {
        let line = vec![f([200, 20, 20], [250, 250, 250], true), f([190, 30, 30], [240, 240, 240], true)];
        let own_far = f([20, 20, 200], [0, 0, 0], false);
        let cands = vec![cand("B1", "Brilliance", Some(f([30, 200, 30], [0, 0, 0], false))), cand("B2", "Recorded Books", Some(f([195, 25, 25], [245, 245, 245], true))), cand("B3", "Tantor", None)];
        assert!(matches!(choose("Transworld", Some(&own_far), Some("penguin"), &line, &cands), Choice::Switch { index: 1, .. }));
        let own_close = f([200, 20, 20], [250, 250, 250], true);
        assert!(matches!(choose("Transworld", Some(&own_close), Some("penguin"), &line, &cands), Choice::Keep(r) if r.contains("already the most similar")));
        assert!(matches!(choose("Transworld", Some(&own_far), Some("penguin"), &[], &cands), Choice::Keep(r) if r.contains("no line cover")));
        let own_near = f([180, 40, 40], [250, 250, 250], true);
        assert!(matches!(choose("Transworld", Some(&own_near), Some("penguin"), &line, &cands), Choice::Keep(_)), "a hair closer is no reason to switch");
    }
}
