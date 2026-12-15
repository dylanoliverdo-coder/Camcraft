//! The shipped machine inventory (#287, #3244): every built-in machine the
//! Setup pane offers mounts, and its declared kind agrees with its axes.
//! Moved from `machine.rs` into this suite directory (#3187) to keep the
//! file under the 400-line limit.
//! Provenance: our own test, specced from the shipped `assets/machines` files.

use camcraft_app::machine::parse_mch;

#[test]
fn every_shipped_machine_mounts_and_speaks_its_declaration() {
    // The built-in library the Setup pane offers: every entry is
    // parseable, sane, and its declared kind matches what its own
    // axis inventory infers - the files are honest both ways.
    use camcraft_app::machine::{Kind, kind};
    let expectations = [
        ("VMC 3-axis", Kind::Mill),
        ("Fehlmann Picomax 55 (iTNC 530)", Kind::Mill),
        ("Tilt-head 5-axis", Kind::Mill),
        ("Mill-turn", Kind::MillTurn),
        ("Lathe", Kind::Lathe),
        ("Tormach 770MX", Kind::Mill),
        ("Tormach 770MX (ML)", Kind::Mill),
        // #785: an A about X leans the tool - still a mill, never a mill-turn.
        ("Tormach 770MX + microARC 4", Kind::Mill),
        // #5666: the same unit on the right side of the table, `axis` [-1, 0, 0].
        ("Tormach 770MX + microARC 4 (right side)", Kind::Mill),
        ("Tormach 770M", Kind::Mill),
        ("Tormach 1100MX", Kind::Mill),
        ("Tormach 1500MX", Kind::Mill),
        ("Tormach PCNC 440", Kind::Mill),
        ("Tormach 1100M", Kind::Mill),
        ("Tormach PCNC 770", Kind::Mill),
        ("Tormach PCNC 770 (Series 3)", Kind::Mill),
        ("Tormach PCNC 1100 (Series I)", Kind::Mill),
        ("Tormach PCNC 1100 (Series II)", Kind::Mill),
        ("Tormach PCNC 1100 (Series 3)", Kind::Mill),
        ("Tormach 770M+", Kind::Mill),
        ("Tormach 1100M+", Kind::Mill),
        ("grblHAL 3-axis", Kind::Mill),
        ("grblHAL 4-axis", Kind::Mill),
        ("TinyG 3-axis", Kind::Mill),
        ("LinuxCNC 3-axis", Kind::Mill),
        // #6743: an A about X leans the tool - a mill, like the microARC 4.
        ("LinuxCNC 4-axis", Kind::Mill),
        ("Mikron WF3 DCM (LinuxCNC)", Kind::Mill),
        ("Grbl 3-axis", Kind::Mill),
        ("3040 router (FluidNC)", Kind::Mill),
        ("Tormach 24R", Kind::Mill),
        ("Tormach xsTECH Pro", Kind::Mill),
        ("Tormach xsTECH", Kind::Mill),
        ("Tormach 1300PL", Kind::Plasma),
        ("Tormach 8L", Kind::Lathe),
        ("Tormach 15L Slant-PRO", Kind::Lathe),
        ("Tormach 15LX Slant-PRO", Kind::Lathe),
        ("Makera Carvera", Kind::Mill),
        ("Makera Carvera Air", Kind::Mill),
        ("Makera Z1", Kind::Mill),
        ("Makera Z1 Pro", Kind::Mill),
        ("Sienci AltMill 2x4", Kind::Mill),
        ("Sienci AltMill 4x4", Kind::Mill),
        ("Sienci AltMill 4x8", Kind::Mill),
        ("Ooznest WorkBee 1000x1500 (Estlcam)", Kind::Mill),
        ("Maxicam S0609", Kind::Mill),
        ("Carbide 3D Shapeoko 5 Pro 4x4", Kind::Mill),
        ("Carbide 3D Shapeoko 5 Pro 4x2", Kind::Mill),
        ("Carbide 3D Shapeoko 5 Pro 2x2", Kind::Mill),
        ("Inventables X-Carve 2021 1000 mm", Kind::Mill),
        ("Inventables X-Carve Pro 4x4", Kind::Mill),
        ("Inventables X-Carve Pro 4x2", Kind::Mill),
        ("SainSmart Genmitsu 3030-PROVer Ultra", Kind::Mill),
        ("Doosan DNM 5700", Kind::Mill),
        ("Doosan DNM 5700 + rotary table", Kind::Mill),
        ("Haas VF-2", Kind::Mill),
        ("Haas VF-2 + HRT210", Kind::Mill),
        ("Haas VF-2SS", Kind::Mill),
        ("Haas VF-2SS YT", Kind::Mill),
        ("Haas Mini Mill", Kind::Mill),
        ("Haas DT-1", Kind::Mill),
        ("Haas DM-1", Kind::Mill),
        ("Haas VF-7 Classic", Kind::Mill),
        ("EMCO VMC-200", Kind::Mill),
        ("Sinker EDM 3-axis (template)", Kind::SinkerEdm),
        ("Sodick ALC400G", Kind::WireEdm),
        ("Sodick AQ600L", Kind::WireEdm),
        ("AGIECUT Classic 2S (template)", Kind::WireEdm),
        ("G-EDM Wire EDM (template)", Kind::WireEdm),
        // #1970: the example XYZAC trunnion - A and C tilt and turn the work: a mill.
        ("AC trunnion 5-axis (Mach4, example)", Kind::Mill),
        // #4081: the Grbl laser template - X and Y only, declared laser.
        ("Grbl laser cutter (template)", Kind::Laser),
    ];
    assert_eq!(camcraft_app::posting::shipped_machines().expect("the shipped machines read").len(), expectations.len(), "the pane offers what the tests pin");
    for ((name, text), (want_name, want_kind)) in camcraft_app::posting::shipped_machines().expect("the shipped machines read").iter().zip(expectations) {
        assert_eq!(*name, want_name);
        let m = parse_mch(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(m.is_sane(), "{name} must be a machine this app can check");
        assert_eq!(kind(Some(&m)), want_kind, "{name} declared");
        let mut inferred = m.clone();
        inferred.kind = None;
        // #669: plasma is declared, never inferred - its X/Y/Z reads mill.
        // #1135: so is a sinker EDM (#530: no axis inventory infers an EDM); #1501: so is a wire EDM.
        // #4081: so is a laser cutter.
        let axes_say =
            if matches!(want_kind, Kind::Plasma | Kind::SinkerEdm | Kind::WireEdm | Kind::Laser) { Kind::Mill } else { want_kind };
        assert_eq!(kind(Some(&inferred)), axes_say, "{name}'s axes agree with its word");
    }
}
