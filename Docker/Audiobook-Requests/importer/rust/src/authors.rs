//! Author photo when Audible has none: the Wikidata portrait (P18) or the Wikipedia article's image under a free licence, else the
//! Open Library author photo. Only for a confirmed match of that person: the same name plus a second fact (a book of theirs that is in
//! our library, found as their work on Wikidata or Open Library, or the birth year from the author's description). The name must be a label of
//! that person, not an alias (a pen name's books would otherwise get the real person's portrait). Open Library photos state no licence: listed, not used.
use crate::config::Config;
use crate::owned::{same_title, search_title};
use crate::ranking::norm_name;
use crate::util::str_of;
use crate::web::{Fetch, DAY};
use regex::Regex;
use serde_json::Value;
use std::fmt;
use std::sync::LazyLock;

const TTL: f64 = 30.0 * DAY;
const MAX_PEOPLE: usize = 10;
const MAX_TITLES: usize = 5;
pub const THUMB_WIDTH: u32 = 500;

/// An ABS author and the titles of their books in the library.
#[derive(Clone, Debug, Default)]
pub struct Author {
    pub id: String,
    pub name: String,
    pub description: String,
    pub titles: Vec<(String, Option<String>)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fact {
    Work(String),
    BirthYear(i32),
}

impl fmt::Display for Fact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fact::Work(t) => write!(f, "known work \"{t}\""),
            Fact::BirthYear(y) => write!(f, "birth year {y}"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub id: String,
    /// labels and aliases (for works); identity uses `labels` only
    pub names: Vec<String>,
    pub labels: Vec<String>,
    pub human: bool,
    pub birth_year: Option<i32>,
    pub images: Vec<String>,
    pub works: Vec<String>,
    pub wikis: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Licence {
    pub short: String,
    pub artist: String,
    pub page: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    pub url: String,
    pub source: &'static str,
    pub person: String,
    pub fact: Fact,
    pub licence: Option<Licence>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Found(Photo),
    NotFound(String),
    /// a source could not be asked: nothing decided, the next pass asks again
    Failed(String),
}

fn strings(v: Option<&Value>, key: &str) -> Vec<String> {
    let mut out = vec![];
    for lang in v.and_then(Value::as_object).into_iter().flat_map(|o| o.values()) {
        match lang {
            Value::Array(a) => out.extend(a.iter().filter_map(|x| str_of(x.get(key)).map(String::from))),
            other => out.extend(str_of(other.get(key)).map(String::from)),
        }
    }
    out
}

fn claim_values<'a>(e: &'a Value, prop: &str) -> impl Iterator<Item = &'a Value> {
    e.pointer(&format!("/claims/{prop}")).and_then(Value::as_array).into_iter().flatten().filter_map(|c| c.pointer("/mainsnak/datavalue/value"))
}

/// The people (and other items) of a `wbgetentities` answer: labels + aliases in every language asked, human (P31 = Q5),
/// birth year (P569 at year precision or better), image (P18), notable works (P800), Wikipedia articles (en, de).
pub fn people(entities: &Value) -> Vec<Person> {
    let mut out = vec![];
    for (id, e) in entities.get("entities").and_then(Value::as_object).into_iter().flatten() {
        if e.get("missing").is_some() {
            continue;
        }
        let labels = strings(e.get("labels"), "value");
        let mut names = labels.clone();
        names.extend(strings(e.get("aliases"), "value"));
        names.dedup();
        let birth_year = claim_values(e, "P569")
            .find(|v| v.get("precision").and_then(Value::as_i64).unwrap_or(0) >= 9)
            .and_then(|v| str_of(v.get("time")))
            .and_then(|t| t.trim_start_matches('+').split('-').next().and_then(|y| y.parse().ok()));
        let wikis = ["enwiki", "dewiki"]
            .iter()
            .filter_map(|site| str_of(e.pointer(&format!("/sitelinks/{site}/title"))).map(|t| (site[..2].to_string(), t.to_string())))
            .collect();
        out.push(Person {
            id: id.clone(),
            names,
            labels,
            human: claim_values(e, "P31").any(|v| str_of(v.get("id")) == Some("Q5")),
            birth_year,
            images: claim_values(e, "P18").filter_map(Value::as_str).map(String::from).collect(),
            works: claim_values(e, "P800").filter_map(|v| str_of(v.get("id"))).map(String::from).collect(),
            wikis,
        });
    }
    out
}

