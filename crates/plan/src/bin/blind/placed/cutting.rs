//! Conditional tool requests. No machine settings, holder or contour are inferred.
use super::*;
use camcraft_geometry::geo2d::Point2;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::drilling::{self, BreakThroughFrom, CycleChoice, CycleParams, Hole};
use camcraft_tools::{
    cutting,
    tools::{Tool, ToolKind},
};

#[derive(Deserialize, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Source {
    Stock,
    Product,
    Standard,
}
#[derive(Deserialize)]
pub(super) struct Cutter {
    source: Source,
    name: String,
    maker: Option<String>,
    number: Option<String>,
    inventory_ref: Option<String>,
    kind: String,
    diameter: f64,
    angle: f64,
    flutes: u32,
    vc: f64,
    fz: f64,
    data: String,
    flute: Option<f64>,
    material: String,
    centre: bool,
}
fn present(s: &Option<String>) -> bool {
    s.as_ref().is_some_and(|a| !a.trim().is_empty())
}
impl Cutter {
    fn fits(&self, metal: &str, reach: f64) -> bool {
        !self.data.trim().is_empty()
            && !self.name.trim().is_empty()
            && self.material == metal
            && self.flutes > 0
            && self.vc > 0.
            && self.fz > 0.
            && self.diameter > 0.
            && self.centre
            && reach > 0.
            && match self.source {
                Source::Stock => {
                    present(&self.inventory_ref) && self.flute.is_some_and(|l| l >= reach)
                }
                Source::Product => {
                    present(&self.maker)
                        && present(&self.number)
                        && self.flute.is_some_and(|l| l >= reach)
                }
                Source::Standard => self.flute.is_none_or(|l| l >= reach),
            }
    }
    fn speeds(&self) -> (f64, f64) {
        let rpm = cutting::rpm_for(self.vc, self.diameter).floor();
        (rpm, cutting::feed_for(self.fz, self.flutes, rpm))
    }
    fn request(&self, reach: f64) -> Value {
        let (rpm, feed) = self.speeds();
        let label = match self.source {
            Source::Stock => "at the shop",
            Source::Product => "to buy",
            Source::Standard => "standard size, maker open",
        };
        json!({"status":label,"item":self.name,"kind":self.kind,"maker":if self.source==Source::Standard{None}else{self.maker.as_ref()},
        "number":if self.source==Source::Standard{None}else{self.number.as_ref()},
        "inventory_ref":self.inventory_ref,"diameter":self.diameter,"point_degrees":self.angle,"minimum_flute_mm":(reach*100.).ceil()/100.,
        "flutes":self.flutes,"feed_mm_min":feed,"rpm":rpm,"source":self.data,"rates":"calculated, confirm on actual cutter and machine"})
    }
    fn drill(&self, reach: f64) -> Tool {
        // Cycle generation uses the cutting end. An unknown assembly must
        // never acquire dimensions fit for a holder check or export.
        let (rpm, feed) = self.speeds();
        Tool {
            kind: ToolKind::Drill,
            diameter: self.diameter,
            corner_r: 0.,
            tip_angle: self.angle,
            flute_len: reach,
            shank_d: f64::NAN,
            shank_len: f64::NAN,
            holder_d: f64::NAN,
            holder_len: f64::NAN,
            material_group: self.material.clone(),
            center_cutting: true,
            rpm,
            feed,
            pitch: 0.,
            nose_radius: 0.,
            width: 0.,
            tool_material: None,
            flutes: None,
            orientation: None,
            pitch_min: 0.,
            thread_hand: Default::default(),
            cutter_hand: Default::default(),
            thread_form: Default::default(),
            catalog: Default::default(),
            cutting: vec![],
            outline: vec![],
            turning: None,
            tip_form: Default::default(),
            tip_diameter: 0.,
            form: None,
            indexable: None,
        }
    }
}
fn record(i: usize, t: &Cutter, reach: f64, path: &Toolpath, kind: &str) -> Value {
    let moves: Vec<_> = path
        .moves
        .iter()
        .map(|m| {
            let mode = match m.kind {
                MoveKind::Rapid => "rapid",
                MoveKind::Feed => "feed",
                MoveKind::Plunge => "plunge",
            };
            json!({"kind":mode,"to":[m.to.x,m.to.y,m.to.z]})
        })
        .collect();
    json!({"index":i,"tool":t.request(reach),"kind":kind,"moves":moves})
}
pub(super) fn choose(input: &Input, i: usize, h: &Bore) -> Result<Value, &'static str> {
    let top = input.setup_stock.as_ref().ok_or("need blank")?.max[2];
    let depth = top - h.floor_z;
    let point_limit = input.point_room.get(i).copied().flatten();
    let Some((t, reach)) = input
        .cutters
        .iter()
        .filter_map(|t| {
            if t.kind != "drill"
                || !(1.0..180.0).contains(&t.angle)
                || (t.diameter - 2. * h.radius).abs() > 1e-6
            {
                return None;
            }
            let point = t.diameter / 2. / (t.angle / 2.).to_radians().tan();
            let reach = depth + point + input.breakout;
            if !t.fits(&input.metal, reach)
                || !point_limit.is_some_and(|l| (l - point).abs() <= 1e-6)
            {
                return None;
            }
            Some((t, reach))
        })
        .min_by_key(|(t, _)| t.source)
    else {
        return interpolate(input, i, h, top);
    };
    let tool = t.drill(reach);
    let hole = Hole {
        xy: Point2::new(h.xy[0], h.xy[1]),
        radius: h.radius,
        entry_z: h.entry_z,
        floor_z: h.floor_z,
        through: true,
        stepped: h.stepped,
    };
    let r = top + drilling::DEFAULT_R_CLEARANCE;
    let p = CycleParams {
        tool: &tool,
        holes: &[hole],
        material_top: &[top],
        through_clear: input.breakout,
        break_through_from: BreakThroughFrom::FullDiameter,
        clearance_z: r + drilling::DEFAULT_R_CLEARANCE,
        r_z: r,
        hop_z: None,
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.,
        dwell: 0.,
        feed: tool.feed,
        plunge_feed: tool.feed,
    };
    let path = drilling::drill(&p).map_err(|_| "cycle refused")?;
    Ok(record(i, t, reach, &path, "drill"))
}

