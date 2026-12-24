//! Reading a saved project: checking it is one this version can open, and
//! bringing older files up to date.

use crate::library::{default_materials, default_types};
use crate::model::{Level, Project};
use serde_json::Value;
use std::collections::HashSet;

/// A new, empty project with one level and the library's materials and types.
pub fn new_project(level_id: &str) -> Project {
    Project {
        version: 1,
        name: "Untitled house".into(),
        levels: vec![Level { id: level_id.into(), name: "Ground floor".into(), elevation: 0.0, height: 3.0 }],
        walls: vec![],
        openings: vec![],
        slabs: vec![],
        columns: vec![],
        stairs: vec![],
        rooms: vec![],
        grids: vec![],
        dimensions: vec![],
        texts: vec![],
        tags: vec![],
        railings: vec![],
        ramps: vec![],
        components: vec![],
        members: vec![],
        footings: vec![],
        extrusions: vec![],
        sections: vec![],
        shafts: vec![],
        details: vec![],
        topos: vec![],
        sheets: vec![],
        families: vec![],
        systems: vec![],
        data: Default::default(),
        options: vec![],
        option_of: Default::default(),
        worksets: vec![],
        equal_spacing: vec![],
        keynotes: Default::default(), schedule_columns: Default::default(),
        aligned_to: Default::default(),
        groups: vec![],
        plan_views: vec![],
        title_block: Default::default(),
        symbols: vec![],
        workset_of: Default::default(),
        parameters: vec![],
        values: Default::default(),
        issues: vec![],
        revisions: vec![],
        notes: vec![],
        view_marks: vec![],
        pinned: vec![],
        opening_types: crate::library::default_opening_types(),
        phases: crate::model::default_phases(),
        phasing: Default::default(),
        materials: default_materials(),
        types: default_types(),
    }
}

