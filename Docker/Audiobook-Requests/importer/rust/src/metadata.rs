//! Metadata passes on Audiobookshelf beyond the Audible match: author photos from a second source, per-item field state (hand edits kept),
//! series covers and the catch-up of books never matched. Run after every import and by hand (`--author-photos`, `--catch-up`, `--series-covers`).
use crate::app::App;
use crate::authors::{find_photo, same_name, Author, Outcome, Photo};
use crate::catchup::{self, Verdict};
use crate::covers::{self, features, Candidate, Choice, Features};
use crate::clients::http_status;
use crate::fields;
use crate::library::book_library_ids;
use crate::util::{now, percent_encode_strict, str_of, Result};
use crate::web::DAY;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// The titles of an author's books among ABS items (minified listing: `authorName` is "A, B").
pub fn author_titles(name: &str, items: &[Value]) -> Vec<(String, Option<String>)> {
    let mut out: Vec<(String, Option<String>)> = vec![];
    for it in items {
        let m = it.pointer("/media/metadata").unwrap_or(&Value::Null);
        let authors: Vec<String> = str_of(m.get("authorName")).unwrap_or("").split(", ").map(str::to_string).collect();
        if !same_name(name, &authors) {
            continue;
        }
        let Some(title) = str_of(m.get("title")).filter(|t| !t.trim().is_empty()) else { continue };
        let entry = (title.to_string(), str_of(m.get("subtitle")).filter(|s| !s.trim().is_empty()).map(String::from));
        if !out.contains(&entry) {
            out.push(entry);
        }
    }
    out
}

pub fn photo_record(photo: &Photo, applied: &str, at: f64) -> Value {
    let lic = photo.licence.as_ref();
    json!({"at": at, "source": photo.source, "person": photo.person, "fact": photo.fact.to_string(), "url": photo.url, "applied": applied,
           "licence": lic.map(|l| l.short.clone()), "artist": lic.map(|l| l.artist.clone()), "page": lic.map(|l| l.page.clone())})
}

pub fn photo_line(name: &str, outcome: &Outcome, applied: &str) -> String {
    match outcome {
        Outcome::Found(p) => {
            let lic = p.licence.as_ref().map(|l| format!(", {} by {} ({})", l.short, if l.artist.is_empty() { "unknown" } else { &l.artist }, l.page)).unwrap_or_else(|| ", licence not stated".to_string());
            format!("| {name} | {} {} | {} | {}{lic} | {applied} |", p.source, p.person, p.fact, p.url)
        }
        Outcome::NotFound(why) => format!("| {name} | none | – | {why} | – |"),
        Outcome::Failed(why) => format!("| {name} | lookup failed, next pass asks again | – | {why} | – |"),
    }
}

/// Uploads the photo to the ABS author (needs the key's ABS user to have the upload permission).
async fn apply_photo(app: &App, author_id: &str, photo: &Photo) -> String {
    match app.abs.post(&format!("/api/authors/{author_id}/image"), &json!({"url": photo.url})).await {
        Ok(_) => "applied".to_string(),
        Err(e) => match http_status(&e) {
            Some(403) => "not applied: the ABS key may not upload images (ABS user permission upload)".to_string(),
            Some(code) => format!("not applied: ABS HTTP {code}"),
            None => format!("not applied: {e}"),
        },
    }
}

fn remember_author(app: &App, author_id: &str, record: Value) {
    let saved = fields::with_state(&app.cfg.metadata_state, |state| {
        let authors = state.entry("authors").or_insert_with(|| json!({}));
        if let Some(o) = authors.as_object_mut() {
            o.insert(author_id.to_string(), record);
        }
    });
    if let Err(e) = saved {
        log::warn!("metadata state (author not recorded): {e}");
    }
}

/// Second photo source for one ABS author without a picture; returns the report line.
pub async fn author_photo(app: &App, abs_author: &Value, items: &[Value], apply: bool) -> String {
    let name = str_of(abs_author.get("name")).unwrap_or("").to_string();
    let id = str_of(abs_author.get("id")).unwrap_or("").to_string();
    let author = Author { id: id.clone(), name: name.clone(), description: str_of(abs_author.get("description")).unwrap_or("").to_string(), titles: author_titles(&name, items) };
    let outcome = find_photo(&app.web, &app.cfg, &author).await;
    let applied = match (&outcome, apply) {
        (Outcome::Found(p), true) => {
            let result = apply_photo(app, &id, p).await;
            remember_author(app, &id, photo_record(p, &result, now()));
            log::info!("author photo for {name}: {} {} ({}), {result}", p.source, p.person, p.fact);
            result
        }
        (Outcome::Found(_), false) => "dry run".to_string(),
        (Outcome::NotFound(why), _) => {
            log::info!("no confirmed author photo for {name}: {why}");
            "–".to_string()
        }
        (Outcome::Failed(why), _) => {
            log::warn!("author photo lookup for {name} failed: {why}");
            "–".to_string()
        }
    };
    photo_line(&name, &outcome, &applied)
}

async fn library_items(app: &App, lib: &str) -> Result<Vec<Value>> {
    app.abs.items(lib).await
}

