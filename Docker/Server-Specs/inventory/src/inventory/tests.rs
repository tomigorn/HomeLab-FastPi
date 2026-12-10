use super::*;
use crate::val::parse;
use std::path::Path;

const PRIVATE_SERIALS: &str = "/home/pi/notes/data/hardware-serials.toml";

const SOURCE: &str = r#"
[[item]]
id = "alpha-board"
host = "alpha"
category = "board"
name = "Mainboard"
make = "ACME"
model = "Board X1"
purchased = 2025-01-31
price = 120.5
shop = "Digitec"
warranty_end = 2027-01-31
location = "rack"

[[item]]
id = "alpha-ssd"
host = "alpha"
category = "disk"
name = "SSD"
make = "Acme"
model = "Fast 1TB"
size = "1 TB"
smart = "PASSED, 1% used"
smart_read = 2026-12-04

[[item]]
id = "plug-alpha"
host = "home"
category = "plug"
name = "Smart plug alpha"
warranty_end = "none"
"#;

const SERIALS: &str = r#"
[alpha-ssd]
serial = "SN-123"

[plug-alpha]
mac = "AA:BB"
"#;

const DUE: &str = r#"
[[due]]
id = "warranty-alpha-board"
title = "Mainboard warranty"
kind = "warranty"
date = 2027-01-31
"#;

const TODAY: &str = "2026-12-04";

fn raises<T: std::fmt::Debug>(got: Result<T, String>, text: &str) {
    match got {
        Ok(v) => panic!("no error: {v:?}"),
        Err(e) => assert!(e.contains(text), "{text:?} not in {e}"),
    }
}

fn items() -> Vec<Table> {
    load_inventory(SOURCE).unwrap()
}

fn ids() -> HashSet<String> {
    items().iter().map(|i| i.str("id").to_string()).collect()
}

fn no_serials() -> Table {
    Table::default()
}

fn due(text: &str) -> Vec<Val> {
    due_list(text).unwrap()
}

fn line_with<'a>(page: &'a str, text: &str) -> &'a str {
    page.lines().find(|l| l.contains(text)).unwrap()
}

#[test]
fn test_loads_items() {
    let got = items();
    let names: Vec<&str> = got.iter().map(|i| i.str("id")).collect();
    assert_eq!(names, ["alpha-board", "alpha-ssd", "plug-alpha"]);
    assert_eq!(got[0].get("purchased"), Some(&Val::Date(2025, 1, 31)));
}

