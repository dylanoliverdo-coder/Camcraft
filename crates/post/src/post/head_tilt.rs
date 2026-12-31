//! The tilting-head refusal of the posts that write for a rotary table
//! (issue #9864): one rule and one text, in the prelude every post script
//! sees.
//!
//! Provenance: original. The pose law is our own (`cl::pose`): the tool axis
//! is Rz(C) Ry(B) Rx(A) Z.
//!
//! Such a post writes the positions of a part that a table turned. When the
//! rotary that makes the tilt stands in the head, the part stands still, and
//! each of these positions is wrong. When the machine does not say what the
//! rotary turns (a job from before #804), nobody can know which program is
//! right.
//!
//! The law, for a record that leans the tool:
//! - the tilt needs the A when it leans about X, or stands the tool upside
//!   down; it needs the B when no A about X reaches it;
//! - a needed rotary that the machine states in the head (`turnsPart` false)
//!   refuses it;
//! - a needed rotary that does not state what it turns (`turnsPart` absent)
//!   refuses it, and the text says how to state it;
//! - an upright record is not judged here.
//!
//! The use, from a post script: `headTilt(p, post, where)` gives the refusal
//! text, or `""`. `post` is the name of the post, `where` the words that name
//! the operation (or `""`). The script counts it with its own `msg`.
//! `turnUnstated(letter)` gives the second text alone, or `""`. A script that
//! turns a table by two rotaries asks it for each one that it writes, whatever
//! the letters of the pose are: an A C trunnion makes the pose A0 B30 with its
//! A and its C, and an A B trunnion makes the part turn of a setup and each
//! solved simultaneous move with its A and its B.

/// Appended to [`super::js::PRELUDE`]: plain JS, no host calls.
pub const HEAD_TILT_JS: &str = r#"
// #9864 (head_tilt.rs): a post for a table refuses a tilt of the head, and a
// tilt by a rotary that does not state what it turns.
function turnUnstated(letter) {
  var m = typeof machine !== "undefined" && machine ? machine : {}, rs = Array.isArray(m.rotaries) ? m.rotaries : [];
  for (var i = 0; i < rs.length; i++) {
    if (String(rs[i].name || "").toUpperCase() !== letter || typeof rs[i].turnsPart === "boolean") continue;
    return (m.name || m.model || "this machine") + " does not state whether its rotary " + letter
      + " turns the part or tilts the head: load the machine again, or state it on the machine page";
  }
  return "";
}
function headTilt(p, post, where) {
  function deg(v) { return v !== null && v !== undefined && isFinite(v) ? Number(v) : 0; }
  function word(l, v) { return l + String(Number(v.toFixed(3)) || 0); }
  var a = deg(p.A), b = deg(p.B), r = Math.PI / 180;
  var ax = Math.cos(a * r) * Math.sin(b * r), ay = -Math.sin(a * r), az = Math.cos(a * r) * Math.cos(b * r);
  if (Math.abs(ax) < 1e-8 && Math.abs(ay) < 1e-8 && az > 0) return "";  // upright
  var needB = Math.abs(ax) > 1e-9, needA = !needB || Math.abs(ay) > 1e-9;
  var m = typeof machine !== "undefined" && machine ? machine : {};
  var rs = Array.isArray(m.rotaries) ? m.rotaries : [], inHead = "";
  for (var i = 0; i < rs.length && !inHead; i++) {
    var n = String(rs[i].name || "").toUpperCase();
    if (rs[i].turnsPart === false && ((n === "A" && needA) || (n === "B" && needB))) inHead = n;
  }
  var tilt = "tilt " + word("A", a) + " " + word("B", b) + (where || "") + " - ";
  if (inHead) {
    return tilt + (m.name || m.model || "this machine") + " has its " + inHead
      + " axis in the head, so the part does not turn; the " + post + " post writes the positions of a part that a table turns; select a post for a tilting head (Fanuc or Doosan DNM) on a control with tool tip control (RTCP)";
  }
  var unstated = (needA && turnUnstated("A")) || (needB && turnUnstated("B")) || "";
  return unstated ? tilt + unstated : "";
}
"#;
