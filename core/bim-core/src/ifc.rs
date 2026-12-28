//! Writes the project as an IFC4 STEP file.
//!
//! IFC is right-handed with Z up. Plan y runs down the screen, so plan (x, y)
//! becomes IFC (x, -y): the building reads the same way round seen from above.
//! Lengths are metres.

use crate::geometry::wall_centre;
use crate::model::{Kind, Point, Project};

const GUID_CHARS: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";

/// A STEP real: always with a decimal point, never in exponent form.
fn num(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6;
    let text = format!("{rounded:.6}");
    let trimmed = text.trim_end_matches('0');
    if trimmed == "-0." { "0.".to_string() } else { trimmed.to_string() }
}

/// A STEP string: quotes doubled, anything outside printable ASCII as \X2\ or \X4\ escapes.
fn text(value: &str) -> String {
    let mut out = String::from("'");
    for ch in value.chars() {
        let code = ch as u32;
        match ch {
            '\'' => out.push_str("''"),
            '\\' => out.push_str("\\\\"),
            _ if (32..127).contains(&code) => out.push(ch),
            _ if code <= 0xffff => out.push_str(&format!("\\X2\\{code:04X}\\X0\\")),
            _ => out.push_str(&format!("\\X4\\{code:08X}\\X0\\")),
        }
    }
    out.push('\'');
    out
}

/// One piece of an element as an imported file drew it, to be written again as it was.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Detail {
    /// The element of the project it belongs to; empty for what the file had and the project has not.
    pub owner: String,
    /// The IFC type it had, without the IFC, in lower case.
    pub kind: String,
    /// What it is called, where there is no element of the project to say so, and a tag to know it by again.
    pub name: String,
    pub tag: String,
    /// The level it stands on; where none is given, its height decides.
    pub level: String,
    /// The number its element had in that file: pieces of one element share it.
    pub source: u32,
    pub color: Option<u32>,
    /// How clear it is, 0 to 100.
    pub clear: f64,
    /// Where its corners start in the positions that come with it, and how many there are.
    pub start: usize,
    pub count: usize,
    /// Corners of its triangles: plan x, height, plan y, in metres.
    #[serde(skip)]
    pub points: Vec<f32>,
}

/// The file being written: its entities, and the random stream its ids come from.
struct Writer {
    lines: Vec<String>,
    seed: u64,
    up: String,
    world: String,
    body: String,
    /// The context a wall's centre line is drawn in.
    axis_context: String,
    /// A second representation for the next shape written (a wall's centre line), used once.
    extra: Option<String>,
    /// Elements whose colour is their own material's and not their kind's: 0xRRGGBB and transparency 0 to 1.
    colours: std::collections::BTreeMap<String, (u32, f64)>,
    /// The pieces of elements that keep the shape an imported file gave them, by the element's id.
    details: std::collections::BTreeMap<String, Vec<Detail>>,
    /// Styles already written, and the solids that have one.
    styles: std::collections::BTreeMap<(u32, u64), String>,
    painted: std::collections::BTreeSet<usize>,
    /// The shapes that components share, by what makes them alike, and the placing that leaves one as it is.
    maps: std::collections::HashMap<String, String>,
    as_it_is: Option<String>,
}

impl Writer {
    /// Append an entity and return its reference.
    fn add(&mut self, body: String) -> String {
        self.lines.push(format!("#{}={};", self.lines.len() + 1, body));
        format!("#{}", self.lines.len())
    }

    /// An IFC GlobalId: 22 characters, a 128-bit number in IFC's base 64.
    fn guid(&mut self) -> String {
        let mut out = String::with_capacity(22);
        for i in 0..22 {
            // xorshift64*: plenty for ids that only have to differ.
            self.seed ^= self.seed >> 12;
            self.seed ^= self.seed << 25;
            self.seed ^= self.seed >> 27;
            let r = (self.seed.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 58) as usize;
            // The first character carries only two bits.
            out.push(GUID_CHARS[if i == 0 { r % 4 } else { r }] as char);
        }
        out
    }

    fn point(&mut self, c: &[f64]) -> String {
        let list: Vec<String> = c.iter().map(|v| num(*v)).collect();
        self.add(format!("IFCCARTESIANPOINT(({}))", list.join(",")))
    }

    fn direction(&mut self, c: &[f64]) -> String {
        let list: Vec<String> = c.iter().map(|v| num(*v)).collect();
        self.add(format!("IFCDIRECTION(({}))", list.join(",")))
    }

    /// A 3D frame at a point, its x axis along (rx, ry).
    fn axis(&mut self, x: f64, y: f64, z: f64, rx: f64, ry: f64) -> String {
        let at = self.point(&[x, y, z]);
        let along = self.direction(&[rx, ry, 0.0]);
        let up = self.up.clone();
        self.add(format!("IFCAXIS2PLACEMENT3D({at},{up},{along})"))
    }

    fn placement(&mut self, relative_to: Option<&str>, frame: &str) -> String {
        self.add(format!("IFCLOCALPLACEMENT({},{frame})", relative_to.unwrap_or("$")))
    }

