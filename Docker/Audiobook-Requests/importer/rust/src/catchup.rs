//! Catch-up of books never matched (no ASIN): an Audible edition counts as certain only when it is the same book (title + author,
//! the library check's rule), in the same language, read by our narrator (when we know one), abridged or not like our copy, as long as our copy
//! (±1 %, narrator unknown ±0.5 %, at least ±3 min), and all such editions are one recording. Everything else is uncertain and listed for the owner, never guessed.
use crate::fields::{self, Plan};
use crate::owned::{same_book, search_title, Wanted};
use crate::ranking::norm_name;
use crate::util::str_of;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

pub const TOLERANCE_SHARE: f64 = 0.01;
pub const TOLERANCE_SHARE_UNKNOWN: f64 = 0.005;
pub const TOLERANCE_MIN_S: f64 = 180.0;

fn meta(item: &Value) -> &Value {
    item.pointer("/media/metadata").unwrap_or(&Value::Null)
}

fn split_names(s: Option<&str>) -> Vec<String> {
    s.unwrap_or("").split(", ").map(str::trim).filter(|n| !n.is_empty()).map(String::from).collect()
}

pub fn item_narrators(item: &Value) -> Vec<String> {
    split_names(str_of(meta(item).get("narratorName")))
}

pub fn item_duration(item: &Value) -> f64 {
    item.pointer("/media/duration").and_then(Value::as_f64).unwrap_or(0.0)
}

/// Same length: our narrator known 1 %, unknown 0.5 % (the length is then the only proof), at least 3 minutes either way.
pub fn same_length(ours_s: f64, audible_min: f64, narrator_known: bool) -> bool {
    let share = if narrator_known { TOLERANCE_SHARE } else { TOLERANCE_SHARE_UNKNOWN };
    ours_s > 0.0 && audible_min > 0.0 && (audible_min * 60.0 - ours_s).abs() <= (ours_s * share).max(TOLERANCE_MIN_S)
}

/// Abridged or not, as Audible's format_type says ("abridged") and ABS's abridged flag.
pub fn abridged_product(p: &Value) -> bool {
    str_of(p.get("format_type")).is_some_and(|f| f.eq_ignore_ascii_case("abridged"))
}

pub fn abridged_item(item: &Value) -> bool {
    meta(item).get("abridged").and_then(Value::as_bool).unwrap_or(false)
}

/// Separate recordings: another narrator, or the same narrator more than 2 minutes apart (the same recording in two regions differs by a minute at most).
pub fn recordings(products: &[&Value]) -> usize {
    let mut keyed: Vec<(BTreeSet<String>, f64)> = products.iter().map(|p| (people_key(&product_narrators(p)), runtime(p))).collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut count = 0;
    let mut last: Option<&(BTreeSet<String>, f64)> = None;
    for k in &keyed {
        if !last.is_some_and(|l| l.0 == k.0 && k.1 - l.1 <= 2.0) {
            count += 1;
        }
        last = Some(k);
    }
    count
}

fn product_narrators(p: &Value) -> Vec<String> {
    crate::ranking::names(p.get("narrators"))
}

fn people_key(names: &[String]) -> BTreeSet<String> {
    names.iter().map(|n| norm_name(n)).filter(|n| !n.is_empty()).collect()
}

/// Publisher names vary ("Orion Publishing Group Limited", "Orion"): case, punctuation and company words ignored.
pub fn publisher_key(p: &str) -> String {
    const NOISE: [&str; 12] = ["limited", "ltd", "llc", "inc", "gmbh", "publishing", "publishers", "group", "digital", "audio", "audiobooks", "books"];
    p.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|w| !w.is_empty() && !NOISE.contains(&w.as_str())).collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Certain { region: String, product: Value },
    Uncertain { reason: String, closest: Option<Value> },
}

pub fn runtime(p: &Value) -> f64 {
    p.get("runtime_length_min").and_then(Value::as_f64).unwrap_or(0.0)
}

