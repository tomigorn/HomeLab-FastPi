mod inventory;
mod val;

use std::collections::HashSet;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = r#"Hardware inventory (README.md "Inventory"): inventory.toml (public, no serials) joined with the private serials file into one Markdown page.
Usage: inventory md [--serials FILE]   prints the page (serial column only with FILE)
       inventory check                 validates inventory.toml and its warranty entries in the due dates file (DUE_DATES_TOML)
       inventory due                   prints the [[due]] blocks still missing in the due dates file"#;

fn path(var: &str, default: &str) -> String {
    std::env::var(var).unwrap_or_else(|_| default.into())
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

fn out(text: &str) {
    let _ = std::io::stdout().write_all(text.as_bytes());
}

fn run(args: &[String]) -> Result<u8, String> {
    let items = inventory::load_inventory(&read(&path(
        "INVENTORY_TOML",
        "/home/pi/Projects/Docker/Server-Specs/inventory.toml",
    ))?)?;
    if args.first().is_some_and(|a| a == "md") {
        let mut serials = val::Table::default();
        if args.get(1).is_some_and(|a| a == "--serials")
            && args.len() > 2
            && Path::new(&args[2]).exists()
        {
            let ids: HashSet<String> = items.iter().map(|e| e.str("id").to_string()).collect();
            serials = inventory::load_serials(&read(&args[2])?, &ids)?;
        }
        let today = jiff::Zoned::now().date().to_string();
        out(&inventory::markdown(&items, &serials, &today));
        return Ok(0);
    }
    let due = inventory::due_list(&read(&path(
        "DUE_DATES_TOML",
        "/var/lib/due-dates/due-dates.toml",
    ))?)?;
    match args {
        [a] if a == "check" => {
            let problems = inventory::check_due(&items, &due);
            for p in &problems {
                eprintln!("{p}");
            }
            if problems.is_empty() {
                println!("ok: {} items, warranties match due-dates.toml", items.len());
                return Ok(0);
            }
            Ok(1)
        }
        [a] if a == "due" => {
            out(&inventory::due_blocks(&items, &due));
            Ok(0)
        }
        _ => {
            eprintln!("{USAGE}");
            Ok(2)
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("inventory: {e}");
            ExitCode::from(1)
        }
    }
}
