//! Desenha o "farol": um círculo colorido com borda, com antialias, em RGBA.

use crate::core::session::Light;

pub fn color(l: Light) -> [u8; 3] {
    match l {
        Light::Red => [0xE5, 0x39, 0x35],
        Light::Yellow => [0xFD, 0xC0, 0x2F],
        Light::Green => [0x43, 0xA0, 0x47],
        Light::Off => [0x9E, 0x9E, 0x9E],
    }
}

/// Retorna `size*size*4` bytes RGBA (não pré-multiplicado).
pub fn rgba(size: u32, l: Light) -> Vec<u8> {
    let [r, g, b] = color(l);
    let border = [r / 2, g / 2, b / 2];
    let s = size as f32;
    let c = s / 2.0;
    let outer = s / 2.0 - s * 0.06; // margem
    let ring = (s / 14.0).max(1.0); // espessura da borda
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - c;
            let dy = y as f32 + 0.5 - c;
            let d = (dx * dx + dy * dy).sqrt();
            let alpha = (outer - d + 0.5).clamp(0.0, 1.0);
            // 0 = borda, 1 = miolo
            let t = (outer - ring - d + 0.5).clamp(0.0, 1.0);
            let mix = |a: u8, b: u8| (a as f32 * t + b as f32 * (1.0 - t)).round() as u8;
            out.extend_from_slice(&[
                mix(r, border[0]),
                mix(g, border[1]),
                mix(b, border[2]),
                (alpha * 255.0).round() as u8,
            ]);
        }
    }
    out
}

/// ARGB32 em ordem de rede, formato do StatusNotifierItem.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn argb(size: u32, l: Light) -> Vec<u8> {
    let mut v = rgba(size, l);
    for px in v.chunks_exact_mut(4) {
        px.rotate_right(1); // RGBA -> ARGB
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_transparency() {
        let v = rgba(22, Light::Red);
        assert_eq!(v.len(), 22 * 22 * 4);
        assert_eq!(v[3], 0, "canto transparente");
        let mid = ((11 * 22 + 11) * 4) as usize;
        assert_eq!(&v[mid..mid + 4], &[0xE5, 0x39, 0x35, 255]);
        let a = argb(22, Light::Red);
        assert_eq!(&a[mid..mid + 4], &[255, 0xE5, 0x39, 0x35]);
    }
}
