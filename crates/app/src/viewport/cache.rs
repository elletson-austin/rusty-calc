//! GPU meshes, kept between frames and rebuilt only when what they show changes.
//!
//! Each frame the viewport prepares every `DrawItem` of the frame plan. A mesh is rebuilt
//! when its item's `Signature` changes (the plot was edited, or a 2D view panned). Meshes
//! not prepared in a frame are dropped, except those of hidden plots (see `end`).

use std::collections::{BTreeMap, BTreeSet};

use render::{DrawItem, Key, Label, Signature};

use crate::viewport::gpu::{Gpu, GpuMesh};

pub struct Entry {
    signature: Signature,
    /// `None` when there's nothing to draw.
    pub mesh: Option<GpuMesh>,
    /// The text that came with the mesh.
    pub labels: Vec<Label>,
}

#[derive(Default)]
pub struct MeshCache {
    entries: BTreeMap<Key, Entry>,
    used: BTreeSet<Key>,
}

impl MeshCache {
    /// Start a frame: nothing prepared yet.
    pub fn begin(&mut self) {
        self.used.clear();
    }

    /// Make sure the mesh for `item` is current: rebuilt if its signature changed since it
    /// was built. Read it afterwards with `entry`.
    pub fn prepare(&mut self, gpu: &Gpu, item: &DrawItem) {
        self.used.insert(item.key);
        if self.entries.get(&item.key).is_some_and(|e| e.signature == item.signature) {
            return;
        }
        let (mesh, labels) = match item.signature.build() {
            None => (None, Vec::new()),
            // a mesh can be only labels (a point's dot): nothing to upload then
            Some(mesh) => ((mesh.vertex_count() > 0).then(|| gpu.upload(&mesh)), mesh.labels),
        };
        self.entries.insert(item.key, Entry { signature: item.signature.clone(), mesh, labels });
    }

    /// End a frame: free the GPU memory of meshes that weren't prepared and aren't in
    /// `keep` (the plots that still exist: a hidden plot keeps its mesh, so showing it
    /// again is instant, unless the view changed meanwhile).
    pub fn end(&mut self, keep: &BTreeSet<Key>) {
        self.entries.retain(|key, _| self.used.contains(key) || keep.contains(key));
    }

    pub fn entry(&self, key: Key) -> Option<&Entry> {
        self.entries.get(&key)
    }
}