#[test]
fn test_refuses_serial_field() {
    raises(
        load_inventory(&SOURCE.replace(r#"size = "1 TB""#, r#"serial = "SN-123""#)),
        "private serials file",
    );
}

#[test]
fn test_refuses_other_identifiers() {
    for key in ["mac", "serial_number", "uuid"] {
        raises(
            load_inventory(&SOURCE.replace(r#"size = "1 TB""#, &format!(r#"{key} = "x""#))),
            "private serials file",
        );
    }
}

#[test]
fn test_refuses_unknown_field() {
    raises(
        load_inventory(&SOURCE.replace(r#"size = "1 TB""#, r#"colour = "red""#)),
        "unknown field colour",
    );
}

#[test]
fn test_refuses_duplicate_id() {
    let src = format!(
        "{SOURCE}\n[[item]]\nid = \"alpha-ssd\"\nhost = \"alpha\"\ncategory = \"disk\"\nname = \"x\"\n"
    );
    raises(load_inventory(&src), "duplicate id");
}

#[test]
fn test_refuses_unknown_category() {
    raises(
        load_inventory(&SOURCE.replace(r#"category = "board""#, r#"category = "toaster""#)),
        "category",
    );
}

#[test]
fn test_gpu_is_a_part() {
    let items =
        load_inventory(&SOURCE.replace(r#"category = "board""#, r#"category = "gpu""#)).unwrap();
    assert!(
        markdown(&items, &no_serials(), TODAY).contains("| alpha | Mainboard | ACME Board X1 |")
    );
}

#[test]
fn test_refuses_quoted_date() {
    raises(
        load_inventory(&SOURCE.replace("purchased = 2025-01-31", r#"purchased = "2025-01-31""#)),
        "TOML date",
    );
}

#[test]
fn test_refuses_bad_price() {
    raises(
        load_inventory(&SOURCE.replace("price = 120.5", r#"price = "120""#)),
        "price",
    );
}

#[test]
fn test_warranty_none_allowed_other_strings_not() {
    assert_eq!(
        items()[2].get("warranty_end"),
        Some(&Val::Str("none".into()))
    );
    raises(
        load_inventory(&SOURCE.replace(r#"warranty_end = "none""#, r#"warranty_end = "2 years""#)),
        "warranty_end",
    );
}

#[test]
fn test_serials_join_by_id() {
    let s = load_serials(SERIALS, &ids()).unwrap();
    let field = |id: &str, k: &str| match s.get(id) {
        Some(Val::Table(t)) => t.str(k).to_string(),
        _ => String::new(),
    };
    assert!(field("alpha-ssd", "serial") == "SN-123" && field("plug-alpha", "mac") == "AA:BB");
}

#[test]
fn test_serials_unknown_id_refused() {
    let only: HashSet<String> = ["alpha-ssd".to_string()].into();
    raises(load_serials("[ghost]\nserial = \"x\"\n", &only), "ghost");
}

#[test]
fn test_serials_unknown_field_refused() {
    let only: HashSet<String> = ["alpha-ssd".to_string()].into();
    raises(
        load_serials("[alpha-ssd]\nprice = 3\n", &only),
        "unknown field price",
    );
}

#[test]
fn test_page_shows_serials_only_when_joined() {
    let page = markdown(&items(), &load_serials(SERIALS, &ids()).unwrap(), TODAY);
    assert!(page.contains("SN-123") && page.contains("AA:BB"));
    let bare = markdown(&items(), &no_serials(), TODAY);
    assert!(!bare.contains("SN-123"));
}

#[test]
fn test_page_marks_owner_fields() {
    let page = markdown(&items(), &no_serials(), TODAY);
    let ssd_row = line_with(&page, "Fast 1TB");
    assert_eq!(ssd_row.matches('✋').count(), 5, "{ssd_row}");
    let board_row = line_with(&page, "Board X1");
    assert!(
        !board_row.contains('✋')
            && board_row.contains("120.50")
            && board_row.contains("2027-01-31")
    );
}

#[test]
fn test_page_owner_list_counts_missing() {
    let page = markdown(&items(), &no_serials(), TODAY);
    assert!(page.contains("## ✋ For the owner"));
    let owner = page.split("## ✋ For the owner").nth(1).unwrap();
    assert!(owner.contains("Fast 1TB"));
    assert!(!owner.contains("Board X1"));
}

#[test]
fn test_page_sections() {
    let page = markdown(&items(), &no_serials(), TODAY);
    let parts: Vec<&str> = page.split("## Disks").collect();
    assert_eq!(parts.len(), 2);
    let (hosts, rest) = (parts[0], parts[1]);
    assert!(
        hosts.contains("Board X1")
            && rest.contains("Fast 1TB")
            && rest
                .split("## Plugs")
                .nth(1)
                .unwrap()
                .contains("Smart plug alpha")
    );
}

#[test]
fn test_page_shows_notes_and_disk_item() {
    let src = SOURCE.replace(r#"size = "1 TB""#, "size = \"1 TB\"\nnotes = \"OEM drive\"");
    let page = markdown(&load_inventory(&src).unwrap(), &no_serials(), TODAY);
    assert!(line_with(&page, "Fast 1TB").contains("SSD — OEM drive"));
}

#[test]
fn test_page_escapes_pipes() {
    let src = SOURCE.replace(r#"model = "Board X1""#, r#"model = "A | B""#);
    assert!(markdown(&load_inventory(&src).unwrap(), &no_serials(), TODAY).contains("A \\| B"));
}

#[test]
fn test_due_check_matches() {
    assert_eq!(check_due(&items(), &due(DUE)), Vec::<String>::new());
}

#[test]
fn test_due_check_missing_and_mismatch() {
    let probs = check_due(&items(), &[]);
    assert!(
        probs
            .iter()
            .any(|p| p.contains("warranty-alpha-board") && p.contains("missing"))
    );
    assert!(probs.iter().all(|p| p.contains("`inventory due`") && !p.contains("inventory.py")));
    let probs = check_due(&items(), &due(&DUE.replace("2027-01-31", "2027-02-01")));
    assert!(probs.iter().any(|p| p.contains("2027-01-31")));
}

#[test]
fn test_due_check_orphan_warranty() {
    let extra = format!(
        "{DUE}\n[[due]]\nid = \"warranty-ghost\"\ntitle = \"x\"\nkind = \"warranty\"\ndate = 2030-01-01\n"
    );
    assert!(
        check_due(&items(), &due(&extra))
            .iter()
            .any(|p| p.contains("warranty-ghost"))
    );
}

#[test]
fn test_due_blocks_for_missing() {
    let text = due_blocks(&items(), &[]);
    let Val::Table(entry) = &due(&text)[0] else {
        panic!("no table")
    };
    assert!(
        entry.str("id") == "warranty-alpha-board"
            && entry.str("kind") == "warranty"
            && entry.get("date") == Some(&Val::Date(2027, 1, 31))
    );
    assert_eq!(due_blocks(&items(), &due(DUE)), "");
}

// The real due-dates list lives outside the repo (private), so this runs on fixtures shaped like it.
#[test]
fn test_real_inventory_loads_and_matches_due_dates() {
    let list = format!(
        "[mam]\nballast = 1\n\n{DUE}\n[[due]]\nid = \"domain-x\"\ntitle = \"x\"\nkind = \"domain\"\ndate = 2027-05-01\n\n[fetched]\ntls = []\n"
    );
    assert_eq!(check_due(&items(), &due(&list)), Vec::<String>::new());
}

#[test]
fn test_real_inventory_holds_no_private_serial() {
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../inventory.toml");
    let (Ok(text), Ok(private)) = (
        std::fs::read_to_string(real),
        std::fs::read_to_string(PRIVATE_SERIALS),
    ) else {
        eprintln!("  skip: no real inventory or private serials file on this host");
        return;
    };
    for (_, fields) in parse(&private).unwrap().0 {
        let Val::Table(fields) = fields else { continue };
        for (_, value) in fields.0 {
            if let Val::Str(v) = value {
                assert!(
                    !text.contains(&v),
                    "a private serial or MAC is in the public inventory"
                );
            }
        }
    }
}