/// The same name: case, accents, punctuation and spaces ignored ("Carlos Ruiz Zafon" = "Carlos Ruiz Zafón"), nothing more.
pub fn same_name(name: &str, names: &[String]) -> bool {
    let key = norm_name(name);
    !key.is_empty() && names.iter().any(|n| norm_name(n) == key)
}

static BORN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:born|geboren)\b[^.;]{0,60}?\b(1[5-9]\d\d|20[0-2]\d)\b").unwrap());

/// "… was born in Hampshire in 1969 …" → 1969: only a year after "born" in the same sentence.
pub fn born_in(description: &str) -> Option<i32> {
    BORN.captures(description).and_then(|m| m[1].parse().ok())
}

/// A work label that names one of the author's books in our library.
pub fn work_fact(labels: &[String], titles: &[(String, Option<String>)]) -> Option<Fact> {
    for (title, subtitle) in titles {
        if labels.iter().any(|l| same_title((l, None), (title, subtitle.as_deref()), &[])) {
            return Some(Fact::Work(title.clone()));
        }
    }
    None
}

/// Exactly one confirmed person, else none: two people of that name with a known work each would be a guess.
pub fn one_confirmed(found: Vec<(Person, Option<Fact>)>, name: &str) -> Result<(Person, Fact), String> {
    let named = found.len();
    let mut confirmed: Vec<(Person, Fact)> = found.into_iter().filter_map(|(p, f)| f.map(|f| (p, f))).collect();
    match confirmed.len() {
        1 => Ok(confirmed.remove(0)),
        0 => Err(format!("{named} Wikidata people named {name}, none with a second fact")),
        n => Err(format!("{n} Wikidata people named {name} with a second fact each: ambiguous")),
    }
}

static TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());
static FREE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:cc0(?:-1\.0)?|pd(?:-[a-z0-9.-]+)?|public-domain|cc-by(?:-sa)?(?:-\d(?:\.\d)?)?(?:-[a-z]{2,})?)$").unwrap());

fn licence_key(s: &str) -> String {
    let k = s.trim().to_lowercase().replace([' ', '_'], "-");
    if k == "public-domain" || k.starts_with("public-domain-") {
        "pd".to_string()
    } else {
        k
    }
}

/// A free licence for reuse: CC0, public domain, CC BY or CC BY-SA (any version or port). Never NC, ND, fair use or "non-free".
pub fn free_licence(page: &Value) -> Result<Licence, String> {
    if page.get("missing").is_some() || page.get("imageinfo").is_none() {
        return Err("file not on Wikimedia Commons (not free)".to_string());
    }
    let meta = page.pointer("/imageinfo/0/extmetadata").cloned().unwrap_or(Value::Null);
    let field = |k: &str| str_of(meta.pointer(&format!("/{k}/value"))).unwrap_or("").to_string();
    let short = field("LicenseShortName");
    if ["true", "1", "yes"].contains(&field("NonFree").to_lowercase().as_str()) {
        return Err(format!("non-free file ({short})"));
    }
    let free = [field("License"), short.clone()].iter().any(|l| {
        let k = licence_key(l);
        !k.is_empty() && FREE.is_match(&k) && !k.split('-').any(|part| part == "nc" || part == "nd")
    });
    if !free {
        return Err(format!("licence not free: {}", if short.is_empty() { "unknown" } else { &short }));
    }
    Ok(Licence {
        short,
        artist: TAGS.replace_all(&field("Artist"), "").trim().to_string(),
        page: str_of(page.pointer("/imageinfo/0/descriptionurl")).unwrap_or("").to_string(),
    })
}