/// `--author-photos [--apply]`: every ABS author without a picture in the book libraries.
pub async fn author_photos(app: &App, apply: bool) -> Result<String> {
    let mut out = vec![format!("# Author photos ({})", if apply { "applied" } else { "dry run" }), String::new(), "| Author | Source | Second fact | Photo | Result |".into(), "|---|---|---|---|---|".into()];
    for lib in book_library_ids(&app.abs.libraries().await?) {
        let items = library_items(app, &lib).await?;
        let authors = app.abs.get(&format!("/api/libraries/{lib}/authors"), crate::clients::DEFAULT_TIMEOUT).await?;
        for a in authors.get("authors").and_then(Value::as_array).into_iter().flatten() {
            if crate::util::truthy(a.get("imagePath")) {
                continue;
            }
            out.push(author_photo(app, a, &items, apply).await);
        }
    }
    Ok(out.join("\n") + "\n")
}

/// After an import's match: a first match records every field as ours (a rematch recorded only what it wrote), then the series cover and
/// the authors' photos. Never fails the import.
pub async fn after_import(app: &App, matched: &Matched) {
    let item = if matched.first {
        remember_item(app, &matched.item, "audible match after import", None).await
    } else {
        app.abs.get(&format!("/api/items/{}?expanded=1", matched.item), crate::clients::DEFAULT_TIMEOUT).await
    };
    match item {
        Ok(item) => {
            after_import_cover(app, &matched.item).await;
            after_match_authors(app, &item).await;
        }
        Err(e) => log::warn!("metadata state for {}: {e}", matched.item),
    }
}

/// After an import's Audible match: a second photo source for every author of the item still without a picture.
pub async fn after_match_authors(app: &App, item: &Value) {
    let lib = str_of(item.get("libraryId")).unwrap_or("").to_string();
    let items = match library_items(app, &lib).await {
        Ok(i) => i,
        Err(e) => return log::warn!("author photos: {e}"),
    };
    for a in item.pointer("/media/metadata/authors").and_then(Value::as_array).into_iter().flatten() {
        let id = str_of(a.get("id")).unwrap_or("");
        match app.abs.get(&format!("/api/authors/{id}"), crate::clients::DEFAULT_TIMEOUT).await {
            Ok(author) if !crate::util::truthy(author.get("imagePath")) => {
                author_photo(app, &author, &items, true).await;
            }
            Ok(_) => {}
            Err(e) => log::warn!("author {id}: {e}"),
        }
    }
}

/// "path|size|mtime" of a cover inside the library (a hand upload changes size or time), else the path alone.
pub fn cover_stamp(cfg: &crate::config::Config, cover_path: &str) -> String {
    let Some(rel) = cover_path.strip_prefix(&format!("{}/", cfg.abs_folder.trim_end_matches('/'))) else { return cover_path.to_string() };
    match std::fs::metadata(cfg.library.join(rel)) {
        Ok(m) => format!("{cover_path}|{}|{}", m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)),
        Err(_) => cover_path.to_string(),
    }
}

/// Records the item's fields as they are now as "last written by us": every field after a first match (`only` None), else only the fields
/// this pass wrote, so a hand edit made earlier never becomes "ours".
pub async fn remember_item(app: &App, item_id: &str, source: &str, only: Option<&[String]>) -> Result<Value> {
    let item = app.abs.get(&format!("/api/items/{item_id}?expanded=1"), crate::clients::DEFAULT_TIMEOUT).await?;
    record_item(app, item_id, &item, source, only)?;
    Ok(item)
}

fn record_item(app: &App, item_id: &str, item: &Value, source: &str, only: Option<&[String]>) -> Result<()> {
    let stamp = cover_stamp(&app.cfg, str_of(item.pointer("/media/coverPath")).unwrap_or(""));
    let snap = fields::snapshot(item, &stamp);
    fields::with_state(&app.cfg.metadata_state, |state| fields::record_fields(state, item_id, &snap, only, source, now()))
}

/// `PATCH /api/items/<id>/media` body for these fields of a proposal (snapshot form: series "Name #n", authors as names). The cover is never
/// part of it (covers go through `apply_cover`).
pub fn media_payload(proposed: &Map<String, Value>, writes: &[String]) -> Value {
    let mut meta = Map::new();
    let mut out = Map::new();
    for f in writes {
        let Some(v) = proposed.get(f) else { continue };
        match f.as_str() {
            "cover" => {}
            "tags" => {
                out.insert("tags".into(), v.clone());
            }
            "authors" => {
                meta.insert(f.clone(), Value::Array(v.as_array().into_iter().flatten().filter_map(Value::as_str).map(|n| json!({"name": n})).collect()));
            }
            "series" => {
                let list = v.as_array().into_iter().flatten().filter_map(Value::as_str).map(|s| match s.rsplit_once(" #") {
                    Some((name, seq)) => json!({"name": name, "sequence": seq}),
                    None => json!({"name": s, "sequence": null}),
                });
                meta.insert(f.clone(), Value::Array(list.collect()));
            }
            _ => {
                meta.insert(f.clone(), v.clone());
            }
        }
    }
    if !meta.is_empty() {
        out.insert("metadata".into(), Value::Object(meta));
    }
    Value::Object(out)
}