/// The decision for one ABS item (minified listing) of library language `lang` over Audible search results (region, product).
pub fn decide(item: &Value, lang: &str, found: &[(String, Value)]) -> Verdict {
    let abridged = abridged_item(item);
    let books: Vec<&(String, Value)> = found
        .iter()
        .filter(|(_, p)| abridged_product(p) == abridged && Wanted::from_product(p).is_some_and(|w| w.language == lang && same_book(&w, item)))
        .collect();
    let Some(first) = books.first() else {
        return Verdict::Uncertain { reason: format!("no {} Audible edition with this title and author", if abridged { "abridged" } else { "unabridged" }), closest: None };
    };
    let ours = people_key(&item_narrators(item));
    let read: Vec<&&(String, Value)> = books.iter().filter(|(_, p)| ours.is_empty() || !ours.is_disjoint(&people_key(&product_narrators(p)))).collect();
    let Some(read_first) = read.first() else {
        let theirs: Vec<String> = books.iter().flat_map(|(_, p)| product_narrators(p)).collect::<BTreeSet<_>>().into_iter().collect();
        return Verdict::Uncertain { reason: format!("Audible editions read by {}, ours by {}", theirs.join(" / "), item_narrators(item).join(", ")), closest: Some(first.1.clone()) };
    };
    let duration = item_duration(item);
    let fit: Vec<&&&(String, Value)> = read.iter().filter(|(_, p)| same_length(duration, runtime(p), !ours.is_empty())).collect();
    if fit.is_empty() {
        let lengths: Vec<String> = read.iter().map(|(_, p)| format!("{} min", runtime(p))).collect();
        return Verdict::Uncertain { reason: format!("length differs: ours {} min, Audible {}", (duration / 60.0).round(), lengths.join(" / ")), closest: Some(read_first.1.clone()) };
    }
    let n = recordings(&fit.iter().map(|f| &f.1).collect::<Vec<_>>());
    if n > 1 {
        return Verdict::Uncertain { reason: format!("{n} Audible recordings of this length"), closest: Some(fit[0].1.clone()) };
    }
    let ours_pub = publisher_key(str_of(meta(item).get("publisher")).unwrap_or(""));
    let pick = fit.iter().find(|(_, p)| !ours_pub.is_empty() && publisher_key(str_of(p.get("publisher_name")).unwrap_or("")) == ours_pub).unwrap_or(&fit[0]);
    Verdict::Certain { region: pick.0.clone(), product: pick.1.clone() }
}

/// The item's fields as the snapshot compares them, from the minified listing (names as "A, B" strings there).
/// The series of an item from ABS's "Name #n, Other #m" string, given the names of the series it belongs to (names may contain ", ").
pub fn parse_series(series_name: &str, names: &[String]) -> Vec<(String, Option<String>)> {
    let mut found: Vec<(usize, String, Option<String>)> = vec![];
    for name in names {
        let Some(at) = series_name.find(name.as_str()) else { continue };
        let rest = &series_name[at + name.len()..];
        let seq = rest.strip_prefix(" #").map(|r| r.split(", ").next().unwrap_or("").trim().to_string()).filter(|q| !q.is_empty());
        found.push((at, name.clone(), seq));
    }
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|(_, n, q)| (n, q)).collect()
}

pub fn current_fields(item: &Value, series: &[(String, Option<String>)]) -> Map<String, Value> {
    let m = meta(item);

    let full = json!({"media": {"tags": item.pointer("/media/tags").cloned().unwrap_or(json!([])), "metadata": {
        "title": m.get("title"), "subtitle": m.get("subtitle"), "authors": split_names(str_of(m.get("authorName"))), "narrators": item_narrators(item),
        "series": series.iter().map(|(n, q)| json!({"name": n, "sequence": q})).collect::<Vec<_>>(), "publishedYear": m.get("publishedYear"), "publisher": m.get("publisher"),
        "language": m.get("language"), "genres": m.get("genres"), "description": m.get("description"), "isbn": m.get("isbn"), "asin": m.get("asin")}}});
    let cover = if item.pointer("/media/coverPath").is_some_and(|c| !fields::is_empty(c)) { "set" } else { "" };
    fields::snapshot(&full, cover)
}

