use super::*;
pub(super) fn choose(_: &Input, i: usize, h: &Bore) -> Result<Value, &'static str> {
    if h.floor == "cannot tell" {
        return Err("confirm hole floor");
    }
    Ok(
        json!({"index":i,"diameter":2.*h.radius,"depth":h.entry_z-h.floor_z,
    "floor":h.floor,"state":"tool selection required","work":if h.through{"through hole"}else{"bore to depth"}}),
    )
}