/// The thumbnail URL of a Commons `imageinfo` answer, without tracking parameters (ABS takes the file type from the URL).
pub fn thumb_url(page: &Value) -> Option<String> {
    let info = page.pointer("/imageinfo/0")?;
    let url = str_of(info.get("thumburl")).or_else(|| str_of(info.get("url")))?;
    Some(url.split('?').next().unwrap_or(url).to_string())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OlPerson {
    pub key: String,
    pub names: Vec<String>,
    pub birth_year: Option<i32>,
    pub top_work: String,
    pub works: u64,
}

static YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(1[5-9]\d\d|20[0-2]\d)\b").unwrap());

pub fn ol_people(search: &Value) -> Vec<OlPerson> {
    search
        .get("docs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let mut names = vec![str_of(d.get("name"))?.to_string()];
            names.extend(d.get("alternate_names").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(String::from));
            Some(OlPerson {
                key: str_of(d.get("key"))?.trim_start_matches("/authors/").to_string(),
                names,
                birth_year: str_of(d.get("birth_date")).and_then(|b| YEAR.captures(b)).and_then(|m| m[1].parse().ok()),
                top_work: str_of(d.get("top_work")).unwrap_or("").to_string(),
                works: d.get("work_count").and_then(Value::as_u64).unwrap_or(0),
            })
        })
        .collect()
}

/// Open Library often has one person under several records: every confirmed record is that person, the one with the most works first.
pub fn ol_confirmed(found: Vec<(OlPerson, Option<Fact>)>) -> Vec<(OlPerson, Fact)> {
    let mut confirmed: Vec<(OlPerson, Fact)> = found.into_iter().filter_map(|(p, f)| f.map(|f| (p, f))).collect();
    confirmed.sort_by(|a, b| b.0.works.cmp(&a.0.works));
    confirmed
}

/// The positive photo ids of an Open Library author record (-1 marks a removed photo).
pub fn ol_photos(record: &Value) -> Vec<i64> {
    record.get("photos").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).filter(|id| *id > 0).collect()
}

/// A source answered (Ok) or the lookup failed (Err: HTTP error, timeout). A failed lookup stops the search for this author: a lower source
/// is never used because a higher one could not be asked, the next pass asks again.
type Asked<T> = Result<T, String>;

fn enc(s: &str) -> String {
    crate::util::percent_encode_strict(s)
}

async fn ask<W: Fetch>(web: &W, what: &str, url: &str) -> Asked<Value> {
    web.json(url, TTL).await.map_err(|e| format!("{what}: {e}"))
}

async fn entities<W: Fetch>(web: &W, cfg: &Config, ids: &[String]) -> Asked<Vec<Person>> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let url = format!("{}/w/api.php?action=wbgetentities&format=json&props=labels%7Caliases%7Cclaims%7Csitelinks&languages=en%7Cde%7Cmul%7Cfr%7Ces%7Cit&ids={}", cfg.wikidata_url, enc(&ids.join("|")));
    Ok(people(&ask(web, "Wikidata", &url).await?))
}

/// One of our titles among the person's works on Wikidata: their notable works (P800), else items with them as author (P50) found by title.
async fn wikidata_work<W: Fetch>(web: &W, cfg: &Config, p: &Person, author: &Author) -> Asked<Option<Fact>> {
    let notable = entities(web, cfg, &p.works.iter().take(50).cloned().collect::<Vec<_>>()).await?;
    let labels: Vec<String> = notable.into_iter().flat_map(|w| w.names).collect();
    if let Some(f) = work_fact(&labels, &author.titles) {
        return Ok(Some(f));
    }
    for (title, subtitle) in author.titles.iter().take(MAX_TITLES) {
        let q = format!("haswbstatement:P50={} {}", p.id, search_title(title));
        let url = format!("{}/w/api.php?action=query&format=json&list=search&srnamespace=0&srlimit=10&srsearch={}", cfg.wikidata_url, enc(&q));
        let hits = ask(web, "Wikidata search", &url).await?;
        let ids: Vec<String> = hits.pointer("/query/search").and_then(Value::as_array).into_iter().flatten().filter_map(|h| str_of(h.get("title")).map(String::from)).collect();
        let labels: Vec<String> = entities(web, cfg, &ids).await?.into_iter().flat_map(|w| w.names).collect();
        if let Some(f) = work_fact(&labels, &[(title.clone(), subtitle.clone())]) {
            return Ok(Some(f));
        }
    }
    Ok(None)
}

