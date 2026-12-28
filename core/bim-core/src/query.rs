//! Questions about a project: what an element is called, where its middle is,
//! which level it is on, and what material it shows.

use crate::model::{Kind, Material, Point, Project, Sel};

impl Project {
    /// The level an element is on. None for a grid line (every level) or a missing element.
    pub fn level_of(&self, sel: &Sel) -> Option<String> {
        match sel.kind {
            Kind::Opening => {
                let o = crate::quick::find(&self.openings, &sel.id)?;
                self.wall(&o.wall_id).map(|w| w.level_id.clone())
            }
            kind => self.list(kind).level(&sel.id),
        }
    }

    /// The name of an element's type or family, where it has one.
    pub fn type_name(&self, sel: &Sel) -> Option<String> {
        match sel.kind {
            Kind::Wall => self.wall(&sel.id).and_then(|w| if w.curtain.is_some() { Some("Curtain wall".into()) } else { self.assembly("wall", w.type_id.as_deref()).map(|t| t.name.clone()) }),
            Kind::Opening => crate::quick::find(&self.openings, &sel.id).and_then(|o| self.opening_type(&o.kind, o.type_id.as_deref())).map(|t| t.name.clone()),
            Kind::Slab => crate::quick::find(&self.slabs, &sel.id).and_then(|s| self.assembly("floor", Some(s.type_id.as_deref()?))).map(|t| t.name.clone()),
            Kind::Component => crate::quick::find(&self.components, &sel.id).and_then(|c| self.family_info(&c.family)).map(|f| f.name),
            _ => None,
        }
    }

    /// The element with an id, whatever kind it is.
    pub fn find(&self, id: &str) -> Option<Sel> {
        use Kind::*;
        [Wall, Opening, Slab, Column, Stair, Room, Grid, Dimension, Text, Tag, Railing, Ramp, Component, Member, Footing, Extrusion, Section, Shaft, Detail, Topo]
            .into_iter()
            .map(|k| Sel::new(k, id))
            .find(|s| self.has(s))
    }

    /// An element's name as the project browser lists it, such as "Door 2". None if it is gone.
    pub fn label(&self, sel: &Sel) -> Option<String> {
        if sel.kind == Kind::Grid {
            return self.grids.iter().find(|g| g.id == sel.id).map(|g| format!("Grid {}", g.label));
        }
        if sel.kind == Kind::Room {
            return crate::quick::find(&self.rooms, &sel.id).map(|r| r.name.clone());
        }
        if sel.kind == Kind::Section {
            return self.sections.iter().find(|s| s.id == sel.id).map(|s| s.name.clone());
        }
        // Within a job that asks for many names, the numbers are known already.
        if let Some(n) = crate::quick::number(self, &sel.id) {
            let word = match sel.kind {
                Kind::Opening => crate::quick::find(&self.openings, &sel.id).map(|o| if o.kind == "door" { "Door".to_string() } else { "Window".into() }),
                Kind::Slab => crate::quick::find(&self.slabs, &sel.id).map(|s| capitalise(&s.kind)),
                Kind::Member => crate::quick::find(&self.members, &sel.id).map(|m| capitalise(&m.role)),
                Kind::Wall | Kind::Column | Kind::Stair | Kind::Component => Some(capitalise(sel.kind.word())),
                _ => None,
            };
            if let Some(word) = word {
                return Some(format!("{word} {n}"));
            }
        }
        let level = self.level_of(sel)?;
        let numbered = |word: &str, peers: Vec<&str>| {
            format!("{word} {}", peers.iter().position(|id| *id == sel.id).map_or(0, |i| i + 1))
        };
        Some(match sel.kind {
            Kind::Opening => {
                let kind = &crate::quick::find(&self.openings, &sel.id)?.kind;
                let peers = self
                    .openings
                    .iter()
                    .filter(|o| &o.kind == kind && self.wall(&o.wall_id).is_some_and(|w| w.level_id == level))
                    .map(|o| o.id.as_str())
                    .collect();
                numbered(if kind == "door" { "Door" } else { "Window" }, peers)
            }
            Kind::Slab => {
                let kind = &crate::quick::find(&self.slabs, &sel.id)?.kind;
                let peers = self.slabs.iter().filter(|s| s.level_id == level && &s.kind == kind).map(|s| s.id.as_str()).collect();
                numbered(&capitalise(kind), peers)
            }
            Kind::Member => {
                // A beam is numbered among the beams, a duct among the ducts.
                let role = &crate::quick::find(&self.members, &sel.id)?.role;
                let peers = self.members.iter().filter(|m| m.level_id == level && &m.role == role).map(|m| m.id.as_str()).collect();
                numbered(&capitalise(role), peers)
            }
            kind => {
                let ids = self.list(kind).ids(Some(&level));
                numbered(&capitalise(kind.word()), ids.iter().map(String::as_str).collect())
            }
        })
    }

