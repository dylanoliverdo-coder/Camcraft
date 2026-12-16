// Provenance: clean-room checks of the catalog case multiaxis/guided (#6463),
// over CamCraft's own project file and posted program. Pulled into
// example_catalog.rs with `include!` so that each test keeps its name (the
// case contract test lists `catalog_multiaxis_guided::regenerates` and
// `catalog_multiaxis_guided::rebuilds`).

mod catalog_multiaxis_guided {
    use super::*;

    /// One Rotary Guided op over two corner guides is saved; its notes
    /// say the hand change; each pass turns A one way, then back.
    #[test]
    fn keeps_the_guided_op_and_posts_passes_that_reverse_a_at_the_hand_change() {
        use camcraft_app::operation::{self, OpParams, SrcRef};
        use camcraft_app::{model, project, setup, world};
        let dir = repo("examples/catalog/multiaxis/guided");
        let w = world::new_world();
        let notes = project::load_noted(&w, &dir.join("guided.camproj")).expect("the guided project must load");
        assert!(notes.is_empty(), "unexpected load notes: {notes:?}");
        let ops = setup::operation_order(&w);
        assert_eq!(ops.len(), 1, "one guided finish");
        let (name, entity) = &ops[0];
        assert_eq!(operation::status_of(&w, entity), operation::OpStatus::Ok, "{name} saved cache");
        let op = model::operation_of(&w, entity).expect("saved operation");
        assert!(matches!(op.params, OpParams::RotaryGuided { .. }), "{:?}", op.params);
        let SrcRef::Selection(picks) = &op.src else { panic!("the guides are picks: {:?}", op.src) };
        assert!(picks.len() >= 2, "two corners' chains: {picks:?}");
        let tp = model::toolpath_of(&w, entity).expect("saved toolpath");
        let said = tp.path.notes.join("\n");
        assert!(said.contains("join into 2 guides"), "{said}");
        assert!(said.contains("changes hand at axial station"), "{said}");
        let part = model::find_by_name(&w, "guided").expect("embedded model");
        assert!(camcraft_app::model_source::of(&w, &part).is_none(), "portable model");

        let nc = fs::read_to_string(dir.join("guided.nc")).expect("read guided.nc");
        let blocks = section(&nc, "Twist finish");
        assert!(blocks.iter().any(|l| l.starts_with("G93 G1") && word(l, 'A').is_some()), "inverse-time A turns");
        // The first pass: from the first G93 to the next G94, A runs one
        // way to the hand change and back - its sweep reverses once.
        let start = blocks.iter().position(|l| l.starts_with("G93")).expect("a pass");
        let a: Vec<f64> = blocks[start..]
            .iter()
            .take_while(|l| !l.contains("G94") && !l.starts_with("G0"))
            .filter_map(|l| word(l, 'A'))
            .collect();
        let turns = a.windows(3).filter(|t| (t[1] - t[0]) * (t[2] - t[1]) < 0.0).count();
        assert_eq!(turns, 1, "A reverses once within the pass: {a:?}");
    }

    /// #6919: the guided kernel turns and reads azimuths by the
    /// host-independent trig (`det_trig`), not the platform `libm`, so
    /// generating the op again gives the saved moves bit for bit on
    /// every host - not only the same program after the post rounds
    /// it. On the platform `libm` one `sin` result one unit in the last
    /// place apart moved the pass family and 106 lines of `guided.nc`.
    #[test]
    fn regenerates_the_saved_moves_bit_for_bit() {
        use camcraft_app::commands::{GenerateOperation, History};
        use camcraft_app::{model, project, setup, world};
        let dir = repo("examples/catalog/multiaxis/guided");
        let w = world::new_world();
        project::load_noted(&w, &dir.join("guided.camproj")).expect("the guided project must load");
        let (name, entity) = setup::operation_order(&w).into_iter().next().expect("one guided finish");
        let moves = |what: &str| model::toolpath_of(&w, &entity).expect(what).path.moves;
        let saved = moves("saved toolpath");
        let mut history = History::default();
        history.execute(&w, GenerateOperation::new(&w, &name).expect("regenerate the guided finish"));
        let fresh = moves("regenerated toolpath");
        assert_eq!(saved.len(), fresh.len(), "move count");
        let bits = |m: &camcraft_app::cl::Move| {
            let (f, t) = (m.from, m.to);
            let ends = [f.x, f.y, f.z, t.x, t.y, t.z].map(f64::to_bits);
            (ends, m.feed.map(f64::to_bits), m.axis.map(|a| a.map(f64::to_bits)))
        };
        let first = saved.iter().zip(&fresh).position(|(a, b)| bits(a) != bits(b));
        assert!(first.is_none(), "move {first:?} differs: saved {:?}, regenerated {:?}", first.map(|i| &saved[i]), first.map(|i| &fresh[i]));
    }

    #[test]
    fn regenerates() {
        run_case("multiaxis", "guided", "regenerates", regenerate);
    }

    #[test]
    fn rebuilds() {
        run_case("multiaxis", "guided", "rebuilds", rebuild);
    }
}