    /// Body items as a product's shape.
    fn shape(&mut self, items: &[String], kind: &str) -> String {
        let body = self.body.clone();
        let rep = self.add(format!("IFCSHAPEREPRESENTATION({body},'Body','{kind}',({}))", items.join(",")));
        match self.extra.take() {
            Some(axis) => self.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,({rep},{axis}))")),
            None => self.add(format!("IFCPRODUCTDEFINITIONSHAPE($,$,({rep}))")),
        }
    }

    /// A surface style of this colour, written once.
    fn style(&mut self, colour: u32, transparency: f64) -> String {
        let key = (colour, transparency.to_bits());
        if let Some(s) = self.styles.get(&key) {
            return s.clone();
        }
        let channel = |shift: u32| num(f64::from((colour >> shift) & 0xFF) / 255.0);
        let rgb = self.add(format!("IFCCOLOURRGB($,{},{},{})", channel(16), channel(8), channel(0)));
        let rendering = self.add(format!("IFCSURFACESTYLERENDERING({rgb},{},$,$,$,$,$,$,.NOTDEFINED.)", num(transparency)));
        let s = self.add(format!("IFCSURFACESTYLE($,.BOTH.,({rendering}))"));
        self.styles.insert(key, s.clone());
        s
    }

    /// An element in the colour of its own material, where it has one.
    fn colour_as(&mut self, project: &Project, kind: Kind, id: &str, element: &str) {
        if let Some(m) = project.element_material(&crate::model::Sel::new(kind, id)) {
            self.colours.insert(element.to_string(), (m.color, m.transparency / 100.0));
        }
    }

    /// The door or window itself, with what is known of it.
    #[allow(clippy::too_many_arguments)]
    fn filling(&mut self, project: &Project, o: &crate::model::Opening, number: &str, placement: &str, shape: &str, width: f64, height: f64) -> String {
        let is_door = o.kind == "door";
        let name = text(&format!("{} {number}", if is_door { "Door" } else { "Window" }));
        let id = self.guid();
        let filling = self.add(format!(
            "{}('{id}',$,{name},$,$,{placement},{shape},$,{},{},{},.NOTDEFINED.,$)",
            if is_door { "IFCDOOR" } else { "IFCWINDOW" },
            num(height),
            num(width),
            if is_door { ".DOOR." } else { ".WINDOW." }
        ));
        self.comments(project, &o.id, &filling);
        self.property_set(
            &filling,
            if is_door { "Pset_DoorCommon" } else { "Pset_WindowCommon" },
            &[("Reference", format!("IFCIDENTIFIER('{} x {}')", (width * 1000.0).round(), (height * 1000.0).round())), ("IsExternal", "IFCBOOLEAN(.F.)".into())],
        );
        self.quantities(
            &filling,
            if is_door { "Qto_DoorBaseQuantities" } else { "Qto_WindowBaseQuantities" },
            &[("LENGTH", "Height", height), ("LENGTH", "Width", width), ("AREA", "Area", width * height)],
        );
        filling
    }

    /// A placement and a shape made of the pieces an imported file had, each a mesh of its own in its colour.
    fn detailed(&mut self, pieces: &[Detail], storey_placement: &str, elevation: f64) -> (String, String) {
        // The element stands at the least corner of its pieces, so that its coordinates stay small.
        let all = || pieces.iter().flat_map(|p| p.points.chunks_exact(3)).map(|p| [f64::from(p[0]), -f64::from(p[2]), f64::from(p[1]) - elevation]);
        let low = all().fold([f64::MAX; 3], |low, p| [0, 1, 2].map(|k| low[k].min(p[k])));
        let items = self.meshes(pieces, low, elevation);
        let frame = self.axis(low[0], low[1], low[2], 1.0, 0.0);
        let placement = self.placement(Some(storey_placement), &frame);
        let shape = self.shape(&items, "Tessellation");
        (placement, shape)
    }

    /// Pieces as triangulated faces, each in its colour, measured from a corner.
    fn meshes(&mut self, pieces: &[Detail], low: [f64; 3], elevation: f64) -> Vec<String> {
        let mut items = Vec::new();
        for piece in pieces {
            let mut corners: Vec<String> = Vec::new();
            let mut known: std::collections::BTreeMap<[i64; 3], usize> = Default::default();
            let mut faces: Vec<String> = Vec::new();
            for t in piece.points.chunks_exact(9) {
                let at: Vec<usize> = t
                    .chunks_exact(3)
                    .map(|p| {
                        // To a hundredth of a millimetre: corners that are one in the file become one again.
                        let c = [f64::from(p[0]) - low[0], -f64::from(p[2]) - low[1], f64::from(p[1]) - elevation - low[2]].map(|v| (v * 1e5).round() as i64);
                        *known.entry(c).or_insert_with(|| {
                            corners.push(format!("({})", c.map(|v| num(v as f64 / 1e5)).join(",")));
                            corners.len()
                        })
                    })
                    .collect();
                if at[0] != at[1] && at[1] != at[2] && at[2] != at[0] {
                    faces.push(format!("({},{},{})", at[0], at[1], at[2]));
                }
            }
            if faces.is_empty() {
                continue;
            }
            let points = self.add(format!("IFCCARTESIANPOINTLIST3D(({}))", corners.join(",")));
            let mesh = self.add(format!("IFCTRIANGULATEDFACESET({points},$,$,({}),$)", faces.join(",")));
            if let Some(colour) = piece.color {
                let style = self.style(colour, piece.clear / 100.0);
                self.add(format!("IFCSTYLEDITEM({mesh},({style}),$)"));
                self.painted.insert(self.reference(&mesh));
            }
            items.push(mesh);
        }
        items
    }

    /// Whether one that is just like this component has been written already.
    fn knows(&self, project: &Project, c: &crate::model::Component) -> bool {
        self.maps.contains_key(&alike(project, c))
    }

    /// A component's shape in its own frame. Those that are alike share one: it is written the first time, and
    /// every other only says where it stands.
    fn shared(&mut self, project: &Project, c: &crate::model::Component, pieces: &[Detail], elevation: f64) -> String {
        let alike = alike(project, c);
        let map = match self.maps.get(&alike) {
            Some(map) => map.clone(),
            None => {
                // Back from where this one stands to its own axes: moved to its middle and turned to face front.
                let (sin, cos) = c.rotation.to_radians().sin_cos();
                let own: Vec<Detail> = pieces
                    .iter()
                    .map(|piece| Detail {
                        // The colour is said here, where the faces are: an element that shares them has no say in it.
                        color: piece.color.or(kind_colour("IFCFURNISHINGELEMENT").map(|k| k.0)),
                        clear: piece.clear,
                        points: piece
                            .points
                            .chunks_exact(3)
                            .flat_map(|p| {
                                let (x, z) = (f64::from(p[0]) - c.x, f64::from(p[2]) - c.y);
                                [(x * cos + z * sin) as f32, (f64::from(p[1]) - elevation) as f32, (z * cos - x * sin) as f32]
                            })
                            .collect(),
                        ..Default::default()
                    })
                    .collect();
                let items = self.meshes(&own, [0.0; 3], 0.0);
                let (body, world) = (self.body.clone(), self.world.clone());
                let rep = self.add(format!("IFCSHAPEREPRESENTATION({body},'Body','Tessellation',({}))", items.join(",")));
                let map = self.add(format!("IFCREPRESENTATIONMAP({world},{rep})"));
                self.maps.insert(alike, map.clone());
                map
            }
        };
        let target = match &self.as_it_is {
            Some(t) => t.clone(),
            None => {
                let origin = self.point(&[0.0, 0.0, 0.0]);
                let t = self.add(format!("IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,{origin},1.,$)"));
                self.as_it_is = Some(t.clone());
                t
            }
        };
        let item = self.add(format!("IFCMAPPEDITEM({map},{target})"));
        self.painted.insert(self.reference(&item));
        self.shape(&[item], "MappedRepresentation")
    }

    fn reference(&self, entity: &str) -> usize {
        entity.trim_start_matches('#').parse().unwrap_or(0)
    }

    /// The parts of an imported element that was made of several, such as a curtain wall's panels and mullions.
    fn detailed_parts(&mut self, pieces: &[Detail], name: &str, storey_placement: &str, elevation: f64) -> Vec<String> {
        let mut by_source: std::collections::BTreeMap<u32, Vec<Detail>> = Default::default();
        for piece in pieces {
            by_source.entry(piece.source).or_default().push(piece.clone());
        }
        by_source
            .into_values()
            .enumerate()
            .map(|(i, pieces)| {
                let (placement, shape) = self.detailed(&pieces, storey_placement, elevation);
                let id = self.guid();
                let known = |given: &str, otherwise: String| if given.is_empty() { otherwise } else { text(given) };
                let (name, tag) = (known(&pieces[0].name, text(&format!("{name} {}", i + 1))), known(&pieces[0].tag, "$".into()));
                let (entity, kind) = match pieces[0].kind.as_str() {
                    "furniture" | "furnishingelement" => ("IFCFURNITURE", ".NOTDEFINED."),
                    "plate" => ("IFCPLATE", ".CURTAIN_PANEL."),
                    "member" => ("IFCMEMBER", ".MULLION."),
                    "railing" => ("IFCRAILING", ".NOTDEFINED."),
                    "wall" | "wallstandardcase" => ("IFCWALL", ".NOTDEFINED."),
                    _ => ("IFCBUILDINGELEMENTPROXY", ".NOTDEFINED."),
                };
                self.add(format!("{entity}('{id}',$,{name},$,$,{placement},{shape},{tag},{kind})"))
            })
            .collect()
    }

    /// A named set of properties on an element, as Revit and other programs list them. Each value is written
    /// with its IFC type, such as `IFCLABEL('x')` or `IFCBOOLEAN(.T.)`.
    fn property_set(&mut self, element: &str, name: &str, values: &[(&str, String)]) {
        let props: Vec<String> = values.iter().map(|(n, v)| self.add(format!("IFCPROPERTYSINGLEVALUE('{n}',$,{v},$)"))).collect();
        let id = self.guid();
        let set = self.add(format!("IFCPROPERTYSET('{id}',$,'{name}',$,({}))", props.join(",")));
        let id = self.guid();
        self.add(format!("IFCRELDEFINESBYPROPERTIES('{id}',$,$,$,({element}),{set})"));
    }

    /// The note written on an element, as the "Comments" Revit keeps under Identity Data.
    fn comments(&mut self, project: &Project, element_id: &str, element: &str) {
        if let Some(note) = project.data.get(element_id).and_then(|d| d.get("comments")).and_then(|v| v.as_str()) {
            self.property_set(element, "Identity Data", &[("Comments", format!("IFCTEXT({})", text(note)))]);
        }
    }

    /// An element's measured quantities: each a kind (LENGTH, AREA or VOLUME), a name and a value.
    fn quantities(&mut self, element: &str, name: &str, values: &[(&str, &str, f64)]) {
        let items: Vec<String> = values.iter().map(|(kind, n, v)| self.add(format!("IFCQUANTITY{kind}('{n}',$,$,{},$)", num(*v)))).collect();
        let id = self.guid();
        let set = self.add(format!("IFCELEMENTQUANTITY('{id}',$,'{name}',$,$,({}))", items.join(",")));
        let id = self.guid();
        self.add(format!("IFCRELDEFINESBYPROPERTIES('{id}',$,$,$,({element}),{set})"));
    }

    /// A profile pushed straight up from the frame `at` (the world frame when none is given).
    fn extrude(&mut self, profile: &str, depth: f64, at: Option<&str>) -> String {
        let (frame, up) = (at.map(str::to_string).unwrap_or_else(|| self.world.clone()), self.up.clone());
        self.add(format!("IFCEXTRUDEDAREASOLID({profile},{frame},{up},{})", num(depth)))
    }

    /// A rectangle in the profile plane, centred at (cx, cy).
    fn rectangle(&mut self, cx: f64, cy: f64, x_dim: f64, y_dim: f64) -> String {
        let at = self.point(&[cx, cy]);
        let frame = self.add(format!("IFCAXIS2PLACEMENT2D({at},$)"));
        self.add(format!("IFCRECTANGLEPROFILEDEF(.AREA.,$,{frame},{},{})", num(x_dim), num(y_dim)))
    }

    /// A closed outline in the profile plane.
    fn outline(&mut self, corners: &[(f64, f64)]) -> String {
        let mut refs: Vec<String> = corners.iter().map(|(x, y)| self.point(&[*x, *y])).collect();
        refs.push(refs[0].clone());
        let line = self.add(format!("IFCPOLYLINE(({}))", refs.join(",")));
        self.add(format!("IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,{line})"))
    }

    /// A closed outline with openings in it.
    fn outline_with_voids(&mut self, corners: &[(f64, f64)], voids: &[Vec<(f64, f64)>]) -> String {
        if voids.is_empty() {
            return self.outline(corners);
        }
        let loop_ = |w: &mut Self, c: &[(f64, f64)]| {
            let mut refs: Vec<String> = c.iter().map(|(x, y)| w.point(&[*x, *y])).collect();
            refs.push(refs[0].clone());
            w.add(format!("IFCPOLYLINE(({}))", refs.join(",")))
        };
        let outer = loop_(self, corners);
        let inner: Vec<String> = voids.iter().map(|v| loop_(self, v)).collect();
        self.add(format!("IFCARBITRARYPROFILEDEFWITHVOIDS(.AREA.,$,{outer},({}))", inner.join(",")))
    }

    fn box_shape(&mut self, width: f64, depth: f64, height: f64) -> String {
        let profile = self.rectangle(width / 2.0, 0.0, width, depth);
        let solid = self.extrude(&profile, height, None);
        self.shape(&[solid], "SweptSolid")
    }

    fn aggregate(&mut self, whole: &str, parts: &[String]) {
        let id = self.guid();
        self.add(format!("IFCRELAGGREGATES('{id}',$,$,$,{whole},({}))", parts.join(",")));
    }
}

/// What two components have to share to be written once.
fn alike(project: &Project, c: &crate::model::Component) -> String {
    let params = project.data.get(&c.id).and_then(|d| d.get("params"));
    format!("{:?}", (&c.family, [c.width, c.depth, c.height], [c.mount_height, c.hob_at, c.sink_at], &c.material_id, &c.second_material_id, params))
}

/// The project as an IFC4 STEP file. `stamp` is the file's timestamp
/// (`2026-01-31T12:00:00`); `seed` starts the stream of GlobalIds, so the same
/// project, stamp and seed always give the same file.
pub fn to_ifc(project: &Project, stamp: &str, seed: u64) -> String {
    to_ifc_detailed(project, stamp, seed, vec![])
}

/// The same, where doors, windows, glazing, stairs and railings keep the shapes and colours an imported file gave
/// them. What the file had beside the project's elements is written too. Walls and floors stay simple solids, which
/// other programs can change.
pub fn to_ifc_detailed(project: &Project, stamp: &str, seed: u64, pieces: Vec<Detail>) -> String {
    crate::quick::with(project, || written(project, stamp, seed, pieces))
}