    /// The point in plan a tag's leader points at: the middle of the element.
    pub fn anchor(&self, sel: &Sel) -> Option<Point> {
        if sel.kind == Kind::Opening {
            let o = crate::quick::find(&self.openings, &sel.id)?;
            let w = self.wall(&o.wall_id)?;
            let t = o.offset / if w.length() > 0.0 { w.length() } else { 1.0 };
            return Some(Point::new(w.ax + (w.bx - w.ax) * t, w.ay + (w.by - w.ay) * t));
        }
        self.list(sel.kind).anchor(&sel.id)
    }

    /// The material an element shows: its own if it has one, else its type's outermost layer.
    pub fn element_material(&self, sel: &Sel) -> Option<&Material> {
        match sel.kind {
            Kind::Wall => {
                let w = self.wall(&sel.id)?;
                if w.curtain.is_some() && w.material_id.is_none() {
                    return self.material("glass");
                }
                match &w.material_id {
                    Some(id) => self.material(id),
                    None => self.wall_type(w).and_then(|t| t.layers.first()).and_then(|l| self.material(&l.material_id)),
                }
            }
            Kind::Slab => {
                let s = crate::quick::find(&self.slabs, &sel.id)?;
                match (&s.material_id, &s.type_id) {
                    (Some(id), _) => self.material(id),
                    (None, Some(ty)) if s.kind == "floor" => self
                        .assembly("floor", Some(ty))
                        .and_then(|t| t.layers.first())
                        .and_then(|l| self.material(&l.material_id)),
                    _ => None,
                }
            }
            Kind::Component => {
                let c = crate::quick::find(&self.components, &sel.id)?;
                let own = self.family_info(&c.family).map(|f| f.material_id);
                self.material(c.material_id.as_deref().or(own.as_deref())?)
            }
            Kind::Column => crate::quick::find(&self.columns, &sel.id)?.material_id.as_deref().and_then(|id| self.material(id)),
            Kind::Stair => self.stairs.iter().find(|c| c.id == sel.id)?.material_id.as_deref().and_then(|id| self.material(id)),
            Kind::Ramp => self.ramps.iter().find(|c| c.id == sel.id)?.material_id.as_deref().and_then(|id| self.material(id)),
            Kind::Railing => self.railings.iter().find(|c| c.id == sel.id)?.material_id.as_deref().and_then(|id| self.material(id)),
            Kind::Member => crate::quick::find(&self.members, &sel.id)?.material_id.as_deref().and_then(|id| self.material(id)),
            Kind::Footing => self.footings.iter().find(|c| c.id == sel.id)?.material_id.as_deref().and_then(|id| self.material(id)),
            Kind::Extrusion => crate::quick::find(&self.extrusions, &sel.id)?.material_id.as_deref().and_then(|id| self.material(id)),
            Kind::Topo => self.topos.iter().find(|c| c.id == sel.id)?.material_id.as_deref().and_then(|id| self.material(id)),
            _ => None,
        }
    }

    /// How an element stands at a phase: "new" (built in it), "existing"
    /// (built earlier), "demolished" (taken down in it) or "hidden" (not yet
    /// built, or already gone). A door or window with no phasing of its own follows its wall.
    pub fn phase_status(&self, sel: &Sel, view_phase: &str) -> &'static str {
        let index = |id: &str| self.phases.iter().position(|p| p.id == id);
        let Some(view) = index(view_phase) else { return "new" };
        let own = self.phasing.get(&sel.id);
        let host = (sel.kind == crate::model::Kind::Opening && own.is_none())
            .then(|| crate::quick::find(&self.openings, &sel.id).and_then(|o| self.phasing.get(&o.wall_id)))
            .flatten();
        let phasing = own.or(host);
        let created = phasing.and_then(|p| p.created.as_deref()).and_then(index).unwrap_or(0);
        let demolished = phasing.and_then(|p| p.demolished.as_deref()).and_then(index);
        match demolished {
            _ if created > view => "hidden",
            Some(d) if d < view => "hidden",
            Some(d) if d == view => "demolished",
            _ if created == view => "new",
            _ => "existing",
        }
    }

    /// How many elements are painted with a material, and how many type layers are made of it.
    pub fn material_uses(&self, id: &str) -> (usize, usize) {
        let painted = |m: &Option<String>| m.as_deref() == Some(id);
        let elements = self.walls.iter().filter(|x| painted(&x.material_id)).count()
            + self.slabs.iter().filter(|x| painted(&x.material_id)).count()
            + self.columns.iter().filter(|x| painted(&x.material_id)).count()
            + self.stairs.iter().filter(|x| painted(&x.material_id)).count()
            + self.ramps.iter().filter(|x| painted(&x.material_id)).count()
            + self.railings.iter().filter(|x| painted(&x.material_id)).count()
            + self.components.iter().filter(|x| painted(&x.material_id) || painted(&x.second_material_id)).count()
            + self.members.iter().filter(|x| painted(&x.material_id)).count()
            + self.footings.iter().filter(|x| painted(&x.material_id)).count()
            + self.extrusions.iter().filter(|x| painted(&x.material_id)).count();
        let layers = self.types.iter().flat_map(|t| &t.layers).filter(|l| l.material_id == id).count();
        (elements, layers)
    }
}