/// A later match of an item we matched before: only fields still as we left them or empty; never the narrator when the downloaded release is
/// not the requested edition's narrator (`narrator_ok` false), never the cover.
pub fn rematch_plan(current: &Map<String, Value>, last: &Map<String, Value>, proposed: &Map<String, Value>, narrator_ok: Option<bool>) -> fields::Plan {
    let mut proposed = proposed.clone();
    proposed.remove("cover");
    if narrator_ok == Some(false) {
        proposed.remove("narrators");
    }
    fields::plan(current, Some(last), &proposed)
}

/// The first match of an import: ABS's Audible match with overrides, except when the release is another narrator's (`narrator_ok` false):
/// then the edition's cover is not taken (`overrideCover` false) and the file's narrator is put back afterwards (`true` = restore).
pub fn first_match_body(book: &crate::naming::Book, asin: Option<&str>, region: Option<&str>, narrator_ok: Option<bool>) -> (Value, bool) {
    let mut body = crate::clients::match_body(book, asin, region);
    let other = narrator_ok == Some(false);
    if other {
        body["overrideCover"] = json!(false);
    }
    (body, other)
}

/// Whether a search result is the requested edition's narrator's release: Some(true) found by the narrator search, Some(false) not,
/// None when the request names no narrator (nothing to compare).
pub fn narrator_verdict(guid: &str, narrated: &std::collections::HashSet<String>, wanted: &[String]) -> Option<bool> {
    (!wanted.is_empty()).then(|| narrated.contains(guid))
}

fn narrators_file(cfg: &crate::config::Config) -> std::path::PathBuf {
    cfg.state.with_file_name("narrators.json")
}

/// At grab time: the torrent's release is (not) the requested narrator's, kept per info hash in `data/narrators.json`.
pub fn record_release_narrator(cfg: &crate::config::Config, hash: &str, ok: bool) -> Result<()> {
    fields::with_state(&narrators_file(cfg), |s| {
        s.insert(hash.to_string(), json!(ok));
    })
}

pub fn release_narrator(cfg: &crate::config::Config, hash: &str) -> Option<bool> {
    match fields::with_state(&narrators_file(cfg), |s| s.get(hash).and_then(Value::as_bool)) {
        Ok(v) => v,
        Err(e) => {
            log::warn!("narrators.json: {e}");
            None
        }
    }
}

pub struct Matched {
    pub item: String,
    pub first: bool,
}

/// The match step of an import: the first match through ABS's own Audible match, a later one only through `rematch_plan`.
pub async fn match_item(app: &App, job: &Value, narrator_ok: Option<bool>) -> Result<Option<Matched>> {
    let Some(item_id) = app.abs.job_item(job).await? else { return Ok(None) };
    let last = fields::with_state(&app.cfg.metadata_state, |s| fields::last_fields(s, &item_id).cloned())?;
    let region = str_of(job.get("region"));
    let asin = str_of(job.get("asin"));
    let Some(last) = last else {
        let (body, restore) = first_match_body(&app.abs.job_book(job), asin, region, narrator_ok);
        let before = if restore { Some(app.abs.get(&format!("/api/items/{item_id}?expanded=1"), crate::clients::DEFAULT_TIMEOUT).await?) } else { None };
        app.abs.match_with(job, &item_id, &body).await?;
        if let Some(before) = before {
            let narrators = before.pointer("/media/metadata/narrators").cloned().unwrap_or(json!([]));
            app.abs.send(reqwest::Method::PATCH, &format!("/api/items/{item_id}/media"), &json!({"metadata": {"narrators": narrators}})).await?;
            log::info!("{item_id}: release read by another narrator than the requested edition, kept the file's narrator {narrators} and cover");
        }
        return Ok(Some(Matched { item: item_id, first: true }));
    };
    let (product, _) = crate::clients::audible(&app.cfg, &app.http, asin).await;
    let Some(product) = product else {
        log::info!("{item_id}: matched before, no Audible product now, nothing changed");
        return Ok(Some(Matched { item: item_id, first: false }));
    };
    let item = app.abs.get(&format!("/api/items/{item_id}?expanded=1"), crate::clients::DEFAULT_TIMEOUT).await?;
    let current = fields::snapshot(&item, &cover_stamp(&app.cfg, str_of(item.pointer("/media/coverPath")).unwrap_or("")));
    let plan = rematch_plan(&current, &last, &catchup::proposed_fields(&product), narrator_ok);
    let writes = plan.writes();
    if !writes.is_empty() {
        app.abs.send(reqwest::Method::PATCH, &format!("/api/items/{item_id}/media"), &media_payload(&catchup::proposed_fields(&product), &writes)).await?;
        remember_item(app, &item_id, "audible rematch", Some(&writes)).await?;
    }
    log::info!("{item_id}: rematch wrote {writes:?}, kept {:?}", plan.kept);
    Ok(Some(Matched { item: item_id, first: false }))
}

fn catch_up_regions(lang: &str) -> &'static [&'static str] {
    match lang {
        "EN" => &["com", "co.uk"],
        "DE" => &["de"],
        _ => &[],
    }
}

async fn audible_search(app: &App, region: &str, title: &str, author: &str) -> Result<Vec<Value>> {
    let url = format!(
        "{}.{region}/1.0/catalog/products?num_results=25&products_sort_by=Relevance&response_groups=contributors,product_attrs,product_desc,product_extended_attrs,series,media,category_ladders&image_sizes=500,1024&title={}&author={}",
        app.cfg.audible_base,
        percent_encode_strict(title),
        percent_encode_strict(author)
    );
    Ok(app.web.json(&url, 7.0 * DAY).await?.get("products").and_then(Value::as_array).cloned().unwrap_or_default())
}