async fn wikidata_person<W: Fetch>(web: &W, cfg: &Config, author: &Author) -> Asked<Result<(Person, Fact), String>> {
    let url = format!("{}/w/api.php?action=wbsearchentities&format=json&type=item&language=en&uselang=en&limit=20&search={}", cfg.wikidata_url, enc(&author.name));
    let found = ask(web, "Wikidata", &url).await?;
    let ids: Vec<String> = found.get("search").and_then(Value::as_array).into_iter().flatten().filter_map(|r| str_of(r.get("id")).map(String::from)).collect();
    let named: Vec<Person> = entities(web, cfg, &ids).await?.into_iter().filter(|p| p.human && same_name(&author.name, &p.labels)).take(MAX_PEOPLE).collect();
    let year = born_in(&author.description);
    let mut checked = vec![];
    for p in named {
        let fact = match wikidata_work(web, cfg, &p, author).await? {
            Some(f) => Some(f),
            None => year.filter(|y| Some(*y) == p.birth_year).map(Fact::BirthYear),
        };
        checked.push((p, fact));
    }
    Ok(one_confirmed(checked, &author.name))
}

/// A Commons file under a free licence: (licence, thumbnail URL); Ok(Err) = not free or not on Commons.
async fn commons_file<W: Fetch>(web: &W, cfg: &Config, file: &str) -> Asked<Result<(Licence, String), String>> {
    let title = format!("File:{}", file.trim_start_matches("File:").replace('_', " "));
    let url = format!(
        "{}/w/api.php?action=query&format=json&prop=imageinfo&iiprop=url%7Cextmetadata&iiurlwidth={THUMB_WIDTH}&iiextmetadatafilter=License%7CLicenseShortName%7CArtist%7CNonFree&titles={}",
        cfg.commons_url,
        enc(&title)
    );
    let v = ask(web, "Commons", &url).await?;
    let page = v.pointer("/query/pages").and_then(Value::as_object).and_then(|p| p.values().next()).cloned().unwrap_or(Value::Null);
    Ok(free_licence(&page).map_err(|e| format!("{title}: {e}")).and_then(|lic| thumb_url(&page).map(|u| (lic, u)).ok_or_else(|| format!("{title}: no image URL"))))
}

async fn wikipedia_image<W: Fetch>(web: &W, cfg: &Config, lang: &str, article: &str) -> Asked<Option<String>> {
    let base = cfg.wikipedia_url.replace("{lang}", lang);
    let url = format!("{base}/w/api.php?action=query&format=json&redirects=1&prop=pageimages&piprop=name&titles={}", enc(article));
    let v = ask(web, "Wikipedia", &url).await?;
    Ok(v.pointer("/query/pages").and_then(Value::as_object).and_then(|p| p.values().find_map(|pg| str_of(pg.get("pageimage")).map(String::from))))
}

async fn open_library<W: Fetch>(web: &W, cfg: &Config, author: &Author, birth: Option<i32>) -> Asked<Result<Photo, String>> {
    let url = format!("{}/search/authors.json?limit=20&q={}", cfg.openlibrary_url, enc(&author.name));
    let found = ask(web, "Open Library", &url).await?;
    let named: Vec<OlPerson> = ol_people(&found).into_iter().filter(|p| same_name(&author.name, &p.names)).take(MAX_PEOPLE).collect();
    if named.is_empty() {
        return Ok(Err(format!("Open Library: nobody named {}", author.name)));
    }
    let mut checked = vec![];
    for p in named {
        let mut fact = work_fact(std::slice::from_ref(&p.top_work), &author.titles);
        if fact.is_none() {
            let works = ask(web, "Open Library", &format!("{}/authors/{}/works.json?limit=200", cfg.openlibrary_url, p.key)).await?;
            let titles: Vec<String> = works.get("entries").and_then(Value::as_array).into_iter().flatten().filter_map(|w| str_of(w.get("title")).map(String::from)).collect();
            fact = work_fact(&titles, &author.titles);
        }
        if fact.is_none() {
            fact = birth.filter(|y| Some(*y) == p.birth_year).map(Fact::BirthYear);
        }
        checked.push((p, fact));
    }
    let confirmed = ol_confirmed(checked);
    if confirmed.is_empty() {
        return Ok(Err(format!("Open Library: nobody named {} with a second fact", author.name)));
    }
    for (p, fact) in confirmed {
        let record = ask(web, "Open Library", &format!("{}/authors/{}.json", cfg.openlibrary_url, p.key)).await?;
        if let Some(id) = ol_photos(&record).first() {
            // Open Library states no licence for author photos; the spec allows free licences only (owner to decide, review 2026-12-17).
            return Ok(Err(format!("Open Library {} ({fact}): photo {}/a/id/{id}-L.jpg found, licence not stated, not used", p.key, cfg.openlibrary_covers_url)));
        }
    }
    Ok(Err("Open Library: confirmed, but no photo".to_string()))
}

