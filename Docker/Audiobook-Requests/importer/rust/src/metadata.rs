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
        Ok(item) => {
            after_import_cover(app, item_id).await;
            after_match_authors(app, &item).await;
        }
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
                    let plan = catchup::catch_up_plan(&item, &[], &product);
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

/// A series of an ABS item from the minified listing ("Name #2, Other #1") as (name, number).
pub fn item_series(item: &Value) -> Vec<(String, f64)> {
    str_of(item.pointer("/media/metadata/seriesName"))
        .unwrap_or("")
        .split(", ")
        .filter(|s| !s.trim().is_empty())
        .map(|s| match s.rsplit_once(" #") {
            Some((name, n)) => (name.trim().to_string(), n.trim().parse().unwrap_or(f64::INFINITY)),
            None => (s.trim().to_string(), f64::INFINITY),
        })
        .collect()
}

fn publisher_of(item: &Value) -> String {
    str_of(item.pointer("/media/metadata/publisher")).unwrap_or("").to_string()
}

pub struct CoverPlan {
    pub series: String,
    pub line: Option<String>,
    pub choice: Choice,
    pub candidates: Vec<Candidate>,
    pub big: Vec<String>,
}

impl CoverPlan {
    pub fn chosen(&self) -> Option<(&Candidate, &str)> {
        match &self.choice {
            Choice::Switch { index, .. } => self.candidates.get(*index).map(|c| (c, self.big[*index].as_str())),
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
pub async fn cover_plan(app: &App, libs: &[Value], items: &[Value], item: &Value) -> Result<Option<CoverPlan>> {
    let Some((series, _)) = item_series(item).into_iter().next() else { return Ok(None) };
    let id = str_of(item.get("id")).unwrap_or("");
    let others: Vec<&Value> = items.iter().filter(|o| str_of(o.get("id")) != Some(id) && item_series(o).iter().any(|(n, _)| *n == series)).collect();
    if others.is_empty() {
        return Ok(None);
    }
    let volumes: Vec<(String, f64)> = others.iter().map(|o| (publisher_of(o), item_series(o).into_iter().find(|(n, _)| *n == series).map(|s| s.1).unwrap_or(f64::INFINITY))).collect();
    let line = covers::series_line(&volumes);
    let own_pub = publisher_of(item);
    if line.is_none() || line.as_deref() == Some(catchup::publisher_key(&own_pub).as_str()) {
        let choice = covers::choose(&own_pub, None, line.as_deref(), &[], &[]);
        return Ok(Some(CoverPlan { series, line, choice, candidates: vec![], big: vec![] }));
    }
    let mut line_covers = vec![];
    for o in others.iter().filter(|o| line.as_deref() == Some(catchup::publisher_key(&publisher_of(o)).as_str())) {
        if let Some(f) = cover_features(app, str_of(o.get("id")).unwrap_or("")).await {
            line_covers.push(f);
        }
    }
    let lang = crate::owned::item_language(item, libs);
    let own_asin = str_of(item.pointer("/media/metadata/asin")).unwrap_or("").to_string();
    let (title, author) = catchup::search_query(item);
    let mut candidates = vec![];
    let mut big = vec![];
    for region in catch_up_regions(&lang) {
        for p in audible_search(app, region, &title, &author).await? {
            let same = crate::owned::Wanted::from_product(&p).is_some_and(|w| w.language == lang && crate::owned::same_book(&w, item));
            let asin = str_of(p.get("asin")).unwrap_or("").to_string();
            let small = str_of(p.pointer("/product_images/500")).map(String::from);
            if !same || asin == own_asin || candidates.iter().any(|c: &Candidate| c.asin == asin) {
                continue;
            }
            let Some(small) = small else { continue };
            let feat = app.web.image(&small).await.ok().and_then(|b| features(&b));
            big.push(str_of(p.pointer("/product_images/1024")).map(String::from).unwrap_or_else(|| small.clone()));
            candidates.push(Candidate { asin, publisher: str_of(p.get("publisher_name")).unwrap_or("").to_string(), url: small, features: feat });
        }
    }
    let own = cover_features(app, id).await;
    let choice = covers::choose(&own_pub, own.as_ref(), line.as_deref(), &line_covers, &candidates);
    Ok(Some(CoverPlan { series, line, choice, candidates, big }))
}

pub const SERIES_COVER: &str = "series-cover.jpg";

/// Writes the chosen cover as series-cover.jpg next to the book (the edition's own cover.jpg stays), rescans the item, points ABS at it.
/// Only when the cover is still the one we last recorded (a cover changed by hand is kept).
pub async fn apply_cover(app: &App, item: &Value, url: &str) -> Result<String> {
    let id = str_of(item.get("id")).unwrap_or("");
    let full = app.abs.get(&format!("/api/items/{id}?expanded=1"), crate::clients::DEFAULT_TIMEOUT).await?;
    let cover_path = str_of(full.pointer("/media/coverPath")).unwrap_or("").to_string();
    let state = fields::load_state(&app.cfg.metadata_state)?;
    let last = fields::last_fields(&state, id).and_then(|l| str_of(l.get("cover")).map(String::from));
    if last.as_deref() != Some(fields::fingerprint(&json!(cover_stamp(&app.cfg, &cover_path))).as_str()) {
        return Ok("kept: cover changed by hand (or never recorded by us)".into());
    }
    let item_path = str_of(full.get("path")).unwrap_or("");
    let Some(rel) = item_path.strip_prefix(&format!("{}/", app.cfg.abs_folder.trim_end_matches('/'))) else { return Ok(format!("kept: {item_path} is outside the library")) };
    let target = app.cfg.library.join(rel).join(SERIES_COVER);
    if target.exists() {
        return Ok(format!("kept: {SERIES_COVER} already there"));
    }
    let bytes = app.web.image(url).await?;
    if features(&bytes).is_none() {
        return Ok("kept: the chosen cover is no readable image".into());
    }
    std::fs::write(&target, &bytes)?;
    app.abs.post(&format!("/api/items/{id}/scan"), &json!({})).await?;
    app.abs.send(reqwest::Method::PATCH, &format!("/api/items/{id}/cover"), &json!({"cover": format!("{item_path}/{SERIES_COVER}")})).await?;
    remember_item(app, id, "series cover").await?;
    Ok("applied".into())
}

fn cover_line(item: &Value, plan: &CoverPlan, result: &str) -> String {
    let chosen = plan.chosen().map(|(c, _)| format!("{} ({}) {}", c.asin, c.publisher, c.url)).unwrap_or_else(|| "–".into());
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
            let Some(plan) = cover_plan(app, &libs, &items, item).await? else { return Ok::<String, crate::util::Error>("in no series with other volumes".into()) };
            let result = match plan.chosen() {
                Some((_, big)) => apply_cover(app, item, big).await?,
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

/// `--series-covers [--apply]`: every volume of a series with other volumes; the ones off the series line with their choice.
pub async fn series_covers(app: &App, apply: bool) -> Result<String> {
    let libs = app.abs.libraries().await?;
    let (mut fit, mut rows) = (0, vec![]);
    for lib in book_library_ids(&libs) {
        let items = app.abs.items(&lib).await?;
        for item in &items {
            let Some(plan) = cover_plan(app, &libs, &items, item).await? else { continue };
            if plan.candidates.is_empty() && matches!(plan.choice, Choice::Keep(_)) && plan.reason().starts_with("fits") {
                fit += 1;
                continue;
            }
            let result = match (plan.chosen(), apply) {
                (Some((_, big)), true) => apply_cover(app, item, big).await.unwrap_or_else(|e| format!("not applied: {e}")),
                (Some(_), false) => "dry run".into(),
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

    #[test]
    fn series_of_a_minified_item() {
        let it = json!({"media": {"metadata": {"seriesName": "Jack Reacher #15, Lee Child Collection #2.5, Standalone"}}});
        assert_eq!(item_series(&it), [("Jack Reacher".to_string(), 15.0), ("Lee Child Collection".to_string(), 2.5), ("Standalone".to_string(), f64::INFINITY)]);
        assert!(item_series(&json!({"media": {"metadata": {"seriesName": ""}}})).is_empty());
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
