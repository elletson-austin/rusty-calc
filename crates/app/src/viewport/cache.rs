//! GPU meshes, kept between frames and rebuilt only when what they show changes.
//!
//! Each frame the viewport prepares every `DrawItem` of the frame plan. A mesh is rebuilt
//! when its item's `Signature` changes (the plot was edited, or a 2D view panned). Meshes
//! not prepared in a frame are dropped, except those of hidden plots (see `end`).

use std::collections::{BTreeMap, BTreeSet};

use document::ObjectId;
use render::{DrawItem, Key, Label, Signature};

use crate::viewport::gpu::{Gpu, GpuMesh};

pub struct Entry {
    signature: Signature,
    /// `None` when there's nothing to draw.
    pub mesh: Option<GpuMesh>,
    /// The text that came with the mesh.
    pub labels: Vec<Label>,
    /// What the mesh says about how it was drawn (a contour's widened interval), for the
    /// editor to show under the plot's line.
    pub note: Option<String>,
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
        let (mesh, labels, note) = match item.signature.build() {
            None => (None, Vec::new(), None),
            // a mesh can be only labels (a point's dot): nothing to upload then
            Some(mesh) => ((mesh.vertex_count() > 0).then(|| gpu.upload(&mesh)), mesh.labels, mesh.note),
        };
        self.entries.insert(item.key, Entry { signature: item.signature.clone(), mesh, labels, note });
    }

    /// Each plot's note, from the meshes prepared this frame.
    pub fn notes(&self) -> BTreeMap<ObjectId, String> {
        self.entries
            .iter()
            .filter(|(key, _)| self.used.contains(key))
            .filter_map(|(key, entry)| match (key, &entry.note) {
                (Key::Plot(id) | Key::Integral(id), Some(note)) => Some((*id, note.clone())),
                _ => None,
            })
            .collect()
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