async fn search<W: Fetch>(web: &W, cfg: &Config, author: &Author) -> Asked<Result<Photo, String>> {
    let mut why = vec![];
    let mut birth = born_in(&author.description);
    match wikidata_person(web, cfg, author).await? {
        Ok((p, fact)) => {
            birth = birth.or(p.birth_year);
            for file in &p.images {
                match commons_file(web, cfg, file).await? {
                    Ok((licence, url)) => return Ok(Ok(Photo { url, source: "Wikidata", person: p.id.clone(), fact, licence: Some(licence) })),
                    Err(e) => why.push(e),
                }
            }
            for (lang, article) in &p.wikis {
                match wikipedia_image(web, cfg, lang, article).await? {
                    Some(file) => match commons_file(web, cfg, &file).await? {
                        Ok((licence, url)) => return Ok(Ok(Photo { url, source: "Wikipedia", person: p.id.clone(), fact, licence: Some(licence) })),
                        Err(e) => why.push(format!("{lang}.wikipedia {e}")),
                    },
                    None => why.push(format!("{lang}.wikipedia: no article image")),
                }
            }
            if p.images.is_empty() && p.wikis.is_empty() {
                why.push(format!("Wikidata {} ({fact}): no image", p.id));
            }
        }
        Err(e) => why.push(e),
    }
    Ok(match open_library(web, cfg, author, birth).await? {
        Ok(photo) => Ok(photo),
        Err(e) => {
            why.push(e);
            Err(why.join("; "))
        }
    })
}

