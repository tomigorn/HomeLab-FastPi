//! Library check before a request (books-proxy page badge and request block): is this book already in Audiobookshelf in the same language.
//! Same book = same ASIN, same ISBN, or the same title (subtitle, "(Unabridged)"/"(Ungekürzt)" and a series prefix ignored) plus one matching author.
//! Other narrators and editions count as the same book; only an abridged copy does not block an unabridged request (owner 2026-12-16).
use crate::library::{can_see, ItemsByLib, ABS_PUBLIC};
use crate::ranking::{norm_name, prefs_from_product};
use crate::util::{parse_qs, str_of, truthy};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::LazyLock;

pub const ADMIN_GROUP: &str = "streaming-admins";
pub const LIBRARY_PAGE: &str = "/_hg/library/?q=";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wanted {
    pub asin: Option<String>,
    pub isbn: Option<String>,
    pub title: String,
    pub subtitle: Option<String>,
    pub series: Vec<String>,
    pub authors: Vec<String>,
    pub language: String,
    pub unabridged: bool,
}

fn non_empty(v: Option<&Value>) -> Option<String> {
    str_of(v).map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

impl Wanted {
    /// The Audible edition behind an ASIN (ABR's search results and requests are Audible products).
    pub fn from_product(p: &Value) -> Option<Wanted> {
        let title = non_empty(p.get("title"))?;
        let prefs = prefs_from_product(Some(p));
        let series = p.get("series").and_then(Value::as_array).map(|a| a.iter().filter_map(|s| non_empty(s.get("title"))).collect()).unwrap_or_default();
        Some(Wanted {
            asin: non_empty(p.get("asin")),
            isbn: non_empty(p.get("isbn")),
            title,
            subtitle: non_empty(p.get("subtitle")),
            series,
            authors: prefs.authors,
            language: prefs.language,
            unabridged: prefs.unabridged,
        })
    }

    /// A manual request (title + comma-separated authors): no edition, so the release policy's defaults, English and unabridged.
    pub fn manual(title: &str, subtitle: Option<&str>, authors: &str) -> Wanted {
        Wanted {
            title: title.trim().to_string(),
            subtitle: subtitle.map(str::trim).filter(|s| !s.is_empty()).map(String::from),
            authors: authors.split(',').map(str::trim).filter(|a| !a.is_empty()).map(String::from).collect(),
            language: "EN".to_string(),
            unabridged: true,
            ..Wanted::default()
        }
    }
}

fn meta(it: &Value) -> &Value {
    it.get("media").and_then(|m| m.get("metadata")).unwrap_or(&Value::Null)
}

fn language_code(name: &str) -> Option<&'static str> {
    let n = name.trim().to_lowercase();
    if n.is_empty() {
        return None;
    }
    Some(match n.as_str() {
        "en" | "eng" | "english" | "englisch" => "EN",
        "de" | "deu" | "ger" | "german" | "deutsch" => "DE",
        _ => "Other",
    })
}

/// The item's own language field, else its library: folder EN / DE / Other, else "[EN]" / "[DE]" in the library's name.
pub fn item_language(it: &Value, libs: &[Value]) -> String {
    if let Some(code) = str_of(meta(it).get("language")).and_then(language_code) {
        return code.to_string();
    }
    let lib = libs.iter().find(|l| l.get("id").is_some_and(|id| Some(id) == it.get("libraryId")));
    let folder = lib
        .and_then(|l| l.get("folders"))
        .and_then(Value::as_array)
        .and_then(|fs| fs.iter().filter_map(|f| str_of(f.get("fullPath"))).find_map(|p| p.trim_end_matches('/').rsplit('/').next().map(str::to_uppercase)));
    match folder.as_deref() {
        Some("EN") => return "EN".into(),
        Some("DE") => return "DE".into(),
        Some(_) => return "Other".into(),
        None => {}
    }
    let name = lib.and_then(|l| str_of(l.get("name"))).unwrap_or("").to_uppercase();
    if name.contains("[EN]") {
        "EN".into()
    } else if name.contains("[DE]") {
        "DE".into()
    } else {
        "Other".into()
    }
}