fn written(project: &Project, stamp: &str, seed: u64, pieces: Vec<Detail>) -> String {
    let mut details: std::collections::BTreeMap<String, Vec<Detail>> = Default::default();
    for piece in pieces.into_iter().filter(|p| p.points.len() >= 9) {
        details.entry(piece.owner.clone()).or_default().push(piece);
    }
    let kept_shapes: std::collections::HashSet<String> = details.keys().cloned().collect();
    let loose = details.remove("").unwrap_or_default();
    // Doors, windows, stairs, railings and components are made of many pieces: they are written as the 3D view shows them.
    // Components are left out here: of all that are alike only the first is built, where it is written.
    let scene = crate::mesh::without_components(project);
    for item in scene.items.iter().filter(|i| matches!(i.kind, Kind::Opening | Kind::Stair | Kind::Railing)) {
        if !kept_shapes.contains(&item.id) {
            details.entry(item.id.clone()).or_default().push(Detail { color: item.color, clear: item.transparency.unwrap_or(0.0), points: scene.positions[item.start * 3..(item.start + item.count) * 3].to_vec(), ..Default::default() });
        }
    }
    // So are glass walls with a door or a window in them or with solid panels, and curved walls with an opening.
    let opened: std::collections::HashSet<&str> = project.openings.iter().map(|o| o.wall_id.as_str()).collect();
    let as_seen: std::collections::HashSet<&str> = project
        .walls
        .iter()
        .filter(|x| x.curtain.is_some_and(|c| c.solid) || opened.contains(x.id.as_str()) && (x.curtain.is_some() || crate::geometry::wall_arc(x).is_some()))
        .map(|x| x.id.as_str())
        .collect();
    let mut seen: std::collections::HashMap<String, Vec<Detail>> = Default::default();
    for item in scene.items.iter().filter(|i| i.kind == Kind::Wall && as_seen.contains(i.id.as_str())) {
        let (color, clear) = match item.role {
            "glass" => (Some(0x9FC9E8), 60.0),
            "mullion" => (Some(MULLION), 0.0),
            _ => (item.color, item.transparency.unwrap_or(0.0)),
        };
        seen.entry(item.id.clone()).or_default().push(Detail { color, clear, points: scene.positions[item.start * 3..(item.start + item.count) * 3].to_vec(), ..Default::default() });
    }
    // One that an imported file had as one piece is written as that again.
    for wall in project.walls.iter().filter(|x| x.curtain.is_some()) {
        if let Some(pieces) = details.get(&wall.id).filter(|p| p.iter().all(|p| p.kind == "curtainwall")) {
            seen.insert(wall.id.clone(), pieces.clone());
        }
    }
    let mut w = Writer {
        lines: Vec::new(),
        seed: seed | 1,
        up: String::new(),
        world: String::new(),
        body: String::new(),
        axis_context: String::new(),
        extra: None,
        colours: Default::default(),
        details,
        styles: Default::default(),
        painted: Default::default(),
        maps: Default::default(),
        as_it_is: None,
    };
    // Who wrote the file and with what: Revit and other programs expect every element to say so.
    let organization = w.add("IFCORGANIZATION($,'web-bim-editor',$,$,$)".into());
    let person = w.add("IFCPERSON($,$,'',$,$,$,$,$)".into());
    let author = w.add(format!("IFCPERSONANDORGANIZATION({person},{organization},$)"));
    let application = w.add(format!("IFCAPPLICATION({organization},'0.1','Web BIM Editor','web-bim-editor')"));
    let owner = w.add(format!("IFCOWNERHISTORY({author},{application},$,$,$,$,$,{})", seconds_since_1970(stamp)));
    w.up = w.direction(&[0.0, 0.0, 1.0]);
    w.world = w.axis(0.0, 0.0, 0.0, 1.0, 0.0);
    let world = w.world.clone();
    let context = w.add(format!("IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,{world},$)"));
    w.body = w.add(format!("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,{context},$,.MODEL_VIEW.,$)"));
    w.axis_context = w.add(format!("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Axis','Model',*,*,*,*,{context},$,.GRAPH_VIEW.,$)"));
    let unit_refs = [
        w.add("IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)".into()),
        w.add("IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.)".into()),
        w.add("IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.)".into()),
        w.add("IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.)".into()),
    ];
    let units = w.add(format!("IFCUNITASSIGNMENT(({}))", unit_refs.join(",")));

    let name = text(&project.name);
    let id = w.guid();
    let project_ref = w.add(format!("IFCPROJECT('{id}',$,{name},$,$,$,$,({context}),{units})"));
    let site_placement = w.placement(None, &world);
    let id = w.guid();
    let site = w.add(format!("IFCSITE('{id}',$,'Site',$,$,{site_placement},$,$,.ELEMENT.,$,$,$,$,$)"));
    let building_placement = w.placement(Some(&site_placement), &world);
    let id = w.guid();
    let building = w.add(format!("IFCBUILDING('{id}',$,{name},$,$,{building_placement},$,$,.ELEMENT.,$,$,$)"));
    w.aggregate(&project_ref, &[site.clone()]);
    w.aggregate(&site, &[building.clone()]);

    let mut levels: Vec<_> = project.levels.iter().collect();
    levels.sort_by(|a, b| a.elevation.total_cmp(&b.elevation));
    let mut storeys: Vec<String> = Vec::new();
    // The walls of each wall type, by the type's id, to write the type once for all of them.
    let mut typed: std::collections::BTreeMap<String, Vec<String>> = Default::default();

    let elevations: Vec<f64> = levels.iter().map(|l| l.elevation).collect();
    for (level_index, level) in levels.into_iter().enumerate() {
        let frame = w.axis(0.0, 0.0, level.elevation, 1.0, 0.0);
        let storey_placement = w.placement(Some(&building_placement), &frame);
        let id = w.guid();
        let storey = w.add(format!(
            "IFCBUILDINGSTOREY('{id}',$,{},$,$,{storey_placement},$,$,.ELEMENT.,{})",
            text(&level.name),
            num(level.elevation)
        ));
        storeys.push(storey.clone());
        let mut contained: Vec<String> = Vec::new();
        // The elements of each layered type, by the type's id.
        let mut layered: std::collections::BTreeMap<String, Vec<String>> = Default::default();

        let walls = project.walls.iter().filter(|x| x.level_id == level.id && x.length() >= 0.001);
        for (wall_index, wall) in walls.enumerate() {
            let length = wall.length();
            let t = wall.thickness;
            let (cax, cay, _, _) = wall_centre(wall);
            // The wall's frame: x along it from its start, y to its left, z up.
            let frame = w.axis(cax, -cay, wall.base_offset.unwrap_or(0.0), (wall.bx - wall.ax) / length, -(wall.by - wall.ay) / length);
            let wall_placement = w.placement(Some(&storey_placement), &frame);
            if let Some(pieces) = w.details.get(&wall.id).cloned().filter(|_| wall.curtain.is_some() && !seen.contains_key(&wall.id)) {
                // Glazing that is still as it was imported: its own panels and mullions.
                let name = format!("Wall {}", wall_index + 1);
                let parts = w.detailed_parts(&pieces, &name, &storey_placement, level.elevation);
                let id = w.guid();
                let whole = w.add(format!("IFCCURTAINWALL('{id}',$,{},$,$,{wall_placement},$,$,.NOTDEFINED.)", text(&name)));
                w.aggregate(&whole, &parts);
                // A viewer picks a panel or a mullion, not the whole: each carries the note.
                for part in &parts {
                    w.comments(project, &wall.id, part);
                }
                contained.push(whole);
                w.comments(project, &wall.id, &contained[contained.len() - 1]);
                continue;
            }
            if let Some(pieces) = seen.get(&wall.id) {
                // Left open where a door or a window stands in it, and those set in it.
                let (placement, shape) = w.detailed(pieces, &storey_placement, level.elevation);
                let id = w.guid();
                let entity = if wall.curtain.is_some() { "IFCCURTAINWALL" } else { "IFCWALL" };
                contained.push(w.add(format!("{entity}('{id}',$,{},$,$,{placement},{shape},$,.NOTDEFINED.)", text(&format!("Wall {}", wall_index + 1)))));
                let wall_ref = contained[contained.len() - 1].clone();
                w.colour_as(project, Kind::Wall, &wall.id, &wall_ref);
                w.comments(project, &wall.id, &wall_ref);
                for (i, o) in crate::quick::openings_of(project, &wall.id).into_iter().enumerate() {
                    if project.opening_type(&o.kind, o.type_id.as_deref()).is_some_and(|t| t.style == "void") {
                        continue;
                    }
                    let Some(pieces) = w.details.get(&o.id).cloned() else { continue };
                    let (placement, shape) = w.detailed(&pieces, &storey_placement, level.elevation);
                    contained.push(w.filling(project, o, &format!("{}.{}", wall_index + 1, i + 1), &placement, &shape, o.width, o.height));
                }
                continue;
            }
            if let Some(grid) = wall.curtain {
                // A curtain wall: one sheet of glass and its mullions, as one element.
                let pane = w.rectangle(length / 2.0, 0.0, length, 0.024);
                let mut solids = vec![w.extrude(&pane, wall.height, None)];
                // Its glass is clear, whatever its frame is made of.
                let glass = w.style(0x9FC9E8, 0.6);
                w.add(format!("IFCSTYLEDITEM({},({glass}),$)", solids[0]));
                w.painted.insert(w.reference(&solids[0]));
                for x in project.curtain_lines(wall) {
                    let post = w.rectangle(x, 0.0, grid.mullion, t);
                    solids.push(w.extrude(&post, wall.height, None));
                }
                for z in crate::model::Wall::grid_lines(wall.height, grid.v) {
                    let rail = w.rectangle(length / 2.0, 0.0, length, t);
                    let at = w.axis(0.0, 0.0, (z - grid.mullion / 2.0).clamp(0.0, wall.height - grid.mullion), 1.0, 0.0);
                    solids.push(w.extrude(&rail, grid.mullion, Some(&at)));
                }
                let shape = w.shape(&solids, "SweptSolid");
                let id = w.guid();
                contained.push(w.add(format!(
                    "IFCCURTAINWALL('{id}',$,{},$,$,{wall_placement},{shape},$,.NOTDEFINED.)",
                    text(&format!("Wall {}", wall_index + 1))
                )));
                w.comments(project, &wall.id, &contained[contained.len() - 1]);
                continue;
            }
            if let Some(arc) = crate::geometry::wall_arc(wall) {
                // A curved wall: its plan outline, both faces of the arc, pushed up.
                let n = arc.len();
                let side = |sign: f64| -> Vec<(f64, f64)> {
                    (0..n)
                        .map(|i| {
                            let (p, q) = (arc[i.saturating_sub(1)], arc[(i + 1).min(n - 1)]);
                            let len = p.distance(q).max(1e-9);
                            (arc[i].x + sign * (q.y - p.y) / len * t / 2.0, -(arc[i].y - sign * (q.x - p.x) / len * t / 2.0))
                        })
                        .collect()
                };
                let mut corners = side(1.0);
                corners.extend(side(-1.0).into_iter().rev());
                let outline = w.outline(&corners);
                let solid = w.extrude(&outline, wall.height, None);
                let frame = w.axis(0.0, 0.0, wall.base_offset.unwrap_or(0.0), 1.0, 0.0);
                let placement = w.placement(Some(&storey_placement), &frame);
                let shape = w.shape(&[solid], "SweptSolid");
                let id = w.guid();
                contained.push(w.add(format!("IFCWALL('{id}',$,{},$,$,{placement},{shape},$,.NOTDEFINED.)", text(&format!("Wall {}", wall_index + 1)))));
                w.comments(project, &wall.id, &contained[contained.len() - 1]);
                continue;
            }
            // Its plan outline: half a thickness past a free end, and cut on the mitre where it meets one other wall.
            // Across the wall, the interior (the right of its direction) is the frame's -y.
            let corners = project.wall_corners(wall);
            let mitred = project.wall_mitres(wall).iter().any(Option::is_some) || project.wall_end_cuts(wall).iter().any(Option::is_some);
            // A slanted wall is pushed up at its angle from vertical, toward its interior (its right).
            let lean = wall.slant.unwrap_or(0.0).clamp(-80.0, 80.0).to_radians().tan();
            // The top of a wall attached to a roof or a floor above, run by run; one level run for any other.
            let tops = project.wall_tops(wall, corners[0].0.min(corners[3].0), corners[1].0.max(corners[2].0));
            let level_top = tops.iter().all(|r| (r.2 - wall.height).abs() < 1e-9 && (r.3 - wall.height).abs() < 1e-9);
            let mut kind = "SweptSolid";
            let solid = if lean == 0.0 && !level_top && mitred {
                // Both joined and under a top that it follows: neither a plan outline pushed up nor an elevation
                // pushed through will do, so it is written face by face. Its plan outline is cut into the runs
                // of its top; each piece has a level bottom, a top on the slope, and sides where the outline is.
                kind = "SurfaceModel";
                let outline: Vec<(f64, f64)> = project.wall_outline(wall).iter().map(|(x, across)| (*x, -across * t / 2.0)).collect();
                let (lowest, highest) = outline.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)));
                let mut loops: Vec<Vec<[f64; 3]>> = vec![];
                for r in &tops {
                    // The part of the outline between this run's two ends.
                    let mut piece = outline.clone();
                    for (edge, keep_above) in [(r.0, true), (r.1, false)] {
                        let inside = |p: &(f64, f64)| if keep_above { p.0 >= edge - 1e-9 } else { p.0 <= edge + 1e-9 };
                        let mut next = vec![];
                        for k in 0..piece.len() {
                            let (a, b) = (piece[k], piece[(k + 1) % piece.len()]);
                            if inside(&a) {
                                next.push(a);
                            }
                            if inside(&a) != inside(&b) {
                                let f = (edge - a.0) / (b.0 - a.0);
                                next.push((edge, a.1 + (b.1 - a.1) * f));
                            }
                        }
                        piece = next;
                    }
                    piece.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
                    if piece.len() < 3 {
                        continue;
                    }
                    let top = |x: f64| r.2 + (r.3 - r.2) * ((x - r.0) / (r.1 - r.0).max(1e-9)).clamp(0.0, 1.0);
                    loops.push(piece.iter().map(|p| [p.0, p.1, 0.0]).collect());
                    loops.push(piece.iter().rev().map(|p| [p.0, p.1, top(p.0)]).collect());
                    for k in 0..piece.len() {
                        let (a, b) = (piece[k], piece[(k + 1) % piece.len()]);
                        // An edge along a cut between two runs is inside the wall, not a face of it.
                        let on_cut = |x: f64| (a.0 - x).abs() < 1e-9 && (b.0 - x).abs() < 1e-9 && x > lowest + 1e-9 && x < highest - 1e-9;
                        if on_cut(r.0) || on_cut(r.1) {
                            continue;
                        }
                        loops.push(vec![[a.0, a.1, 0.0], [b.0, b.1, 0.0], [b.0, b.1, top(b.0)], [a.0, a.1, top(a.0)]]);
                    }
                }
                let faces: Vec<String> = loops
                    .iter()
                    .map(|corners| {
                        let corners: Vec<String> = corners.iter().map(|c| w.point(c)).collect();
                        let lp = w.add(format!("IFCPOLYLOOP(({}))", corners.join(",")));
                        let bound = w.add(format!("IFCFACEOUTERBOUND({lp},.T.)"));
                        w.add(format!("IFCFACE(({bound}))"))
                    })
                    .collect();
                let shell = w.add(format!("IFCOPENSHELL(({}))", faces.join(",")));
                w.add(format!("IFCSHELLBASEDSURFACEMODEL(({shell}))"))
            } else if lean != 0.0 {
                let profile = w.rectangle(length / 2.0, 0.0, length + t, t);
                let world = w.world.clone();
                let run = (1.0 + lean * lean).sqrt();
                let direction = w.direction(&[0.0, -lean / run, 1.0 / run]);
                w.add(format!("IFCEXTRUDEDAREASOLID({profile},{world},{direction},{})", num(wall.height * run)))
            } else if !level_top {
                // Its elevation, with the top it follows, pushed through its thickness.
                let mut outline = vec![(tops[0].0, 0.0), (tops[tops.len() - 1].1, 0.0)];
                for r in tops.iter().rev() {
                    outline.extend([(r.1, r.3), (r.0, r.2)]);
                }
                outline.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
                let profile = w.outline(&outline);
                let at = w.point(&[0.0, t / 2.0, 0.0]);
                let (through, along) = (w.direction(&[0.0, -1.0, 0.0]), w.direction(&[1.0, 0.0, 0.0]));
                let position = w.add(format!("IFCAXIS2PLACEMENT3D({at},{through},{along})"));
                w.extrude(&profile, t, Some(&position))
            } else if mitred {
                let outline: Vec<(f64, f64)> = project.wall_outline(wall).iter().map(|(x, across)| (*x, -across * t / 2.0)).collect();
                let profile = w.outline(&outline);
                w.extrude(&profile, wall.height, None)
            } else {
                let (x0, x1) = (corners[0].0, corners[1].0);
                let profile = w.rectangle((x0 + x1) / 2.0, 0.0, x1 - x0, t);
                w.extrude(&profile, wall.height, None)
            };
            // A straight, upright wall also carries its centre line, which is what lets Revit rebuild it as a
            // wall of its own kind instead of a fixed solid.
            let straight = kind == "SweptSolid" && lean == 0.0;
            if straight {
                let (a, b) = (w.add("IFCCARTESIANPOINT((0.,0.))".into()), w.add(format!("IFCCARTESIANPOINT(({},0.))", num(length))));
                let line = w.add(format!("IFCPOLYLINE(({a},{b}))"));
                let axis_context = w.axis_context.clone();
                w.extra = Some(w.add(format!("IFCSHAPEREPRESENTATION({axis_context},'Axis','Curve2D',({line}))")));
            }
            let wall_shape = w.shape(&[solid], kind);
            let wall_type = project.wall_type(wall);
            let type_name = wall_type.map(|t| text(&t.name)).unwrap_or_else(|| "$".into());
            let id = w.guid();
            let wall_ref = w.add(format!(
                "IFCWALL('{id}',$,{},$,{type_name},{wall_placement},{wall_shape},{},.NOTDEFINED.)",
                text(&format!("Wall {}", wall_index + 1)),
                text(&wall.id)
            ));
            contained.push(wall_ref.clone());
            if let Some(ty) = wall_type {
                typed.entry(ty.id.clone()).or_default().push(wall_ref.clone());
            }
            // Its colour: its own material's, or that of its type's outermost layer.
            let outer = wall.material_id.as_deref().or_else(|| wall_type.and_then(|t| t.layers.first()).map(|l| l.material_id.as_str()));
            if let Some(m) = outer.and_then(|id| project.material(id)) {
                w.colours.insert(wall_ref.clone(), (m.color, m.transparency / 100.0));
            }
            w.comments(project, &wall.id, &wall_ref);
            let external = wall_type.is_some_and(|t| t.function.eq_ignore_ascii_case("exterior"));
            w.property_set(
                &wall_ref,
                "Pset_WallCommon",
                &[
                    ("Reference", format!("IFCIDENTIFIER({type_name})").replace("($)", "('')")),
                    ("IsExternal", format!("IFCBOOLEAN({})", if external { ".T." } else { ".F." })),
                    ("LoadBearing", "IFCBOOLEAN(.F.)".into()),
                ],
            );
            w.quantities(
                &wall_ref,
                "Qto_WallBaseQuantities",
                &[
                    ("LENGTH", "Length", length),
                    ("LENGTH", "Width", t),
                    ("LENGTH", "Height", wall.height),
                    ("AREA", "GrossSideArea", length * wall.height),
                    ("VOLUME", "GrossVolume", length * wall.height * t),
                ],
            );
            // Which type's layers it is built of, to say so once for all the walls of that type.
            if let Some(ty) = project.wall_type(wall).filter(|_| wall.material_id.is_none()) {
                layered.entry(ty.id.clone()).or_default().push(wall_ref.clone());
            }

            // Where a void extrusion passes through the wall: an opening with nothing in it.
            for (x0, x1, sill, top) in project.wall_void_cuts(wall) {
                let frame = w.axis(x0, 0.0, sill, 1.0, 0.0);
                let void_placement = w.placement(Some(&wall_placement), &frame);
                let void_shape = w.box_shape(x1 - x0, t + 0.1, top - sill);
                let id = w.guid();
                let void = w.add(format!("IFCOPENINGELEMENT('{id}',$,'Void',$,$,{void_placement},{void_shape},$,.OPENING.)"));
                let id = w.guid();
                w.add(format!("IFCRELVOIDSELEMENT('{id}',$,$,$,{wall_ref},{void})"));
            }
            let openings = crate::quick::openings_of(project, &wall.id).into_iter();
            for (i, o) in openings.enumerate() {
                let x0 = (o.offset - o.width / 2.0).max(0.0);
                let width = (o.offset + o.width / 2.0).min(length) - x0;
                let height = (o.sill + o.height).min(wall.height) - o.sill;
                if width < 0.001 || height < 0.001 {
                    continue;
                }
                let frame = w.axis(x0, 0.0, o.sill, 1.0, 0.0);
                let void_placement = w.placement(Some(&wall_placement), &frame);
                let void_shape = match crate::openings::outline(project.opening_type(&o.kind, o.type_id.as_deref()), &o.kind, width, height) {
                    // Its own outline, standing up and pushed through the wall.
                    Some(outline) => {
                        let profile = w.outline(&outline);
                        let (at, through, along) = (w.point(&[0.0, t / 2.0 + 0.05, 0.0]), w.direction(&[0.0, -1.0, 0.0]), w.direction(&[1.0, 0.0, 0.0]));
                        let upright = w.add(format!("IFCAXIS2PLACEMENT3D({at},{through},{along})"));
                        let solid = w.extrude(&profile, t + 0.1, Some(&upright));
                        w.shape(&[solid], "SweptSolid")
                    }
                    None => w.box_shape(width, t + 0.1, height),
                };
                let id = w.guid();
                let void = w.add(format!("IFCOPENINGELEMENT('{id}',$,'Opening',$,$,{void_placement},{void_shape},$,.OPENING.)"));
                let id = w.guid();
                w.add(format!("IFCRELVOIDSELEMENT('{id}',$,$,$,{wall_ref},{void})"));
                // An opening without a leaf is a hole and nothing more.
                if project.opening_type(&o.kind, o.type_id.as_deref()).is_some_and(|t| t.style == "void") {
                    continue;
                }

                let frame = w.axis(x0, 0.0, o.sill, 1.0, 0.0);
                let fill_placement = w.placement(Some(&wall_placement), &frame);
                let (fill_placement, fill_shape) = match w.details.get(&o.id).cloned() {
                    Some(pieces) => w.detailed(&pieces, &storey_placement, level.elevation),
                    None => (fill_placement, w.box_shape(width, if o.kind == "door" { 0.045 } else { 0.02 }, height)),
                };
                let filling = w.filling(project, o, &format!("{}.{}", wall_index + 1, i + 1), &fill_placement, &fill_shape, width, height);
                let id = w.guid();
                w.add(format!("IFCRELFILLSELEMENT('{id}',$,$,$,{void},{filling})"));
                contained.push(filling);
            }
        }

        for (i, topo) in project.topos.iter().filter(|t| t.level_id == level.id).enumerate() {
            // The ground as a surface of triangles.
            let mut faces: Vec<String> = Vec::new();
            // As it is built: cut where a building pad sits in it.
            let (points, heights, triangles) = project.ground(topo);
            for t in triangles {
                let corners: Vec<String> = t.iter().map(|&k| w.point(&[points[k].x, -points[k].y, heights[k]])).collect();
                let lp = w.add(format!("IFCPOLYLOOP(({}))", corners.join(",")));
                let bound = w.add(format!("IFCFACEOUTERBOUND({lp},.T.)"));
                faces.push(w.add(format!("IFCFACE(({bound}))")));
            }
            if faces.is_empty() {
                continue;
            }
            let shell = w.add(format!("IFCOPENSHELL(({}))", faces.join(",")));
            let surface = w.add(format!("IFCSHELLBASEDSURFACEMODEL(({shell}))"));
            let frame = w.axis(0.0, 0.0, 0.0, 1.0, 0.0);
            let placement = w.placement(Some(&storey_placement), &frame);
            let shape = w.shape(&[surface], "SurfaceModel");
            let name = text(&format!("Toposurface {}", i + 1));
            let id = w.guid();
            contained.push(w.add(format!("IFCGEOGRAPHICELEMENT('{id}',$,{name},$,$,{placement},{shape},$,.TERRAIN.)")));
            w.comments(project, &topo.id, &contained[contained.len() - 1]);
            w.colour_as(project, Kind::Topo, &topo.id, &contained[contained.len() - 1]);
        }

        let slabs = project.slabs.iter().filter(|s| s.level_id == level.id && s.points.len() >= 3);
        for (i, slab) in slabs.enumerate() {
            let is_pad = slab.kind == "pad";
            let is_floor = slab.kind == "floor" || is_pad;
            let is_ceiling = slab.kind == "ceiling";
            let name = text(&format!("{} {}", if is_floor { "Floor" } else if is_ceiling { "Ceiling" } else { "Roof" }, i + 1));
            if slab.kind == "roof" && slab.pitch > 0.0 {
                // Sloped faces, eaves on top of the level's walls.
                let gable = slab.shape.as_deref() == Some("gable");
                let tris = crate::geometry::cut_faces(&crate::geometry::roof_faces(slab), &project.roof_holes(slab));
                let mut faces: Vec<String> = Vec::new();
                for tri in tris.chunks(9) {
                    let corners: Vec<String> = tri.chunks(3).map(|c| w.point(&[c[0], -c[2], c[1]])).collect();
                    let lp = w.add(format!("IFCPOLYLOOP(({}))", corners.join(",")));
                    let bound = w.add(format!("IFCFACEOUTERBOUND({lp},.T.)"));
                    faces.push(w.add(format!("IFCFACE(({bound}))")));
                }
                let shell = w.add(format!("IFCOPENSHELL(({}))", faces.join(",")));
                let surface = w.add(format!("IFCSHELLBASEDSURFACEMODEL(({shell}))"));
                let frame = w.axis(0.0, 0.0, level.height, 1.0, 0.0);
                let roof_placement = w.placement(Some(&storey_placement), &frame);
                let roof_shape = w.shape(&[surface], "SurfaceModel");
                let id = w.guid();
                contained.push(w.add(format!("IFCROOF('{id}',$,{name},$,$,{roof_placement},{roof_shape},$,{})", if gable { ".GABLE_ROOF." } else { ".HIP_ROOF." })));
                w.comments(project, &slab.id, &contained[contained.len() - 1]);
            w.colour_as(project, Kind::Slab, &slab.id, &contained[contained.len() - 1]);
                continue;
            }
            let outline = if slab.kind == "roof" { crate::geometry::offset_polygon(&slab.points, slab.overhang.unwrap_or(0.0).max(0.0)) } else { slab.points.clone() };
            let corners: Vec<(f64, f64)> = outline.iter().map(|p| (p.x, -p.y)).collect();
            let voids: Vec<Vec<(f64, f64)>> = project.slab_holes(slab).iter().map(|h| h.iter().map(|p| (p.x, -p.y)).collect()).collect();
            let profile = w.outline_with_voids(&corners, &voids);
            // A floor's top is at the level; a flat roof sits on the level's walls; a ceiling hangs below them.
            let bottom = if is_pad {
                slab.height.unwrap_or(0.0) - slab.thickness
            } else if is_floor {
                -slab.thickness
            } else if is_ceiling {
                slab.height.unwrap_or(level.height - 0.3)
            } else {
                level.height
            };
            let frame = w.axis(0.0, 0.0, bottom, 1.0, 0.0);
            let slab_placement = w.placement(Some(&storey_placement), &frame);
            let solid = w.extrude(&profile, slab.thickness, None);
            let slab_shape = w.shape(&[solid], "SweptSolid");
            let id = w.guid();
            // A floor of a layered type is tied to its layers too.
            let slab_ref = format!("#{}", w.lines.len() + 1);
            if let Some(ty) = slab.type_id.as_ref().filter(|_| slab.material_id.is_none() && is_floor && !is_pad) {
                layered.entry(ty.clone()).or_default().push(slab_ref);
            }
            contained.push(w.add(format!(
                "{}('{id}',$,{name},$,{},{slab_placement},{slab_shape},$,{})",
                if is_ceiling { "IFCCOVERING" } else { "IFCSLAB" },
                // A floor marked structural says so in its object type.
                if slab.structural == Some(true) { "'Structural'" } else { "$" },
                if is_pad { ".BASESLAB." } else if is_floor { ".FLOOR." } else if is_ceiling { ".CEILING." } else { ".ROOF." }
            )));
            w.comments(project, &slab.id, &contained[contained.len() - 1]);
            w.colour_as(project, Kind::Slab, &slab.id, &contained[contained.len() - 1]);
        }

        for (i, column) in project.columns.iter().filter(|c| c.level_id == level.id).enumerate() {
            let turn = column.rotation.to_radians();
            let frame = w.axis(column.x, -column.y, 0.0, turn.cos(), -turn.sin());
            let column_placement = w.placement(Some(&storey_placement), &frame);
            let profile = w.rectangle(0.0, 0.0, column.width, column.depth);
            let solid = w.extrude(&profile, column.height, None);
            let column_shape = w.shape(&[solid], "SweptSolid");
            let id = w.guid();
            contained.push(w.add(format!(
                "IFCCOLUMN('{id}',$,{},$,$,{column_placement},{column_shape},$,.COLUMN.)",
                text(&format!("Column {}", i + 1))
            )));
            w.comments(project, &column.id, &contained[contained.len() - 1]);
            w.colour_as(project, Kind::Column, &column.id, &contained[contained.len() - 1]);
        }

        for (i, stair) in project.stairs.iter().filter(|t| t.level_id == level.id).enumerate() {
            let length = (stair.bx - stair.ax).hypot(stair.by - stair.ay);
            if length < 0.01 {
                continue;
            }
            // Each step and landing is a block from the floor up to its tread.
            let frame = w.axis(0.0, 0.0, 0.0, 1.0, 0.0);
            let stair_placement = w.placement(Some(&storey_placement), &frame);
            let mut blocks: Vec<String> = Vec::new();
            for k in crate::geometry::stair_shape(stair, level.height).0 {
                let corners: Vec<(f64, f64)> = k.corners().iter().map(|p| (p.x, -p.y)).collect();
                let profile = w.outline(&corners);
                blocks.push(w.extrude(&profile, k.top, None));
            }
            let (stair_placement, stair_shape) = match w.details.get(&stair.id).cloned() {
                Some(pieces) => w.detailed(&pieces, &storey_placement, level.elevation),
                None => (stair_placement, w.shape(&blocks, "SweptSolid")),
            };
            let id = w.guid();
            contained.push(w.add(format!(
                "IFCSTAIR('{id}',$,{},$,$,{stair_placement},{stair_shape},$,{})",
                text(&format!("Stair {}", i + 1)),
                match stair.shape.as_deref() {
                    Some("landing") => ".TWO_STRAIGHT_RUN_STAIR.",
                    Some("l") => ".QUARTER_TURN_STAIR.",
                    Some("u") => ".HALF_TURN_STAIR.",
                    _ => ".STRAIGHT_RUN_STAIR.",
                }
            )));
            w.comments(project, &stair.id, &contained[contained.len() - 1]);
            w.colour_as(project, Kind::Stair, &stair.id, &contained[contained.len() - 1]);
        }

        for (i, railing) in project.railings.iter().filter(|r| r.level_id == level.id).enumerate() {
            let length = (railing.bx - railing.ax).hypot(railing.by - railing.ay);
            if length < 0.01 {
                continue;
            }
            let frame = w.axis(railing.ax, -railing.ay, 0.0, (railing.bx - railing.ax) / length, -(railing.by - railing.ay) / length);
            let railing_placement = w.placement(Some(&storey_placement), &frame);
            // Posts no more than a metre apart, then the top rail lying along them.
            let mut parts: Vec<String> = Vec::new();
            let posts = (length.ceil() as u32).max(1);
            for k in 0..=posts {
                let profile = w.rectangle(length * f64::from(k) / f64::from(posts), 0.0, 0.05, 0.05);
                parts.push(w.extrude(&profile, railing.height, None));
            }
            let profile = w.rectangle(length / 2.0, 0.0, length, 0.05);
            let top = w.axis(0.0, 0.0, railing.height - 0.05, 1.0, 0.0);
            parts.push(w.extrude(&profile, 0.05, Some(&top)));
            let (railing_placement, railing_shape) = match w.details.get(&railing.id).cloned() {
                Some(pieces) => w.detailed(&pieces, &storey_placement, level.elevation),
                None => (railing_placement, w.shape(&parts, "SweptSolid")),
            };
            let id = w.guid();
            contained.push(w.add(format!(
                "IFCRAILING('{id}',$,{},$,$,{railing_placement},{railing_shape},$,.HANDRAIL.)",
                text(&format!("Railing {}", i + 1))
            )));
            w.comments(project, &railing.id, &contained[contained.len() - 1]);
            w.colour_as(project, Kind::Railing, &railing.id, &contained[contained.len() - 1]);
        }

        for (i, ramp) in project.ramps.iter().filter(|r| r.level_id == level.id).enumerate() {
            if (ramp.bx - ramp.ax).hypot(ramp.by - ramp.ay) < 0.01 {
                continue;
            }
            // A ramp that turns is exported flight by flight.
            for (n, (a, b, top)) in ramp.runs().into_iter().enumerate() {
                let length = a.distance(b);
                let frame = w.axis(a.x, -a.y, 0.0, (b.x - a.x) / length, -(b.y - a.y) / length);
                let ramp_placement = w.placement(Some(&storey_placement), &frame);
                // The side view of the flight (run by rise) pushed across its width.
                // Its top follows its slopes and any landing between them.
                let mut side = vec![(0.0, 0.0), (length, 0.0)];
                side.extend(top.into_iter().rev().filter(|(x, h)| *x > 1e-9 || *h > 1e-9));
                let profile = w.outline(&side);
                let at = w.point(&[0.0, ramp.width / 2.0, 0.0]);
                let z = w.direction(&[0.0, -1.0, 0.0]);
                let x = w.direction(&[1.0, 0.0, 0.0]);
                let across = w.add(format!("IFCAXIS2PLACEMENT3D({at},{z},{x})"));
                let solid = w.extrude(&profile, ramp.width, Some(&across));
                let ramp_shape = w.shape(&[solid], "SweptSolid");
                let id = w.guid();
                contained.push(w.add(format!(
                    "IFCRAMP('{id}',$,{},$,$,{ramp_placement},{ramp_shape},$,.STRAIGHT_RUN_RAMP.)",
                    text(&if n == 0 { format!("Ramp {}", i + 1) } else { format!("Ramp {}, upper flight", i + 1) })
                )));
                w.comments(project, &ramp.id, &contained[contained.len() - 1]);
            w.colour_as(project, Kind::Ramp, &ramp.id, &contained[contained.len() - 1]);
            }
        }

        for (i, c) in project.components.iter().filter(|c| c.level_id == level.id).enumerate() {
            let fam = project.family_info(&c.family);
            let turn = c.rotation.to_radians();
            // Its own frame: x across its width, y toward its back (plan y is flipped), z up.
            let own_frame = |w: &mut Writer| {
                let frame = w.axis(c.x, -c.y, 0.0, turn.cos(), -turn.sin());
                w.placement(Some(&storey_placement), &frame)
            };
            let (component_placement, component_shape) = match w.details.get(&c.id).cloned() {
                // One that keeps the shape of an imported file is like no other.
                Some(pieces) if kept_shapes.contains(&c.id) => w.detailed(&pieces, &storey_placement, level.elevation),
                _ if w.knows(project, c) => (own_frame(&mut w), w.shared(project, c, &[], level.elevation)),
                _ => {
                    let made = crate::mesh::component_in_place(project, c);
                    let pieces: Vec<Detail> = made.items.iter().map(|item| Detail { color: item.color, clear: item.transparency.unwrap_or(0.0), points: made.positions[item.start * 3..(item.start + item.count) * 3].to_vec(), ..Default::default() }).collect();
                    if !pieces.is_empty() {
                        (own_frame(&mut w), w.shared(project, c, &pieces, level.elevation))
                    } else {
                    let mut boxes: Vec<String> = Vec::new();
                    for part in project.component_parts(c) {
                        let profile = w.rectangle(part.x, -part.z, part.sx, part.sz);
                        let at = w.axis(0.0, 0.0, part.y - part.sy / 2.0, 1.0, 0.0);
                        boxes.push(w.extrude(&profile, part.sy, Some(&at)));
                    }
                    (own_frame(&mut w), w.shape(&boxes, "SweptSolid"))
                    }
                }
            };
            let id = w.guid();
            contained.push(w.add(format!(
                "IFCFURNISHINGELEMENT('{id}',$,{},$,{},{component_placement},{component_shape},$)",
                text(&format!("{} {}", fam.as_ref().map_or("Component", |f| f.name.as_str()), i + 1)),
                text(fam.as_ref().map_or("", |f| f.category.as_str()))
            )));
            w.comments(project, &c.id, &contained[contained.len() - 1]);
        }

        for m in project.members.iter().filter(|m| m.level_id == level.id) {
            let length = (m.bx - m.ax).hypot(m.by - m.ay);
            if length < 0.01 {
                continue;
            }
            // A run starts at its height, and is round or square, level or sloping as it is.
            let frame = w.axis(m.ax, -m.ay, m.offset - m.depth / 2.0, (m.bx - m.ax) / length, -(m.by - m.ay) / length);
            let member_placement = w.placement(Some(&storey_placement), &frame);
            // A rolled section is its own profile pushed along the run; anything else is a box on its run.
            let section = project.data.get(&m.id).and_then(|d| d.get("section")).and_then(|v| v.as_str()).filter(|_| matches!(m.role.as_str(), "beam" | "brace"));
            let flexible = m.role == "duct" && project.data.get(&m.id).and_then(|d| d.get("flex")).and_then(|v| v.as_bool()) == Some(true);
            let round = m.role == "pipe" || m.role == "conduit" || flexible;
            let solid = match section {
                Some(kind) => {
                    let (flange, web) = ((m.depth / 12.0).max(0.008), (m.width / 14.0).max(0.006));
                    let origin = w.point(&[0.0, 0.0]);
                    let across = w.add(format!("IFCAXIS2PLACEMENT2D({origin},$)"));
                    let profile = match kind {
                        "i" => w.add(format!("IFCISHAPEPROFILEDEF(.AREA.,$,{across},{},{},{},{},$,$,$)", num(m.width), num(m.depth), num(web), num(flange))),
                        "channel" => w.add(format!("IFCUSHAPEPROFILEDEF(.AREA.,$,{across},{},{},{},{},$,$,$)", num(m.depth), num(m.width), num(web), num(flange))),
                        _ => w.add(format!("IFCRECTANGLEHOLLOWPROFILEDEF(.AREA.,$,{across},{},{},{},$,$)", num(m.width), num(m.depth), num(web))),
                    };
                    // The profile stands across the run, its middle at the run's centre line, and is pushed along it.
                    let at = w.point(&[0.0, 0.0, m.depth / 2.0]);
                    let (along, side) = (w.direction(&[1.0, 0.0, 0.0]), w.direction(&[0.0, 1.0, 0.0]));
                    let stand = w.add(format!("IFCAXIS2PLACEMENT3D({at},{along},{side})"));
                    w.extrude(&profile, length, Some(&stand))
                }
                None if round || m.rise.abs() > 1e-6 => {
                    let profile = if round {
                        let origin = w.point(&[0.0, 0.0]);
                        let middle = w.add(format!("IFCAXIS2PLACEMENT2D({origin},$)"));
                        w.add(format!("IFCCIRCLEPROFILEDEF(.AREA.,$,{middle},{})", num(m.width / 2.0)))
                    } else {
                        w.rectangle(0.0, 0.0, m.width, m.depth)
                    };
                    let whole = length.hypot(m.rise);
                    let at = w.point(&[0.0, 0.0, m.depth / 2.0]);
                    let (along, side) = (w.direction(&[length / whole, 0.0, m.rise / whole]), w.direction(&[0.0, 1.0, 0.0]));
                    let stand = w.add(format!("IFCAXIS2PLACEMENT3D({at},{along},{side})"));
                    w.extrude(&profile, whole, Some(&stand))
                }
                None => {
                    let profile = w.rectangle(length / 2.0, 0.0, length, m.width);
                    w.extrude(&profile, m.depth, None)
                }
            };
            let member_shape = w.shape(&[solid], "SweptSolid");
            let name = text(&project.label(&crate::model::Sel::new(crate::model::Kind::Member, &m.id)).unwrap_or_default());
            let (entity, kind) = match m.role.as_str() {
                "beam" => ("IFCBEAM", ".BEAM."),
                "duct" => ("IFCDUCTSEGMENT", ".RIGIDSEGMENT."),
                "strip" => ("IFCFOOTING", ".STRIP_FOOTING."),
                "brace" => ("IFCMEMBER", ".BRACE."),
                "tray" => ("IFCCABLECARRIERSEGMENT", ".CABLETRAYSEGMENT."),
                "conduit" => ("IFCCABLECARRIERSEGMENT", ".CONDUITSEGMENT."),
                _ => ("IFCPIPESEGMENT", ".RIGIDSEGMENT."),
            };
            let id = w.guid();
            contained.push(w.add(format!("{entity}('{id}',$,{name},$,$,{member_placement},{member_shape},$,{kind})")));
            w.comments(project, &m.id, &contained[contained.len() - 1]);
            // In the colour of what it is made of, so that water, waste and power read apart.
            if let Some(made) = m.material_id.as_deref().and_then(|id| project.material(id)) {
                w.colours.insert(contained[contained.len() - 1].clone(), (made.color, made.transparency / 100.0));
            }
        }

        // Steel connections: each plate as a plate of its own, named with its bolts.
        for (id, end, kind, width, height, thick, bolts) in project.connections() {
            let (placement, shape, name) = if let Some(c) = project.columns.iter().find(|c| c.id == id && c.level_id == level.id) {
                let turn = c.rotation.to_radians();
                let frame = w.axis(c.x, -c.y, -thick, turn.cos(), -turn.sin());
                let profile = w.rectangle(0.0, 0.0, width, height);
                let solid = w.extrude(&profile, thick, None);
                (w.placement(Some(&storey_placement), &frame), w.shape(&[solid], "SweptSolid"), format!("Base plate, {bolts} anchors"))
            } else if let Some(m) = project.members.iter().find(|m| m.id == id && m.level_id == level.id) {
                let length = (m.bx - m.ax).hypot(m.by - m.ay);
                if length < 0.01 {
                    continue;
                }
                let (rx, ry) = ((m.bx - m.ax) / length, -(m.by - m.ay) / length);
                // Along the member from its start, and across it to the side the fin plate is on.
                let (along, across, long, deep) = match (kind.as_str(), end) {
                    ("fin", "start") => (0.0, -(m.width / 2.0 + thick / 2.0), width, thick),
                    ("fin", _) => (length - width, -(m.width / 2.0 + thick / 2.0), width, thick),
                    (_, "start") => (-thick, 0.0, thick, width),
                    _ => (length, 0.0, thick, width),
                };
                let frame = w.axis(m.ax + rx * along - ry * across, -m.ay + ry * along + rx * across, m.offset - height / 2.0, rx, ry);
                (w.placement(Some(&storey_placement), &frame), w.box_shape(long, deep, height), format!("{}, {bolts} bolts", if kind == "fin" { "Fin plate" } else { "End plate" }))
            } else {
                continue;
            };
            let guid = w.guid();
            contained.push(w.add(format!("IFCPLATE('{guid}',$,{},$,$,{placement},{shape},$,.NOTDEFINED.)", text(&name))));
        }

        for (i, t) in project.footings.iter().filter(|t| t.level_id == level.id).enumerate() {
            let frame = w.axis(t.x, -t.y, -t.thickness, 1.0, 0.0);
            let footing_placement = w.placement(Some(&storey_placement), &frame);
            let profile = w.rectangle(0.0, 0.0, t.width, t.depth);
            let solid = w.extrude(&profile, t.thickness, None);
            let footing_shape = w.shape(&[solid], "SweptSolid");
            let id = w.guid();
            contained.push(w.add(format!(
                "IFCFOOTING('{id}',$,{},$,$,{footing_placement},{footing_shape},$,.PAD_FOOTING.)",
                text(&format!("Footing {}", i + 1))
            )));
            w.comments(project, &t.id, &contained[contained.len() - 1]);
            w.colour_as(project, Kind::Footing, &t.id, &contained[contained.len() - 1]);
        }

        // Voids are marks in the model, not things to build: only solid extrusions are written.
        for (i, e) in project.extrusions.iter().filter(|e| e.level_id == level.id && !e.void && e.mass != Some(true) && e.points.len() >= 3).enumerate() {
            let corners: Vec<(f64, f64)> = e.points.iter().map(|p| (p.x, -p.y)).collect();
            let profile = w.outline(&corners);
            let frame = w.axis(0.0, 0.0, e.start.min(e.end), 1.0, 0.0);
            let extrusion_placement = w.placement(Some(&storey_placement), &frame);
            let extrusion_shape = if e.taper.is_some() || e.tilt.is_some() {
                // A blend is written face by face: its base, its top and the sides between them.
                let (top, height) = (e.top_points(), (e.end - e.start).abs());
                let n = e.points.len();
                let mut loops: Vec<Vec<[f64; 3]>> = vec![e.points.iter().map(|p| [p.x, -p.y, 0.0]).collect(), top.iter().map(|p| [p.x, -p.y, height]).collect()];
                loops.extend((0..n).map(|i| {
                    let j = (i + 1) % n;
                    vec![[e.points[i].x, -e.points[i].y, 0.0], [e.points[j].x, -e.points[j].y, 0.0], [top[j].x, -top[j].y, height], [top[i].x, -top[i].y, height]]
                }));
                // On a tilted work plane every corner is turned with it.
                for c in loops.iter_mut().flatten() {
                    let t = e.tilt_point([c[0], c[2], -c[1]]);
                    *c = [t[0], -t[2], t[1]];
                }
                let faces: Vec<String> = loops
                    .iter()
                    .map(|corners| {
                        let corners: Vec<String> = corners.iter().map(|c| w.point(c)).collect();
                        let lp = w.add(format!("IFCPOLYLOOP(({}))", corners.join(",")));
                        let bound = w.add(format!("IFCFACEOUTERBOUND({lp},.T.)"));
                        w.add(format!("IFCFACE(({bound}))"))
                    })
                    .collect();
                let shell = w.add(format!("IFCOPENSHELL(({}))", faces.join(",")));
                let surface = w.add(format!("IFCSHELLBASEDSURFACEMODEL(({shell}))"));
                w.shape(&[surface], "SurfaceModel")
            } else {
                let solid = w.extrude(&profile, (e.end - e.start).abs(), None);
                w.shape(&[solid], "SweptSolid")
            };
            let id = w.guid();
            contained.push(w.add(format!(
                "IFCBUILDINGELEMENTPROXY('{id}',$,{},$,$,{extrusion_placement},{extrusion_shape},$,.NOTDEFINED.)",
                text(&format!("Extrusion {}", i + 1))
            )));
            w.comments(project, &e.id, &contained[contained.len() - 1]);
            w.colour_as(project, Kind::Extrusion, &e.id, &contained[contained.len() - 1]);
        }

        // Rooms are spaces: parts of the storey, not things contained in it.
        let mut spaces: Vec<String> = Vec::new();
        for room in project.rooms.iter().filter(|r| r.level_id == level.id && r.points.len() >= 3) {
            let corners: Vec<(f64, f64)> = room.points.iter().map(|p: &Point| (p.x, -p.y)).collect();
            let profile = w.outline(&corners);
            let room_placement = w.placement(Some(&storey_placement), &world);
            let solid = w.extrude(&profile, level.height, None);
            let room_shape = w.shape(&[solid], "SweptSolid");
            let id = w.guid();
            let name = text(&room.name);
            spaces.push(w.add(format!(
                "IFCSPACE('{id}',$,{name},$,$,{room_placement},{room_shape},{name},.ELEMENT.,.SPACE.,$)"
            )));
            w.comments(project, &room.id, &spaces[spaces.len() - 1]);
        }
        if !spaces.is_empty() {
            w.aggregate(&storey, &spaces);
        }
        // What each type is built of: its layers, each a material and a thickness, tied to every element of the type.
        for (type_id, elements) in &layered {
            let Some(ty) = project.types.iter().find(|t| &t.id == type_id) else { continue };
            let layers: Vec<String> = ty
                .layers
                .iter()
                .map(|l| {
                    let name = project.material(&l.material_id).map_or(l.material_id.as_str(), |m| m.name.as_str());
                    let material = w.add(format!("IFCMATERIAL({},$,$)", text(name)));
                    w.add(format!("IFCMATERIALLAYER({material},{},$,{},$,$,$)", num(l.thickness), text(&l.function)))
                })
                .collect();
            if layers.is_empty() {
                continue;
            }
            let set = w.add(format!("IFCMATERIALLAYERSET(({}),{},$)", layers.join(","), text(&ty.name)));
            // How the layers sit on the wall's line: centred on it, as the walls here are drawn.
            let total: f64 = ty.layers.iter().map(|l| l.thickness).sum();
            let usage = w.add(format!("IFCMATERIALLAYERSETUSAGE({set},.AXIS2.,.POSITIVE.,{},$)", num(-total / 2.0)));
            let id = w.guid();
            w.add(format!("IFCRELASSOCIATESMATERIAL('{id}',$,$,$,({}),{usage})", elements.join(",")));
        }
        // What an imported file had that the project has no element for, on the storey it stands on.
        let next = elevations.get(level_index + 1).copied();
        let lowest = |p: &Detail| p.points.chunks_exact(3).map(|c| f64::from(c[1])).fold(f64::MAX, f64::min);
        let here: Vec<Detail> = loose.iter().filter(|p| if p.level.is_empty() { (level_index == 0 || lowest(p) >= level.elevation - 0.5) && next.is_none_or(|n| lowest(p) < n - 0.5) } else { p.level == level.id }).cloned().collect();
        contained.extend(w.detailed_parts(&here, "Imported", &storey_placement, level.elevation));
        if !contained.is_empty() {
            let id = w.guid();
            w.add(format!("IFCRELCONTAINEDINSPATIALSTRUCTURE('{id}',$,$,$,({}),{storey})", contained.join(",")));
        }
    }
    w.aggregate(&building, &storeys);

    // Each wall type once, with the walls that are of it: Revit lists these as its wall types.
    for (type_id, walls) in &typed {
        let Some(ty) = project.types.iter().find(|t| &t.id == type_id) else { continue };
        let id = w.guid();
        let wall_type = w.add(format!("IFCWALLTYPE('{id}',$,{},$,$,$,$,{},$,.STANDARD.)", text(&ty.name), text(&ty.id)));
        let id = w.guid();
        w.add(format!("IFCRELDEFINESBYTYPE('{id}',$,$,$,({}),{wall_type})", walls.join(",")));
    }
    colour_elements(&mut w);
    // Every rooted entity names who wrote it.
    for line in &mut w.lines {
        let Some(open) = line.find("('") else { continue };
        if line[open..].len() > 28 && line[open + 24..].starts_with("',$,") && line[..open].ends_with(char::is_alphanumeric) {
            line.replace_range(open + 26..open + 27, &owner);
        }
    }

    let mut out = vec![
        "ISO-10303-21;".to_string(),
        "HEADER;".to_string(),
        "FILE_DESCRIPTION(('ViewDefinition [ReferenceView_V1.2]'),'2;1');".to_string(),
        format!("FILE_NAME({},'{stamp}',(''),(''),'web-bim-editor','web-bim-editor','');", text(&format!("{}.ifc", project.name))),
        "FILE_SCHEMA(('IFC4'));".to_string(),
        "ENDSEC;".to_string(),
        "DATA;".to_string(),
    ];
    out.append(&mut w.lines);
    out.extend(["ENDSEC;".to_string(), "END-ISO-10303-21;".to_string(), String::new()]);
    out.join("\n")
}