fn mins(s: f64) -> String {
    format!("{} min", (s / 60.0).round())
}

fn ours(item: &Value) -> String {
    let m = item.pointer("/media/metadata").unwrap_or(&Value::Null);
    let narr = str_of(m.get("narratorName")).filter(|n| !n.is_empty()).unwrap_or("narrator unknown");
    format!("{} – {} ({narr}, {}, {})", str_of(m.get("title")).unwrap_or(""), str_of(m.get("authorName")).unwrap_or(""), mins(catchup::item_duration(item)),
        str_of(m.get("publisher")).filter(|p| !p.is_empty()).unwrap_or("publisher unknown"))
}

fn theirs(region: &str, p: &Value) -> String {
    format!("{} {} – {} ({}, {} min, {})", str_of(p.get("asin")).unwrap_or(""), region, str_of(p.get("title")).unwrap_or(""),
        crate::ranking::names(p.get("narrators")).join(", "), catchup::runtime(p), str_of(p.get("publisher_name")).unwrap_or(""))
}

/// Up to n entries spread over the whole list (not only its start).
pub fn spread<T: Clone>(all: &[T], n: usize) -> Vec<T> {
    if all.len() <= n {
        return all.to_vec();
    }
    (0..n).map(|i| all[i * all.len() / n].clone()).collect()
}

/// The names of the series each item of a library belongs to (`/api/libraries/<id>/series`): whole names, commas included.
pub fn series_names(listing: &Value) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for series in listing.get("results").and_then(Value::as_array).into_iter().flatten() {
        let Some(name) = str_of(series.get("name")) else { continue };
        for b in series.get("books").and_then(Value::as_array).into_iter().flatten() {
            if let Some(id) = str_of(b.get("id")) {
                out.entry(id.to_string()).or_default().push(name.to_string());
            }
        }
    }
    out
}

async fn library_series(app: &App, lib: &str) -> Result<HashMap<String, Vec<String>>> {
    Ok(series_names(&app.abs.get(&format!("/api/libraries/{lib}/series?limit=1000"), std::time::Duration::from_secs(60)).await?))
}

/// The series of an item (minified listing) as (name, number), from its whole series names.
pub fn item_series(item: &Value, names: &HashMap<String, Vec<String>>) -> Vec<(String, Option<String>)> {
    let id = str_of(item.get("id")).unwrap_or("");
    catchup::parse_series(str_of(item.pointer("/media/metadata/seriesName")).unwrap_or(""), names.get(id).map(Vec::as_slice).unwrap_or(&[]))
}

/// A catch-up write took: ABS now shows the decided ASIN.
pub fn check_written(after: &Value, asin: &str) -> std::result::Result<(), String> {
    match str_of(after.pointer("/media/metadata/asin")) {
        Some(a) if a.eq_ignore_ascii_case(asin) => Ok(()),
        other => Err(format!("ABS shows ASIN {} instead of {asin}", other.unwrap_or("none"))),
    }
}

/// `--catch-up [--apply]`: every book without an ASIN in the EN and DE libraries; certain ones get their empty fields filled from the decided
/// Audible edition (with --apply), uncertain ones are listed.
pub async fn catch_up(app: &App, apply: bool) -> Result<String> {
    let libs = app.abs.libraries().await?;
    let mut certain = vec![];
    let mut uncertain = vec![];
    let mut failed = vec![];
    for lib in book_library_ids(&libs) {
        let names = library_series(app, &lib).await?;
        for item in app.abs.items(&lib).await? {
            if !fields::is_empty(item.pointer("/media/metadata/asin").unwrap_or(&Value::Null)) {
                continue;
            }
            let lang = crate::owned::item_language(&item, &libs);
            if catch_up_regions(&lang).is_empty() {
                continue;
            }
            let (title, author) = catchup::search_query(&item);
            let mut found = vec![];
            let mut error = None;
            for region in catch_up_regions(&lang) {
                match audible_search(app, region, &title, &author).await {
                    Ok(products) => found.extend(products.into_iter().map(|p| (region.to_string(), p))),
                    Err(e) => error = Some(format!("Audible {region}: {e}")),
                }
            }
            if let Some(e) = error {
                failed.push(format!("- {} – {e}", ours(&item)));
                continue;
            }
            let series = item_series(&item, &names);
            match catchup::decide(&item, &lang, &found) {
                Verdict::Certain { region, product } => {
                    let plan = catchup::catch_up_plan(&item, &series, &product);
                    let mut result = "dry run".to_string();
                    if apply {
                        result = apply_catch_up(app, &item, &product, &plan).await;
                        log::info!("catch-up {}: {result}", ours(&item));
                    }
                    let row = format!("| {} | {} | {} | {} | {result} |", ours(&item), theirs(&region, &product), plan.fill.join(", "), plan.kept.join(", "));
                    if result.starts_with("not applied") {
                        uncertain.push(format!("- {} – {result}", ours(&item)));
                    } else {
                        certain.push(row);
                    }
                }
                Verdict::Uncertain { reason, closest } => {
                    let near = closest.map(|p| format!(" (closest: {})", theirs("", &p))).unwrap_or_default();
                    uncertain.push(format!("- {} – {reason}{near}", ours(&item)));
                }
            }
        }
    }
    let head = "| Ours | Audible | Fills | Kept (not empty, never overwritten) | Result |\n|---|---|---|---|---|";
    let mut out = format!(
        "# Catch-up of books never matched ({})\n\n{} certain, {} uncertain, {} not checked (Audible did not answer)\n\nRule: same title + author, same language and format (abridged or not), our narrator (when known), same length (±1 %, narrator unknown ±0.5 %, at least ±3 min), one recording. A write fills empty fields only and is read back.\n\n## Sample of the certain ones (10, spread over the list)\n\n{head}\n{}\n\n## Uncertain (for the owner, never guessed)\n\n{}\n\n## Not checked\n\n{}\n\n## All certain\n\n{head}\n{}\n",
        if apply { "applied" } else { "dry run" },
        certain.len(),
        uncertain.len(),
        failed.len(),
        spread(&certain, 10).join("\n"),
        uncertain.join("\n"),
        failed.join("\n"),
        certain.join("\n")
    );
    if failed.is_empty() {
        out = out.replace("\n## Not checked\n\n\n", "\n");
    }
    Ok(out)
}

