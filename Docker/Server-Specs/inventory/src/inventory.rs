use crate::val::{Table, Val, parse};
use std::collections::HashSet;

pub const CATEGORIES: [&str; 16] = [
    "board",
    "cpu",
    "gpu",
    "ram",
    "disk",
    "cooler",
    "case",
    "psu",
    "hat",
    "nic",
    "plug",
    "router",
    "switch",
    "ap",
    "ups",
    "accessory",
];
const EDGE: [&str; 6] = ["plug", "router", "switch", "ap", "ups", "accessory"];
const TEXT: [&str; 13] = [
    "id", "host", "category", "name", "make", "model", "size", "facts", "smart", "shop",
    "location", "notes", "open",
];
const DATES: [&str; 2] = ["purchased", "smart_read"];
const REQUIRED: [&str; 4] = ["id", "host", "category", "name"];
const OWNER: [(&str, &str); 5] = [
    ("purchased", "purchased"),
    ("price", "price"),
    ("shop", "shop"),
    ("warranty_end", "warranty end"),
    ("location", "location"),
];
const OWNER_HEAD: [&str; 5] = [
    "Purchased",
    "Price (CHF)",
    "Shop",
    "Warranty end",
    "Location",
];
const PRIVATE: [&str; 6] = ["serial", "mac", "uuid", "imei", "sn", "wwn"];
const SERIAL_FIELDS: [&str; 2] = ["serial", "mac"];

fn private(key: &str) -> bool {
    let k = key.to_lowercase();
    PRIVATE
        .iter()
        .any(|p| k == *p || k.starts_with(&format!("{p}_")) || k.ends_with(&format!("_{p}")))
}

fn known(key: &str) -> bool {
    TEXT.contains(&key) || DATES.contains(&key) || key == "price" || key == "warranty_end"
}

fn tables(v: Option<&Val>, what: &str) -> Result<Vec<Table>, String> {
    match v {
        None => Ok(Vec::new()),
        Some(Val::Array(a)) => a
            .iter()
            .map(|e| match e {
                Val::Table(t) => Ok(t.clone()),
                _ => Err(format!("every {what} must be a table")),
            })
            .collect(),
        Some(_) => Err(format!("{what} must be an array of tables")),
    }
}

fn check_item(e: &Table, seen: &mut HashSet<String>) -> Result<(), String> {
    let name = e.get("id").map_or("None".to_string(), Val::repr);
    let fail = |msg: String| Err(format!("item {name}: {msg}"));
    for (key, _) in &e.0 {
        if private(key) {
            return fail(format!(
                "{key} belongs in the private serials file, never in the public inventory"
            ));
        }
        if !known(key) {
            return fail(format!("unknown field {key}"));
        }
    }
    if REQUIRED
        .iter()
        .any(|k| !matches!(e.get(k), Some(Val::Str(s)) if !s.is_empty()))
    {
        return fail(format!("needs {}", REQUIRED.join(", ")));
    }
    if !seen.insert(e.str("id").to_string()) {
        return fail("duplicate id".into());
    }
    if !CATEGORIES.contains(&e.str("category")) {
        return fail(format!("category must be one of {}", CATEGORIES.join(", ")));
    }
    for key in TEXT {
        if e.get(key).is_some_and(|v| !matches!(v, Val::Str(_))) {
            return fail(format!("{key} must be text"));
        }
    }
    for key in DATES {
        if e.get(key).is_some_and(|v| !v.is_date()) {
            return fail(format!("{key} must be a TOML date (YYYY-MM-DD, no quotes)"));
        }
    }
    let bad_price = match e.get("price") {
        None => false,
        Some(Val::Int(i)) => *i < 0,
        Some(Val::Float(x)) => *x < 0.0,
        Some(_) => true,
    };
    if bad_price {
        return fail("price must be a number (CHF)".into());
    }
    if e.get("warranty_end")
        .is_some_and(|v| !(v.is_date() || v.is_str("none")))
    {
        return fail("warranty_end must be a TOML date or \"none\"".into());
    }
    Ok(())
}

pub fn load_inventory(text: &str) -> Result<Vec<Table>, String> {
    let doc = parse(text).map_err(|e| format!("invalid TOML: {e}"))?;
    let entries = tables(doc.get("item"), "item")?;
    let mut seen = HashSet::new();
    for e in &entries {
        check_item(e, &mut seen)?;
    }
    Ok(entries)
}