/// The frame of a glass wall, as the editor shows it.
const MULLION: u32 = 0x4D5560;

/// The colour each kind of element is shown in where its material does not say: 0xRRGGBB and transparency 0 to 1.
fn kind_colour(entity: &str) -> Option<(u32, f64)> {
    Some(match entity {
        "IFCWALL" => (0xD9D4C7, 0.0),
        "IFCCURTAINWALL" => (MULLION, 0.0),
        "IFCDOOR" => (0x8B5A2B, 0.0),
        "IFCWINDOW" => (0x9FC9E8, 0.6),
        "IFCSLAB" | "IFCRAMP" | "IFCFOOTING" => (0xB8B8B8, 0.0),
        "IFCROOF" => (0x9C4A32, 0.0),
        "IFCCOLUMN" | "IFCBEAM" | "IFCMEMBER" | "IFCPLATE" => (0xA3A8AD, 0.0),
        "IFCSTAIR" => (0xC8C0B0, 0.0),
        "IFCRAILING" => (0x4A4F55, 0.0),
        "IFCFURNISHINGELEMENT" => (0xB08D57, 0.0),
        "IFCPIPESEGMENT" => (0x1E78D2, 0.0),
        "IFCCABLECARRIERSEGMENT" => (0xF08A1D, 0.0),
        "IFCDUCTSEGMENT" => (0x12A5B8, 0.0),
        "IFCGEOGRAPHICELEMENT" => (0x7BA05B, 0.0),
        "IFCBUILDINGELEMENTPROXY" => (0xBBBBBB, 0.0),
        _ => return None,
    })
}

