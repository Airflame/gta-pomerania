//! What the goods of each kind look like.

use super::plan::Goods;
use super::Color;

/// How the goods of a kind look.
pub(super) struct Range {
    /// the sizes of their packs, from and to, m
    pub widths: (f32, f32),
    pub heights: (f32, f32),
    pub colors: &'static [Color],
    /// how many shelves they stand on
    pub shelves: usize,
    /// the word over them, where their racks have a sign
    pub word: &'static str,
}

pub(super) fn range(goods: Goods) -> Range {
    match goods {
        Goods::Drinks => Range {
            widths: (0.06, 0.085),
            heights: (0.17, 0.32),
            colors: &[[196, 32, 38], [30, 122, 62], [240, 150, 30], [40, 88, 168], [238, 238, 232], [122, 74, 36], [242, 214, 60], [26, 28, 34], [120, 190, 210], [206, 70, 130]],
            shelves: 5,
            word: "ZIMNE NAPOJE",
        },
        Goods::Chilled => Range {
            widths: (0.1, 0.2),
            heights: (0.07, 0.17),
            colors: &[[240, 240, 234], [226, 190, 120], [86, 150, 70], [210, 60, 50], [60, 120, 190], [248, 224, 120], [236, 150, 160], [150, 96, 56]],
            shelves: 5,
            word: "NA SZYBKO",
        },
        Goods::Bread => Range {
            widths: (0.12, 0.24),
            heights: (0.08, 0.14),
            colors: &[[196, 138, 74], [170, 108, 54], [218, 170, 102], [142, 88, 46], [226, 190, 130]],
            shelves: 4,
            word: "PIECZYWO",
        },
        Goods::Snacks => Range {
            widths: (0.11, 0.19),
            heights: (0.16, 0.26),
            colors: &[[236, 176, 24], [206, 40, 40], [40, 130, 70], [50, 80, 160], [240, 110, 30], [120, 50, 120], [30, 30, 34], [240, 228, 200]],
            shelves: 4,
            word: "",
        },
        Goods::Sweets => Range {
            widths: (0.07, 0.16),
            heights: (0.07, 0.17),
            colors: &[[120, 70, 160], [206, 40, 50], [232, 190, 60], [90, 50, 30], [240, 130, 170], [50, 110, 190], [240, 236, 226], [60, 160, 110]],
            shelves: 5,
            word: "",
        },
        Goods::Household => Range {
            widths: (0.07, 0.18),
            heights: (0.12, 0.25),
            colors: &[[230, 234, 238], [60, 120, 200], [90, 180, 160], [240, 200, 70], [200, 60, 80], [150, 110, 190], [90, 160, 60]],
            shelves: 4,
            word: "",
        },
    }
}