pub fn load_serials(text: &str, ids: &HashSet<String>) -> Result<Table, String> {
    let data = parse(text).map_err(|e| format!("serials file: invalid TOML: {e}"))?;
    for (name, fields) in &data.0 {
        if !ids.contains(name) {
            return Err(format!("serials file: {name} is no id in inventory.toml"));
        }
        let Val::Table(fields) = fields else {
            return Err(format!("serials file: [{name}] must be a table"));
        };
        for (key, value) in &fields.0 {
            if !SERIAL_FIELDS.contains(&key.as_str()) {
                return Err(format!("serials file: [{name}] unknown field {key}"));
            }
            if !matches!(value, Val::Str(_)) {
                return Err(format!("serials file: [{name}] {key} must be text"));
            }
        }
    }
    Ok(data)
}

fn cell(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', " ")
}

fn or(text: String, empty: &str) -> String {
    if text.is_empty() { empty.into() } else { text }
}

fn joined(e: &Table, keys: &[&str], sep: &str) -> String {
    keys.iter()
        .map(|k| e.str(k))
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(sep)
}

fn blank(v: Option<&Val>) -> bool {
    match v {
        None => true,
        Some(Val::Str(s)) => s.is_empty(),
        Some(_) => false,
    }
}

fn price(v: &Val) -> String {
    let x = match v {
        Val::Int(i) => *i as f64,
        Val::Float(x) => *x,
        other => return other.to_string(),
    };
    if x.is_nan() {
        "nan".into()
    } else {
        format!("{x:.2}")
    }
}

fn owner_cells(e: &Table) -> Vec<String> {
    OWNER
        .iter()
        .map(|(key, _)| match e.get(key) {
            v if blank(v) => "✋".into(),
            Some(v) if *key == "price" => price(v),
            v => cell(&shown(v)),
        })
        .collect()
}

fn make_model(e: &Table) -> String {
    or(cell(&joined(e, &["make", "model"], " ")), "✋")
}

fn private_cell(serials: &Table, e: &Table) -> String {
    let text = match serials.get(e.str("id")) {
        Some(Val::Table(s)) => joined(s, &SERIAL_FIELDS, " · "),
        _ => String::new(),
    };
    or(cell(&text), "-")
}

fn table(rows: &[(&Table, Vec<String>)], head: &[&str], serials: &Table) -> String {
    let with_serials = !serials.0.is_empty();
    let mut cols: Vec<&str> = head.to_vec();
    if with_serials {
        cols.push("Serial / MAC");
    }
    cols.extend(OWNER_HEAD);
    let mut lines = vec![
        format!("| {} |", cols.join(" | ")),
        format!("|{}", "---|".repeat(cols.len())),
    ];
    for (e, cells) in rows {
        let mut all = cells.clone();
        if with_serials {
            all.push(private_cell(serials, e));
        }
        all.extend(owner_cells(e));
        lines.push(format!("| {} |", all.join(" | ")));
    }
    lines.join("\n")
}

fn facts_cell(e: &Table) -> String {
    or(cell(&joined(e, &["facts", "notes"], "; ")), "-")
}

fn item_cell(e: &Table) -> String {
    cell(&joined(e, &["name", "notes"], " — "))
}

fn smart_cell(e: &Table) -> String {
    if e.str("smart").is_empty() {
        return "-".into();
    }
    let read = match e.get("smart_read") {
        Some(v) if !blank(Some(v)) => format!(" ({v})"),
        _ => String::new(),
    };
    cell(e.str("smart")) + &read
}