/// Fills the plan's empty fields from the decided edition (PATCH, never a match: ABS's match could pick another edition), then reads back.
async fn apply_catch_up(app: &App, item: &Value, product: &Value, plan: &fields::Plan) -> String {
    let id = str_of(item.get("id")).unwrap_or("");
    let asin = str_of(product.get("asin")).unwrap_or("");
    let writes = plan.writes();
    if writes.is_empty() {
        return "nothing to fill".into();
    }
    let body = media_payload(&catchup::proposed_fields(product), &writes);
    if let Err(e) = app.abs.send(reqwest::Method::PATCH, &format!("/api/items/{id}/media"), &body).await {
        return format!("not applied: {e}");
    }
    let after = match app.abs.get(&format!("/api/items/{id}?expanded=1"), crate::clients::DEFAULT_TIMEOUT).await {
        Ok(a) => a,
        Err(e) => return format!("not applied: read back failed: {e}"),
    };
    if let Err(e) = check_written(&after, asin) {
        log::warn!("catch-up {id}: {e}, nothing recorded as ours");
        return format!("not applied: {e}");
    }
    match record_item(app, id, &after, &format!("audible:{asin} catch-up"), Some(&writes)) {
        Ok(()) => format!("filled {}", writes.join(", ")),
        Err(e) => format!("filled {}, state not saved: {e}", writes.join(", ")),
    }
}

fn publisher_of(item: &Value) -> String {
    str_of(item.pointer("/media/metadata/publisher")).unwrap_or("").to_string()
}

pub struct CoverPlan {
    pub series: String,
    pub line: Option<String>,
    pub choice: Choice,
    pub candidates: Vec<Candidate>,
}

impl CoverPlan {
    pub fn chosen(&self) -> Option<&Candidate> {
        match &self.choice {
            Choice::Switch { index, .. } => self.candidates.get(*index),
            Choice::Keep(_) => None,
        }
    }

    pub fn reason(&self) -> &str {
        match &self.choice {
            Choice::Switch { reason, .. } | Choice::Keep(reason) => reason,
        }
    }
}

async fn cover_features(app: &App, item_id: &str) -> Option<Features> {
    app.abs.cover(item_id).await.ok().and_then(|(_, b)| features(&b))
}

/// The series cover decision for one item (minified) of a library listing; None when the item is in no series with other volumes.
pub async fn cover_plan(app: &App, libs: &[Value], items: &[Value], names: &HashMap<String, Vec<String>>, item: &Value) -> Result<Option<CoverPlan>> {
    let Some((series, _)) = item_series(item, names).into_iter().next() else { return Ok(None) };
    let id = str_of(item.get("id")).unwrap_or("");
    let number = |o: &Value| item_series(o, names).into_iter().find(|(n, _)| *n == series).map(|s| s.1.and_then(|q| q.parse().ok()).unwrap_or(f64::INFINITY));
    let others: Vec<(&Value, f64)> = items.iter().filter(|o| str_of(o.get("id")) != Some(id)).filter_map(|o| number(o).map(|n| (o, n))).collect();
    if others.is_empty() {
        return Ok(None);
    }
    // every volume votes, this one too: all volumes of a series agree on one line (a tie goes to the lowest number)
    let mut volumes: Vec<(String, f64)> = others.iter().map(|(o, n)| (publisher_of(o), *n)).collect();
    volumes.push((publisher_of(item), number(item).unwrap_or(f64::INFINITY)));
    let line = covers::series_line(&volumes);
    let own_pub = publisher_of(item);
    if line.is_none() || line.as_deref() == Some(catchup::publisher_key(&own_pub).as_str()) {
        let choice = covers::choose(&own_pub, None, line.as_deref(), &[], &[]);
        return Ok(Some(CoverPlan { series, line, choice, candidates: vec![] }));
    }
    let mut line_covers = vec![];
    for (o, _) in others.iter().filter(|(o, _)| line.as_deref() == Some(catchup::publisher_key(&publisher_of(o)).as_str())) {
        if let Some(f) = cover_features(app, str_of(o.get("id")).unwrap_or("")).await {
            line_covers.push(f);
        }
    }
    let lang = crate::owned::item_language(item, libs);
    let (title, author) = catchup::search_query(item);
    let mut products = vec![];
    for region in catch_up_regions(&lang) {
        products.extend(audible_search(app, region, &title, &author).await?);
    }
    let mut candidates = covers::candidates(item, &lang, &products, &app.cfg.audible_images);
    for c in candidates.iter_mut() {
        c.features = app.web.image(&c.url).await.ok().and_then(|b| features(&b));
    }
    let own = cover_features(app, id).await;
    let choice = covers::choose(&own_pub, own.as_ref(), line.as_deref(), &line_covers, &candidates);
    Ok(Some(CoverPlan { series, line, choice, candidates }))
}

