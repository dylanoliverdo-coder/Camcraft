//! #6120: group and per-seat insert assignment for multi-seat indexable
//! milling cutters. A user assigns one insert to a group of equal seats and
//! may override individual seats. An incomplete or incompatible seat stays
//! unresolved and is refused by name; the resolver never guesses.

use crate::component::{ComponentKind, ToolComponent};
use crate::component_fit::check_insert_fit;
use crate::milling_cutter::{MAX_SEATS, MillingBody, MillingCutter, MillingError, derive};

/// Insert assignment across a cutter body's seats: a shared group insert
/// plus optional per-seat overrides keyed by seat port name (for example
/// `"CSW1_2"` or `"CSW1"`). Setting an override to `None` marks that seat
/// explicitly unassigned (incomplete) and causes a named refusal.
#[derive(Clone, Debug, Default)]
pub struct SeatAssignment<'a> {
    pub group_insert: Option<&'a ToolComponent>,
    pub overrides: Vec<(String, Option<&'a ToolComponent>)>,
}

impl<'a> SeatAssignment<'a> {
    /// Assign one shared insert to every seat on the cutter body.
    #[must_use]
    pub fn uniform(insert: &'a ToolComponent) -> Self {
        Self {
            group_insert: Some(insert),
            overrides: Vec::new(),
        }
    }

    /// Add or replace a per-seat override for `port`.
    #[must_use]
    pub fn with_override(
        mut self,
        port: impl Into<String>,
        insert: Option<&'a ToolComponent>,
    ) -> Self {
        let port = port.into();
        if let Some((_, slot)) = self.overrides.iter_mut().find(|(p, _)| p == &port) {
            *slot = insert;
        } else {
            self.overrides.push((port, insert));
        }
        self
    }

    /// Effective insert assigned to `port`, applying any per-seat override.
    #[must_use]
    pub fn insert_for(&self, port: &str) -> Option<&'a ToolComponent> {
        if let Some((_, ov)) = self.overrides.iter().find(|(p, _)| p == port) {
            return *ov;
        }
        self.group_insert
    }
}

/// Resolve the effective `(seat_label, insert)` pair for every seat on
/// `body` under `spec` and `assignment`. Every seat must have a compatible
/// insert; any unknown override port, incomplete seat, or incompatible
/// insert is refused by name.
pub fn effective_seats<'a>(
    body: &ToolComponent,
    spec: &MillingBody,
    assignment: &SeatAssignment<'a>,
) -> Result<Vec<(String, &'a ToolComponent)>, MillingError> {
    let name = body.name().to_owned();
    if !matches!(body.kind(), ComponentKind::ToolItem { .. }) {
        return Err(MillingError::NotABody { name });
    }
    let body_ports = body.ports();
    if body_ports.is_empty() {
        return Err(MillingError::NoSeats { name });
    }
    let count = match spec.seat_count {
        None => body_ports.len(),
        Some(0) => return Err(MillingError::NoSeats { name }),
        Some(n) => {
            let n_usize = usize::try_from(n).unwrap_or(usize::MAX);
            if body_ports.len() != 1 && body_ports.len() != n_usize {
                return Err(MillingError::SeatCount {
                    name,
                    stated: n,
                    ports: body_ports.len(),
                });
            }
            n_usize
        }
    };
    if count > MAX_SEATS {
        return Err(MillingError::TooManySeats { name, count });
    }
    let seat_labels: Vec<(String, &str)> = if body_ports.len() == 1 && count > 1 {
        let base_port = body_ports[0];
        (1..=count)
            .map(|i| (format!("{base_port}_{i}"), base_port))
            .collect()
    } else {
        body_ports.iter().map(|&p| (p.to_owned(), p)).collect()
    };

    // Refuse unknown override port names so typos never hide silently.
    for (ov_port, _) in &assignment.overrides {
        if !seat_labels.iter().any(|(label, _)| label == ov_port) {
            return Err(MillingError::IncompleteSeat {
                name,
                port: ov_port.clone(),
            });
        }
    }

    let mut seats = Vec::with_capacity(seat_labels.len());
    for (label, fit_port) in seat_labels {
        let Some(insert) = assignment.insert_for(&label) else {
            return Err(MillingError::IncompleteSeat {
                name,
                port: label,
            });
        };
        check_insert_fit(body, fit_port, insert)?;
        seats.push((label, insert));
    }
    Ok(seats)
}

/// Resolve a multi-seat cutter body using group assignment and optional
/// per-seat overrides. Every seat must have a compatible insert; any
/// incomplete or incompatible seat is refused by name.
pub fn derive_seats(
    body: &ToolComponent,
    spec: &MillingBody,
    assignment: &SeatAssignment<'_>,
) -> Result<MillingCutter, MillingError> {
    let name = body.name().to_owned();
    let seats = effective_seats(body, spec, assignment)?;
    let count = seats.len();

    let mut derived: Vec<MillingCutter> = Vec::with_capacity(count);
    for (_, insert) in &seats {
        derived.push(derive(body, spec, insert)?);
    }

    let Some(mut combined) = derived.into_iter().reduce(|mut acc, next| {
        // Conservative envelope across per-seat overrides: widest diameter,
        // smallest corner radius, shallowest APMX, tallest insert envelope,
        // smallest lead angle, smallest max ramp angle, fewest engaged edges.
        acc.diameter = acc.diameter.max(next.diameter);
        acc.corner_r = acc.corner_r.min(next.corner_r);
        acc.flute_len = acc.flute_len.min(next.flute_len);
        acc.insert_d = acc.insert_d.max(next.insert_d);
        acc.insert_top = acc.insert_top.max(next.insert_top);
        acc.lead_angle_deg = match (acc.lead_angle_deg, next.lead_angle_deg) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        acc.max_ramp_angle_deg = match (acc.max_ramp_angle_deg, next.max_ramp_angle_deg) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        acc.engaged_edges_per_insert = acc
            .engaged_edges_per_insert
            .min(next.engaged_edges_per_insert);
        acc.center_cutting = acc.center_cutting && next.center_cutting;
        acc.kind = if acc.corner_r <= 0.0 {
            crate::tools::ToolKind::EndMill
        } else if (acc.corner_r - 0.5 * acc.diameter).abs() <= 1e-9 {
            crate::tools::ToolKind::BallNose
        } else {
            crate::tools::ToolKind::BullNose
        };
        acc
    }) else {
        return Err(MillingError::NoSeats { name });
    };
    combined.occupied_seats = u32::try_from(count).unwrap_or(u32::MAX);
    combined.flutes = combined
        .occupied_seats
        .saturating_mul(combined.engaged_edges_per_insert);
    combined.seat_inserts = seats
        .into_iter()
        .map(|(label, insert)| (label, insert.clone()))
        .collect();
    Ok(combined)
}
