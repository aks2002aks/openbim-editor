//! What can be set on each kind of element, read from the core's own source, so that it is never out of date.

use serde_json::{json, Value};

const MODEL: &str = include_str!("../../bim-core/src/model.rs");

/// The struct that holds a kind of element, and any it holds in turn.
fn structs(kind: &str) -> &'static [&'static str] {
    match kind {
        "wall" => &["Wall", "Curtain"],
        "opening" => &["Opening"],
        "slab" => &["Slab"],
        "column" => &["Column"],
        "stair" => &["Stair"],
        "room" => &["Room"],
        "grid" => &["Grid"],
        "dimension" => &["Dimension"],
        "text" => &["TextNote"],
        "tag" => &["Tag"],
        "railing" => &["Railing"],
        "ramp" => &["Ramp"],
        "component" => &["Component"],
        "member" => &["Member"],
        "footing" => &["Footing"],
        "extrusion" => &["Extrusion"],
        "section" => &["Section"],
        "shaft" => &["Shaft"],
        "detail" => &["Detail"],
        "topo" => &["Topo"],
        "level" => &["Level"],
        "material" => &["Material"],
        _ => &[],
    }
}

fn camel(name: &str) -> String {
    let mut parts = name.split('_');
    let first = parts.next().unwrap_or("").to_string();
    parts.fold(first, |out, p| out + &p[..1].to_uppercase() + &p[1..])
}

/// Name, type and what it says about itself, for each field of a struct.
fn of(name: &str) -> Vec<(String, String, String)> {
    let head = format!("pub struct {name} {{");
    let Some(at) = MODEL.find(&head) else { return vec![] };
    let body = &MODEL[at + head.len()..];
    let body = &body[..body.find("\n}").unwrap_or(body.len())];
    let (mut out, mut told, mut called) = (vec![], String::new(), None);
    for line in body.lines().map(str::trim) {
        if let Some(words) = line.strip_prefix("///") {
            told = format!("{told} {}", words.trim()).trim().to_string();
        } else if line.starts_with("#[serde") {
            called = line.split("rename = \"").nth(1).and_then(|r| r.split('"').next()).map(str::to_string).or(called);
        } else if let Some((field, ty)) = line.strip_prefix("pub ").and_then(|l| l.split_once(": ")) {
            let ty = ty.split(',').next().unwrap_or(ty).trim_end_matches(',');
            let may = ty.starts_with("Option<");
            let inner = ty.trim_start_matches("Option<").trim_end_matches('>');
            let plain = match inner {
                "f64" => "number",
                "String" => "text",
                "bool" => "true or false",
                "Vec<Point" | "Vec<Point>" => "list of {x, y}",
                "u8" | "u32" | "usize" => "whole number",
                other => other,
            };
            out.push((called.take().unwrap_or_else(|| camel(field)), if may { format!("{plain}, optional") } else { plain.to_string() }, std::mem::take(&mut told)));
        }
    }
    out
}

/// The fields of a kind of element by name.
pub fn names(kind: &str) -> Vec<String> {
    structs(kind).first().map(|s| of(s).into_iter().map(|f| f.0).collect()).unwrap_or_default()
}

/// Everything there is to know about a kind's fields; None for a kind there is not.
pub fn describe(kind: &str) -> Option<Value> {
    let all = structs(kind);
    let list = |name: &str| {
        let fields: serde_json::Map<String, Value> = of(name).into_iter().filter(|f| f.0 != "id").map(|(n, ty, told)| (n, json!(if told.is_empty() { ty } else { format!("{ty}. {told}") }))).collect();
        json!(fields)
    };
    let mut out = json!({ "kind": kind, "fields": list(all.first()?) });
    for inner in &all[1..] {
        out[camel(&(inner[..1].to_lowercase() + &inner[1..]))] = list(inner);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_fields_with_the_names_a_project_uses() {
        for kind in ["wall", "opening", "slab", "column", "stair", "room", "grid", "dimension", "text", "tag", "railing", "ramp", "component", "member", "footing", "extrusion", "section", "shaft", "detail", "topo", "level", "material"] {
            assert!(names(kind).contains(&"id".to_string()), "{kind}: {:?}", names(kind));
        }
        let wall = names("wall");
        for f in ["type", "materialId", "baseOffset", "bulge", "curtain", "topLevel"] {
            assert!(wall.contains(&f.to_string()), "{f}: {wall:?}");
        }
        let told = describe("wall").unwrap();
        assert!(told["fields"]["bulge"].as_str().unwrap().contains("arc") && told["curtain"]["mullion"].is_string(), "{told}");
        assert!(describe("sofa").is_none());
    }
}