static EDITION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s*[(\[](?:unabridged|abridged|ungekürzt|gekürzt)(?:e)?(?:\s+(?:edition|lesung|fassung|ausgabe))?[)\]]").unwrap());
static TRAILING_PAREN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.+?)\s*\([^()]*\)\s*$").unwrap());
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^.+?\s(?:book|band|teil|folge|buch|vol\.?|volume|part)?\s*#?\d+(?:\.\d+)?\s*[:.\-–—]\s+(.+)$").unwrap());
static SERIES_NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*#[\d.]+\s*$").unwrap());

fn clean(title: &str) -> String {
    EDITION.replace_all(title, "").trim().to_string()
}

/// Series names of an ABS item ("The First Law trilogy #1, Other #2") without their numbers.
fn item_series(m: &Value) -> Vec<String> {
    str_of(m.get("seriesName")).unwrap_or("").split(", ").map(|s| SERIES_NO.replace(s, "").trim().to_string()).filter(|s| !s.is_empty()).collect()
}

struct Title {
    core: String,
    alts: HashSet<String>,
}

/// core = the title without edition marks and without its own subtitle; alts = core plus the shorter readings (before ":" / " - ", without a trailing
/// "(…)", without a series prefix). Two titles match when one's core is among the other's readings, so "Mistborn: A" never matches "Mistborn: B".
fn title_keys(title: &str, subtitle: Option<&str>, series: &[String]) -> Title {
    let t = clean(title);
    let mut core = norm_name(&t);
    let sub = norm_name(&clean(subtitle.unwrap_or("")));
    if !sub.is_empty() && core.len() > sub.len() && core.ends_with(&sub) {
        core.truncate(core.len() - sub.len());
    }
    let mut alts: HashSet<String> = HashSet::from([core.clone()]);
    for sep in [":", " - ", " – ", " — "] {
        if let Some((before, _)) = t.split_once(sep) {
            alts.insert(norm_name(before));
        }
    }
    if let Some(m) = TRAILING_PAREN.captures(&t) {
        alts.insert(norm_name(&m[1]));
    }
    if let Some(m) = NUMBERED.captures(&t) {
        alts.insert(norm_name(&m[1]));
    }
    for s in series {
        let pattern = format!(r"(?i)^\s*{}\s*(?:,?\s*(?:book|band|teil|folge|buch|vol\.?|volume|part)?\s*#?\s*\d+(?:\.\d+)?)?\s*[:.,\-–—]?\s+(.+)$", regex::escape(s));
        if let Some(m) = Regex::new(&pattern).ok().and_then(|re| re.captures(&t)) {
            alts.insert(norm_name(&m[1]));
        }
    }
    alts.retain(|a| !a.is_empty());
    Title { core, alts }
}

fn author_keys<'a>(names: impl Iterator<Item = &'a str>) -> HashSet<String> {
    names.map(|n| n.split(" - ").next().unwrap_or(n)).map(norm_name).filter(|n| !n.is_empty()).collect()
}

/// ISBN-10 or ISBN-13 as ISBN-13 digits.
fn isbn13(s: &str) -> Option<String> {
    let d: String = s.chars().filter(|c| c.is_ascii_digit() || *c == 'X' || *c == 'x').collect::<String>().to_uppercase();
    match d.len() {
        13 if d.chars().all(|c| c.is_ascii_digit()) => Some(d),
        10 => {
            let body = format!("978{}", &d[..9]);
            let sum: u32 = body.chars().enumerate().map(|(i, c)| c.to_digit(10).unwrap_or(0) * if i % 2 == 0 { 1 } else { 3 }).sum();
            Some(format!("{body}{}", (10 - sum % 10) % 10))
        }
        _ => None,
    }
}