pub const SERIES_COVER: &str = "series-cover.jpg";

/// May a series cover replace this item's cover: not when it already shows ours, not when we never recorded its cover, not when the cover
/// changed since we recorded it (by hand). The dry run asks the same, so it lists only what --apply would do.
pub fn cover_gate(last_cover: Option<&str>, stamp: &str, cover_path: &str) -> std::result::Result<(), String> {
    if cover_path.ends_with(&format!("/{SERIES_COVER}")) {
        return Err("the series cover is already applied".into());
    }
    match last_cover {
        None => Err("cover never recorded by us".into()),
        Some(fp) if fp != fields::fingerprint(&json!(stamp)) => Err("cover changed by hand since our last match".into()),
        Some(_) => Ok(()),
    }
}

async fn gate_for(app: &App, item_id: &str) -> Result<std::result::Result<(String, String), String>> {
    let full = app.abs.get(&format!("/api/items/{item_id}?expanded=1"), crate::clients::DEFAULT_TIMEOUT).await?;
    let cover_path = str_of(full.pointer("/media/coverPath")).unwrap_or("").to_string();
    let last = fields::with_state(&app.cfg.metadata_state, |s| fields::last_fields(s, item_id).and_then(|l| str_of(l.get("cover")).map(String::from)))?;
    Ok(cover_gate(last.as_deref(), &cover_stamp(&app.cfg, &cover_path), &cover_path).map(|()| (str_of(full.get("path")).unwrap_or("").to_string(), cover_path)))
}

/// Writes the chosen cover as series-cover.jpg beside the book (temp file + rename, the edition's own cover.jpg stays), rescans the item and
/// points ABS at it; a run that stopped half way is simply repeated (the gate only stops once ABS shows the series cover).
pub async fn apply_cover(app: &App, item_id: &str, url: &str) -> Result<String> {
    let (item_path, _) = match gate_for(app, item_id).await? {
        Ok(p) => p,
        Err(why) => return Ok(format!("kept: {why}")),
    };
    let Some(rel) = item_path.strip_prefix(&format!("{}/", app.cfg.abs_folder.trim_end_matches('/'))) else { return Ok(format!("kept: {item_path} is outside the library")) };
    let bytes = app.web.image(url).await?;
    if features(&bytes).is_none() {
        return Ok("kept: the chosen cover is no readable image".into());
    }
    let dir = app.cfg.library.join(rel);
    let tmp = dir.join(format!(".{SERIES_COVER}.tmp"));
    std::fs::write(&tmp, &bytes)?;
    std::fs::rename(&tmp, dir.join(SERIES_COVER))?;
    app.abs.post(&format!("/api/items/{item_id}/scan"), &json!({})).await?;
    let target = format!("{item_path}/{SERIES_COVER}");
    app.abs.send(reqwest::Method::PATCH, &format!("/api/items/{item_id}/cover"), &json!({"cover": target})).await?;
    let after = remember_item(app, item_id, "series cover", Some(&["cover".to_string()])).await?;
    if str_of(after.pointer("/media/coverPath")) != Some(target.as_str()) {
        return Ok(format!("not applied: ABS shows {}", str_of(after.pointer("/media/coverPath")).unwrap_or("no cover")));
    }
    Ok("applied".into())
}

fn cover_line(item: &Value, plan: &CoverPlan, result: &str) -> String {
    let chosen = plan.chosen().map(|c| format!("{} ({}{}) {}", c.asin, c.publisher, if c.ours_narrator { ", our narrator" } else { "" }, c.url)).unwrap_or_else(|| "–".into());
    format!("| {} | {} | {} | {} | {} | {chosen} | {result} |", plan.series, str_of(item.pointer("/media/metadata/title")).unwrap_or(""), publisher_of(item),
        plan.line.as_deref().unwrap_or("–"), plan.reason())
}

/// After an import's match: the series cover for the new volume (applied when it does not fit the volumes already there).
pub async fn after_import_cover(app: &App, item_id: &str) {
    let result = async {
        let libs = app.abs.libraries().await?;
        for lib in book_library_ids(&libs) {
            let items = app.abs.items(&lib).await?;
            let Some(item) = items.iter().find(|i| str_of(i.get("id")) == Some(item_id)) else { continue };
            let names = library_series(app, &lib).await?;
            let Some(plan) = cover_plan(app, &libs, &items, &names, item).await? else { return Ok::<String, crate::util::Error>("in no series with other volumes".into()) };
            let result = match plan.chosen() {
                Some(c) => apply_cover(app, item_id, &c.big).await?,
                None => "kept".into(),
            };
            return Ok(cover_line(item, &plan, &result));
        }
        Ok("item not found".into())
    }
    .await;
    match result {
        Ok(line) => log::info!("series cover {item_id}: {line}"),
        Err(e) => log::warn!("series cover {item_id}: {e}"),
    }
}