// The standalone bore ring and axial dive mirror operation/kinds.rs.
// This is a motion-only draft. No access or setup proof follows from it.
fn interpolate(input: &Input, i: usize, h: &Bore, top: f64) -> Result<Value, &'static str> {
    use camcraft_motion::{
        entry::Entry3D,
        links::Links,
        machining2d::{BoreHole, BoreParams, BoreStrategy, bore},
    };
    use camcraft_tools::cutting::{ToolMaterial, WorkMaterial};
    if h.stepped {
        return Err("confirm stepped stack and entry");
    }
    if !matches!(
        h.floor.as_str(),
        "opens below" | "opens partly" | "really blind"
    ) {
        return Err("confirm floor");
    }
    let mat = WorkMaterial::from_word(&input.metal).ok_or("need mill material")?;
    let win = mat.window(ToolMaterial::Carbide);
    let run = if h.through {
        drilling::THROUGH_CLEAR
    } else {
        0.
    };
    let reach = top - h.floor_z + run;
    // Request a square centre-cutting tool from the metric library size list.
    // Do not infer ownership or installed projection from a generic tool.
    let diameter = input
        .metric_mills
        .iter()
        .copied()
        .filter(|d| d.is_finite() && *d > 0. && *d < 2. * h.radius - 1e-6)
        .max_by(f64::total_cmp)
        .ok_or("special: need a smaller centre-cutting mill")?;
    let t = Cutter {
        source: Source::Standard,
        name: "square centre-cutting carbide end mill".into(),
        maker: None,
        number: None,
        inventory_ref: None,
        kind: "end_mill".into(),
        diameter,
        angle: 180.,
        flutes: 2,
        vc: win.vc.0,
        fz: win.fz10.0 * mat.chip_scale(diameter),
        data: "CamCraft cutting window, low end with diameter scaling. No machine clamp applied."
            .into(),
        flute: None,
        material: input.metal.clone(),
        centre: true,
    };
    if !t.fits(&input.metal, reach) {
        return Err("confirm mill reach or rates");
    }
    let (_, feed) = t.speeds();
    let path = bore(&BoreParams {
        holes: vec![BoreHole {
            xy: Point2::new(h.xy[0], h.xy[1]),
            radius: h.radius,
            top_z: h.entry_z,
            floor_z: h.floor_z,
            through: h.through,
            stepped: h.stepped,
        }],
        tool_diameter: diameter,
        corner_radius: 0.,
        stock_to_leave: 0.,
        stepdown: input.bore_step.min(diameter),
        through_allowance: run,
        clearance_z: top + drilling::DEFAULT_R_CLEARANCE,
        retract_z: None,
        feed,
        plunge_feed: feed * 0.5,
        climb: true,
        tolerance: 0.01,
        entry: Entry3D::Plunge,
        helix_radius: 0.,
        strategy: BoreStrategy::Rings,
        links: Links::PLANAR,
    })
    .map_err(|_| "bore refused by motion generator")?;
    Ok(record(i, &t, reach, &path, "bore"))
}
