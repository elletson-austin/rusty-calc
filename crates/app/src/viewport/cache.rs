//! GPU meshes, kept between frames and rebuilt only when what they show changes.
//!
//! Each frame the viewport prepares every mesh it draws, with a `Signature` describing
//! what that mesh shows. A mesh is rebuilt when its signature changes (the plot was
//! edited, or a 2D view panned); meshes not prepared in a frame are dropped.

use std::collections::{BTreeMap, BTreeSet};

use document::{ObjectId, Plane, Plot};
use mathcore::Point;
use render::{GridVertex, Mesh, Range, Region};

use crate::viewport::gpu::{Gpu, GpuMesh};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Axes,
    Grid,
    Plot(ObjectId),
}

/// Everything a mesh depends on. Same signature, same mesh.
#[derive(Debug, Clone, PartialEq)]
pub enum Signature {
    Axes,
    Grid { plane: Plane, h_range: Range, v_range: Range },
    Plot { plot: Box<Plot>, region: Region }, // boxed: a plot is much bigger than the other variants
}

/// What a build produced, before it's uploaded.
pub enum Built {
    /// Nothing to draw here (a surface in a 2D view).
    Nothing,
    Mesh(Mesh),
    /// Grid vertices have their own layout.
    Grid(Vec<GridVertex>),
}

pub struct Entry {
    signature: Signature,
    /// `None` when there's nothing to draw.
    pub mesh: Option<GpuMesh>,
    /// Where a plot's label goes in 2D: the last point of its line mesh.
    pub anchor: Option<Point>,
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

    /// Make sure the mesh for `key` is current: rebuilt with `build` if `signature` changed
    /// since it was built. Read it afterwards with `entry`.
    pub fn prepare(&mut self, gpu: &Gpu, key: Key, signature: Signature, build: impl FnOnce() -> Built) {
        self.used.insert(key);
        if self.entries.get(&key).is_some_and(|e| e.signature == signature) {
            return;
        }
        let (mesh, anchor) = match build() {
            Built::Nothing => (None, None),
            Built::Mesh(mesh) => {
                let anchor = match &mesh {
                    Mesh::Lines(vertices) => vertices.last().map(|v| v.position.map(f64::from)),
                    Mesh::Triangles(_) => None,
                };
                (Some(gpu.upload(&mesh)), anchor)
            }
            Built::Grid(vertices) if vertices.is_empty() => (None, None),
            Built::Grid(vertices) => (Some(gpu.upload_grid(&vertices)), None),
        };
        self.entries.insert(key, Entry { signature, mesh, anchor });
    }

    /// End a frame: free the GPU memory of meshes that weren't prepared.
    pub fn end(&mut self) {
        self.entries.retain(|key, _| self.used.contains(key));
    }

    pub fn entry(&self, key: Key) -> Option<&Entry> {
        self.entries.get(&key)
    }
}