/// `--series-covers [--apply]`: every volume of a series with other volumes that is off its line; the dry run says what --apply would do.
pub async fn series_covers(app: &App, apply: bool) -> Result<String> {
    let libs = app.abs.libraries().await?;
    let (mut fit, mut rows) = (0, vec![]);
    for lib in book_library_ids(&libs) {
        let items = app.abs.items(&lib).await?;
        let names = library_series(app, &lib).await?;
        for item in &items {
            let Some(plan) = cover_plan(app, &libs, &items, &names, item).await? else { continue };
            if plan.reason().starts_with("fits") {
                fit += 1;
                continue;
            }
            let id = str_of(item.get("id")).unwrap_or("");
            let result = match (plan.chosen(), apply) {
                (Some(c), true) => apply_cover(app, id, &c.big).await.unwrap_or_else(|e| format!("not applied: {e}")),
                (Some(_), false) => match gate_for(app, id).await {
                    Ok(Ok(_)) => "would apply".into(),
                    Ok(Err(why)) => format!("would be kept: {why}"),
                    Err(e) => format!("not checked: {e}"),
                },
                (None, _) => "–".into(),
            };
            rows.push(cover_line(item, &plan, &result));
        }
    }
    Ok(format!(
        "# Series covers ({})\n\n{fit} volumes fit their series line; {} off the line or without one:\n\n| Series | Volume | Publisher | Line | Decision | Chosen cover | Result |\n|---|---|---|---|---|---|---|\n{}\n",
        if apply { "applied" } else { "dry run" },
        rows.len(),
        rows.join("\n")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authors::{Fact, Licence};

    fn m(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn series_of_an_item_by_whole_names() {
        let listing = json!({"results": [{"name": "Memory, Sorrow & Thorn", "books": [{"id": "li1"}, {"id": "li2"}]}, {"name": "Jack Reacher", "books": [{"id": "li3"}]},
                                         {"name": "Memory", "books": [{"id": "li9"}]}]});
        let names = series_names(&listing);
        let it = json!({"id": "li1", "media": {"metadata": {"seriesName": "Memory, Sorrow & Thorn #1"}}});
        assert_eq!(item_series(&it, &names), [("Memory, Sorrow & Thorn".to_string(), Some("1".to_string()))]);
        assert!(item_series(&json!({"id": "x", "media": {"metadata": {"seriesName": ""}}}), &names).is_empty());
        assert_eq!(names.get("li9"), Some(&vec!["Memory".to_string()]));
    }

    #[test]
    fn media_payload_sends_only_the_planned_fields() {
        let proposed = m(json!({"title": "T", "subtitle": "S", "authors": ["A", "B"], "narrators": ["N"], "series": ["Memory, Sorrow & Thorn #1", "Other"],
                                "publishedYear": "2010", "genres": ["G"], "tags": ["t"], "description": "D", "asin": "B1", "cover": "audible"}));
        let all: Vec<String> = proposed.keys().cloned().collect();
        let p = media_payload(&proposed, &all);
        assert_eq!(p, json!({"metadata": {"title": "T", "subtitle": "S", "authors": [{"name": "A"}, {"name": "B"}], "narrators": ["N"],
            "series": [{"name": "Memory, Sorrow & Thorn", "sequence": "1"}, {"name": "Other", "sequence": null}], "publishedYear": "2010", "genres": ["G"],
            "description": "D", "asin": "B1"}, "tags": ["t"]}));
        assert_eq!(media_payload(&proposed, &["asin".to_string(), "cover".to_string()]), json!({"metadata": {"asin": "B1"}}));
    }

    #[test]
    fn hand_fixed_narrators_survive_a_rematch() {
        // Atonement and Schachnovelle 2026-12-17: matched to the requested edition's narrator, fixed by hand to the release's reader afterwards
        for (edition, hand) in [("Edition Reader", "Jill Tanner"), ("Gert Westphal", "Reiner Unglaub")] {
            let at_match = m(json!({"title": "Atonement", "narrators": [edition], "publisher": "Old"}));
            let last = fields::fingerprints(&at_match);
            let current = m(json!({"title": "Atonement", "narrators": [hand], "publisher": "Old"}));
            let proposed = m(json!({"title": "Atonement", "narrators": [edition], "publisher": "New"}));
            for ok in [None, Some(true), Some(false)] {
                let plan = rematch_plan(&current, &last, &proposed, ok);
                assert!(!plan.writes().contains(&"narrators".to_string()), "{hand} {ok:?}");
                assert_eq!(plan.replace, ["publisher"]);
            }
        }
    }

    #[test]
    fn another_narrators_release_never_gets_the_editions_narrator_or_cover() {
        let at_match = m(json!({"narrators": ["File Reader"], "cover": "c|1|1"}));
        let last = fields::fingerprints(&at_match);
        let proposed = m(json!({"narrators": ["Edition Reader"], "cover": "audible"}));
        let plan = rematch_plan(&at_match, &last, &proposed, Some(false));
        assert!(plan.writes().is_empty(), "{plan:?}");
        assert_eq!(rematch_plan(&at_match, &last, &proposed, Some(true)).writes(), ["narrators"], "our narrator's release: the edition's names are right");
        let book = crate::naming::Book::new("Atonement", vec!["Ian McEwan".into()], None, None, "EN");
        let (body, restore) = first_match_body(&book, Some("B0CX2BRGP8"), Some("com"), Some(false));
        assert_eq!((body["overrideCover"].clone(), body["overrideDetails"].clone(), restore), (json!(false), json!(true), true));
        let (body, restore) = first_match_body(&book, Some("B0CX2BRGP8"), Some("com"), None);
        assert_eq!((body["overrideCover"].clone(), restore), (json!(true), false));
    }

    #[test]
    fn the_release_narrator_is_known_from_the_search_to_the_match() {
        let narrated: std::collections::HashSet<String> = ["g1".to_string()].into_iter().collect();
        assert_eq!(narrator_verdict("g1", &narrated, &["Karen Savage".into()]), Some(true));
        assert_eq!(narrator_verdict("g2", &narrated, &["Karen Savage".into()]), Some(false));
        assert_eq!(narrator_verdict("g2", &narrated, &[]), None);
        let dir = std::env::temp_dir().join(format!("importer-narr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut cfg = crate::config::Config::from_env();
        cfg.state = dir.join("jobs.json");
        record_release_narrator(&cfg, "aaa", false).unwrap();
        record_release_narrator(&cfg, "bbb", true).unwrap();
        assert_eq!((release_narrator(&cfg, "aaa"), release_narrator(&cfg, "bbb"), release_narrator(&cfg, "ccc")), (Some(false), Some(true), None));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn catch_up_write_must_show_the_decided_asin() {
        assert!(check_written(&json!({"media": {"metadata": {"asin": "B1"}}}), "B1").is_ok());
        assert!(check_written(&json!({"media": {"metadata": {"asin": "B2"}}}), "B1").unwrap_err().contains("B2"));
        assert!(check_written(&json!({"media": {"metadata": {"asin": null}}}), "B1").is_err());
    }

    #[test]
    fn cover_gate_only_lets_recorded_unchanged_covers_through() {
        let fp = fields::fingerprint(&json!("/audiobooks/EN/a/b/cover.jpg|10|5"));
        assert!(cover_gate(Some(&fp), "/audiobooks/EN/a/b/cover.jpg|10|5", "/audiobooks/EN/a/b/cover.jpg").is_ok());
        assert!(cover_gate(Some(&fp), "/audiobooks/EN/a/b/cover.jpg|99|6", "/audiobooks/EN/a/b/cover.jpg").unwrap_err().contains("by hand"));
        assert!(cover_gate(None, "x", "/audiobooks/EN/a/b/cover.jpg").unwrap_err().contains("never recorded"));
        assert!(cover_gate(Some(&fp), "x", "/audiobooks/EN/a/b/series-cover.jpg").unwrap_err().contains("already"));
    }

    #[test]
    fn sample_spreads_over_the_list() {
        let all: Vec<u32> = (0..100).collect();
        assert_eq!(spread(&all, 10), [0, 10, 20, 30, 40, 50, 60, 70, 80, 90]);
        assert_eq!(spread(&all[..3], 10), [0, 1, 2]);
    }

    #[test]
    fn titles_of_one_author() {
        let it = |t: &str, s: Option<&str>, a: &str| json!({"media": {"metadata": {"title": t, "subtitle": s, "authorName": a}}});
        let items = vec![it("Cloud Atlas", None, "David Mitchell"), it("The Bone Clocks", Some("A Novel"), "David Mitchell, Someone Else"),
                         it("Cloud Atlas", None, "David Mitchell"), it("Other", None, "David J. Mitchell"), it("", None, "David Mitchell")];
        assert_eq!(author_titles("David Mitchell", &items), [("Cloud Atlas".to_string(), None), ("The Bone Clocks".to_string(), Some("A Novel".to_string()))]);
    }

    #[test]
    fn report_lines_name_source_fact_and_licence() {
        let p = Photo { url: "https://upload.wikimedia.org/a.jpg".into(), source: "Wikidata", person: "Q40479".into(), fact: Fact::Work("Cloud Atlas".into()),
                        licence: Some(Licence { short: "CC BY 2.5".into(), artist: "Mariusz Kubik".into(), page: "https://commons.wikimedia.org/wiki/File:a.jpg".into() }) };
        let line = photo_line("David Mitchell", &Outcome::Found(p.clone()), "applied");
        assert_eq!(line, "| David Mitchell | Wikidata Q40479 | known work \"Cloud Atlas\" | https://upload.wikimedia.org/a.jpg, CC BY 2.5 by Mariusz Kubik (https://commons.wikimedia.org/wiki/File:a.jpg) | applied |");
        assert_eq!(photo_line("X", &Outcome::NotFound("none".into()), "–"), "| X | none | – | none | – |");
        let r = photo_record(&p, "applied", 1.0);
        assert_eq!((r["licence"].clone(), r["fact"].clone()), (json!("CC BY 2.5"), json!("known work \"Cloud Atlas\"")));
    }
}