/// Wikidata portrait, then the Wikipedia article's image (both only under a free licence), then Open Library: the first confirmed photo.
pub async fn find_photo<W: Fetch>(web: &W, cfg: &Config, author: &Author) -> Outcome {
    match search(web, cfg, author).await {
        Ok(Ok(photo)) => Outcome::Found(photo),
        Ok(Err(why)) => Outcome::NotFound(why),
        Err(e) => Outcome::Failed(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn titles(t: &[&str]) -> Vec<(String, Option<String>)> {
        t.iter().map(|s| (s.to_string(), None)).collect()
    }

    fn entity(label: &str, human: bool, born: Option<(&str, i64)>, image: Option<&str>) -> Value {
        let mut claims = json!({"P31": [{"mainsnak": {"datavalue": {"value": {"id": if human { "Q5" } else { "Q571" }}}}}]});
        if let Some((t, precision)) = born {
            claims["P569"] = json!([{"mainsnak": {"datavalue": {"value": {"time": t, "precision": precision}}}}]);
        }
        if let Some(i) = image {
            claims["P18"] = json!([{"mainsnak": {"datavalue": {"value": i}}}]);
        }
        json!({"labels": {"en": {"value": label}}, "aliases": {"en": [{"value": format!("{label} (alias)")}]}, "claims": claims,
               "sitelinks": {"enwiki": {"title": format!("{label} (author)")}}})
    }

    #[test]
    fn people_from_wbgetentities() {
        let v = json!({"entities": {"Q40479": entity("David Mitchell", true, Some(("+1969-01-12T00:00:00Z", 11)), Some("David Mitchell by Kubik.JPG")),
                                    "Q1": entity("David Mitchell", true, Some(("+1600-00-00T00:00:00Z", 7)), None),
                                    "Q2": entity("Cloud Atlas", false, None, None), "Q3": {"id": "Q3", "missing": ""}}});
        let mut ps = people(&v);
        ps.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(ps.len(), 3);
        let dm = ps.iter().find(|p| p.id == "Q40479").unwrap();
        assert!(dm.human);
        assert_eq!(dm.birth_year, Some(1969));
        assert_eq!(dm.images, ["David Mitchell by Kubik.JPG"]);
        assert_eq!(dm.names, ["David Mitchell", "David Mitchell (alias)"]);
        assert_eq!(dm.wikis, [("en".to_string(), "David Mitchell (author)".to_string())]);
        assert_eq!(ps.iter().find(|p| p.id == "Q1").unwrap().birth_year, None, "century precision is no birth year");
        assert!(!ps.iter().find(|p| p.id == "Q2").unwrap().human);
    }

    #[test]
    fn names_must_be_the_same_not_similar() {
        assert!(same_name("Carlos Ruiz Zafon", &["Carlos Ruiz Zafón".into()]));
        assert!(same_name("david  mitchell", &["David Mitchell".into()]));
        assert!(!same_name("David Mitchell", &["David J. Mitchell".into(), "Dave Mitchell".into(), "David Mitchell Jr.".into()]));
        assert!(!same_name("Lev Grossman", &["Lev".into()]));
        assert!(!same_name("", &["".into()]));
    }

    #[test]
    fn birth_year_only_after_born() {
        assert_eq!(born_in("David Mitchell was born in Southport, Merseyside, in 1969 and grew up in Worcestershire."), Some(1969));
        assert_eq!(born_in("Geboren 1985 in Wetzikon."), Some(1985));
        assert_eq!(born_in("Her novel of 1892 is a classic."), None);
        assert_eq!(born_in("She was born in Ohio. In 1990 she moved."), None);
    }

    #[test]
    fn a_known_work_is_one_of_our_titles() {
        let ours = titles(&["Cloud Atlas (20th Anniversary Edition)", "The Bone Clocks"]);
        assert_eq!(work_fact(&["Der Wolkenatlas".into(), "Cloud Atlas".into()], &ours), Some(Fact::Work("Cloud Atlas (20th Anniversary Edition)".into())));
        assert_eq!(work_fact(&["The Magicians: A Novel".into()], &titles(&["The Magicians"])), Some(Fact::Work("The Magicians".into())));
        assert_eq!(work_fact(&["Black Swan Green".into()], &ours), None);
        assert_eq!(work_fact(&[], &ours), None);
    }

    #[test]
    fn exactly_one_confirmed_person() {
        let p = |id: &str| Person { id: id.into(), human: true, ..Person::default() };
        let one = one_confirmed(vec![(p("Q1"), None), (p("Q40479"), Some(Fact::Work("Cloud Atlas".into())))], "David Mitchell").unwrap();
        assert_eq!((one.0.id.as_str(), one.1), ("Q40479", Fact::Work("Cloud Atlas".into())));
        assert!(one_confirmed(vec![(p("Q1"), None), (p("Q2"), None)], "X").unwrap_err().contains("none with a second fact"));
        let two = one_confirmed(vec![(p("Q1"), Some(Fact::BirthYear(1969))), (p("Q2"), Some(Fact::Work("A".into())))], "X");
        assert!(two.unwrap_err().contains("ambiguous"));
        assert!(one_confirmed(vec![], "X").is_err());
    }

    fn file(license: &str, short: &str, nonfree: Option<&str>) -> Value {
        let mut meta = json!({"License": {"value": license}, "LicenseShortName": {"value": short}, "Artist": {"value": "<a href=\"x\">Mariusz Kubik</a>"}});
        if let Some(n) = nonfree {
            meta["NonFree"] = json!({"value": n});
        }
        json!({"title": "File:X.jpg", "imageinfo": [{"thumburl": "https://upload.wikimedia.org/x/500px-X.jpg?utm_source=commons", "url": "https://upload.wikimedia.org/x/X.jpg",
               "descriptionurl": "https://commons.wikimedia.org/wiki/File:X.jpg", "extmetadata": meta}]})
    }

    #[test]
    fn only_free_licences() {
        for (l, s) in [("cc-by-2.5", "CC BY 2.5"), ("cc-by-sa-4.0", "CC BY-SA 4.0"), ("cc0", "CC0"), ("pd", "Public domain"), ("cc-by-sa-3.0-de", "CC BY-SA 3.0 de"), ("", "Public domain")] {
            let lic = free_licence(&file(l, s, None)).unwrap_or_else(|e| panic!("{l}: {e}"));
            assert_eq!(lic.artist, "Mariusz Kubik");
        }
        for (l, s) in [("cc-by-nc-2.0", "CC BY-NC 2.0"), ("cc-by-nd-4.0", "CC BY-ND 4.0"), ("cc-by-nc-sa-3.0", "CC BY-NC-SA 3.0"), ("", "Fair use"), ("", ""), ("gfdl", "GFDL"), ("cc-by-nc", "CC BY-NC"), ("cc-by-nd", "")] {
            assert!(free_licence(&file(l, s, None)).is_err(), "{l} {s} must not pass");
        }
        assert!(free_licence(&file("cc-by-4.0", "CC BY 4.0", Some("true"))).is_err());
        assert!(free_licence(&json!({"title": "File:Local.jpg", "missing": ""})).unwrap_err().contains("not on Wikimedia Commons"));
        assert_eq!(thumb_url(&file("cc0", "CC0", None)).as_deref(), Some("https://upload.wikimedia.org/x/500px-X.jpg"));
    }

    #[test]
    fn a_pen_name_is_no_label_of_the_real_person() {
        let v = json!({"entities": {"Q34660": {"labels": {"en": {"value": "J. K. Rowling"}}, "aliases": {"en": [{"value": "Robert Galbraith"}]},
            "claims": {"P31": [{"mainsnak": {"datavalue": {"value": {"id": "Q5"}}}}]}}}});
        let p = &people(&v)[0];
        assert!(!same_name("Robert Galbraith", &p.labels));
        assert!(same_name("J. K. Rowling", &p.labels));
        assert!(p.names.contains(&"Robert Galbraith".to_string()), "aliases still name works");
    }

    /// Answers by URL substring, in order; records every URL asked.
    struct Fake {
        answers: Vec<(&'static str, Result<Value, String>)>,
        asked: std::sync::Mutex<Vec<String>>,
    }

    impl Fetch for Fake {
        async fn json(&self, url: &str, _ttl: f64) -> crate::util::Result<Value> {
            self.asked.lock().unwrap().push(url.to_string());
            match self.answers.iter().find(|(k, _)| url.contains(k)) {
                Some((_, Ok(v))) => Ok(v.clone()),
                Some((_, Err(e))) => Err(e.clone().into()),
                None => Ok(json!({})),
            }
        }
    }

    fn fake(answers: Vec<(&'static str, Result<Value, String>)>) -> Fake {
        Fake { answers, asked: std::sync::Mutex::new(vec![]) }
    }

    fn cfg() -> Config {
        let mut c = Config::from_env();
        (c.wikidata_url, c.commons_url, c.wikipedia_url, c.openlibrary_url) = ("https://wd".into(), "https://commons".into(), "https://{lang}.wp".into(), "https://ol".into());
        c
    }

    fn author() -> Author {
        Author { id: "a1".into(), name: "David Mitchell".into(), description: String::new(), titles: titles(&["Cloud Atlas"]) }
    }

    fn wd(image: Option<&str>) -> Value {
        json!({"entities": {"Q40479": entity("David Mitchell", true, None, image)}})
    }

    fn work_hit() -> Vec<(&'static str, Result<Value, String>)> {
        vec![("haswbstatement", Ok(json!({"query": {"search": [{"title": "Q40205"}]}}))), ("ids=Q40205", Ok(json!({"entities": {"Q40205": entity("Cloud Atlas", false, None, None)}})))]
    }

    fn commons(license: &str) -> Value {
        json!({"query": {"pages": {"1": file(license, license, None)}}})
    }

    fn ol_with_photo() -> Vec<(&'static str, Result<Value, String>)> {
        vec![("search/authors.json", Ok(json!({"docs": [{"key": "OL1A", "name": "David Mitchell", "top_work": "Cloud Atlas", "work_count": 9}]}))),
             ("authors/OL1A.json", Ok(json!({"photos": [123]})))]
    }

    fn run(f: &Fake) -> Outcome {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(find_photo(f, &cfg(), &author()))
    }

    fn asked(f: &Fake, part: &str) -> bool {
        f.asked.lock().unwrap().iter().any(|u| u.contains(part))
    }

    #[test]
    fn source_order_wikidata_portrait_first() {
        let mut a = vec![("wbsearchentities", Ok(json!({"search": [{"id": "Q40479"}]}))), ("ids=Q40479", Ok(wd(Some("DM.jpg"))))];
        a.extend(work_hit());
        a.push(("commons", Ok(commons("cc-by-2.5"))));
        a.extend(ol_with_photo());
        let f = fake(a);
        match run(&f) {
            Outcome::Found(p) => assert_eq!((p.source, p.person.as_str(), p.fact), ("Wikidata", "Q40479", Fact::Work("Cloud Atlas".into()))),
            o => panic!("{o:?}"),
        }
        assert!(!asked(&f, "https://ol"), "Open Library is never asked when Wikidata has a free portrait");
    }

    #[test]
    fn source_order_wikipedia_when_the_portrait_is_not_free() {
        let mut a = vec![("wbsearchentities", Ok(json!({"search": [{"id": "Q40479"}]}))), ("ids=Q40479", Ok(wd(Some("DM.jpg"))))];
        a.extend(work_hit());
        a.push(("titles=File%3ADM.jpg", Ok(commons("cc-by-nc-2.0"))));
        a.push(("wp/w/api.php", Ok(json!({"query": {"pages": {"1": {"pageimage": "Other.jpg"}}}}))));
        a.push(("titles=File%3AOther.jpg", Ok(commons("cc0"))));
        let f = fake(a);
        assert!(matches!(run(&f), Outcome::Found(p) if p.source == "Wikipedia"));
    }

    #[test]
    fn a_failed_source_stops_the_lookup() {
        let mut a = vec![("wbsearchentities", Err("HTTP 429".to_string()))];
        a.extend(ol_with_photo());
        let f = fake(a);
        assert!(matches!(run(&f), Outcome::Failed(e) if e.contains("429")));
        assert!(!asked(&f, "https://ol"), "no fallback to a lower source after a failure");
    }

    #[test]
    fn a_pen_name_never_gets_the_real_persons_photo() {
        let rowling = json!({"entities": {"Q34660": {"labels": {"en": {"value": "J. K. Rowling"}}, "aliases": {"en": [{"value": "Robert Galbraith"}]},
            "claims": {"P31": [{"mainsnak": {"datavalue": {"value": {"id": "Q5"}}}}], "P18": [{"mainsnak": {"datavalue": {"value": "JKR.jpg"}}}]}}}});
        let f = fake(vec![("wbsearchentities", Ok(json!({"search": [{"id": "Q34660"}]}))), ("ids=Q34660", Ok(rowling)),
            ("haswbstatement", Ok(json!({"query": {"search": [{"title": "Q1"}]}}))), ("ids=Q1", Ok(json!({"entities": {"Q1": entity("The Cuckoo's Calling", false, None, None)}}))),
            ("commons", Ok(commons("cc-by-2.0"))), ("search/authors.json", Ok(json!({"docs": []})))]);
        let galbraith = Author { id: "a2".into(), name: "Robert Galbraith".into(), description: String::new(), titles: titles(&["The Cuckoo's Calling"]) };
        let out = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(find_photo(&f, &cfg(), &galbraith));
        assert!(matches!(out, Outcome::NotFound(_)), "{out:?}");
    }

    #[test]
    fn open_library_photos_without_a_stated_licence_are_not_used() {
        let mut a = vec![("wbsearchentities", Ok(json!({"search": []})))];
        a.extend(ol_with_photo());
        let f = fake(a);
        assert!(matches!(run(&f), Outcome::NotFound(why) if why.contains("licence not stated")));
        assert!(asked(&f, "https://ol/authors/OL1A.json"));
    }

    #[test]
    fn open_library_records() {
        let v = json!({"docs": [{"key": "OL391079A", "name": "Lev Grossman", "top_work": "The Magicians: A Novel", "work_count": 75},
                                {"key": "OL9127394A", "name": "Lev Grossman", "birth_date": "1969", "top_work": "Codex, le manuscrit oublié", "work_count": 1},
                                {"key": "OL1A", "name": "L. Grossman", "alternate_names": ["Lev Grossman"], "birth_date": "12 March 1950"}, {"name": "no key"}]});
        let ps = ol_people(&v);
        assert_eq!(ps.len(), 3);
        assert_eq!((ps[1].birth_year, ps[2].birth_year), (Some(1969), Some(1950)));
        assert!(same_name("Lev Grossman", &ps[2].names));
        let confirmed = ol_confirmed(vec![(ps[1].clone(), Some(Fact::BirthYear(1969))), (ps[0].clone(), Some(Fact::Work("The Magicians".into()))), (ps[2].clone(), None)]);
        assert_eq!(confirmed.iter().map(|c| c.0.key.as_str()).collect::<Vec<_>>(), ["OL391079A", "OL9127394A"]);
        assert_eq!(ol_photos(&json!({"photos": [-1, 6923041, 7]})), [6923041, 7]);
        assert!(ol_photos(&json!({})).is_empty());
    }
}
