use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::Vec3;

// Coordinates from the GTA VI Landmarks Data (CC BY 4.0, gtadb.org and contributors),
// republished by Kerosene's locations table. Named places use z=0 so teleport resolves ground.
pub const PRESETS: &[(&str, [f32; 3])] = &[
    ("Ocean Beach Apartments", [1584.3, 522.0, 0.0]),
    ("Boardwalk", [1935.0, 564.9, 0.0]),
    ("Beach Volleyball", [2023.9, 337.8, 0.0]),
    ("Vice Museum of Art", [1792.0, 1474.0, 0.0]),
    ("Crayshaw Park", [1828.4, 1477.0, 0.0]),
    ("Washington Beach Welcome Mural", [1408.3, 1764.9, 0.0]),
    ("Large Lure", [1562.3, -309.0, 0.0]),
    ("Annabelle Hotel", [1845.3, -245.4, 0.0]),
    ("City Hall", [1684.6, 603.5, 0.0]),
    ("Vice City Sign", [-3767.2, -462.0, 0.0]),
    ("Palaestra Tower", [-464.9, 687.4, 0.0]),
    ("Leonida Point", [-469.4, -242.3, 0.0]),
    ("Galina Ballet Opera House", [-513.9, 724.4, 0.0]),
    ("Panos Plaza", [-242.5, 687.0, 0.0]),
    ("V-Rock Cafe", [-106.1, -9.6, 0.0]),
    ("Tequesta Retreat Park", [-352.3, -1302.5, 0.0]),
    ("Fleeca Field", [-1605.6, 1038.3, 0.0]),
    ("Melody Theater", [-699.8, 717.5, 0.0]),
    ("Calle Creativa", [-1163.5, 110.7, 0.0]),
    ("Matador Park", [-1214.6, 36.1, 0.0]),
    ("Redford Gallery", [-367.6, 1839.7, 0.0]),
    ("Key Lento Marina Club", [-2582.2, -5782.2, 0.0]),
    ("Key Lento Intersection", [-2295.6, -5552.6, 0.0]),
    ("Fatal Incursion Plaque", [-3400.0, -6839.4, 0.0]),
    ("Permit Keys Beach Party Site", [-5909.9, -6169.3, 0.0]),
    ("Permit Keys Fingerpost", [-5965.1, -6243.7, 0.0]),
    (
        "Mount Kalaga National Park Visitor Center",
        [-3233.6, 6844.6, 0.0],
    ),
    ("Gellhorn International Raceway", [-6733.3, 2325.4, 0.0]),
    ("Gellhorn Drive-In Theatre", [-6562.5, 3976.6, 0.0]),
    ("Ambrosia Rodeo", [-3156.1, 4367.6, 0.0]),
    ("Allied Crystal Stadium", [-2735.3, 4693.6, 0.0]),
    ("Capri City Jackals Stadium", [-6409.2, -210.7, 0.0]),
    ("Capri Concert Hall", [-6953.4, 275.5, 0.0]),
    ("Evergreen Mall Sign", [-556.1, 4068.9, 0.0]),
    ("Lake Bonner", [47.6, 3511.9, 0.0]),
    (
        "Belville Community Recreation Center",
        [-1139.3, 2872.3, 0.0],
    ),
    ("Gellhorn Roadhouse Sign", [-6288.0, 3921.9, 0.0]),
    ("Mount Kalaga", [-3430.5, 6370.6, 0.0]),
    ("Lake Leonida", [-1975.2, 4731.9, 0.0]),
    ("Sharktooth Island", [155.9, 5289.8, 0.0]),
    ("Ambrosia Hill", [-3450.3, 5626.2, 0.0]),
    ("Mount Mountain", [-4476.2, 5312.8, 0.0]),
    (
        "Grassrivers Information & Chamber of Commerce",
        [-4040.8, -2461.4, 0.0],
    ),
    ("Mount Waffles", [-5263.4, 5579.0, 0.0]),
    ("Ocean Beach Skydive (1200m)", [1584.3, 522.0, 1200.0]),
    ("Mount Kalaga Skydive (1200m)", [-3430.5, 6370.6, 1200.0]),
    ("Key Lento Skydive (800m)", [-2582.2, -5782.2, 800.0]),
];

pub fn set(natives: Natives, pos: Vec3) -> bool {
    let pos = [pos.x, pos.y, pos.z];
    if !pos.iter().all(|axis| axis.is_finite()) {
        return false;
    }
    let [x, y, z] = pos.map(|axis| u64::from(axis.to_bits()));
    // SAFETY: SDK MAP notes verify three unpacked float cells and one integer cell.
    unsafe { natives.call_void(0x43D5_F41A_ED04_7FF0, &[x, y, z, 0]) }
}

pub fn clear(natives: Natives) -> bool {
    // SAFETY: SET_WAYPOINT_OFF is a zero-argument script-thread call.
    unsafe { natives.call_void(0xFDF2_CBC6_0573_BE17, &[]) }
}
