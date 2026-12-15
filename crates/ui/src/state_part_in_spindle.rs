//! Part-in-spindle mode and table station commands from the Setups page (#4487).
//! Provenance: our own command bridge; no vendor material consulted.

use camcraft_app::commands::{SetPartInSpindle, SetTableStation};
use camcraft_app::part_in_spindle::{Holding, TableStation};

use super::{ErrorScope, State};

impl State {
    /// Set (`Some`) or clear (`None`) `name`'s part-in-spindle holding record.
    pub(super) fn set_part_in_spindle(&mut self, name: &str, holding: Option<Holding>) {
        match SetPartInSpindle::new(&self.world, name, holding) {
            Ok(c) => {
                self.history.execute(&self.world, c);
                self.doc_version += 1;
                self.status = match holding {
                    Some(h) => format!("{name}: part-in-spindle set (H{}, collet Ø{:.1} mm)", h.h_register, h.collet_od).into(),
                    None => format!("{name}: part-in-spindle cleared").into(),
                };
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("part-in-spindle not changed: {err}")),
        }
    }

    /// Put (`Some`) or remove (`None`) a table station on `name`.
    pub(super) fn set_table_station(&mut self, name: &str, tool: &str, station: Option<TableStation>) {
        let status_msg = match &station {
            Some(st) => format!("{name}: table station set for {}", st.tool),
            None => format!("{name}: table station removed for {tool}"),
        };
        let cmd = match station {
            Some(st) => SetTableStation::put(&self.world, name, st),
            None => SetTableStation::remove(&self.world, name, tool),
        };
        match cmd {
            Ok(c) => {
                self.history.execute(&self.world, c);
                self.doc_version += 1;
                self.status = status_msg.into();
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("table station not changed: {err}")),
        }
    }
}
