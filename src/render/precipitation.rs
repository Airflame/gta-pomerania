//! Falling rain and snow around the camera: the particles on the GPU (moved and shaped by
//! `precipitation.vert`) and what the weather asks to draw of them.

use super::mesh::MeshVertex;
use macroquad::prelude::Vec3;

/// Most raindrops (or snowflakes) drawn at once.
pub const MAX_PRECIPITATION_PARTICLES: usize = 14000;

/// Rain or snow falling in a box around the camera (see `Renderer::draw_precipitation`).
pub struct Precipitation {
    /// how many of the particles to draw (up to `MAX_PRECIPITATION_PARTICLES`)
    pub count: usize,
    /// flakes (round, fluttering) rather than drops (streaks)
    pub snow: bool,
    /// the box, m
    pub box_size: Vec3,
    /// where the particles are in the box (they fall and the camera moves), fractions of it
    pub shift: [f32; 3],
    /// seconds, for the flutter of the flakes
    pub time: f32,
    /// how far a drop moves relative to the camera while the frame is exposed (the streak), m
    pub streak: Vec3,
    /// rgb and opacity
    pub color: [f32; 4],
}

/// Seed of the particles' random numbers (any non-zero value).
const PARTICLE_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
/// The uv of a particle's corners: x across it (-1..1), y along it from the head (0) to the tail (1).
const PARTICLE_CORNER_UVS: [[f32; 2]; 4] = [[-1.0, 0.0], [1.0, 0.0], [1.0, 1.0], [-1.0, 1.0]];

/// The particles: quads at random places in the unit box, with three random numbers of their own
/// in the colour. The same every run.
pub(super) fn particle_quads() -> (Vec<MeshVertex>, Vec<u32>) {
    let mut state = PARTICLE_SEED;
    let mut random = move || {
        // xorshift64
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        // the top 24 bits as a fraction 0..1
        (state >> 40) as f32 / (1u64 << 24) as f32
    };
    let mut vertices = Vec::with_capacity(MAX_PRECIPITATION_PARTICLES * 4);
    let mut indices = Vec::with_capacity(MAX_PRECIPITATION_PARTICLES * 6);
    for particle in 0..MAX_PRECIPITATION_PARTICLES as u32 {
        let position = [random(), random(), random()];
        let color = [(random() * 255.0) as u8, (random() * 255.0) as u8, (random() * 255.0) as u8, 0];
        for uv in PARTICLE_CORNER_UVS {
            vertices.push(MeshVertex { position, color, uv });
        }
        let first = particle * 4;
        indices.extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    (vertices, indices)
}
