//! The upload gate of the viewport's scene (#5933): it says whether the
//! scene of this frame differs from the one the GPU holds.
//!
//! The scene is collected on every frame, an orbit frame too, but its big
//! lists (the toolpath lines, the model vertices, the shade data) are the
//! caches' own allocations. The gate first compares the scene's identity:
//! each such allocation and its range, plus the floats of the small lists
//! a producer made this frame. The gate holds the allocations it saw, so
//! none of them can be freed and its address used again, and a shared
//! allocation is never written while the gate holds it. Equal identity is
//! therefore equal content, and the frame costs no walk of the vertices.
//! A different identity falls back to the content digest of the old gate,
//! so a fresh allocation with the old content still uploads nothing.
//! Provenance: our own code over our own scene buffers.

use std::sync::Arc;

use super::world::Scene;
use crate::ground_shadow::ShadowVertex;

/// One allocation the identity holds.
pub(crate) enum Held {
    Verts(Arc<Vec<[f32; 3]>>),
    Lines(Arc<Vec<[f32; 6]>>, usize, usize),
    Slice(Arc<[[f32; 6]]>, usize, usize),
    Shadow(Arc<Vec<ShadowVertex>>),
    Occlusion(Arc<Vec<f32>>),
    /// A model part's source faces (#6582): held like the vertices.
    Source(camcraft_app::pick::SourcePartition),
}

impl Held {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Verts(a), Self::Verts(b)) => Arc::ptr_eq(a, b),
            (Self::Lines(a, s, n), Self::Lines(b, t, m)) => Arc::ptr_eq(a, b) && s == t && n == m,
            (Self::Slice(a, s, n), Self::Slice(b, t, m)) => Arc::ptr_eq(a, b) && s == t && n == m,
            (Self::Shadow(a), Self::Shadow(b)) => Arc::ptr_eq(a, b),
            (Self::Occlusion(a), Self::Occlusion(b)) => Arc::ptr_eq(a, b),
            (Self::Source(a), Self::Source(b)) => a.same(b),
            _ => false,
        }
    }
}

/// A scene's identity: the allocations it shares, in scene order, and a
/// hash of everything else.
pub(crate) struct Identity {
    held: Vec<Held>,
    rest: u64,
}

impl Default for Identity {
    fn default() -> Self {
        Self { held: Vec::new(), rest: FNV_OFFSET }
    }
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

impl Identity {
    pub(crate) fn eat(&mut self, v: u64) {
        self.rest ^= v;
        self.rest = self.rest.wrapping_mul(FNV_PRIME);
    }

    /// Hold `h`; its place in the scene order goes into the hash.
    pub(crate) fn hold(&mut self, h: Held) {
        self.eat(0x5933 ^ self.held.len() as u64);
        self.held.push(h);
    }

    /// Where two identities differ, for a test's message.
    #[cfg(test)]
    pub(crate) fn diff(&self, other: &Self) -> String {
        let mut out = Vec::new();
        if self.rest != other.rest {
            out.push("the hash of the unshared lists".to_owned());
        }
        if self.held.len() != other.held.len() {
            out.push(format!("{} vs {} held lists", self.held.len(), other.held.len()));
        }
        for (i, (a, b)) in self.held.iter().zip(&other.held).enumerate() {
            if !a.same(b) {
                let kind = match a {
                    Held::Verts(_) => "model or stock vertices",
                    Held::Lines(..) => "shared lines",
                    Held::Slice(..) => "shared slice",
                    Held::Shadow(_) => "shadow",
                    Held::Occlusion(_) => "occlusion",
                    Held::Source(_) => "source faces",
                };
                out.push(format!("held list {i} ({kind})"));
            }
        }
        out.join(", ")
    }