/// The `#n` references in an entity's line, in order.
fn refs(line: &str) -> Vec<usize> {
    let body = line.split_once('=').map_or(line, |(_, b)| b);
    let mut out = Vec::new();
    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            // Skip a string; a doubled quote inside it reads as two strings end to end, which is harmless here.
            i += 1;
            while i < bytes.len() && bytes[i] != b'\'' {
                i += 1;
            }
        } else if bytes[i] == b'#' {
            let start = i + 1;
            i = start;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if let Ok(n) = body[start..i].parse() {
                out.push(n);
            }
            continue;
        }
        i += 1;
    }
    out
}

/// Give every element's solids a colour, so the model does not arrive all grey: the element's own where the
/// writer noted one, else its kind's.
fn colour_elements(w: &mut Writer) {
    let mut styled = std::mem::take(&mut w.painted);
    for index in 0..w.lines.len() {
        let line = w.lines[index].clone();
        let Some((_, body)) = line.split_once('=') else { continue };
        let entity = body.split('(').next().unwrap_or("");
        let own = w.colours.get(&format!("#{}", index + 1)).copied();
        let Some((colour, transparency)) = own.or_else(|| kind_colour(entity)) else { continue };
        let mut items = Vec::new();
        for shape in refs(&line).into_iter().filter(|r| w.lines.get(r - 1).is_some_and(|l| l.contains("=IFCPRODUCTDEFINITIONSHAPE("))) {
            for rep in refs(&w.lines[shape - 1].clone()) {
                let rep_line = &w.lines[rep - 1];
                if rep_line.contains(",'Body',") {
                    items.extend(refs(rep_line).into_iter().skip(1));
                }
            }
        }
        for item in items {
            if !styled.insert(item) {
                continue;
            }
            let style = w.style(colour, transparency);
            w.add(format!("IFCSTYLEDITEM(#{item},({style}),$)"));
        }
    }
}