/// Two titles (each with its subtitle) name the same book: one's core is among the other's readings (see `title_keys`).
pub fn same_title(a: (&str, Option<&str>), b: (&str, Option<&str>), series: &[String]) -> bool {
    let mine = title_keys(a.0, a.1, series);
    let theirs = title_keys(b.0, b.1, series);
    !mine.core.is_empty() && !theirs.core.is_empty() && (theirs.alts.contains(&mine.core) || mine.alts.contains(&theirs.core))
}

/// The title as a search phrase: without edition marks and a trailing "(…)".
pub fn search_title(title: &str) -> String {
    let t = clean(title);
    TRAILING_PAREN.captures(&t).map(|m| m[1].trim().to_string()).unwrap_or(t)
}

pub fn same_book(w: &Wanted, it: &Value) -> bool {
    let m = meta(it);
    if let (Some(a), Some(b)) = (w.asin.as_deref(), str_of(m.get("asin")).filter(|s| !s.is_empty())) {
        if a.eq_ignore_ascii_case(b.trim()) {
            return true;
        }
    }
    if let (Some(a), Some(b)) = (w.isbn.as_deref().and_then(isbn13), str_of(m.get("isbn")).and_then(isbn13)) {
        if a == b {
            return true;
        }
    }
    let mut series = w.series.clone();
    series.extend(item_series(m));
    if !same_title((&w.title, w.subtitle.as_deref()), (str_of(m.get("title")).unwrap_or(""), str_of(m.get("subtitle"))), &series) {
        return false;
    }
    let wanted = author_keys(w.authors.iter().map(String::as_str));
    let have = author_keys(str_of(m.get("authorName")).unwrap_or("").split([',', '&', ';']).map(str::trim));
    !wanted.is_disjoint(&have)
}

pub fn blocks(w: &Wanted, it: &Value, libs: &[Value]) -> bool {
    same_book(w, it) && item_language(it, libs) == w.language && !(w.unabridged && truthy(meta(it).get("abridged")))
}

pub fn find<'a>(w: &Wanted, libs: &[Value], items: &'a ItemsByLib) -> Option<&'a Value> {
    crate::library::book_library_ids(libs)
        .iter()
        .flat_map(|lib| items.get(lib).and_then(Value::as_array).map(|a| a.iter()).into_iter().flatten())
        .find(|it| blocks(w, it, libs))
}

pub fn text(it: &Value, libs: &[Value]) -> String {
    let m = meta(it);
    let narrator = non_empty(m.get("narratorName")).map(|n| format!(", read by {n}")).unwrap_or_default();
    format!("Already in the library: {} ({}){narrator}.", str_of(m.get("title")).unwrap_or("?"), item_language(it, libs))
}

/// The badge's data: the book in Audiobookshelf when the viewer's ABS account may open it, else our library page searching its title.
pub fn entry(it: &Value, libs: &[Value], viewer: Option<&Value>) -> Value {
    let m = meta(it);
    let id = str_of(it.get("id")).unwrap_or("");
    let title = str_of(m.get("title")).unwrap_or("");
    let abs = viewer.is_some_and(|u| can_see(u, it));
    let link = if abs { format!("{ABS_PUBLIC}{id}") } else { format!("{LIBRARY_PAGE}{}", utf8_percent_encode(title, NON_ALPHANUMERIC)) };
    let library = libs.iter().find(|l| l.get("id").is_some_and(|i| Some(i) == it.get("libraryId"))).and_then(|l| l.get("name")).cloned().unwrap_or(Value::Null);
    json!({"owned": true, "id": id, "title": title, "narrator": non_empty(m.get("narratorName")), "language": item_language(it, libs), "library": library,
           "link": link, "abs": abs, "text": text(it, libs)})
}

static REQUEST_PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/(?:request/hx-add|api/requests)/([A-Za-z0-9]{10})$").unwrap());