pub fn markdown(items: &[Table], serials: &Table, today: &str) -> String {
    let cat = |e: &Table| e.str("category").to_string();
    let parts: Vec<_> = items
        .iter()
        .filter(|e| !EDGE.contains(&cat(e).as_str()) && cat(e) != "disk")
        .map(|e| {
            (
                e,
                vec![
                    cell(e.str("host")),
                    cell(e.str("name")),
                    make_model(e),
                    facts_cell(e),
                ],
            )
        })
        .collect();
    let disks: Vec<_> = items
        .iter()
        .filter(|e| cat(e) == "disk")
        .map(|e| {
            let size = or(cell(e.str("size")), "✋");
            (
                e,
                vec![
                    cell(e.str("host")),
                    item_cell(e),
                    make_model(e),
                    size,
                    smart_cell(e),
                ],
            )
        })
        .collect();
    let edge: Vec<_> = items
        .iter()
        .filter(|e| EDGE.contains(&cat(e).as_str()))
        .map(|e| (e, vec![cell(e.str("name")), make_model(e), facts_cell(e)]))
        .collect();
    let mut out = vec![
        "# Hardware inventory".to_string(),
        String::new(),
        format!("Generated on every notes build ({today}) from fastpi `Docker/Server-Specs/inventory.toml` (public, no serials) and `~/notes/data/hardware-serials.toml` (private). Edit those, not this page."),
        String::new(),
        "✋ = only the owner knows it (receipt, shop account, shelf). Size = disk space. SMART = health when last read, no history. Warranty ends also feed the due dates (`kind = \"warranty\"`).".into(),
        String::new(),
        "## Hosts and parts".into(),
        String::new(),
        table(&parts, &["Host", "Item", "Make and model", "Facts"], serials),
        String::new(),
        "## Disks".into(),
        String::new(),
        table(&disks, &["Host", "Item", "Make and model", "Size", "SMART (read)"], serials),
        String::new(),
        "## Plugs, network, power, accessories".into(),
        String::new(),
        table(&edge, &["Item", "Make and model", "Facts"], serials),
        String::new(),
        "## ✋ For the owner".into(),
        String::new(),
    ];
    let mut todo = Vec::new();
    for e in items {
        let missing: Vec<&str> = OWNER
            .iter()
            .filter(|(k, _)| blank(e.get(k)))
            .map(|(_, label)| *label)
            .collect();
        let mut what = Vec::new();
        if !missing.is_empty() {
            what.push(missing.join(", "));
        }
        if !e.str("open").is_empty() {
            what.push(e.str("open").to_string());
        }
        if !what.is_empty() {
            let mm = joined(e, &["make", "model"], " ");
            let model = if mm.is_empty() {
                String::new()
            } else {
                format!(" ({mm})")
            };
            todo.push(format!(
                "- **{}: {}**{model}: {}",
                e.str("host"),
                e.str("name"),
                what.join("; ")
            ));
        }
    }
    if todo.is_empty() {
        todo.push("Nothing open.".into());
    }
    out.extend(todo);
    out.join("\n") + "\n"
}

pub fn due_list(text: &str) -> Result<Vec<Val>, String> {
    let doc = parse(text)?;
    Ok(tables(doc.get("due"), "due")?
        .into_iter()
        .map(Val::Table)
        .collect())
}

fn due_id(e: &Table) -> String {
    format!("warranty-{}", e.str("id"))
}

fn field<'a>(d: &'a Val, key: &str) -> Option<&'a Val> {
    match d {
        Val::Table(t) => t.get(key),
        _ => None,
    }
}

fn shown(v: Option<&Val>) -> String {
    v.map_or("None".into(), Val::to_string)
}

pub fn check_due(items: &[Table], due: &[Val]) -> Vec<String> {
    let mut problems = Vec::new();
    let wanted: Vec<(String, &Table)> = items
        .iter()
        .filter(|e| e.get("warranty_end").is_some_and(Val::is_date))
        .map(|e| (due_id(e), e))
        .collect();
    for (did, e) in &wanted {
        let end = e.get("warranty_end").unwrap();
        match due.iter().rev().find(|d| field(d, "id").is_some_and(|v| v.is_str(did))) {
            None => problems.push(format!("{did}: missing in due-dates.toml (warranty_end {end}; `inventory due` prints it)")),
            Some(d) if !field(d, "kind").is_some_and(|v| v.is_str("warranty")) || field(d, "date") != Some(end) => {
                problems.push(format!("{did}: due-dates.toml must have kind = \"warranty\" and date = {end}"))
            }
            Some(_) => {}
        }
    }
    for d in due {
        let id = field(d, "id");
        let known = wanted
            .iter()
            .any(|(did, _)| id.is_some_and(|v| v.is_str(did)));
        if field(d, "kind").is_some_and(|v| v.is_str("warranty")) && !known {
            problems.push(format!(
                "{}: warranty in due-dates.toml without a dated warranty_end in inventory.toml",
                shown(id)
            ));
        }
    }
    problems
}

pub fn due_blocks(items: &[Table], due: &[Val]) -> String {
    let mut blocks = Vec::new();
    for e in items {
        let Some(end) = e.get("warranty_end").filter(|v| v.is_date()) else {
            continue;
        };
        let did = due_id(e);
        if due
            .iter()
            .any(|d| field(d, "id").is_some_and(|v| v.is_str(&did)))
        {
            continue;
        }
        let title = joined(e, &["host", "name", "model"], " ");
        let bought = match e.get("purchased") {
            Some(p) if !blank(Some(p)) => format!("bought {p}"),
            _ => "purchase date open".into(),
        };
        let shop = if e.str("shop").is_empty() {
            String::new()
        } else {
            format!(" at {}", e.str("shop"))
        };
        blocks.push(format!(
            "[[due]]\nid = \"{did}\"\ntitle = \"Warranty: {title}\"\nkind = \"warranty\"\ndate = {end}\nnotes = \"{bought}{shop}; inventory id {}\"\n",
            e.str("id")
        ));
    }
    blocks.join("\n")
}

#[cfg(test)]
mod tests;
