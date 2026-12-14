//! Provenance: circular boundary primitives from the placed B-rep and native pocket finder.
use super::{drawing::Row, *};

fn extents(set: &[&Face]) -> [f64; 4] {
    let mut x = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for a in set {
        for k in 0..2 {
            x[k] = x[k].min(a[k] - a[2]);
            x[k + 2] = x[k + 2].max(a[k] + a[2]);
        }
    }
    x
}
pub(super) fn plan(t: &Input, rows: &[Row], p: &mut Plan) -> R<()> {
    let h = t.stock[2];
    let mut ends: Vec<_> = t.faces.iter().filter(|a| close(a[5], PI)).collect();
    ends.sort_by(|a, b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
    let mut left = 0;
    let mut used = vec![];
    if !rows.iter().any(|r| r.tag == "CR") {
        return Err("need outside corner callout".into());
    }
    for r in rows.iter().filter(|r| r.centres.is_empty()) {
        let line = r.text.replace(',', "");
        let words: Vec<_> = line.split_whitespace().collect();
        if let ["OUTER", "CORNER", rad] = words.as_slice() {
            let a = t
                .faces
                .iter()
                .find(|a| close(a[5], FRAC_PI_2) && close(a[3], 0.0) && close(a[4], h))
                .ok_or("outer corner")?;
            if r.count != 4 {
                return Err("confirm corner count".into());
            }
            r.same(rad.trim_start_matches('R'), a[2])?;
            p.work.push(json!({"kind":"outline","radius":a[2]}));
            continue;
        }
        if r.count != 1 {
            return Err(format!("{}: one recess per tag required", r.tag));
        }
        if line.contains("SLOT") {
            if r.back {
                return Err("need a back slot setup".into());
            }
            let dir = line
                .strip_prefix("OPEN SLOT (")
                .and_then(|s| s.split_once(") "));
            let open = dir.is_some();
            let along = match dir.map(|d| d.0) {
                Some("+Y" | "-Y") => 1,
                Some("+X" | "-X") | None => 0,
                _ => return Err("confirm open slot side".into()),
            };
            let across = 1 - along;
            let text = line
                .strip_prefix("CLOSED SLOT ")
                .or_else(|| dir.map(|d| d.1))
                .ok_or("slot direction")?;
            let i = ends
                .iter()
                .position(|a| {
                    ends.iter().filter(|b| close(a[across], b[across])).count()
                        == if open { 1 } else { 2 }
                })
                .ok_or("missing slot ends")?;
            let a = ends.remove(i);
            let b = if open {
                a
            } else {
                let k = ends
                    .iter()
                    .position(|b| close(a[across], b[across]))
                    .ok_or("slot end")?;
                ends.remove(k)
            };
            if !close(a[2], b[2]) || !close(a[3], b[3]) || !close(a[4], h) || !close(b[4], h) {
                return Err("slot walls differ".into());
            }
            let mut end = [b[0], b[1]];
            if let Some((side, _)) = dir {
                end[along] = if side.starts_with('+') {
                    t.bounds[3 + along] + a[2]
                } else {
                    t.bounds[along] - a[2]
                };
            }
            let length = (end[along] - a[along]).abs() + if open { 0. } else { 2. * a[2] };
            let fields = text.split_whitespace().collect::<Vec<_>>();
            match fields.as_slice() {
                [l, "x", w, "THRU"] if close(a[3], 0.0) => {
                    r.same(l, length)?;
                    r.same(w, 2. * a[2])?;
                }
                [l, "x", w, "DP", dep] if a[3] > 0. => {
                    r.same(l, length)?;
                    r.same(w, 2. * a[2])?;
                    r.same(dep, h - a[3])?;
                }
                _ => return Err(format!("{}: confirm slot depth", r.tag)),
            }
            let c = &t.controls;
            if a[2] <= 3. {
                return Err("need smaller slot cutter".into());
            }
            let params = json!({"a":[a[0],a[1]],"b":end,"width":2.*a[2],"top_z":h,"bottom_z":a[3],"stepdown":c.slot_step,"stepover":6.*c.slot_fraction});
            p.work
                .push(json!({"print":line,"tag":r.tag,"open":open,"dimensions":params}));
            p.front.push(op(&r.tag, "slot", "Slot mill", params));
            continue;
        }
        let mut q: Vec<_> = t
            .faces
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                close(a[5], FRAC_PI_2)
                    && if r.back {
                        close(a[3], 0.0) && a[4] < h
                    } else {
                        a[3] > 0. && close(a[4], h)
                    }
            })
            .collect();
        q.sort_by(|(_, a), (_, b)| b[0].abs().total_cmp(&a[0].abs()));
        if q.len() < 4 {
            return Err(format!("{}: no four recess corners", r.tag));
        }
        let corners: Vec<_> = q[..4].iter().map(|(_, a)| *a).collect();
        let a = corners[0];
        let depth = if r.back { a[4] } else { h - a[3] };
        if corners.iter().any(|b| !(2..5).all(|i| close(b[i], a[i]))) {
            return Err("confirm each pocket radius and depth".into());
        }
        for (i, _) in &q {
            if used.contains(i) {
                return Err("duplicate recess".into());
            }
            used.push(*i)
        }
        let [x, y, x1, y1] = extents(&corners);
        match words.as_slice() {
            ["POCKET", l, "x", w, "x", z, "DP", "CORNER", rad] if q.len() == 4 => {
                r.same(l, x1 - x)?;
                r.same(w, y1 - y)?;
                r.same(z, depth)?;
                r.same(rad.trim_start_matches('R'), a[2])?;
            }
            ["BOSS", "DIA", d, "x", z, "H", "DECK", rad] if q.len() == 4 && !r.back => {
                let (i, b) = one(
                    t.faces.iter().enumerate().filter(|(_, b)| {
                        b[0] - b[2] > x
                            && b[0] + b[2] < x1
                            && b[1] - b[2] > y
                            && b[1] + b[2] < y1
                            && close(b[5], TAU)
                            && close(b[3], a[3])
                            && close(b[4], h)
                    }),
                    "boss",
                )?;
                p.used.push(i);
                r.same(d, b[2] * 2.0)?;
                r.same(z, depth)?;
                r.same(rad.trim_start_matches('R'), a[2])?;
            }
            ["BOSS", l, "x", w, "x", z, "H"] if q.len() == 8 && !r.back => {
                let inner: Vec<_> = q[4..].iter().map(|(_, b)| *b).collect();
                let [u, v, u1, v1] = extents(&inner);
                r.same(l, u1 - u)?;
                r.same(w, v1 - v)?;
                r.same(z, depth)?;
            }
            _ => return Err(format!("{}: check print against pocket or boss", r.tag)),
        }
        if a[2] < 4. {
            return Err(format!("{} needs a smaller pocket mill", r.tag));
        }
        let ops = if r.back { &mut p.back } else { &mut p.front };
        let label = if r.back { "Back pocket" } else { &r.tag };
        let (ymin, ymax) = if r.back { (-y1, -y) } else { (y, y1) };
        ops.push(json!({"pocket":[x,ymin,x1,ymax,h-depth],"name":label}));
        let centres: Vec<_> = corners
            .iter()
            .map(|a| [a[0], if r.back { -a[1] } else { a[1] }])
            .collect();
        p.work.push(json!({"print":line,"tag":r.tag,"side_back":r.back,"corners":centres,"radius":a[2],"depth":depth,"walls":q.iter().map(|(_,a)|&a[..5]).collect::<Vec<_>>()}));
    }
    for (i, a) in t.faces.iter().enumerate() {
        if close(a[5], FRAC_PI_2) && (!close(a[3], 0.0) || !close(a[4], h)) && !used.contains(&i) {
            left += 1
        }
    }
    if left != 0 || !ends.is_empty() {
        return Err("missing callout for pocket or slot".into());
    }
    Ok(())
}
