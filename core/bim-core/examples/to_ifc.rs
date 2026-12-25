//! Turn a project file of this editor (`.bim.json`) into an IFC file, from the command line:
//!
//!   cargo run -p bim-core --example to_ifc -- house.bim.json house.ifc
//!
//! It is the same export the editor's "Export IFC" runs, so a file can be made and checked without the browser.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(from), Some(to)) = (args.get(1), args.get(2)) else {
        eprintln!("usage: to_ifc <project.bim.json> <out.ifc>");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(from).unwrap_or_else(|e| {
        eprintln!("Could not read {from}: {e}");
        std::process::exit(1);
    });
    let project = bim_core::parse::parse_project(&text).unwrap_or_else(|e| {
        eprintln!("{from} is not a project of this editor: {e}");
        std::process::exit(1);
    });
    // A fixed time and seed, so that the same project always gives the same file.
    let ifc = bim_core::ifc::to_ifc(&project, "2026-12-25T00:00:00", 1);
    std::fs::write(to, &ifc).unwrap_or_else(|e| {
        eprintln!("Could not write {to}: {e}");
        std::process::exit(1);
    });
    println!("{to}: {} bytes, {} lines", ifc.len(), ifc.lines().count());
}