/// The ASIN of a request route (ABR: POST /request/hx-add/{asin}, POST /api/requests/{asin}); manual requests have none.
pub fn requested_asin(path: &str) -> Option<String> {
    REQUEST_PATH.captures(path).map(|m| m[1].to_string())
}

/// A manual request's body: ABR's JSON API (title, author, subtitle) or its htmx form with the same fields.
pub fn manual_wanted(content_type: &str, body: &[u8]) -> Option<Wanted> {
    let (title, author, subtitle) = if content_type.starts_with("application/x-www-form-urlencoded") {
        let pairs = parse_qs(std::str::from_utf8(body).ok()?);
        let get = |k: &str| pairs.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
        (get("title"), get("author"), get("subtitle"))
    } else {
        let v: Value = serde_json::from_slice(body).ok()?;
        (non_empty(v.get("title")), non_empty(v.get("author")), non_empty(v.get("subtitle")))
    };
    let title = title.filter(|t| !t.trim().is_empty())?;
    Some(Wanted::manual(&title, subtitle.as_deref(), author.as_deref().unwrap_or("")))
}

/// Traefik's forward auth sends the Holy Grail groups as "a|b|c".
pub fn is_admin(groups: &str) -> bool {
    groups.split('|').any(|g| g.trim() == ADMIN_GROUP)
}

/// An admin's explicit "request anyway": confirm_owned=1 on the request URL.
pub fn confirmed(uri: &str) -> bool {
    uri.split_once('?').is_some_and(|(_, q)| parse_qs(q).iter().any(|(k, v)| k == "confirm_owned" && v == "1"))
}