/// Read a project from the JSON the editor saves. The error says, in words a
/// user can act on, why the file cannot be opened.
pub fn parse_project(json: &str) -> Result<Project, String> {
    let value: Value = serde_json::from_str(json).map_err(|_| "It is not valid JSON.".to_string())?;
    let shaped = value.get("version").and_then(Value::as_u64) == Some(1)
        && value.get("levels").is_some_and(Value::is_array)
        && value.get("walls").is_none_or(Value::is_array);
    if !shaped {
        return Err("This is not a web-bim-editor project file.".into());
    }
    let mut p: Project = serde_json::from_value(value).map_err(|e| format!("The project file is damaged: {e}."))?;
    if p.levels.is_empty() {
        return Err("The project has no levels.".into());
    }

    let levels: HashSet<&str> = p.levels.iter().map(|l| l.id.as_str()).collect();
    let walls: HashSet<&str> = p.walls.iter().map(|w| w.id.as_str()).collect();
    let on_level = |id: &String| levels.contains(id.as_str());
    let damaged = |what: &str| Err(format!("The project has a damaged {what}."));
    if !p.walls.iter().all(|w| on_level(&w.level_id)) {
        return damaged("wall");
    }
    if !p.openings.iter().all(|o| (o.kind == "door" || o.kind == "window") && walls.contains(o.wall_id.as_str())) {
        return damaged("door or window");
    }
    if !p.slabs.iter().all(|s| on_level(&s.level_id) && s.points.len() >= 3 && ["floor", "roof", "ceiling", "pad"].contains(&s.kind.as_str())) {
        return damaged("floor, roof or ceiling");
    }
    if !p.rooms.iter().all(|r| on_level(&r.level_id) && r.points.len() >= 3) {
        return damaged("room");
    }
    let rest_on_levels = p.columns.iter().all(|x| on_level(&x.level_id))
        && p.stairs.iter().all(|x| on_level(&x.level_id))
        && p.railings.iter().all(|x| on_level(&x.level_id))
        && p.ramps.iter().all(|x| on_level(&x.level_id))
        && p.components.iter().all(|x| on_level(&x.level_id))
        && p.members.iter().all(|x| on_level(&x.level_id) && crate::model::MEMBER_ROLES.contains(&x.role.as_str()))
        && p.footings.iter().all(|x| on_level(&x.level_id))
        && p.extrusions.iter().all(|x| on_level(&x.level_id) && x.points.len() >= 3)
        && p.shafts.iter().all(|x| on_level(&x.level_id) && x.points.len() >= 3)
        && p.details.iter().all(|x| on_level(&x.level_id) && x.points.len() >= 2 && ["line", "region", "mask", "cloud", "property", "subregion", "callout", "separator", "model", "refplane", "north", "insulation", "symbol"].contains(&x.shape.as_str()))
        && p.topos.iter().all(|x| on_level(&x.level_id) && x.points.len() >= 3 && x.heights.len() == x.points.len())
        && p.dimensions.iter().all(|x| on_level(&x.level_id))
        && p.texts.iter().all(|x| on_level(&x.level_id))
        && p.tags.iter().all(|x| on_level(&x.level_id));
    if !rest_on_levels {
        return damaged("column, stair, railing, ramp, component, beam, duct, pipe, footing, extrusion or annotation");
    }

    // Projects saved before materials and types existed get the library's.
    p.sync_wall_heights();
    if p.opening_types.is_empty() {
        p.opening_types = crate::library::default_opening_types();
    }
    if p.phases.is_empty() {
        p.phases = crate::model::default_phases();
    }
    if p.materials.is_empty() {
        p.materials = default_materials();
    }
    // A project with no wall types, or no floor types, gets the library's of that kind.
    for kind in ["wall", "floor"] {
        if !p.types.iter().any(|t| t.kind == kind) {
            let missing: Vec<_> = default_types().into_iter().filter(|t| t.kind == kind && !p.types.iter().any(|o| o.id == t.id)).collect();
            p.types.extend(missing);
        }
    }
    // Where each wall's core lies, from its type's layers.
    p.refresh_wall_cores();
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = r#"{"version":1,"name":"Old","levels":[{"id":"l","name":"Ground","elevation":0,"height":3}],"walls":[]}"#;

    #[test]
    fn an_old_project_gains_the_library_and_empty_lists() {
        let p = parse_project(MINIMAL).unwrap();
        assert_eq!(p.materials.len(), 20);
        assert!(p.types.iter().any(|t| t.kind == "floor"));
        assert!(p.components.is_empty() && p.tags.is_empty());
    }

    #[test]
    fn a_project_survives_a_round_trip_unchanged() {
        let mut p = new_project("level-1");
        p.walls.push(crate::model::Wall {
            id: "w".into(), level_id: "level-1".into(), ax: 0.0, ay: 0.0, bx: 4.0, by: 0.0, thickness: 0.23, height: 3.0,
            type_id: Some("brick230".into()), material_id: None, location: Some(1), core: None, base_offset: Some(0.5), structural: None, top_level: None, top_offset: None, slant: None, attach: None, unjoined: None, bulge: None, taper: None, profile: None, curtain: None,
        });
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains(r#""levelId":"level-1""#) && json.contains(r#""type":"brick230""#));
        assert!(!json.contains("materialId\":null"), "absent options are left out, not written as null");
        // Reading it works out where the wall's core lies; nothing else differs.
        p.refresh_wall_cores();
        assert_eq!(parse_project(&json).unwrap(), p);
    }

    #[test]
    fn what_is_wrong_is_said_plainly() {
        assert_eq!(parse_project("{").unwrap_err(), "It is not valid JSON.");
        assert_eq!(parse_project(r#"{"version":2,"levels":[]}"#).unwrap_err(), "This is not a web-bim-editor project file.");
        assert_eq!(parse_project(r#"{"version":1,"name":"x","levels":[]}"#).unwrap_err(), "The project has no levels.");
        let stray = MINIMAL.replace(r#""walls":[]"#, r#""walls":[{"id":"w","levelId":"nowhere","ax":0,"ay":0,"bx":1,"by":0,"thickness":0.2,"height":3}]"#);
        assert_eq!(parse_project(&stray).unwrap_err(), "The project has a damaged wall.");
        let orphan = MINIMAL.replace(r#""walls":[]"#, r#""walls":[],"openings":[{"id":"d","wallId":"gone","kind":"door","offset":1,"width":1,"height":2,"sill":0}]"#);
        assert_eq!(parse_project(&orphan).unwrap_err(), "The project has a damaged door or window.");
        assert!(parse_project(&MINIMAL.replace(r#""height":3"#, r#""height":"tall""#)).unwrap_err().starts_with("The project file is damaged"));
    }
}