    fn same(&self, other: &Self) -> bool {
        self.rest == other.rest
            && self.held.len() == other.held.len()
            && self.held.iter().zip(&other.held).all(|(a, b)| a.same(b))
    }
}

/// The identity of `scene`. Costs the small lists' floats and one entry
/// for each shared allocation, never a walk of a shared list.
pub(crate) fn identity(scene: &Scene) -> Identity {
    let mut id = Identity::default();
    id.eat(scene.parts.len() as u64);
    let mut sources = scene.sources.iter().peekable();
    for (at, p) in scene.parts.iter().enumerate() {
        id.eat(u64::from(p.selected) | (u64::from(p.stock) << 1) | (u64::from(p.fill) << 2));
        id.eat(p.verts.len() as u64);
        let mut src = None;
        while let Some((i, s)) = sources.next_if(|(i, _)| *i <= at) {
            if *i == at {
                src = Some(s);
            }
        }
        // A part is held only when it is still a copy of its source; a
        // list that does not match is fed by its floats. `collect_parts`
        // pushes a plain clone of the source: code that ever changes a
        // part's vertices after the clone must drop its `sources` entry;
        // `each_held_part_equals_its_source_in_full` pins the invariant.
        match src {
            Some(s) if s.len() == p.verts.len() && s.first() == p.verts.first() && s.last() == p.verts.last() => {
                id.hold(Held::Verts(Arc::clone(s)));
            }
            _ => p.verts.iter().flatten().for_each(|f| id.eat(u64::from(f.to_bits()))),
        }
        id.eat(p.classes.len() as u64);
        p.classes.iter().for_each(|f| id.eat(u64::from(f.to_bits())));
        // #6582: the source faces change the wire: held, never walked.
        if let Some(s) = &p.source {
            id.hold(Held::Source(s.clone()));
        }
    }
    // An empty list is fed by its length: a frame without shade data
    // makes two fresh empty ones.
    id.eat(scene.shade.shadow.len() as u64);
    if !scene.shade.shadow.is_empty() {
        id.hold(Held::Shadow(Arc::clone(&scene.shade.shadow)));
    }
    id.eat(scene.shade.occlusion.len() as u64);
    if !scene.shade.occlusion.is_empty() {
        id.hold(Held::Occlusion(Arc::clone(&scene.shade.occlusion)));
    }
    for list in [&scene.overlay, &scene.arrows, &scene.marks] {
        id.eat(!0);
        list.identify(&mut id);
    }
    id
}

/// What the GPU holds: the identity and the digest of the scene last
/// uploaded.
#[derive(Default)]
pub(crate) struct SceneGate {
    seen: Option<Identity>,
    digest: Option<u64>,
    #[cfg(test)]
    walks: u64,
}

impl SceneGate {
    /// True when `scene` differs from the scene last seen, which it now
    /// becomes.
    #[must_use]
    pub(crate) fn changed(&mut self, scene: &Scene) -> bool {
        let id = crate::frame_cost::time("scene/gate.identity", || identity(scene));
        if self.seen.as_ref().is_some_and(|seen| seen.same(&id)) {
            return false;
        }
        #[cfg(test)]
        {
            self.walks += 1;
        }
        let d = crate::frame_cost::time("scene/gate.digest", || scene.digest());
        let changed = self.digest != Some(d);
        self.digest = Some(d);
        self.seen = Some(id);
        changed
    }

    /// Full content walks so far: one for each changed identity.
    #[cfg(test)]
    pub(crate) fn walks(&self) -> u64 {
        self.walks
    }
}

impl Scene {
    /// Content digest for the upload gate: the scene is rebuilt every frame
    /// (it must track camera-independent world truth), but re-uploading
    /// unchanged vertex buffers is traffic for nothing. `GpuPart` derives
    /// nothing, so the digest walks the floats' bits - exact, no hash-skein.
    /// The gate reads it only when the scene's identity changed (#5933).
    #[must_use]
    pub fn digest(&self) -> u64 {
        let mut h = FNV_OFFSET;
        let mut eat = |v: u64| {
            h ^= v;
            h = h.wrapping_mul(FNV_PRIME);
        };
        for p in &self.parts {
            eat(u64::from(p.selected) | (u64::from(p.stock) << 1) | (u64::from(p.fill) << 2));
            eat(p.verts.len() as u64);
            for v in &p.verts {
                for f in v {
                    eat(u64::from(f.to_bits()));
                }
            }
            // The deviation classes are part of what the buffer holds -
            // a re-color must re-upload exactly like a re-mesh.
            eat(p.classes.len() as u64);
            for f in &p.classes {
                eat(u64::from(f.to_bits()));
            }
            // #6582: the source faces draw edges of their own (a part with
            // none digests as before).
            if let Some(s) = &p.source {
                eat(s.digest() | 1);
            }
        }
        // #2834: the shade buffers are uploaded with the parts.
        self.shade.digest(&mut eat);
        eat(!0);
        eat(self.overlay.len() as u64);
        for e in self.overlay.slices().flatten() {
            for f in e {
                eat(u64::from(f.to_bits()));
            }
        }
        // #2261: the arrows and the marks upload with the overlay.
        for list in [&self.arrows, &self.marks] {
            eat(list.len() as u64);
            for f in list.slices().flatten().flatten() {
                eat(u64::from(f.to_bits()));
            }
        }
        h
    }
}

#[cfg(test)]
#[path = "scene_gate_tests.rs"]
mod tests;
