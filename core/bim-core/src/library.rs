//! The component families the editor offers.

pub struct Family {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub material_id: &'static str,
}

pub const FAMILIES: &[Family] = &[
    Family { id: "table", name: "Dining table", category: "Furniture", material_id: "hardwood" },
    Family { id: "chair", name: "Chair", category: "Furniture", material_id: "softwood" },
    Family { id: "desk", name: "Desk", category: "Furniture", material_id: "plywood" },
    Family { id: "bed", name: "Bed, double", category: "Furniture", material_id: "fabric" },
    Family { id: "sofa", name: "Sofa, three seat", category: "Furniture", material_id: "fabric" },
    Family { id: "wardrobe", name: "Wardrobe", category: "Casework", material_id: "plywood" },
    Family { id: "counter", name: "Kitchen counter", category: "Casework", material_id: "marble" },
    Family { id: "wc", name: "Water closet", category: "Plumbing fixtures", material_id: "ceramic" },
    Family { id: "basin", name: "Wash basin", category: "Plumbing fixtures", material_id: "ceramic" },
    Family { id: "fridge", name: "Refrigerator", category: "Specialty equipment", material_id: "steel" },
];

pub fn family(id: &str) -> Option<&'static Family> {
    FAMILIES.iter().find(|f| f.id == id)
}
