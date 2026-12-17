//! Metadata passes on Audiobookshelf beyond the Audible match: author photos from a second source, per-item field state (hand edits kept),
//! series covers and the catch-up of books never matched. Run after every import and by hand (`--author-photos`, `--catch-up`, `--series-covers`).
use crate::app::App;
use crate::authors::{find_photo, same_name, Author, Outcome, Photo};
use crate::catchup::{self, Verdict};
use crate::clients::http_status;
use crate::fields;
use crate::library::book_library_ids;
use crate::util::{now, percent_encode_strict, str_of, Result};
use crate::web::DAY;
use serde_json::{json, Value};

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
    let path = &app.cfg.metadata_state;
    let mut state = fields::load_state(path).unwrap_or_default();
    let authors = state.entry("authors").or_insert_with(|| json!({}));
    if let Some(o) = authors.as_object_mut() {
        o.insert(author_id.to_string(), record);
    }
    if let Err(e) = fields::save_state(path, &state) {
        log::warn!("metadata state: {e}");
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

/// After an import's Audible match: its fields recorded as ours (hand edits later are kept), then the authors' photos. Never fails the import.
pub async fn after_import(app: &App, item_id: &str) {
    let source = "audible match after import";
    match remember_item(app, item_id, source).await {
        Ok(item) => after_match_authors(app, &item).await,
        Err(e) => log::warn!("metadata state for {item_id}: {e}"),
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

/// Records the item's fields as they are now as "last written by us" (after an import's match or a catch-up match).
pub async fn remember_item(app: &App, item_id: &str, source: &str) -> Result<Value> {
    let item = app.abs.get(&format!("/api/items/{item_id}?expanded=1"), crate::clients::DEFAULT_TIMEOUT).await?;
    let stamp = cover_stamp(&app.cfg, str_of(item.pointer("/media/coverPath")).unwrap_or(""));
    let path = &app.cfg.metadata_state;
    let mut state = fields::load_state(path)?;
    fields::record_item(&mut state, item_id, &fields::snapshot(&item, &stamp), source, now());
    fields::save_state(path, &state)?;
    Ok(item)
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

/// `--catch-up [--apply]`: every book without an ASIN in the EN and DE libraries; certain ones matched (with --apply), uncertain ones listed.
pub async fn catch_up(app: &App, apply: bool) -> Result<String> {
    let libs = app.abs.libraries().await?;
    let mut certain = vec![];
    let mut uncertain = vec![];
    let mut failed = vec![];
    for lib in book_library_ids(&libs) {
        for item in app.abs.items(&lib).await? {
            if !fields::is_empty(item.pointer("/media/metadata/asin").unwrap_or(&Value::Null)) {
                continue;
            }
            let lang = crate::owned::item_language(&item, &libs);
            let (title, author) = catchup::search_query(&item);
            let mut found = vec![];
            let mut error = None;
            for region in catch_up_regions(&lang) {
                match audible_search(app, region, &title, &author).await {
                    Ok(products) => found.extend(products.into_iter().map(|p| (region.to_string(), p))),
                    Err(e) => error = Some(format!("Audible {region}: {e}")),
                }
            }
            if catch_up_regions(&lang).is_empty() {
                continue;
            }
            if let Some(e) = error {
                failed.push(format!("- {} – {e}", ours(&item)));
                continue;
            }
            match catchup::decide(&item, &lang, &found) {
                Verdict::Certain { region, product } => {
                    let plan = catchup::catch_up_plan(&item, &product);
                    let mut result = "dry run".to_string();
                    if apply {
                        let id = str_of(item.get("id")).unwrap_or("");
                        let asin = str_of(product.get("asin")).unwrap_or("");
                        result = match app.abs.post(&format!("/api/items/{id}/match"), &catchup::match_body(&region, asin)).await {
                            Ok(_) => match remember_item(app, id, &format!("audible:{asin}")).await {
                                Ok(_) => "matched".to_string(),
                                Err(e) => format!("matched, state not saved: {e}"),
                            },
                            Err(e) => format!("not matched: {e}"),
                        };
                        log::info!("catch-up {}: {result}", ours(&item));
                    }
                    certain.push(format!("| {} | {} | {} | {} | {result} |", ours(&item), theirs(&region, &product), plan.fill.join(", "), plan.kept.join(", ")));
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
        "# Catch-up of books never matched ({})\n\n{} certain, {} uncertain, {} not checked (Audible did not answer)\n\nRule: same title + author, same language, our narrator (when known), same length (±2 %, at least ±3 min), one recording. A match fills empty fields only.\n\n## Sample of the certain ones (10, spread over the list)\n\n{head}\n{}\n\n## Uncertain (for the owner, never guessed)\n\n{}\n\n## Not checked\n\n{}\n\n## All certain\n\n{head}\n{}\n",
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authors::{Fact, Licence};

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