fn capitalise(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + chars.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_project;

    fn sample() -> Project {
        parse_project(
            r#"{"version":1,"name":"T","levels":[{"id":"g","name":"Ground","elevation":0,"height":3},{"id":"f","name":"First","elevation":3,"height":3}],
            "walls":[{"id":"a","levelId":"g","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.23,"height":3},
                     {"id":"b","levelId":"f","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.23,"height":3,"type":"brick230","materialId":"paint-blue"},
                     {"id":"c","levelId":"f","ax":0,"ay":0,"bx":0,"by":3,"thickness":0.23,"height":3,"type":"brick230"}],
            "openings":[{"id":"d1","wallId":"a","kind":"door","offset":1,"width":0.9,"height":2.1,"sill":0},
                        {"id":"w1","wallId":"a","kind":"window","offset":3,"width":1.2,"height":1.2,"sill":0.9},
                        {"id":"d2","wallId":"c","kind":"door","offset":1.5,"width":0.9,"height":2.1,"sill":0}],
            "slabs":[{"id":"s","levelId":"g","kind":"roof","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":2}],"thickness":0.2,"pitch":0}],
            "rooms":[{"id":"r","levelId":"g","name":"Kitchen","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":2}]}],
            "grids":[{"id":"gr","label":"A","ax":0,"ay":0,"bx":4,"by":0}],
            "components":[{"id":"k","levelId":"g","family":"sofa","x":1,"y":1,"rotation":0,"width":2,"depth":1,"height":1}]}"#,
        )
        .unwrap()
    }

    #[test]
    fn labels_number_elements_among_their_kind_on_their_level() {
        let p = sample();
        let label = |kind, id: &str| p.label(&Sel::new(kind, id));
        assert_eq!(label(Kind::Wall, "a").as_deref(), Some("Wall 1"));
        assert_eq!(label(Kind::Wall, "c").as_deref(), Some("Wall 2"), "the second wall on the first floor");
        assert_eq!(label(Kind::Opening, "w1").as_deref(), Some("Window 1"));
        assert_eq!(label(Kind::Opening, "d2").as_deref(), Some("Door 1"), "the first door on its own level");
        assert_eq!(label(Kind::Slab, "s").as_deref(), Some("Roof 1"));
        assert_eq!(label(Kind::Room, "r").as_deref(), Some("Kitchen"));
        assert_eq!(label(Kind::Grid, "gr").as_deref(), Some("Grid A"));
        assert_eq!(label(Kind::Wall, "gone"), None);
    }

    #[test]
    fn anchors_are_the_middle_of_the_element() {
        let p = sample();
        assert_eq!(p.anchor(&Sel::new(Kind::Wall, "a")), Some(Point::new(2.0, 0.0)));
        assert_eq!(p.anchor(&Sel::new(Kind::Opening, "w1")), Some(Point::new(3.0, 0.0)));
        assert_eq!(p.anchor(&Sel::new(Kind::Component, "k")), Some(Point::new(1.0, 1.0)));
        assert_eq!(p.anchor(&Sel::new(Kind::Opening, "gone")), None);
    }

    #[test]
    fn an_element_shows_its_own_material_or_its_types() {
        let p = sample();
        let name = |kind, id: &str| p.element_material(&Sel::new(kind, id)).map(|m| m.name.as_str());
        assert_eq!(name(Kind::Wall, "a"), Some("Plaster"), "no type: the first wall type's outer layer");
        assert_eq!(name(Kind::Wall, "b"), Some("Paint, blue"), "painted");
        assert_eq!(name(Kind::Wall, "c"), Some("Plaster"), "brick230's outer layer is plaster");
        assert_eq!(name(Kind::Component, "k"), Some("Fabric, linen"), "from its family");
        assert_eq!(name(Kind::Slab, "s"), None);
        assert_eq!(p.material_uses("paint-blue"), (1, 0));
        assert_eq!(p.material_uses("plaster").1, 6);
    }
}
