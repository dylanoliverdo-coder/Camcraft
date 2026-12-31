//! Two tools of one name, value by value: the document's and the library's.
//! Provenance: our own comparison of our own tool records; no HSMWorks
//! material involved.

use egui::Ui;

use camcraft_app::schema::ToolBody;
use camcraft_app::tool_cutting_rows::{CuttingRow, material_label};
use camcraft_app::tools::{Tool, WorkMaterial};
use camcraft_app::units::Unit;

use super::shelf_rows::size;
use crate::egui_app::browser_tree::kind_name;

/// One value that differs: its name, the document's and the library's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Change {
    pub what: String,
    pub here: String,
    pub library: String,
}

/// A size of a tool, mm.
type SizeOf = fn(&Tool) -> f64;

/// How a length of a tool reads in one of the two passes: in the unit of the
/// document, or as it is stored.
struct Show {
    unit: Unit,
    stored: bool,
}

impl Show {
    fn n(&self, v: f64) -> String {
        if self.stored { v.to_string() } else { number(v, self.unit) }
    }

    fn suffix(&self) -> &'static str {
        if self.stored { "mm" } else { self.unit.suffix() }
    }

    fn len(&self, v: f64) -> String {
        format!("{} {}", self.n(v), self.suffix())
    }

    fn stated(&self, v: Option<f64>) -> String {
        stated(v.map(|v| self.len(v)))
    }

    fn speeds(&self, rpm: f64, feed: f64) -> String {
        format!("S {rpm} · F {} {}/min", self.n(feed), self.suffix())
    }

    /// The numbers of a row of the cutting data, and what a recipe adds.
    fn cutting(&self, r: &CuttingRow) -> String {
        let mut out = format!("{} · stepdown {} · stepover {}", self.speeds(r.rpm, r.feed), self.stated(r.stepdown), self.stated(r.stepover));
        if let Some(w) = &r.waterjet {
            out.push_str(&format!(" · kerf {} · pierce {} s, again {} s, {} · abrasive delay {} s", self.len(w.kerf), w.pierce_time, w.re_pierce_time, format!("{:?}", w.pierce_method).to_lowercase(), w.abrasive_delay));
        }
        if let Some(p) = &r.plasma {
            out.push_str(&format!(
                " · kerf {} · cut height {} · pierce height {}, delay {} · transfer height {} · current {} · arc voltage {} · pierces up to {}{}",
                self.len(p.kerf), self.stated(p.cut_height), self.stated(p.pierce_height),
                stated(p.pierce_delay.map(|v| format!("{v} s"))), self.stated(p.transfer_height),
                stated(p.amperage.map(|v| format!("{v} A"))), stated(p.arc_voltage.map(|v| format!("{v} V"))),
                self.stated(p.max_pierce_thickness), if p.edge_start { " · starts off the edge" } else { "" },
            ));
            if let Some(j) = &p.puddle_jump {
                out.push_str(&format!(" · puddle jump {} %, {} s", j.percent, j.dwell));
            }
        }
        out
    }
}

/// A length in the unit of the document. A millimetre value is not rounded.
pub(super) fn number(v_mm: f64, u: Unit) -> String {
    if u == Unit::Inches { size(v_mm, u) } else { v_mm.to_string() }
}

fn stated(v: Option<String>) -> String {
    v.unwrap_or_else(|| "not stated".to_owned())
}

/// Which row of the cutting data `r` is: its material, and for a recipe the
/// thickness (`None` for a plain row).
fn cutting_key(r: &CuttingRow) -> (Option<WorkMaterial>, Option<f64>) {
    (r.material, r.waterjet.map(|w| w.thickness).or(r.plasma.map(|p| p.thickness)))
}