/// The fields an Audible product would give, in the snapshot's form (series as "Name #n", like ABS shows them).
pub fn proposed_fields(p: &Value) -> Map<String, Value> {
    let series: Vec<Value> = p.get("series").and_then(Value::as_array).into_iter().flatten().map(|s| json!({"name": s.get("title"), "sequence": s.get("sequence")})).collect();
    let language = str_of(p.get("language")).map(|l| {
        let mut c = l.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    });
    let year = str_of(p.get("release_date")).and_then(|d| d.get(..4)).map(String::from);
    let genres: Vec<Value> = p.get("category_ladders").and_then(Value::as_array).into_iter().flatten()
        .filter_map(|l| l.pointer("/ladder/0/name").cloned()).collect::<Vec<_>>();
    let full = json!({"media": {"metadata": {"title": p.get("title"), "subtitle": p.get("subtitle"), "authors": p.get("authors"), "narrators": p.get("narrators"),
        "series": series, "publishedYear": year, "publisher": p.get("publisher_name"), "language": language, "genres": genres,
        "description": p.get("publisher_summary"), "asin": p.get("asin")}}});
    let mut out = fields::snapshot(&full, if p.get("product_images").is_some_and(|i| !fields::is_empty(i)) { "audible" } else { "" });
    let mut seen = std::collections::HashSet::new();
    if let Some(Value::Array(g)) = out.get_mut("genres") {
        g.retain(|x| seen.insert(x.clone()));
    }
    out
}

/// A catch-up write never replaces a value: books without an earlier match have no record of what was changed by hand.
pub fn catch_up_plan(item: &Value, series: &[(String, Option<String>)], product: &Value) -> Plan {
    fields::plan(&current_fields(item, series), None, &proposed_fields(product))
}

/// ABS's own match for a certain book: this ASIN, empty fields filled, nothing overwritten, cover kept.
pub fn match_body(region: &str, asin: &str) -> Value {
    json!({"provider": crate::clients::provider(Some(region)).0, "asin": asin, "overrideCover": false, "overrideDetails": false})
}

