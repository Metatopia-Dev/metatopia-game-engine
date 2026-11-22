//! Asset Pipeline & Scene Persistence Subsystem
//!
//! Provides JSON/binary scene loading and 3D mesh format parsing.

pub mod gltf_loader;
pub mod scene_io;

pub use gltf_loader::{LoadedMesh, ModelLoader};
pub use scene_io::{SceneDocument, SceneEntityData, SceneEnvironmentData};