/// Each value of `lib` that `here` does not have. A difference that has no row
/// of its own is still said, so the list is never empty for two tools that
/// are not the same.
pub(crate) fn changes(here: &Tool, lib: &Tool, u: Unit) -> Vec<Change> {
    let mut out = Vec::new();
    // Two values that read the same in the unit of the document are shown as
    // they are stored: a row never has the same words two times.
    let mut add = |what: &str, read: &dyn Fn(&Tool, &Show) -> String| {
        let pair = |stored| {
            let show = Show { unit: u, stored };
            (read(here, &show), read(lib, &show))
        };
        let (mut a, mut b) = pair(false);
        if a == b {
            (a, b) = pair(true);
        }
        if a != b {
            out.push(Change { what: what.to_owned(), here: a, library: b });
        }
    };
    let hand = |right: bool| if right { "Right".to_owned() } else { "Left".to_owned() };
    let yes = |flag: bool| if flag { "Yes".to_owned() } else { "No".to_owned() };
    let sizes: [(&str, SizeOf); 12] = [
        ("Diameter", |t| t.diameter),
        ("Corner radius", |t| t.corner_r),
        ("Pitch", |t| t.pitch),
        ("Minimum pitch", |t| t.pitch_min),
        ("Width", |t| t.width),
        ("Nose radius", |t| t.nose_radius),
        ("Flute length", |t| t.flute_len),
        ("Shank diameter", |t| t.shank_d),
        ("Shank outside the holder", |t| t.shank_len),
        ("Holder diameter", |t| t.holder_d),
        ("Holder length", |t| t.holder_len),
        ("Tip diameter", |t| t.tip_diameter),
    ];
    for (field, of) in sizes {
        add(field, &|t, show| if show.stored { show.len(of(t)) } else { format!("{} {}", size(of(t), u), u.suffix()) });
    }
    add("Type", &|t, _| kind_name(t.kind).to_owned());
    add("Point angle", &|t, _| format!("{}°", t.tip_angle));
    add("Tip shape", &|t, _| t.tip_form.word().to_owned());
    add("Cutter hand", &|t, _| hand(t.cutter_hand.is_right()));
    add("Thread hand", &|t, _| hand(t.thread_hand.is_right()));
    add("Thread form", &|t, _| t.thread_form.name().to_owned());
    add("Centre cutting", &|t, _| yes(t.center_cutting));
    add("Load by hand", &|t, _| yes(t.manual_load));
    add("Maximum chip load per tooth", &|t, show| show.stated(t.max_chip_load));
    add("Orientation", &|t, _| stated(t.orientation.map(|v| v.to_string())));
    add("Flutes", &|t, _| stated(t.flutes.map(|z| z.to_string())));
    add("Tool material", &|t, _| stated(t.tool_material.map(|m| m.label().to_owned())));
    add("Material group", &|t, _| t.material_group.clone());
    add("Speed and feed", &|t, show| show.speeds(t.rpm, t.feed));
    add("Turning", &|t, show| {
        stated(t.turning.as_ref().map(|d| {
            let limit = stated(d.max_rpm.map(|v| format!("{v} rpm")));
            format!("{} m/min · {}/rev · limit {limit}", d.vc, show.len(d.feed_per_rev))
        }))
    });
    let mut seen = Vec::new();
    for r in here.cutting.iter().chain(&lib.cutting) {
        let key = cutting_key(r);
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let thick = key.1.map_or_else(String::new, |t| format!(", {} {}", number(t, u), u.suffix()));
        // Two rows of one key stand together: neither goes without a word.
        add(&format!("{}{thick}", material_label(key.0)), &|t, show| {
            let rows: Vec<String> = t.cutting.iter().filter(|r| cutting_key(r) == key).map(|r| show.cutting(r)).collect();
            stated((!rows.is_empty()).then(|| rows.join(" / ")))
        });
    }
    add("Catalogue", &|t, _| {
        let c = &t.catalog;
        [c.part_number.clone(), c.vendor.clone(), c.coating.clone(), c.helix_deg.map(|v| format!("Helix {v}°")), c.notes.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    });
    add("Outline", &|t, show| t.outline.iter().map(|[x, y]| format!("X{} Y{} {}", show.n(*x), show.n(*y), show.suffix())).collect::<Vec<_>>().join(" · "));
    add("Form", &|t, show| {
        stated(t.form.as_ref().map(|f| {
            let points = f.points.iter().map(|[z, r, a]| format!("Z{} R{} arc {}", show.n(*z), show.n(*r), show.n(*a))).collect::<Vec<_>>().join(" · ");
            format!("Pilot {} · {points} {}", show.len(f.pilot_len), show.suffix())
        }))
    });
    add("Indexable cutter", &|t, show| {
        stated(t.indexable.as_ref().map(|i| {
            let degrees = |d: Option<f64>| stated(d.map(|v| format!("{v}°")));
            format!("Ø{} to Ø{} · {} · depth {} · lead {} · ramp {} · {} seats · {} edges each · {} · {}",
                show.n(i.nominal_diameter), show.len(i.max_diameter), i.diameter_basis.label(), show.len(i.apmx),
                degrees(i.lead_angle_deg), degrees(i.max_ramp_angle_deg), i.occupied_seats, i.engaged_edges_per_insert,
                stated(i.insert_grade.clone()), stated(i.body_material.clone()))
        }))
    });
    if out.is_empty() && here != lib {
        out.push(Change { what: "Other values".to_owned(), here: "of this document".to_owned(), library: "of the library".to_owned() });
    }
    out
}

pub(super) fn holder_words(body: Option<&ToolBody>, tool: &Tool, u: Unit) -> String {
    // Without a separate body the holder can still be defined by the
    // cutter's own diameter and length. Show what the side view draws.
    let Some(b) = body else {
        return if tool.holder_d > 0.0 && tool.holder_len > 0.0 {
            format!("Ø{} × {} {}", number(tool.holder_d, u), number(tool.holder_len, u), u.suffix())
        } else {
            "No holder".to_owned()
        };
    };
    match &b.library {
        Some(r) => format!("{} · gauge {} · stick-out {} {}", r.entry, number(r.gauge_len, u), number(r.projection, u), u.suffix()),
        None => super::list::holder::read(Some(b.clone())).map(|r| r.name).unwrap_or_default(),
    }
}

pub(super) fn table(ui: &mut Ui, rows: &[Change], from: &str) {
    egui::ScrollArea::both().id_salt("tool-update-rows").max_height(280.0).show(ui, |ui| {
        egui::Grid::new("tool-update-values").num_columns(3).striped(true).spacing([16.0, 6.0]).show(ui, |ui| {
            for head in ["Value", "This document", from] {
                ui.add(egui::Label::new(egui::RichText::new(head).weak()).extend());
            }
            ui.end_row();
            for r in rows {
                // The prompt cuts a plain label; a value is never cut.
                for cell in [&r.what, &r.here, &r.library] {
                    ui.add(egui::Label::new(cell).extend());
                }
                ui.end_row();
            }
        });
    });
}
