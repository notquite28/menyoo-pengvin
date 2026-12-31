use pengvin_kit::pengvin_mod::hooks::Natives;
use pengvin_kit::prelude::Vec3;

// Menyoo DX12's METRO_LOCATIONS (src/menu/mod.rs), used as named map pins, not warp targets.
pub const PRESETS: &[(&str, [f32; 3])] = &[
    ("Coastal Harbor Pier", [-2432.8, -5869.0, 4.6]),
    ("Oceanfront Boardwalk", [-347.4, 1571.7, 2.5]),
    ("Downtown Financial Plaza", [620.0, -1120.0, 28.0]),
    ("South Bay Marina", [1640.0, -2450.0, 8.0]),
    ("Metro International Runway", [-480.0, -2950.0, 14.0]),
    ("East Coast Causeway", [1150.0, -680.0, 16.0]),
    ("Northern Bay Overpass", [210.0, 1240.0, 32.0]),
    ("Palm Strip Boulevard", [1520.0, -1420.0, 10.0]),
    ("Harbor Container Terminal", [-920.0, -2640.0, 11.0]),
    ("Westside Industrial Yard", [-1680.0, -1140.0, 18.0]),
    ("Wetlands Airboat Dock", [-2150.0, 420.0, 5.5]),
    ("Cypress Marsh Overlook", [-2840.0, 1180.0, 7.0]),
    ("Central Agricultural Basin", [-850.0, 2450.0, 22.0]),
    ("North Ridge National Park", [420.0, 4120.0, 145.0]),
    ("Alpine Summit Lookout", [780.0, 4680.0, 290.0]),
    ("Pine Valley Airstrip", [-340.0, 3220.0, 48.0]),
    ("Coral Archipelago Bridge", [-1890.0, -4920.0, 14.0]),
    ("Southern Lighthouse Point", [-3120.0, -6410.0, 12.0]),
    ("Lagoon Boat Launch", [-1420.0, -4180.0, 5.0]),
    ("Metro Racing Speedway", [940.0, 1820.0, 26.0]),
    ("Sunset Beach Promenade", [1710.0, -1980.0, 8.5]),
    ("Midtown Neon District", [880.0, -1350.0, 19.0]),
    ("Riverfront Amphitheater", [310.0, -780.0, 15.0]),
    ("Eastside Cargo Docks", [1280.0, -2810.0, 9.0]),
    ("Regional Correctional Facility", [-1480.0, 1960.0, 24.0]),
    ("Coastal Golf and Country Club", [1190.0, -150.0, 18.0]),
    ("High-Altitude Launch (500m)", [-347.4, 1571.7, 500.0]),
    ("Stratosphere Skydive (1200m)", [620.0, -1120.0, 1200.0]),
    ("Island Chain Skydive (800m)", [-2432.8, -5869.0, 800.0]),
    ("Mountain Peak Jump (900m)", [780.0, 4680.0, 900.0]),
    ("Open Ocean Offshore", [2650.0, -2200.0, 15.0]),
    ("Beachside Club Strip", [1585.0, -1690.0, 10.0]),
    ("Downtown Nightclub Plaza", [740.0, -980.0, 22.0]),
    ("Midtown Neon Club Lounge", [920.0, -1420.0, 18.0]),
    ("Harbor District Nightclub", [-1180.0, -2420.0, 12.0]),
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
