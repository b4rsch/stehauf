//! Renders the tray icon: a colored disc with the remaining time in a small
//! bitmap font. No graphics library needed.

use crate::core::Phase;

pub const SIZE: usize = 48;

/// 5x7 glyphs, one row per byte, lowest 5 bits used (MSB = left).
fn glyph(c: char) -> Option<[u8; 7]> {
    Some(match c {
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
        '3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        's' => [
            0b00000, 0b00000, 0b01111, 0b10000, 0b01110, 0b00001, 0b11110,
        ],
        // play triangle and check mark
        '▶' => [
            0b10000, 0b11000, 0b11100, 0b11110, 0b11100, 0b11000, 0b10000,
        ],
        '✓' => [
            0b00000, 0b00001, 0b00010, 0b10100, 0b01000, 0b00000, 0b00000,
        ],
        _ => return None,
    })
}

fn color(phase: Phase) -> [u8; 3] {
    match phase {
        Phase::Idle => [0x6b, 0x72, 0x80],
        Phase::Sit => [0x25, 0x63, 0xeb],
        Phase::Stand => [0xd9, 0x77, 0x06],
        Phase::Walk | Phase::Done => [0x16, 0xa3, 0x4a],
    }
}

/// ARGB32 pixels in network byte order, as StatusNotifierItem expects.
pub fn render(phase: Phase, label: &str) -> Vec<u8> {
    let mut px = vec![0u8; SIZE * SIZE * 4];
    let [r, g, b] = color(phase);

    // Disc with a one-pixel antialiased edge.
    let center = SIZE as f64 / 2.0;
    let radius = center - 1.0;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f64 + 0.5 - center;
            let dy = y as f64 + 0.5 - center;
            let coverage = (radius - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            let i = (y * SIZE + x) * 4;
            px[i..i + 4].copy_from_slice(&[(coverage * 255.0) as u8, r, g, b]);
        }
    }

    let glyphs: Vec<[u8; 7]> = label.chars().filter_map(glyph).collect();
    if glyphs.is_empty() {
        return px;
    }
    let scale = match glyphs.len() {
        1 => 4,
        2 => 3,
        _ => 2,
    };
    let gap = scale;
    let width = glyphs.len() * 5 * scale + (glyphs.len() - 1) * gap;
    let height = 7 * scale;
    let x0 = (SIZE - width) / 2;
    let y0 = (SIZE - height) / 2;

    for (n, rows) in glyphs.iter().enumerate() {
        let gx = x0 + n * (5 * scale + gap);
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..5 {
                if bits & (0b10000 >> col) == 0 {
                    continue;
                }
                for sy in 0..scale {
                    for sx in 0..scale {
                        let x = gx + col * scale + sx;
                        let y = y0 + row * scale + sy;
                        let i = (y * SIZE + x) * 4;
                        px[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                    }
                }
            }
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_labels_within_bounds() {
        for label in ["▶", "✓", "40", "1", "59s", "9s"] {
            let px = render(Phase::Sit, label);
            assert_eq!(px.len(), SIZE * SIZE * 4);
            assert!(px.chunks(4).any(|p| p == [255, 255, 255, 255]), "{label}");
        }
    }

    #[test]
    fn corners_are_transparent() {
        let px = render(Phase::Idle, "▶");
        assert_eq!(px[0], 0);
    }
}
