//! Portable interleaved vertex format shared by the quickstart runtime and the procedural
//! mesh, particle, decal and UI builders (no windowing dependencies).

/// Vertex with position, normal, UV, color, and a material/PBR param field.
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GameVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 3],
    pub pbr: [f32; 4], // metallic, roughness, emission, custom
}

impl GameVertex {
    #[cfg(not(target_arch = "wasm32"))]
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Self>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3,  // position
            1 => Float32x3,  // normal
            2 => Float32x2,  // uv
            3 => Float32x3,  // color
            4 => Float32x4,  // pbr
        ],
    };

    /// Quick constructor for a colored vertex.
    pub fn colored(pos: [f32; 3], normal: [f32; 3], color: [f32; 3]) -> Self {
        Self {
            position: pos,
            normal,
            uv: [0.0, 0.0],
            color,
            pbr: [0.0, 0.5, 0.0, 0.0],
        }
    }

    /// Full constructor for GameVertex.
    pub fn new(pos: [f32; 3], normal: [f32; 3], color: [f32; 3], pbr: [f32; 4]) -> Self {
        Self {
            position: pos,
            normal,
            uv: [0.0, 0.0],
            color,
            pbr,
        }
    }
}
