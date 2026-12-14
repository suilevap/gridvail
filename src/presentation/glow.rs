//! Shared bloom and haze for the WebGL and Canvas renderers.
use bevy::prelude::*;

/// Light (linear luminance) under this does not bloom.
const BLOOM_THRESHOLD: f32 = 0.45;
/// How far bloom spreads, in cells either side, and how sharply.
const BLOOM_RADIUS: usize = 3;
const BLOOM_SIGMA: f32 = 1.4;
/// How strongly the glow and the haze add to what is drawn.
const BLOOM_STRENGTH: f32 = 0.7;
const HAZE_STRENGTH: f32 = 0.12;

/// Points along the view ray the haze is gathered from.
const HAZE_STEPS: usize = 8;
/// Steps of the linear to sRGB table: fine enough at the dark end.
const SRGB_STEPS: usize = 4096;

/// Bakes the light in the air for the glow texture from light texels, with
/// room to work in.
pub struct AirBaker {
    /// Bloom before and between the two passes of its blur.
    bright: Vec<Vec3>,
    spread: Vec<Vec3>,
    /// What lights the air: light seen now, squared (bright light far more
    /// than dim).
    lit: Vec<Vec3>,
    /// The baked texels.
    pub air: Vec<u8>,
    /// sRGB byte to linear, and linear (in `SRGB_STEPS` steps) to sRGB.
    linear: [f32; 256],
    srgb: Vec<u8>,
    pub(crate) weights: [f32; BLOOM_RADIUS + 1],
}

impl Default for AirBaker {
    fn default() -> Self {
        let mut linear = [0.0; 256];
        for (byte, value) in linear.iter_mut().enumerate() {
            *value = Color::srgb_u8(byte as u8, 0, 0).to_linear().red;
        }
        let srgb = (0..SRGB_STEPS)
            .map(|step| {
                let value = step as f32 / (SRGB_STEPS - 1) as f32;
                let srgb = Color::linear_rgb(value, 0.0, 0.0).to_srgba().red;
                (srgb * 255.0).round() as u8
            })
            .collect();
        let mut weights = [0.0; BLOOM_RADIUS + 1];
        for (d, weight) in weights.iter_mut().enumerate() {
            *weight = (-((d * d) as f32) / (2.0 * BLOOM_SIGMA * BLOOM_SIGMA)).exp();
        }
        let total = weights[0] + 2.0 * weights[1..].iter().sum::<f32>();
        weights.iter_mut().for_each(|weight| *weight /= total);
        Self {
            bright: Vec::new(),
            spread: Vec::new(),
            lit: Vec::new(),
            air: Vec::new(),
            linear,
            srgb,
            weights,
        }
    }
}

impl AirBaker {
    pub fn resize(&mut self, texels: usize) {
        self.bright = vec![Vec3::ZERO; texels];
        self.spread = vec![Vec3::ZERO; texels];
        self.lit = vec![Vec3::ZERO; texels];
        self.air = vec![0; texels * 4];
    }

    /// Bakes the light in the air above each texel of `texels` (a `size`
    /// grid) into `air`: the light seen now that is bright enough to bloom,
    /// blurred, and the haze, the light the air holds along `haze` from
    /// each cell, averaged.
    pub fn bake(&mut self, texels: &[u8], size: IVec2, haze: Vec2) {
        let (width, height) = (size.x as usize, size.y as usize);
        for (texel, (bright, lit)) in self.bright.iter_mut().zip(&mut self.lit).enumerate() {
            let rgba = &texels[texel * 4..texel * 4 + 4];
            if rgba[3] == 0 {
                *bright = Vec3::ZERO;
                *lit = Vec3::ZERO;
                continue;
            }
            let color = Vec3::new(
                self.linear[rgba[0] as usize],
                self.linear[rgba[1] as usize],
                self.linear[rgba[2] as usize],
            );
            let luminance = color.dot(Vec3::new(0.2126, 0.7152, 0.0722));
            let over = ((luminance - BLOOM_THRESHOLD) / (1.0 - BLOOM_THRESHOLD)).max(0.0);
            *bright = color * over * over;
            *lit = color * color;
        }
        // Across, then down.
        blur(
            &self.bright,
            &mut self.spread,
            width,
            height,
            1,
            &self.weights,
        );
        blur(
            &self.spread,
            &mut self.bright,
            width,
            height,
            width,
            &self.weights,
        );
        // The haze above a cell gathers the light from it toward the viewer,
        // blended between cells as the shaders do.
        let lit_at = |at: Vec2| {
            let corner = at.floor();
            let t = at - corner;
            let texel = |x: i32, y: i32| {
                let inside = x >= 0 && y >= 0 && x < size.x && y < size.y;
                if inside {
                    self.lit[(y * size.x + x) as usize]
                } else {
                    Vec3::ZERO
                }
            };
            let (x, y) = (corner.x as i32, corner.y as i32);
            let top = texel(x, y).lerp(texel(x + 1, y), t.x);
            let bottom = texel(x, y + 1).lerp(texel(x + 1, y + 1), t.x);
            top.lerp(bottom, t.y)
        };
        for y in 0..size.y {
            for x in 0..size.x {
                let texel = (y * size.x + x) as usize;
                let cell = Vec2::new(x as f32, y as f32);
                let mut gathered = Vec3::ZERO;
                for step in 0..HAZE_STEPS {
                    let along = (step as f32 + 0.5) / HAZE_STEPS as f32;
                    gathered += lit_at(cell - haze * along);
                }
                let air = self.bright[texel] * BLOOM_STRENGTH
                    + gathered / HAZE_STEPS as f32 * HAZE_STRENGTH;
                self.air[texel * 4..texel * 4 + 4].copy_from_slice(&[
                    self.srgb[srgb_step(air.x)],
                    self.srgb[srgb_step(air.y)],
                    self.srgb[srgb_step(air.z)],
                    255,
                ]);
            }
        }
    }
}

/// The step of the linear to sRGB table for linear light `value`.
fn srgb_step(value: f32) -> usize {
    (value.clamp(0.0, 1.0) * (SRGB_STEPS - 1) as f32).round() as usize
}

/// One pass of a separable blur over a `width` x `height` grid, along
/// `stride` (1 across, `width` down); off the grid is dark.
pub(crate) fn blur(
    from: &[Vec3],
    to: &mut [Vec3],
    width: usize,
    height: usize,
    stride: usize,
    weights: &[f32],
) {
    let along = if stride == 1 { width } else { height };
    for (texel, out) in to.iter_mut().enumerate() {
        let at = if stride == 1 {
            texel % width
        } else {
            texel / width
        };
        let mut sum = from[texel] * weights[0];
        for (d, &weight) in weights.iter().enumerate().skip(1) {
            if at >= d {
                sum += from[texel - d * stride] * weight;
            }
            if at + d < along {
                sum += from[texel + d * stride] * weight;
            }
        }
        *out = sum;
    }
}