/// Seconds from the start of 1970 to a `YYYY-MM-DDThh:mm:ss` time, which is how IFC stamps who wrote what.
fn seconds_since_1970(stamp: &str) -> i64 {
    let part = |from: usize, to: usize| stamp.get(from..to).and_then(|p| p.parse::<i64>().ok()).unwrap_or(0);
    let (mut y, m, d) = (part(0, 4), part(5, 7).max(1), part(8, 10).max(1));
    // Days from the civil date, counting years from March so the leap day falls last.
    if m <= 2 {
        y -= 1;
    }
    let era = y.div_euclid(400);
    let year_of_era = y - era * 400;
    let day_of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year - 719_468;
    days * 86_400 + part(11, 13) * 3600 + part(14, 16) * 60 + part(17, 19)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reals_always_carry_a_decimal_point() {
        assert_eq!(num(3.0), "3.");
        assert_eq!(num(0.23), "0.23");
        assert_eq!(num(-0.0000001), "0.");
        assert_eq!(num(1.0 / 3.0), "0.333333");
        assert_eq!(num(-2.5), "-2.5");
    }

    #[test]
    fn strings_are_escaped_for_step() {
        assert_eq!(text("O'Brien"), "'O''Brien'");
        assert_eq!(text("a\\b"), "'a\\\\b'");
        assert_eq!(text("घर"), "'\\X2\\0918\\X0\\\\X2\\0930\\X0\\'");
        assert_eq!(text("😀"), "'\\X4\\0001F600\\X0\\'");
    }

    fn sample() -> Project {
        serde_json::from_str(
            r#"{"name":"Test","levels":[{"id":"l","name":"Ground","elevation":0,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.23,"height":3}],
            "openings":[{"id":"d","wallId":"w","kind":"door","offset":2,"width":0.9,"height":2.1,"sill":0}],
            "slabs":[{"id":"f","levelId":"l","kind":"floor","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":3},{"x":0,"y":3}],"thickness":0.15,"pitch":0},
                     {"id":"r","levelId":"l","kind":"roof","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":3},{"x":0,"y":3}],"thickness":0.2,"pitch":30}],
            "rooms":[{"id":"rm","levelId":"l","name":"Living","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":3}]}],
            "components":[{"id":"c","levelId":"l","family":"sofa","x":1,"y":1,"rotation":90,"width":2.1,"depth":0.9,"height":0.8}]}"#,
        )
        .unwrap()
    }

    #[test]
    fn writes_every_element_once_with_valid_references() {
        let ifc = to_ifc(&sample(), "2026-01-01T00:00:00", 42);
        assert!(ifc.starts_with("ISO-10303-21;\nHEADER;"));
        assert!(ifc.ends_with("END-ISO-10303-21;\n"));
        for (entity, count) in [
            ("IFCWALL(", 1), ("IFCDOOR(", 1), ("IFCOPENINGELEMENT(", 1), ("IFCRELVOIDSELEMENT(", 1), ("IFCSLAB(", 1),
            ("IFCROOF(", 1), ("IFCSPACE(", 1), ("IFCFURNISHINGELEMENT(", 1), ("IFCBUILDINGSTOREY(", 1),
        ] {
            assert_eq!(ifc.matches(&format!("={entity}")).count(), count, "{entity}");
        }
        // Every #n used is defined, and defined before it is used.
        let data: Vec<&str> = ifc.lines().filter(|l| l.starts_with('#')).collect();
        for (i, line) in data.iter().enumerate() {
            assert!(line.starts_with(&format!("#{}=", i + 1)));
            let body = &line[line.find('=').unwrap()..];
            let mut rest = body;
            while let Some(at) = rest.find('#') {
                let digits: String = rest[at + 1..].chars().take_while(char::is_ascii_digit).collect();
                assert!(digits.parse::<usize>().unwrap() <= i, "forward reference in {line}");
                rest = &rest[at + 1 + digits.len()..];
            }
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_file_and_unique_ids() {
        let a = to_ifc(&sample(), "2026-01-01T00:00:00", 7);
        assert_eq!(a, to_ifc(&sample(), "2026-01-01T00:00:00", 7));
        assert_ne!(a, to_ifc(&sample(), "2026-01-01T00:00:00", 8));
        // A GlobalId is the first argument of a rooted entity: 22 characters in quotes.
        let mut ids: Vec<&str> = a
            .lines()
            .filter(|l| l.starts_with('#'))
            .filter_map(|l| l.split_once("('").map(|(_, rest)| rest))
            .filter(|rest| rest.as_bytes().get(22) == Some(&b'\''))
            .map(|rest| &rest[..22])
            .collect();
        assert!(ids.len() > 10);
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total, "GlobalIds repeat");
    }

    #[test]
    fn carries_what_revit_writes_about_an_element() {
        let ifc = to_ifc(&sample(), "2026-01-01T00:00:00", 42);
        // Who wrote it, on every rooted entity.
        assert_eq!(ifc.matches("=IFCOWNERHISTORY(").count(), 1);
        assert!(ifc.contains(",$,$,$,$,$,1767225600)"), "the time written is counted from 1970");
        assert!(!ifc.lines().any(|l| l.contains("=IFCWALL('") && l.contains("',$,'Wall")));
        // A wall's centre line, type, properties, quantities and colour.
        assert_eq!(ifc.matches("'Axis','Curve2D'").count(), 1);
        let typed = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"a","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.23,"height":3,"type":"brick230"},
            {"id":"b","levelId":"l","ax":0,"ay":3,"bx":4,"by":3,"thickness":0.23,"height":3,"type":"brick230"}]}"#,
        )
        .unwrap();
        let typed = to_ifc(&typed, "2026-01-01T00:00:00", 1);
        assert_eq!(typed.matches("=IFCWALLTYPE(").count(), 1, "one type for the two walls of it");
        assert_eq!(typed.matches("=IFCRELDEFINESBYTYPE(").count(), 1);
        assert_eq!(typed.matches("=IFCMATERIALLAYERSETUSAGE(").count(), 1);
        assert!(ifc.contains("'Pset_WallCommon'") && ifc.contains("'Qto_WallBaseQuantities'") && ifc.contains("'Pset_DoorCommon'"));
        assert!(ifc.matches("=IFCSTYLEDITEM(").count() >= 3);
        // A note on an element goes with it.
        let mut noted = sample();
        noted.data.entry("w".into()).or_default().insert("comments".into(), "Check the lintel".into());
        let noted = to_ifc(&noted, "2026-01-01T00:00:00", 42);
        assert!(noted.contains("'Identity Data'") && noted.contains("IFCPROPERTYSINGLEVALUE('Comments',$,IFCTEXT('Check the lintel'),$)"));
        // Nothing points at an entity that is not there.
        let count = ifc.lines().filter(|l| l.starts_with('#')).count();
        assert!(ifc.lines().filter(|l| l.starts_with('#')).all(|l| refs(l).iter().all(|r| *r >= 1 && *r <= count)));
    }

    #[test]
    fn layered_types_are_written_with_their_materials() {
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"a","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.23,"height":3,"type":"brick230"},
            {"id":"b","levelId":"l","ax":0,"ay":3,"bx":4,"by":3,"thickness":0.23,"height":3,"type":"brick230"},
            {"id":"c","levelId":"l","ax":0,"ay":6,"bx":4,"by":6,"thickness":0.23,"height":3,"type":"brick230","materialId":"concrete"}]}"#,
        )
        .unwrap();
        let ifc = to_ifc(&p, "2026-01-01T00:00:00", 1);
        // One layer set for the type, of its three layers, tied to the two walls that are built of it.
        assert_eq!(ifc.matches("=IFCMATERIALLAYERSET(").count(), 1);
        assert_eq!(ifc.matches("=IFCMATERIALLAYER(").count(), 3);
        assert!(ifc.contains("IFCMATERIALLAYER(") && ifc.contains(",0.2,$,'Structure',"));
        let tie = ifc.lines().find(|l| l.contains("=IFCRELASSOCIATESMATERIAL(")).unwrap();
        let walls: Vec<&str> = ifc.lines().filter(|l| l.contains("=IFCWALL(")).map(|l| l.split('=').next().unwrap()).collect();
        assert!(tie.contains(&format!("({},{})", walls[0], walls[1])) && !tie.contains(&format!("{},", walls[2])), "{tie}");
    }

    #[test]
    fn a_round_window_is_a_round_hole_and_a_corner_window_opens_both_walls() {
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "openingTypes":[{"id":"r","kind":"window","name":"Round","width":0.9,"height":0.9,"sill":1.2,"leaves":1,"style":"fixed","family":"Round with Trim"},
            {"id":"c","kind":"window","name":"Corner","width":1.2,"height":1.2,"sill":0.9,"leaves":1,"style":"fixed","family":"Fixed-Corner"}],
            "walls":[{"id":"a","levelId":"l","ax":6,"ay":4,"bx":0,"by":4,"thickness":0.2,"height":3},{"id":"b","levelId":"l","ax":6,"ay":0,"bx":6,"by":4,"thickness":0.2,"height":3}],
            "openings":[{"id":"o","wallId":"a","kind":"window","type":"r","offset":3,"width":0.9,"height":0.9,"sill":1.2},
            {"id":"k","wallId":"a","kind":"window","type":"c","offset":0.62,"width":1.2,"height":1.2,"sill":0.9}]}"#,
        )
        .unwrap();
        assert_eq!(p.corner_returns(&p.walls[1]).len(), 1, "the other wall is cut too");
        assert!(p.corner_returns(&p.walls[0]).is_empty(), "its own wall has only its own opening");
        let ifc = to_ifc(&p, "2026-01-01T00:00:00", 1);
        let holes: Vec<&str> = ifc.lines().filter(|l| l.contains("=IFCOPENINGELEMENT(")).collect();
        assert!(holes.len() >= 2, "{holes:?}");
        // The round one is drawn round it, not as a rectangle.
        assert!(ifc.lines().any(|l| l.contains("=IFCPOLYLINE(") && l.matches('#').count() > 16), "a many-sided outline");
        let count = ifc.lines().filter(|l| l.starts_with('#')).count();
        assert!(ifc.lines().filter(|l| l.starts_with('#')).all(|l| refs(l).iter().all(|r| *r >= 1 && *r <= count)));
    }

    #[test]
    fn a_comment_on_any_kind_of_element_goes_with_it() {
        let mut p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3},
            {"id":"arc","levelId":"l","ax":0,"ay":3,"bx":4,"by":3,"thickness":0.2,"height":3,"bulge":0.6},
            {"id":"glass","levelId":"l","ax":0,"ay":6,"bx":4,"by":6,"thickness":0.1,"height":3,"curtain":{"u":1,"v":1,"mullion":0.05}}],
            "openings":[{"id":"win","wallId":"w","kind":"window","offset":2,"width":1,"height":1,"sill":1}],
            "slabs":[{"id":"floor","levelId":"l","kind":"floor","thickness":0.2,"points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":4},{"x":0,"y":4}]},
            {"id":"roof","levelId":"l","kind":"roof","thickness":0.2,"pitch":30,"points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":4},{"x":0,"y":4}]}],
            "columns":[{"id":"col","levelId":"l","x":1,"y":1,"width":0.3,"depth":0.3,"height":3}],
            "stairs":[{"id":"stair","levelId":"l","ax":0,"ay":1,"bx":4,"by":1,"width":1}],
            "railings":[{"id":"rail","levelId":"l","ax":0,"ay":2,"bx":4,"by":2,"height":1}],
            "components":[{"id":"chair","levelId":"l","family":"table","x":2,"y":2,"rotation":0,"width":1.6,"depth":0.9,"height":0.75}],
            "rooms":[{"id":"room","levelId":"l","name":"Hall","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":4},{"x":0,"y":4}]}]}"#,
        )
        .unwrap();
        let ids = ["w", "arc", "glass", "win", "floor", "roof", "col", "stair", "rail", "chair", "room"];
        for id in ids {
            p.data.entry(id.into()).or_default().insert("comments".into(), format!("note on {id}").into());
        }
        let ifc = to_ifc(&p, "2026-01-01T00:00:00", 1);
        for id in ids {
            assert_eq!(ifc.matches(&format!("IFCTEXT('note on {id}')")).count(), 1, "{id}");
        }
        let count = ifc.lines().filter(|l| l.starts_with('#')).count();
        assert!(ifc.lines().filter(|l| l.starts_with('#')).all(|l| refs(l).iter().all(|r| *r >= 1 && *r <= count)));
    }

    #[test]
    fn pipes_and_conduits_keep_the_colour_of_their_material() {
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],"walls":[],
            "materials":[{"id":"hot","name":"Pipe, hot water","category":"Plastic","color":14692401}],
            "members":[{"id":"p","levelId":"l","role":"pipe","ax":0,"ay":0,"bx":4,"by":0,"width":0.05,"depth":0.05,"offset":2.6,"materialId":"hot"},
            {"id":"c","levelId":"l","role":"conduit","ax":0,"ay":1,"bx":4,"by":1,"width":0.02,"depth":0.02,"offset":2.6}]}"#,
        )
        .unwrap();
        let ifc = to_ifc(&p, "2026-01-01T00:00:00", 1);
        assert!(ifc.contains("IFCCOLOURRGB($,0.878431,0.188235,0.192157)"), "the pipe's red");
        assert_eq!(ifc.matches("=IFCSTYLEDITEM(").count(), 2, "the conduit without a material has the colour of its kind");
    }

    #[test]
    fn a_door_in_a_glass_wall_and_every_material_reach_the_file() {
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":3,"height":3}],
            "materials":[{"id":"walnut","name":"Walnut","category":"Wood","color":6049343}],
            "walls":[{"id":"g","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.1,"height":3,"curtain":{"u":1.5,"v":1.5,"mullion":0.05}},
                     {"id":"arc","levelId":"l","ax":0,"ay":5,"bx":6,"by":5,"thickness":0.2,"height":3,"bulge":0.6}],
            "openings":[{"id":"d","wallId":"g","kind":"door","offset":3,"width":1,"height":2.1,"sill":0},{"id":"a","wallId":"arc","kind":"window","offset":3,"width":1,"height":1,"sill":1}],
            "extrusions":[{"id":"e","levelId":"l","points":[{"x":2,"y":3},{"x":3,"y":3},{"x":3,"y":4},{"x":2,"y":4}],"start":0,"end":1,"materialId":"walnut"}],
            "slabs":[{"id":"s","levelId":"l","kind":"floor","thickness":0.2,"materialId":"walnut","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":4},{"x":0,"y":4}]}],
            "members":[{"id":"p","levelId":"l","role":"pipe","ax":0,"ay":0,"bx":4,"by":0,"width":0.1,"depth":0.1,"offset":2.6,"rise":-0.3}]}"#,
        )
        .unwrap();
        let ifc = to_ifc(&p, "2026-01-01T00:00:00", 1);
        let n = |what: &str| ifc.matches(what).count();
        assert_eq!((n("=IFCCURTAINWALL("), n("=IFCDOOR("), n("=IFCWINDOW("), n("=IFCWALL(")), (1, 1, 1, 1));
        assert!(!ifc.contains("IFCRECTANGLEPROFILEDEF(.AREA.,$,$,6."), "the glass is not one sheet across the door");
        // The floor and the extrusion share the walnut's style.
        let walnut = ifc.lines().find(|l| l.contains("IFCCOLOURRGB($,0.360784,0.305882,0.247059)"));
        assert!(walnut.is_some(), "the walnut's colour");
        // The pipe is round, and as long as it is with its fall.
        assert_eq!(n("=IFCCIRCLEPROFILEDEF("), 1);
        assert!(ifc.contains("4.011234"), "a pipe of 4 m that falls 0.3 m");
        let count = ifc.lines().filter(|l| l.starts_with('#')).count();
        assert!(ifc.lines().filter(|l| l.starts_with('#')).all(|l| refs(l).iter().all(|r| *r >= 1 && *r <= count)));
    }

    #[test]
    fn components_that_are_alike_share_one_shape() {
        let chair = |id: &str, x: f64, turn: f64, more: &str| format!(r#"{{"id":"{id}","levelId":"l","family":"table","x":{x},"y":2,"rotation":{turn},"width":1.6,"depth":0.9,"height":0.75{more}}}"#);
        let list = [chair("a", 2.0, 30.0, ""), chair("b", 5.0, 120.0, ""), chair("c", 8.0, 0.0, ""), chair("d", 11.0, 0.0, r#","materialId":"marble""#)].join(",");
        let p = crate::parse::parse_project(&format!(r#"{{"version":1,"name":"t","levels":[{{"id":"l","name":"G","elevation":3,"height":3}}],"walls":[],"components":[{list}]}}"#)).unwrap();
        let ifc = to_ifc(&p, "2026-01-01T00:00:00", 1);
        let n = |what: &str| ifc.matches(what).count();
        assert_eq!((n("=IFCFURNISHINGELEMENT("), n("=IFCMAPPEDITEM("), n("=IFCREPRESENTATIONMAP(")), (4, 4, 2), "the marble one has a shape of its own");
        // The shared shape is square to its own axes and as big as the table, though the first stands turned.
        let points = ifc.lines().find(|l| l.contains("=IFCCARTESIANPOINTLIST3D(")).unwrap();
        let v: Vec<f64> = points.split(['(', ')', ',']).filter_map(|t| t.parse().ok()).collect();
        let reach = |k: usize| v.chunks_exact(3).map(|p| p[k].abs()).fold(0.0, f64::max);
        assert!((reach(0) - 0.8).abs() < 1e-3 && (reach(1) - 0.45).abs() < 1e-3, "{} {}", reach(0), reach(1));
        // No colour is laid over a shared shape.
        let mapped: Vec<&str> = ifc.lines().filter(|l| l.contains("=IFCMAPPEDITEM(")).filter_map(|l| l.split('=').next()).collect();
        assert!(mapped.iter().all(|m| !ifc.contains(&format!("IFCSTYLEDITEM({m},"))));
        let count = ifc.lines().filter(|l| l.starts_with('#')).count();
        assert!(ifc.lines().filter(|l| l.starts_with('#')).all(|l| refs(l).iter().all(|r| *r >= 1 && *r <= count)));
    }
}
