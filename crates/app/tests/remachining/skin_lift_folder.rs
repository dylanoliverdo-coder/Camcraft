//! #8698: the skin that a rough left, for a floor pass in a pattern folder (#9212). The rough is in no folder and does not cut copy 2,
//! so the readings of the copies drop it. The skin that it left on the first tower stands all the same, and the links beside that
//! tower are fed through it. The row of `skin_lift` takes any held post for a pass, whatever holds it: here the path itself must
//! not run through the skin.
//! Provenance: our own synthetic tower of `skin_lift`.

use super::*;

#[test]
fn a_rough_that_a_folder_drops_still_makes_the_floor_pass_feed_through_its_skin() {
    use camcraft_app::commands::CreatePatternFolder;
    use camcraft_app::schema::PatternKind;
    for (leave, rough_bottom, rest_rough) in [(0.3, 15.3, false), (2.0, 17.0, false), (0.3, 15.3, true)] {
        let (world, _, _) = rough_then_floor(leave, rough_bottom, floor_pass(rest_rough));
        let mut h = History::default();
        let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 400.0 };
        h.execute(&world, CreatePatternFolder::new(&world, &kind, Default::default(), &["floor".to_owned()]).expect("folder"));
        h.execute(&world, GenerateOperation::new(&world, "floor").expect("the floor pass generates in its folder"));
        let tp = model::toolpath_of(&world, &model::find_by_name(&world, "floor").expect("the floor op")).expect("a path");
        let tag = format!("leave {leave}, rest rough {rest_rough}");
        let hits = through_skin(&tp.path, leave);
        assert!(hits.is_empty(), "{tag}: {} rapids run through the skin:\n{}", hits.len(), hits.join("\n"));
        assert!(tp.path.notes.iter().any(|n| n == SKIN_FED), "{tag}: the links are fed and say so: {:?}", tp.path.notes);
    }
}