/// A JSON string literal in plain ASCII (non-ASCII and <, >, & as \u escapes): safe in a response header, a JSON body and an inline script.
pub fn json_ascii(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()).chars() {
        if c.is_ascii() && !matches!(c, '<' | '>' | '&') {
            out.push(c);
        } else {
            let mut buf = [0u16; 2];
            for u in c.encode_utf16(&mut buf) {
                out.push_str(&format!("\\u{u:04x}"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Map};

    fn libs() -> Vec<Value> {
        vec![
            json!({"id": "en", "name": "[EN] Audiobooks", "mediaType": "book", "folders": [{"fullPath": "/audiobooks/EN"}]}),
            json!({"id": "de", "name": "[DE] Hörbücher", "mediaType": "book", "folders": [{"fullPath": "/audiobooks/DE"}]}),
            json!({"id": "other", "name": "[Div] Hörbücher", "mediaType": "book", "folders": [{"fullPath": "/audiobooks/Other"}]}),
        ]
    }

    fn item(id: &str, lib: &str, meta: Value) -> Value {
        let mut m = json!({"title": "The Hunger Games", "subtitle": "Hunger Games, Book 1", "authorName": "Suzanne Collins", "narratorName": "",
                           "seriesName": "The Hunger Games #1", "asin": null, "isbn": null, "language": "English", "abridged": false});
        for (k, v) in meta.as_object().unwrap() {
            m[k] = v.clone();
        }
        json!({"id": id, "libraryId": lib, "media": {"metadata": m}})
    }

    fn wanted() -> Wanted {
        Wanted::from_product(&json!({"asin": "B07HHH7L77", "title": "The Hunger Games", "subtitle": "Hunger Games, Book One", "language": "english",
            "format_type": "unabridged", "authors": [{"name": "Suzanne Collins"}], "narrators": [{"name": "Tatiana Maslany"}],
            "series": [{"title": "The Hunger Games", "sequence": "1"}]}))
        .unwrap()
    }

    #[test]
    fn wanted_from_audible_and_manual() {
        let w = wanted();
        assert_eq!(w.asin.as_deref(), Some("B07HHH7L77"));
        assert_eq!((w.title.as_str(), w.language.as_str(), w.unabridged), ("The Hunger Games", "EN", true));
        assert_eq!(w.authors, ["Suzanne Collins"]);
        assert_eq!(w.series, ["The Hunger Games"]);
        let de = Wanted::from_product(&json!({"asin": "B007JFJ24O", "title": "Tödliche Spiele", "language": "german", "format_type": "abridged", "isbn": "978-3-8373-0000-1"})).unwrap();
        assert_eq!((de.language.as_str(), de.unabridged, de.isbn.as_deref()), ("DE", false, Some("978-3-8373-0000-1")));
        assert!(Wanted::from_product(&json!({"asin": "X"})).is_none(), "no title, nothing to compare");
        let m = Wanted::manual("Dune", Some("Book 1"), "Frank Herbert, Brian Herbert");
        assert_eq!((m.title.as_str(), m.subtitle.as_deref(), m.authors.clone(), m.language.as_str(), m.unabridged), ("Dune", Some("Book 1"), vec!["Frank Herbert".to_string(), "Brian Herbert".to_string()], "EN", true));
    }

    #[test]
    fn same_asin_or_isbn_is_the_same_book() {
        let w = wanted();
        assert!(same_book(&w, &item("1", "en", json!({"title": "Totally different", "authorName": "Someone", "asin": "b07hhh7l77"}))));
        let mut w2 = Wanted::manual("Something", None, "Nobody");
        w2.isbn = Some("0-306-40615-2".into());
        assert!(same_book(&w2, &item("1", "en", json!({"isbn": "9780306406157"}))), "ISBN-10 and ISBN-13 of the same book");
        assert!(!same_book(&w2, &item("1", "en", json!({"isbn": "9780306406158"}))));
    }

    #[test]
    fn book_without_asin_matches_by_title_and_author() {
        let w = wanted();
        assert!(same_book(&w, &item("1", "en", json!({}))), "the library copy has no ASIN, other subtitle wording");
        assert!(!same_book(&w, &item("1", "en", json!({"authorName": "Someone Else"}))), "same title, other author");
        assert!(!same_book(&w, &item("1", "en", json!({"title": "Catching Fire", "subtitle": "The Hunger Games, Book 2"}))));
        assert!(!same_book(&w, &item("1", "en", json!({"asin": "B000000000", "title": "Mockingjay"}))), "other ASIN and other title");
    }

    #[test]
    fn search_titles_drop_edition_marks() {
        assert_eq!(search_title("Cloud Atlas (20th Anniversary Edition)"), "Cloud Atlas");
        assert_eq!(search_title("Life of Pi (Unabridged)"), "Life of Pi");
        assert_eq!(search_title("Mistborn: The Final Empire"), "Mistborn: The Final Empire");
        assert!(same_title(("The Magicians: A Novel", None), ("The Magicians", None), &[]));
        assert!(!same_title(("Mistborn: The Well of Ascension", None), ("Mistborn: The Final Empire", None), &[]));
    }

    #[test]
    fn title_variants() {
        let w = wanted();
        for title in ["The Hunger Games: Hunger Games, Book 1", "The Hunger Games (Unabridged)", "The Hunger Games [Unabridged]", "The Hunger Games (Ungekürzt)",
                      "The Hunger Games, Book 1 - The Hunger Games", "The Hunger Games 1: The Hunger Games", "THE HUNGER GAMES!", "The Hunger Games (The Hunger Games)"] {
            assert!(same_book(&w, &item("1", "en", json!({"title": title, "subtitle": null}))), "{title}");
        }
        let mistborn = Wanted::manual("Mistborn: The Final Empire", None, "Brandon Sanderson");
        let other = item("1", "en", json!({"title": "Mistborn: Secret History", "subtitle": null, "authorName": "Brandon Sanderson", "seriesName": "Mistborn #3.5"}));
        assert!(!same_book(&mistborn, &other), "same text before the colon is not the same book");
        let series_first = item("1", "en", json!({"title": "The Final Empire", "subtitle": "Mistborn, Book 1", "authorName": "Brandon Sanderson", "seriesName": "Mistborn #1"}));
        assert!(same_book(&mistborn, &series_first), "series prefix");
        let de = Wanted::manual("Die Tribute von Panem 1. Tödliche Spiele", None, "Suzanne Collins");
        assert!(same_book(&de, &item("1", "de", json!({"title": "Tödliche Spiele", "subtitle": "Die Tribute von Panem 1", "seriesName": "Die Tribute von Panem #1"}))));
    }

    #[test]
    fn author_match_ignores_case_accents_and_co_authors() {
        let w = Wanted::manual("Headhunters", None, "Jo Nesbø, Don Bartlett - Übersetzer");
        assert!(same_book(&w, &item("1", "en", json!({"title": "Headhunters", "subtitle": null, "authorName": "JO NESBO"}))));
        assert!(same_book(&w, &item("1", "en", json!({"title": "Headhunters", "subtitle": null, "authorName": "Someone, Jo Nesbo"}))));
        assert!(!same_book(&w, &item("1", "en", json!({"title": "Headhunters", "subtitle": null, "authorName": ""}))));
        assert!(!same_book(&Wanted::manual("Headhunters", None, ""), &item("1", "en", json!({"title": "Headhunters", "subtitle": null}))), "no author: title alone is not enough");
    }

    #[test]
    fn language_from_the_item_else_its_library() {
        assert_eq!(item_language(&item("1", "en", json!({"language": "English"})), &libs()), "EN");
        assert_eq!(item_language(&item("1", "en", json!({"language": "German"})), &libs()), "DE", "the item's own field wins over the library");
        assert_eq!(item_language(&item("1", "en", json!({"language": "de"})), &libs()), "DE");
        assert_eq!(item_language(&item("1", "other", json!({"language": "French"})), &libs()), "Other");
        assert_eq!(item_language(&item("1", "en", json!({"language": null})), &libs()), "EN");
        assert_eq!(item_language(&item("1", "de", json!({"language": ""})), &libs()), "DE");
        assert_eq!(item_language(&item("1", "other", json!({"language": null})), &libs()), "Other");
        let named = vec![json!({"id": "x", "name": "[DE] Hörbücher", "mediaType": "book", "folders": []})];
        assert_eq!(item_language(&item("1", "x", json!({"language": null})), &named), "DE", "no folder: the library's name");
    }

    #[test]
    fn same_language_required() {
        let w = wanted();
        assert!(blocks(&w, &item("1", "en", json!({})), &libs()));
        assert!(!blocks(&w, &item("1", "de", json!({"language": null})), &libs()), "owned in German only: English is requestable");
        let mut de = w.clone();
        de.language = "DE".into();
        assert!(!blocks(&de, &item("1", "en", json!({})), &libs()), "owned in English only: German is requestable");
    }

    #[test]
    fn abridged_rules() {
        let w = wanted();
        let abridged = item("1", "en", json!({"abridged": true}));
        assert!(!blocks(&w, &abridged, &libs()), "only an abridged copy: unabridged request allowed");
        let mut wa = w.clone();
        wa.unabridged = false;
        assert!(blocks(&wa, &item("1", "en", json!({})), &libs()), "abridged request, unabridged copy: blocked");
        assert!(blocks(&wa, &abridged, &libs()), "abridged request, abridged copy: blocked");
    }

    #[test]
    fn other_narrator_is_the_same_book() {
        let w = wanted();
        let it = item("1", "en", json!({"narratorName": "Someone Else", "publishedYear": "2008"}));
        assert!(blocks(&w, &it, &libs()));
        assert_eq!(text(&it, &libs()), "Already in the library: The Hunger Games (EN), read by Someone Else.");
        assert_eq!(text(&item("1", "en", json!({})), &libs()), "Already in the library: The Hunger Games (EN).");
    }

    #[test]
    fn find_looks_in_every_library() {
        let w = wanted();
        let mut items: ItemsByLib = Map::new();
        items.insert("de".into(), json!([item("d1", "de", json!({"language": "German"}))]));
        assert!(find(&w, &libs(), &items).is_none());
        items.insert("en".into(), json!([item("e0", "en", json!({"abridged": true})), item("e1", "en", json!({}))]));
        assert_eq!(find(&w, &libs(), &items).unwrap()["id"], "e1", "the abridged copy does not count, the unabridged one does");
    }

    #[test]
    fn entry_links_to_abs_when_the_viewer_may_open_it() {
        let it = item("li_1", "en", json!({"narratorName": "Carolyn McCormick"}));
        let jane = json!({"username": "jane", "type": "user", "permissions": {"accessAllLibraries": true, "accessAllTags": true, "accessExplicitContent": true}});
        let e = entry(&it, &libs(), Some(&jane));
        assert_eq!(e, json!({"owned": true, "id": "li_1", "title": "The Hunger Games", "narrator": "Carolyn McCormick", "language": "EN", "library": "[EN] Audiobooks",
                             "link": "https://audiobookshelf.holy-grail.ch/item/li_1", "abs": true,
                             "text": "Already in the library: The Hunger Games (EN), read by Carolyn McCormick."}));
        let de_only = json!({"username": "kim", "type": "user", "librariesAccessible": ["de"], "permissions": {"accessAllLibraries": false, "accessAllTags": true}});
        for viewer in [Some(&de_only), None] {
            let e = entry(&it, &libs(), viewer);
            assert_eq!((e["link"].as_str().unwrap(), &e["abs"]), ("/_hg/library/?q=The%20Hunger%20Games", &json!(false)));
        }
    }

    #[test]
    fn gate_inputs() {
        assert_eq!(requested_asin("/api/requests/B07HHH7L77").as_deref(), Some("B07HHH7L77"));
        assert_eq!(requested_asin("/request/hx-add/B07HHH7L77").as_deref(), Some("B07HHH7L77"));
        for no in ["/api/requests/manual", "/api/requests/B07HHH7L77/download", "/search/manual/hx-add", "/api/requests/../x", "/api/requests/"] {
            assert!(requested_asin(no).is_none(), "{no}");
        }
        let m = manual_wanted("application/json", br#"{"title": "The Hunger Games", "author": "Suzanne Collins", "subtitle": null}"#).unwrap();
        assert_eq!((m.title.as_str(), m.authors.clone(), m.language.as_str()), ("The Hunger Games", vec!["Suzanne Collins".to_string()], "EN"));
        let f = manual_wanted("application/x-www-form-urlencoded", b"title=Die+Tribute&author=Suzanne%20Collins&subtitle=").unwrap();
        assert_eq!((f.title.as_str(), f.subtitle.clone()), ("Die Tribute", None));
        assert!(manual_wanted("application/json", b"not json").is_none());
        assert!(manual_wanted("application/json", br#"{"author": "A"}"#).is_none());
        assert!(is_admin("streaming-requesters|streaming-admins"));
        assert!(is_admin("streaming-admins"));
        assert!(!is_admin("streaming-admins-old|streaming-requesters"));
        assert!(!is_admin(""));
        assert!(confirmed("/request/hx-add/B07HHH7L77?confirm_owned=1"));
        assert!(confirmed("/api/requests/B07HHH7L77?region=us&confirm_owned=1"));
        assert!(!confirmed("/api/requests/B07HHH7L77?confirm_owned=0"));
        assert!(!confirmed("/api/requests/B07HHH7L77"));
    }

    #[test]
    fn header_text_is_ascii_json() {
        assert_eq!(json_ascii("Tödliche \"Spiele\" </script>"), r#""T\u00f6dliche \"Spiele\" \u003c/script\u003e""#);
        assert_eq!(serde_json::from_str::<String>(&json_ascii("Tödliche Spiele")).unwrap(), "Tödliche Spiele");
    }
}
