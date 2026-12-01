//! Metatopia Non-Euclidean Game Engine
//!
//! A game engine that treats space as a manifold with support for
//! curved geometries, portals, and seamless space transitions.

pub mod ai;
pub mod animation;
pub mod assets;
pub mod atmosphere;
#[cfg(feature = "native")]
pub mod audio;
pub mod collision;
pub mod core;
pub mod decals;
pub mod ecs;
pub mod geometry;
pub mod graphics;
pub mod input;
pub mod lighting;
pub mod manifold;
pub mod math;
pub mod net;
pub mod particles;
pub mod photonics;
pub mod physics;
pub mod portal_explorer;
#[cfg(feature = "native")]
pub mod quickstart;
pub mod relativity;
pub mod resources;
pub mod scene;
pub mod scoring;
#[cfg(feature = "native")]
pub mod scripting;
pub mod terrain;
pub mod time;
pub mod ui;
pub mod vertex;
pub mod vr;
pub mod wasm;
#[cfg(feature = "native")]
pub mod window;

// Re-export commonly used types
pub use ai::{
    ActionNode, BehaviorNode, Blackboard, BlackboardValue, ConditionNode, InverterNode, NavGraph, NavNode,
    NodeStatus, SelectorNode, SequenceNode,
};
pub use animation::{
    Bone, EaseFunction, Interpolate, Keyframe, KeyframeTrack, LoopMode, Skeleton, Tween, TwoBoneIk,
};
pub use assets::{LoadedMesh, ModelLoader, SceneDocument, SceneEntityData, SceneEnvironmentData};
pub use atmosphere::{AtmosphereController, TimeOfDay, VolumetricFog};
#[cfg(feature = "native")]
pub use audio::{AttenuationModel, AudioEngine, AudioListener, SpatialAudioEngine, SpatialSoundSource};
pub use collision::{AABB, Collider, CollisionWorld, Ray, RayHit, SphereCollider};
pub use core::{Engine, EngineConfig, GameState};
pub use decals::{Decal, DecalSystem, DecalType};
pub use ecs::{
    Component, Entity, PortalTransitionSystem, Renderable, Transform as EcsTransform, TransformSystem,
    Velocity, World,
};
pub use geometry::ProceduralMesh;
pub use graphics::{
    Camera, Color, NodeConnection, ShaderGraph, ShaderNode, ShaderNodeType, Vertex,
    camera::FPSCameraController,
};
#[cfg(not(target_arch = "wasm32"))]
pub use graphics::{Mesh, RenderContext, Renderer};
pub use input::{GamepadAxis, GamepadButton, InputEvent, InputManager, KeyCode, MouseButton};
pub use lighting::{DirectionalLight, GpuLight, LightManager, PointLight, SpotLight};
pub use math::{Mat4, Transform, Vec2, Vec3};
pub use net::{
    ChannelType, ClientMessage, ClientPrediction, EntityState, NetClient, NetServer, ServerMessage, Snapshot,
    SnapshotBuffer,
};
pub use particles::{EmitterShape, Particle, ParticleEmitter, ParticleSystem};
pub use photonics::{ArchitectureMode, PhotonicsConfig, PhotonicsSimulator, SimMetrics};
pub use physics::{
    BodyType, GravityField, PhysicsCollider, PhysicsWorld, RaycastVehicle, RigidBody, WheelSuspension,
};
pub use relativity::{
    KerrBlackHole, MorrisThorneWormhole, SchwarzschildBlackHole, SchwarzschildRayResult, WormholeState,
};
pub use resources::{AssetLoader, ResourceManager};
pub use scene::{NodeId, SceneGraph, SceneNode};
pub use scoring::{HudData, ScoreEvent, ScoreTracker};
#[cfg(feature = "native")]
pub use scripting::{ScriptEngine, ScriptEntityState};
pub use terrain::{VoxelChunk, VoxelType};
pub use time::{Time, Timer};
pub use ui::{Anchor, DamagePopup, Rect, UiCanvas, UiQuad};
pub use vr::{Eye, StereoCameraRig, StereoMode, VrController, VrHand, VrHeadPose, VrTrackingContext};
pub use wasm::{WasmConfig, WasmExportRunner, WebXrSession};
#[cfg(feature = "native")]
pub use window::{Window, WindowBuilder, WindowEvent};