/// The Audible search for an item: its title without edition marks and its first author.
pub fn search_query(item: &Value) -> (String, String) {
    let m = meta(item);
    (search_title(str_of(m.get("title")).unwrap_or("")), split_names(str_of(m.get("authorName"))).into_iter().next().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(title: &str, author: &str, narrator: &str, minutes: f64, publisher: &str) -> Value {
        json!({"id": "li", "media": {"duration": minutes * 60.0, "coverPath": "/audiobooks/EN/x/cover.jpg", "tags": [],
            "metadata": {"title": title, "subtitle": null, "authorName": author, "narratorName": narrator, "seriesName": "", "publisher": publisher,
                         "language": "English", "genres": [], "description": "", "publishedYear": null, "isbn": null, "asin": null}}})
    }

    fn product(asin: &str, title: &str, author: &str, narrators: &[&str], minutes: f64, publisher: &str, language: &str) -> Value {
        json!({"asin": asin, "title": title, "authors": [{"name": author}], "narrators": narrators.iter().map(|n| json!({"name": n})).collect::<Vec<_>>(),
               "runtime_length_min": minutes, "publisher_name": publisher, "language": language, "format_type": "unabridged",
               "release_date": "2010-05-01", "publisher_summary": "<p>Text</p>", "series": [{"title": "Jack Reacher", "sequence": "15"}],
               "category_ladders": [{"ladder": [{"name": "Mystery, Thriller & Suspense"}, {"name": "Thriller"}]}], "product_images": {"500": "https://m.media-amazon.com/x.jpg"}})
    }

    fn certain_asin(v: &Verdict) -> Option<String> {
        match v {
            Verdict::Certain { product, .. } => str_of(product.get("asin")).map(String::from),
            Verdict::Uncertain { .. } => None,
        }
    }

    #[test]
    fn length_tolerance() {
        assert!(same_length(600.0 * 60.0, 606.0, true), "our narrator: 1 %");
        assert!(!same_length(600.0 * 60.0, 607.0, true));
        assert!(same_length(60.0 * 60.0, 63.0, true), "short books: at least 3 minutes");
        assert!(!same_length(60.0 * 60.0, 64.0, true));
        assert!(same_length(1653.0 * 60.0, 1645.0, false), "narrator unknown: 0.5 %");
        assert!(!same_length(1653.0 * 60.0, 1627.0, false), "Without Remorse: 26 min off on 27 h is not the same length");
        assert!(!same_length(0.0, 60.0, true));
        assert!(!same_length(3600.0, 0.0, false));
    }

    #[test]
    fn an_abridged_edition_is_never_our_unabridged_copy() {
        let it = item("The Wee Free Men", "Terry Pratchett", "", 432.0, "");
        let mut abridged = product("B1", "The Wee Free Men", "Terry Pratchett", &["Tony Robinson"], 431.0, "Corgi", "english");
        abridged["format_type"] = json!("abridged");
        assert_eq!(certain_asin(&decide(&it, "EN", &[("com".to_string(), abridged)])), None);
    }

    #[test]
    fn same_narrator_two_recordings_is_uncertain() {
        let it = item("The Affair", "Lee Child", "Jeff Harding", 845.0, "");
        let found = vec![("com".to_string(), product("A1", "The Affair", "Lee Child", &["Jeff Harding"], 845.0, "Penguin", "english")),
                         ("co.uk".to_string(), product("A2", "The Affair", "Lee Child", &["Jeff Harding"], 838.0, "Transworld", "english")),
                         ("co.uk".to_string(), product("A3", "The Affair", "Lee Child", &["Jeff Harding"], 846.0, "Penguin", "english"))];
        match decide(&it, "EN", &found) {
            Verdict::Uncertain { reason, .. } => assert!(reason.contains("2 Audible recordings"), "{reason}"),
            v => panic!("{v:?}"),
        }
    }

    #[test]
    fn series_names_with_commas_stay_whole() {
        let names = vec!["Memory, Sorrow & Thorn".to_string()];
        assert_eq!(parse_series("Memory, Sorrow & Thorn #1", &names), [("Memory, Sorrow & Thorn".to_string(), Some("1".to_string()))]);
        let two = vec!["A, B".to_string(), "C".to_string()];
        assert_eq!(parse_series("A, B #2.5, C", &two), [("A, B".to_string(), Some("2.5".to_string())), ("C".to_string(), None)]);
        assert!(parse_series("", &[]).is_empty());
        let it = item("The Dragonbone Chair", "Tad Williams", "", 1.0, "");
        assert_eq!(current_fields(&it, &[("Memory, Sorrow & Thorn".into(), Some("1".into()))])["series"], json!(["Memory, Sorrow & Thorn #1"]));
    }

    #[test]
    fn publisher_names_vary() {
        assert_eq!(publisher_key("Orion Publishing Group Limited"), publisher_key("Orion"));
        assert_eq!(publisher_key("Penguin Audio "), "penguin");
        assert_ne!(publisher_key("Gollancz"), publisher_key("Orion"));
        assert_eq!(publisher_key(""), "");
    }

    #[test]
    fn same_book_narrator_and_length_is_certain() {
        let it = item("Worth Dying For", "Lee Child", "Jeff Harding", 827.0, "Transworld Digital");
        let found = vec![("com".to_string(), product("B1", "Worth Dying For", "Lee Child", &["Dick Hill"], 830.0, "Brilliance Audio", "english")),
                         ("co.uk".to_string(), product("B2", "Worth Dying For", "Lee Child", &["Jeff Harding"], 828.0, "Transworld Digital", "english"))];
        assert_eq!(certain_asin(&decide(&it, "EN", &found)).as_deref(), Some("B2"));
    }

    #[test]
    fn without_a_narrator_the_length_must_single_out_one_recording() {
        let it = item("Without Remorse", "Tom Clancy", "", 1653.0, "");
        let one = vec![("com".to_string(), product("B1", "Without Remorse", "Tom Clancy", &["Michael Prichard"], 1654.0, "Random House", "english")),
                       ("com".to_string(), product("B2", "Without Remorse", "Tom Clancy", &["J. Charles"], 400.0, "Brilliance", "english"))];
        assert_eq!(certain_asin(&decide(&it, "EN", &one)).as_deref(), Some("B1"));
        let two = vec![("com".to_string(), product("B1", "Without Remorse", "Tom Clancy", &["Michael Prichard"], 1655.0, "Random House", "english")),
                       ("co.uk".to_string(), product("B3", "Without Remorse", "Tom Clancy", &["Someone Else"], 1652.0, "Penguin", "english"))];
        match decide(&it, "EN", &two) {
            Verdict::Uncertain { reason, .. } => assert!(reason.contains("2 Audible recordings"), "{reason}"),
            v => panic!("{v:?}"),
        }
    }

    #[test]
    fn one_recording_in_two_regions_takes_our_publisher_else_the_first() {
        let it = item("The Affair", "Lee Child", "Jeff Harding", 845.0, "Penguin Audio");
        let found = vec![("com".to_string(), product("US1", "The Affair", "Lee Child", &["Jeff Harding"], 845.0, "Random House Audio", "english")),
                         ("co.uk".to_string(), product("UK1", "The Affair", "Lee Child", &["Jeff Harding"], 845.0, "Penguin Audio", "english"))];
        assert_eq!(certain_asin(&decide(&it, "EN", &found)).as_deref(), Some("UK1"));
        let it = item("The Affair", "Lee Child", "Jeff Harding", 845.0, "");
        assert_eq!(certain_asin(&decide(&it, "EN", &found)).as_deref(), Some("US1"));
    }

    #[test]
    fn everything_else_is_uncertain_with_a_reason() {
        let it = item("Mornings in Jenin", "Susan Abulhawa", "", 658.0, "");
        let other_length = vec![("com".to_string(), product("B0GZ8FCFD7", "Mornings in Jenin", "Susan Abulhawa", &["Suzanne Toren"], 726.0, "Simon & Schuster Audio", "english"))];
        let reason = |v: Verdict| match v {
            Verdict::Uncertain { reason, .. } => reason,
            v => panic!("{v:?}"),
        };
        assert!(reason(decide(&it, "EN", &other_length)).contains("length differs: ours 658 min"));
        let narr = item("Mornings in Jenin", "Susan Abulhawa", "Someone", 726.0, "");
        assert!(reason(decide(&narr, "EN", &other_length)).contains("read by Suzanne Toren, ours by Someone"));
        assert!(reason(decide(&it, "EN", &[])).contains("Audible edition with this title and author"));
        let other_author = vec![("com".to_string(), product("B9", "Mornings in Jenin", "Somebody Else", &["Suzanne Toren"], 658.0, "X", "english"))];
        assert!(reason(decide(&it, "EN", &other_author)).contains("Audible edition with this title and author"));
        let german = vec![("de".to_string(), product("B8", "Mornings in Jenin", "Susan Abulhawa", &["Suzanne Toren"], 658.0, "X", "german"))];
        assert!(reason(decide(&it, "EN", &german)).contains("Audible edition with this title and author"));
        let no_runtime = vec![("com".to_string(), product("B7", "Mornings in Jenin", "Susan Abulhawa", &["Suzanne Toren"], 0.0, "X", "english"))];
        assert!(reason(decide(&it, "EN", &no_runtime)).contains("length differs"));
    }

    #[test]
    fn catch_up_fills_empty_fields_and_keeps_the_rest() {
        let it = item("Worth Dying For", "Lee Child", "Jeff Harding", 827.0, "Transworld Digital");
        let p = product("B2", "Worth Dying For", "Lee Child", &["Jeff Harding"], 828.0, "Penguin", "english");
        let plan = catch_up_plan(&it, &[], &p);
        assert_eq!(plan.fill, ["series", "publishedYear", "genres", "description", "asin"]);
        assert!(plan.replace.is_empty());
        assert_eq!(plan.kept, ["publisher", "cover"]);
        assert_eq!(proposed_fields(&p)["genres"], json!(["Mystery, Thriller & Suspense"]));
        assert_eq!(proposed_fields(&p)["language"], json!("English"));
    }

    #[test]
    fn apply_is_abs_match_without_overrides() {
        assert_eq!(match_body("co.uk", "B2"), json!({"provider": "audible.uk", "asin": "B2", "overrideCover": false, "overrideDetails": false}));
        assert_eq!(search_query(&item("Life of Pi (Unabridged)", "Yann Martel, X", "", 1.0, "")), ("Life of Pi".to_string(), "Yann Martel".to_string()));
    }
}