// Prelude module for easy imports
pub mod prelude {
    pub use crate::ai::{
        ActionNode, BehaviorNode, Blackboard, BlackboardValue, ConditionNode, InverterNode, NavGraph,
        NavNode, NodeStatus, SelectorNode, SequenceNode,
    };
    pub use crate::animation::{
        Bone, EaseFunction, Interpolate, Keyframe, KeyframeTrack, LoopMode, Skeleton, Tween, TwoBoneIk,
    };
    pub use crate::assets::{LoadedMesh, ModelLoader, SceneDocument, SceneEntityData, SceneEnvironmentData};
    pub use crate::atmosphere::{AtmosphereController, TimeOfDay, VolumetricFog};
    #[cfg(feature = "native")]
    pub use crate::audio::{
        AttenuationModel, AudioEngine, AudioListener, SpatialAudioEngine, SpatialSoundSource,
    };
    pub use crate::collision::{AABB, Collider, CollisionWorld, Ray, RayHit, SphereCollider};
    pub use crate::core::{Engine, EngineConfig, GameState};
    pub use crate::decals::{Decal, DecalSystem, DecalType};
    pub use crate::ecs::{
        Component, Entity, PortalTransitionSystem, Renderable, Transform as EcsTransform, TransformSystem,
        Velocity, World,
    };
    pub use crate::geometry::ProceduralMesh;
    pub use crate::graphics::{
        Camera, Color, NodeConnection, ShaderGraph, ShaderNode, ShaderNodeType, Vertex,
        camera::FPSCameraController,
    };
    #[cfg(not(target_arch = "wasm32"))]
    pub use crate::graphics::{Mesh, RenderContext, Renderer};
    pub use crate::input::{GamepadAxis, GamepadButton, InputEvent, InputManager, KeyCode, MouseButton};
    pub use crate::lighting::{DirectionalLight, GpuLight, LightManager, PointLight, SpotLight};
    pub use crate::manifold::{
        Chart, ChartId, ChristoffelSymbols, Geodesic, GeodesicParticle, GeodesicParticleSwarm, GeometryType,
        Manifold, ManifoldPosition, ManifoldRay, ManifoldRayHit, ManifoldRayTrace, ManifoldRaycaster,
        MetricTensor, Portal, PortalBenchmarkMetrics, PortalId, PortalShape,
    };
    pub use crate::math::{Mat4, Transform, Vec2, Vec3};
    pub use crate::net::{
        ChannelType, ClientMessage, ClientPrediction, EntityState, NetClient, NetServer, ServerMessage,
        Snapshot, SnapshotBuffer,
    };
    pub use crate::particles::{EmitterShape, Particle, ParticleEmitter, ParticleSystem};
    pub use crate::photonics::{ArchitectureMode, PhotonicsConfig, PhotonicsSimulator, SimMetrics};
    pub use crate::physics::{
        BodyType, GravityField, PhysicsCollider, PhysicsWorld, RaycastVehicle, RigidBody, WheelSuspension,
    };
    pub use crate::relativity::{
        KerrBlackHole, MorrisThorneWormhole, SchwarzschildBlackHole, SchwarzschildRayResult, WormholeState,
    };
    pub use crate::resources::{AssetLoader, ResourceManager};
    pub use crate::scene::{NodeId, SceneGraph, SceneNode};
    pub use crate::scoring::{HudData, ScoreEvent, ScoreTracker};
    #[cfg(feature = "native")]
    pub use crate::scripting::{ScriptEngine, ScriptEntityState};
    pub use crate::terrain::{VoxelChunk, VoxelType};
    pub use crate::time::{Time, Timer};
    pub use crate::ui::{Anchor, DamagePopup, Rect, UiCanvas, UiQuad};
    pub use crate::vr::{
        Eye, StereoCameraRig, StereoMode, VrController, VrHand, VrHeadPose, VrTrackingContext,
    };
    pub use crate::wasm::{WasmConfig, WasmExportRunner, WebXrSession};
    #[cfg(feature = "native")]
    pub use crate::window::{Window, WindowBuilder, WindowEvent};
    pub use cgmath::{Point3, Quaternion, Vector3};
}
pub use manifold::geodesic::GeodesicRay;
pub use manifold::{
    Chart, ChartId, ChristoffelSymbols, Geodesic, GeodesicParticle, GeodesicParticleSwarm, GeodesicPath,
    GeometryType, LocalCoordinate, Manifold, ManifoldOrientation, ManifoldPosition, ManifoldRay,
    ManifoldRayHit, ManifoldRayTrace, ManifoldRaycaster, Metric, MetricTensor, Portal,
    PortalBenchmarkMetrics, PortalBounds, PortalId, PortalShape,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifold_creation() {
        let manifold = Manifold::new();
        assert_eq!(manifold.charts().len(), 1);
    }

    #[test]
    fn geodesic_computation() {
        use cgmath::Point3;
        let metric = Metric::from_geometry(GeometryType::Euclidean);
        let path = Geodesic::compute(
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 1.0, 0.0),
            &metric,
            10,
        );
        assert_eq!(path.points.len(), 11);
    }
}
