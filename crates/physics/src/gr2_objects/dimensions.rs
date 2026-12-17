// Measured envelopes and documented RR collision reconstructions. See docs/FORMATS.md.
use super::{Bounds, Spec, Style, paint_styles};

// The source large house uses a MeshCollider. Its recorded AABB cannot retain
// the recesses beside the porch, so reconstruct the RR house outline in metres.
// Upper roof surfaces remain box approximations, as on the small house.
const LARGE_HOUSE_PARTS: &[Bounds] = &[
    Bounds {
        min: [-2.55, -4., -7.],
        max: [2.55, 5.99921, 7.],
    },
    Bounds {
        min: [-4.62, -4., -2.2],
        max: [-2.55, 5.15, 2.2],
    },
    Bounds {
        min: [-5., 4.05, -2.2],
        max: [-4.62, 5.15, 2.2],
    },
    Bounds {
        min: [-5.4, 0., -1.21],
        max: [-4.62, 0.13, 1.21],
    },
    Bounds {
        min: [-5.01, 0.13, -1.21],
        max: [-4.62, 0.26, 1.21],
    },
];
pub const SPECS: &[Spec] = &[
    Spec {
        source: 10,
        name: "Concrete barrier",
        styles: &paint_styles(
            super::BARRIER,
            Bounds {
                min: [-0.37, -0.4, -3.0],
                max: [0.37, 1.2, 3.0],
            },
            Bounds {
                min: [-0.4, -0.8, -3.15],
                max: [0.4, 1.2, 3.15],
            },
        ),
    },
    Spec {
        source: 11,
        name: "Tyre barrier",
        styles: &paint_styles(
            super::SOFT,
            Bounds {
                min: [-0.86694, -0.4, -2.93841],
                max: [0.86694, 1.2, 2.93841],
            },
            Bounds {
                min: [-0.86694, -0.4, -2.93841],
                max: [0.86694, 1.2, 2.93841],
            },
        ),
    },
    Spec {
        source: 12,
        name: "Armco barrier",
        styles: &paint_styles(
            super::BARRIER,
            Bounds {
                min: [-0.2, -0.4, -3.0],
                max: [0.06, 1.2, 3.0],
            },
            Bounds {
                min: [-0.27, -0.4, -3.1],
                max: [0.13, 1.2, 3.1],
            },
        ),
    },
    Spec {
        source: 18,
        name: "Short hedge",
        styles: &paint_styles(
            super::GREEN,
            Bounds {
                min: [-1.2, -0.3, -1.3],
                max: [1.2, 1.3, 1.3],
            },
            Bounds {
                min: [-0.8, -0.2, -1.0],
                max: [0.8, 1.2, 1.0],
            },
        ),
    },
    Spec {
        source: 35,
        name: "Cactus",
        styles: &paint_styles(
            super::GREEN,
            Bounds {
                min: [-1.07933, -0.4, -1.46091],
                max: [1.51367, 5.13, 1.72918],
            },
            Bounds {
                min: [-1.0, -0.61, -1.0],
                max: [1.0, 5.2, 1.0],
            },
        ),
    },
    Spec {
        source: 44,
        name: "Sunk tyre",
        styles: &paint_styles(
            super::TYRE,
            Bounds {
                min: [-0.24, -1.20016, -0.86016],
                max: [0.24, 0.52016, 0.86016],
            },
            Bounds {
                // Bounds of GR1's radius-0.7 spherical contact at the terrain anchor.
                min: [-0.7; 3],
                max: [0.7; 3],
            },
        ),
    },
    Spec {
        source: 47,
        name: "Medium rock",
        styles: &paint_styles(
            super::STONE,
            Bounds {
                min: [-1.73628, -0.49997, -1.45005],
                max: [1.4944, 2.83988, 1.38928],
            },
            Bounds {
                min: [-1.81062, -0.46535, -1.73254],
                max: [1.58938, 2.93465, 1.66746],
            },
        ),
    },
    Spec {
        source: 48,
        name: "Large rock",
        styles: &paint_styles(
            super::STONE,
            Bounds {
                min: [-2.34392, -0.46038, -2.18611],
                max: [2.51655, 1.76917, 2.20138],
            },
            Bounds {
                min: [-2.5, -2.0, -2.23309],
                max: [2.7, 1.9, 2.26691],
            },
        ),
    },
    Spec {
        source: 49,
        name: "Extra large rock",
        styles: &paint_styles(
            super::STONE,
            Bounds {
                min: [-4.14098, -0.56563, -2.75603],
                max: [3.71497, 4.50657, 3.22709],
            },
            Bounds {
                min: [-4.14814, -1.5, -2.5788],
                max: [3.85186, 4.5, 3.4212],
            },
        ),
    },
    Spec {
        source: 80,
        name: "Container",
        styles: &paint_styles(
            super::CONTAINER,
            Bounds {
                min: [-1.4975, -0.0, -3.01307],
                max: [1.4975, 3.18741, 3.01307],
            },
            Bounds {
                min: [-1.5, 0.0, -3.0],
                max: [1.5, 3.2, 3.0],
            },
        ),
    },
    Spec {
        source: 105,
        name: "Parked car",
        styles: &paint_styles(
            super::VEHICLE,
            Bounds {
                min: [-1.11175, -0.04, -1.99048],
                max: [1.11175, 1.53465, 2.03578],
            },
            Bounds {
                min: [-0.925, 0.035, -2.01313],
                max: [0.925, 1.505, 2.01313],
            },
        ),
    },
    Spec {
        source: 106,
        name: "Trailer",
        styles: &paint_styles(
            super::VEHICLE,
            Bounds {
                min: [-1.57, -0.04, -6.155],
                max: [1.57, 3.80418, 6.15379],
            },
            Bounds {
                min: [-1.275, -0.04, -6.15379],
                max: [1.275, 3.80418, 6.155],
            },
        ),
    },
    Spec {
        source: 107,
        name: "Truck",
        styles: &paint_styles(
            super::VEHICLE,
            Bounds {
                min: [-1.57, -0.04, -2.64617],
                max: [1.57, 3.59, 2.64617],
            },
            Bounds {
                min: [-1.175, -0.005, -2.64617],
                max: [1.175, 3.215, 2.64617],
            },
        ),
    },
    Spec {
        source: 108,
        name: "Van",
        styles: &paint_styles(
            super::VEHICLE,
            Bounds {
                min: [-1.26288, -0.04, -2.25],
                max: [1.26288, 2.1467, 2.25],
            },
            Bounds {
                min: [-1.0, -0.04, -2.25],
                max: [1.0, 2.1467, 2.25],
            },
        ),
    },
    Spec {
        source: 13,
        name: "Roadside Armco",
        styles: &paint_styles(
            super::BARRIER,
            Bounds {
                min: [-0.2, -0.4, -3.0],
                max: [0.06, 0.9, 3.0],
            },
            Bounds {
                min: [-0.27, -0.4, -3.1],
                max: [0.13, 0.9, 3.1],
            },
        ),
    },
    Spec {
        source: 19,
        name: "Armco with fence",
        styles: &paint_styles(
            super::BARRIER,
            Bounds {
                min: [-0.3, -0.4, -3.0],
                max: [0.26928, 4.0, 3.0],
            },
            Bounds {
                min: [-0.35, -0.4, -3.15],
                max: [0.35, 4.0, 3.15],
            },
        ),
    },
    Spec {
        source: 20,
        name: "Concrete wall with fence",
        styles: &paint_styles(
            super::BARRIER,
            Bounds {
                min: [-0.37, -0.4, -3.0],
                max: [0.37, 4.0, 3.0],
            },
            Bounds {
                min: [-0.4, -0.8, -3.15],
                max: [0.4, 4.0, 3.15],
            },
        ),
    },
    Spec {
        source: 21,
        name: "Upright round hay bale",
        styles: &[
            Style {
                name: "Straw",
                paint: super::Paint::Straw,
                visual: Bounds {
                    min: [-1.30878, 0.0, -1.30878],
                    max: [1.30878, 2.25, 1.30878],
                },
                collision: Bounds {
                    min: [-1.2, 0.0, -1.2],
                    max: [1.2, 2.4, 1.2],
                },
                parts: &[],
            },
            Style {
                name: "White wrap",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-1.33678, 0.0, -1.33678],
                    max: [1.33678, 2.25, 1.33678],
                },
                collision: Bounds {
                    min: [-1.2, 0.0, -1.2],
                    max: [1.2, 2.4, 1.2],
                },
                parts: &[],
            },
            Style {
                name: "Black wrap",
                paint: super::Paint::Black,
                visual: Bounds {
                    min: [-1.33678, 0.0, -1.33678],
                    max: [1.33678, 2.25, 1.33678],
                },
                collision: Bounds {
                    min: [-1.2, 0.0, -1.2],
                    max: [1.2, 2.4, 1.2],
                },
                parts: &[],
            },
        ],
    },
    Spec {
        source: 22,
        name: "Sideways round hay bale",
        styles: &[
            Style {
                name: "Straw",
                paint: super::Paint::Straw,
                visual: Bounds {
                    min: [-1.31145, -0.18343, -1.18583],
                    max: [1.31145, 2.43343, 1.18583],
                },
                collision: Bounds {
                    min: [-1.2, 0.0, -1.2],
                    max: [1.2, 2.4, 1.2],
                },
                parts: &[],
            },
            Style {
                name: "White wrap",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-1.33678, -0.21178, -1.125],
                    max: [1.33678, 2.46178, 1.125],
                },
                collision: Bounds {
                    min: [-1.2, 0.0, -1.2],
                    max: [1.2, 2.4, 1.2],
                },
                parts: &[],
            },
            Style {
                name: "Black wrap",
                paint: super::Paint::Black,
                visual: Bounds {
                    min: [-1.33678, -0.21178, -1.125],
                    max: [1.33678, 2.46178, 1.125],
                },
                collision: Bounds {
                    min: [-1.2, 0.0, -1.2],
                    max: [1.2, 2.4, 1.2],
                },
                parts: &[],
            },
        ],
    },
    Spec {
        source: 23,
        name: "Chain-link fence",
        styles: &paint_styles(
            super::METAL,
            Bounds {
                min: [-0.06928, -0.4, -2.95],
                max: [0.06928, 4.0, 2.94],
            },
            Bounds {
                min: [-0.05, -0.4, -2.95],
                max: [0.05, 4.0, 2.95],
            },
        ),
    },
    Spec {
        source: 50,
        name: "Traffic bollard",
        styles: &paint_styles(
            super::BOLLARD,
            Bounds {
                min: [-0.43298, -0.2, -0.49996],
                max: [0.43298, 2.0, 0.49996],
            },
            Bounds {
                min: [-0.49996, -0.72996, -0.49996],
                max: [0.49996, 2.01, 0.49996],
            },
        ),
    },
    Spec {
        source: 15,
        name: "Wooden gate",
        styles: &[Style {
            name: "Default",
            paint: super::Paint::Wood,
            visual: Bounds {
                min: [-0.12483, -0.5, -2.34584],
                max: [0.12483, 1.6, 0.14],
            },
            collision: Bounds {
                min: [-0.2, -0.5, -2.33],
                max: [0.12886, 1.6, 0.23],
            },
            parts: &[Bounds {
                min: [-0.2, -0.5, -2.33],
                max: [0.12886, 1.6, 0.23],
            }],
        }],
    },
    Spec {
        source: 30,
        name: "Palm tree",
        styles: &[
            Style {
                name: "Large",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-5.46782, -0.5, -5.11952],
                    max: [5.68623, 11.55505, 5.86411],
                },
                collision: Bounds {
                    min: [-0.82118, -1.16798, -0.82118],
                    max: [0.82118, 9.59202, 0.82118],
                },
                parts: &[Bounds {
                    min: [-0.82118, -1.16798, -0.82118],
                    max: [0.82118, 9.59202, 0.82118],
                }],
            },
            Style {
                name: "Stump",
                paint: super::Paint::Wood,
                visual: Bounds {
                    min: [-0.59128, -0.3825, -0.59128],
                    max: [0.59128, 1.85027, 0.59128],
                },
                collision: Bounds {
                    min: [-0.5, -0.5, -0.5],
                    max: [0.5, 1.6, 0.5],
                },
                parts: &[Bounds {
                    min: [-0.5, -0.5, -0.5],
                    max: [0.5, 1.6, 0.5],
                }],
            },
            Style {
                name: "Medium",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-4.22832, -0.405, -4.06752],
                    max: [3.90467, 8.50336, 3.91536],
                },
                collision: Bounds {
                    min: [-0.55, -0.65, -0.55],
                    max: [0.55, 6.65, 0.55],
                },
                parts: &[Bounds {
                    min: [-0.55, -0.65, -0.55],
                    max: [0.55, 6.65, 0.55],
                }],
            },
            Style {
                name: "Small",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-2.7552, -0.3159, -3.13951],
                    max: [3.16525, 5.88533, 2.98921],
                },
                collision: Bounds {
                    min: [-0.45, -0.6, -0.45],
                    max: [0.45, 4.6, 0.45],
                },
                parts: &[Bounds {
                    min: [-0.45, -0.6, -0.45],
                    max: [0.45, 4.6, 0.45],
                }],
            },
        ],
    },
    Spec {
        source: 31,
        name: "Fir tree",
        styles: &[
            Style {
                name: "Large",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-3.81171, -0.5, -3.65162],
                    max: [3.65121, 10.02707, 3.58166],
                },
                collision: Bounds {
                    min: [-1.2, -0.92, -1.2],
                    max: [1.2, 10.08, 1.2],
                },
                parts: &[Bounds {
                    min: [-1.2, -0.92, -1.2],
                    max: [1.2, 10.08, 1.2],
                }],
            },
            Style {
                name: "Stump",
                paint: super::Paint::Wood,
                visual: Bounds {
                    min: [-0.5, -0.5, -0.5],
                    max: [0.5, 1.47832, 0.5],
                },
                collision: Bounds {
                    min: [-0.45, -0.45, -0.45],
                    max: [0.45, 1.25, 0.45],
                },
                parts: &[Bounds {
                    min: [-0.45, -0.45, -0.45],
                    max: [0.45, 1.25, 0.45],
                }],
            },
            Style {
                name: "Medium",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-2.85879, -0.375, -2.73871],
                    max: [2.73841, 7.5203, 2.68624],
                },
                collision: Bounds {
                    min: [-0.9, -0.7, -0.9],
                    max: [0.9, 7.6, 0.9],
                },
                parts: &[Bounds {
                    min: [-0.9, -0.7, -0.9],
                    max: [0.9, 7.6, 0.9],
                }],
            },
            Style {
                name: "Small",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-1.90586, -0.25, -1.82581],
                    max: [1.82561, 5.01353, 1.79083],
                },
                collision: Bounds {
                    min: [-0.6, -0.45, -0.6],
                    max: [0.6, 5.05, 0.6],
                },
                parts: &[Bounds {
                    min: [-0.6, -0.45, -0.6],
                    max: [0.6, 5.05, 0.6],
                }],
            },
            Style {
                name: "Snow large",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-3.81171, -0.5, -3.65162],
                    max: [3.65121, 10.02707, 3.58166],
                },
                collision: Bounds {
                    min: [-1.2, -0.92, -1.2],
                    max: [1.2, 10.08, 1.2],
                },
                parts: &[Bounds {
                    min: [-1.2, -0.92, -1.2],
                    max: [1.2, 10.08, 1.2],
                }],
            },
            Style {
                name: "Snow medium",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-2.85879, -0.375, -2.73871],
                    max: [2.73841, 7.5203, 2.68624],
                },
                collision: Bounds {
                    min: [-0.9, -0.7, -0.9],
                    max: [0.9, 7.6, 0.9],
                },
                parts: &[Bounds {
                    min: [-0.9, -0.7, -0.9],
                    max: [0.9, 7.6, 0.9],
                }],
            },
            Style {
                name: "Snow small",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-1.90586, -0.25, -1.82581],
                    max: [1.82561, 5.01353, 1.79083],
                },
                collision: Bounds {
                    min: [-0.6, -0.45, -0.6],
                    max: [0.6, 5.05, 0.6],
                },
                parts: &[Bounds {
                    min: [-0.6, -0.45, -0.6],
                    max: [0.6, 5.05, 0.6],
                }],
            },
        ],
    },
    Spec {
        source: 32,
        name: "Birch tree",
        styles: &[
            Style {
                name: "Large",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-3.86898, -0.5, -4.8855],
                    max: [4.54793, 11.92246, 4.87941],
                },
                collision: Bounds {
                    min: [-0.5, -1.06665, -0.5],
                    max: [0.5, 10.88335, 0.5],
                },
                parts: &[Bounds {
                    min: [-0.5, -1.06665, -0.5],
                    max: [0.5, 10.88335, 0.5],
                }],
            },
            Style {
                name: "Stump",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-0.40387, -0.5, -0.40388],
                    max: [0.40387, 1.18537, 0.40388],
                },
                collision: Bounds {
                    min: [-0.38, -0.38, -0.38],
                    max: [0.38, 1.02, 0.38],
                },
                parts: &[Bounds {
                    min: [-0.38, -0.38, -0.38],
                    max: [0.38, 1.02, 0.38],
                }],
            },
            Style {
                name: "Medium",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-3.55621, -0.375, -3.9829],
                    max: [3.818, 9.16863, 3.98878],
                },
                collision: Bounds {
                    min: [-0.3, -0.9, -0.3],
                    max: [0.3, 7.9, 0.3],
                },
                parts: &[Bounds {
                    min: [-0.3, -0.9, -0.3],
                    max: [0.3, 7.9, 0.3],
                }],
            },
            Style {
                name: "Small",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-2.08515, -0.25, -2.21718],
                    max: [2.05066, 6.10081, 2.34567],
                },
                collision: Bounds {
                    min: [-0.22, -0.5, -0.22],
                    max: [0.22, 4.9, 0.22],
                },
                parts: &[Bounds {
                    min: [-0.22, -0.5, -0.22],
                    max: [0.22, 4.9, 0.22],
                }],
            },
            Style {
                name: "Snow large",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-3.44097, -0.5, -5.46677],
                    max: [4.7189, 12.25681, 5.12707],
                },
                collision: Bounds {
                    min: [-0.5, -0.97, -0.5],
                    max: [0.5, 10.03, 0.5],
                },
                parts: &[Bounds {
                    min: [-0.5, -0.97, -0.5],
                    max: [0.5, 10.03, 0.5],
                }],
            },
            Style {
                name: "Snow medium",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-3.84746, -0.375, -3.92384],
                    max: [3.62589, 8.91387, 3.89117],
                },
                collision: Bounds {
                    min: [-0.3, -0.72, -0.3],
                    max: [0.3, 7.54, 0.3],
                },
                parts: &[Bounds {
                    min: [-0.3, -0.72, -0.3],
                    max: [0.3, 7.54, 0.3],
                }],
            },
            Style {
                name: "Snow small",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-2.35742, -0.25, -1.95285],
                    max: [1.90905, 6.32305, 2.36356],
                },
                collision: Bounds {
                    min: [-0.22, -0.51, -0.22],
                    max: [0.22, 4.77, 0.22],
                },
                parts: &[Bounds {
                    min: [-0.22, -0.51, -0.22],
                    max: [0.22, 4.77, 0.22],
                }],
            },
        ],
    },
    Spec {
        source: 33,
        name: "Pine tree",
        styles: &[
            Style {
                name: "Large",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-3.01303, -0.5, -3.03681],
                    max: [3.15235, 13.72616, 3.31899],
                },
                collision: Bounds {
                    min: [-0.5, -0.9, -0.5],
                    max: [0.5, 13.1, 0.5],
                },
                parts: &[Bounds {
                    min: [-0.5, -0.9, -0.5],
                    max: [0.5, 13.1, 0.5],
                }],
            },
            Style {
                name: "Stump",
                paint: super::Paint::Wood,
                visual: Bounds {
                    min: [-0.5, -0.5, -0.5],
                    max: [0.5, 1.47832, 0.5],
                },
                collision: Bounds {
                    min: [-0.45, -0.455, -0.45],
                    max: [0.45, 1.295, 0.45],
                },
                parts: &[Bounds {
                    min: [-0.45, -0.455, -0.45],
                    max: [0.45, 1.295, 0.45],
                }],
            },
            Style {
                name: "Medium",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-2.41042, -0.375, -2.38541],
                    max: [2.34651, 10.29462, 2.29321],
                },
                collision: Bounds {
                    min: [-0.35, -0.5, -0.35],
                    max: [0.35, 9.8, 0.35],
                },
                parts: &[Bounds {
                    min: [-0.35, -0.5, -0.35],
                    max: [0.35, 9.8, 0.35],
                }],
            },
            Style {
                name: "Small",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-1.43326, -0.25, -1.50651],
                    max: [1.49088, 6.86308, 1.46657],
                },
                collision: Bounds {
                    min: [-0.25, -0.625, -0.25],
                    max: [0.25, 6.525, 0.25],
                },
                parts: &[Bounds {
                    min: [-0.25, -0.625, -0.25],
                    max: [0.25, 6.525, 0.25],
                }],
            },
            Style {
                name: "Snow large",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-3.01303, -0.5, -3.03681],
                    max: [3.15235, 13.72616, 3.31899],
                },
                collision: Bounds {
                    min: [-0.5, -0.9, -0.5],
                    max: [0.5, 13.1, 0.5],
                },
                parts: &[Bounds {
                    min: [-0.5, -0.9, -0.5],
                    max: [0.5, 13.1, 0.5],
                }],
            },
            Style {
                name: "Snow medium",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-2.41042, -0.375, -2.38541],
                    max: [2.34651, 10.29462, 2.29321],
                },
                collision: Bounds {
                    min: [-0.35, -0.5, -0.35],
                    max: [0.35, 9.8, 0.35],
                },
                parts: &[Bounds {
                    min: [-0.35, -0.5, -0.35],
                    max: [0.35, 9.8, 0.35],
                }],
            },
            Style {
                name: "Snow small",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-1.43326, -0.25, -1.50651],
                    max: [1.49088, 6.86308, 1.46657],
                },
                collision: Bounds {
                    min: [-0.25, -0.625, -0.25],
                    max: [0.25, 6.525, 0.25],
                },
                parts: &[Bounds {
                    min: [-0.25, -0.625, -0.25],
                    max: [0.25, 6.525, 0.25],
                }],
            },
        ],
    },
    Spec {
        source: 34,
        name: "Bush",
        styles: &[
            Style {
                name: "Large",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-4.17677, -1.90513, -4.17189],
                    max: [4.0701, 5.90324, 3.98982],
                },
                collision: Bounds {
                    min: [-2.0, -3.5, -2.0],
                    max: [2.0, 0.5, 2.0],
                },
                parts: &[Bounds {
                    min: [-2.0, -3.5, -2.0],
                    max: [2.0, 0.5, 2.0],
                }],
            },
            Style {
                name: "Medium",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-3.1173, -1.5234, -3.03335],
                    max: [3.13242, 4.65101, 3.22782],
                },
                collision: Bounds {
                    min: [-2.0, -3.5, -2.0],
                    max: [2.0, 0.5, 2.0],
                },
                parts: &[Bounds {
                    min: [-2.0, -3.5, -2.0],
                    max: [2.0, 0.5, 2.0],
                }],
            },
            Style {
                name: "Small",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-2.13834, -1.05419, -2.21891],
                    max: [2.22777, 3.09604, 2.06179],
                },
                collision: Bounds {
                    min: [-2.0, -3.6, -2.0],
                    max: [2.0, 0.4, 2.0],
                },
                parts: &[Bounds {
                    min: [-2.0, -3.6, -2.0],
                    max: [2.0, 0.4, 2.0],
                }],
            },
            Style {
                name: "Snow large",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-4.17677, -1.90513, -4.17189],
                    max: [4.0701, 5.90324, 3.98982],
                },
                collision: Bounds {
                    min: [-2.0, -3.5, -2.0],
                    max: [2.0, 0.5, 2.0],
                },
                parts: &[Bounds {
                    min: [-2.0, -3.5, -2.0],
                    max: [2.0, 0.5, 2.0],
                }],
            },
            Style {
                name: "Snow medium",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-3.1173, -1.5234, -3.03335],
                    max: [3.13242, 4.65101, 3.22782],
                },
                collision: Bounds {
                    min: [-2.0, -3.5, -2.0],
                    max: [2.0, 0.5, 2.0],
                },
                parts: &[Bounds {
                    min: [-2.0, -3.5, -2.0],
                    max: [2.0, 0.5, 2.0],
                }],
            },
            Style {
                name: "Snow small",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-2.13834, -1.05419, -2.21891],
                    max: [2.22777, 3.09604, 2.06179],
                },
                collision: Bounds {
                    min: [-2.0, -3.6, -2.0],
                    max: [2.0, 0.4, 2.0],
                },
                parts: &[Bounds {
                    min: [-2.0, -3.6, -2.0],
                    max: [2.0, 0.4, 2.0],
                }],
            },
        ],
    },
    Spec {
        source: 36,
        name: "Dead tree",
        styles: &[
            Style {
                name: "Large",
                paint: super::Paint::Wood,
                visual: Bounds {
                    min: [-1.78189, -0.5, -2.63257],
                    max: [2.21311, 8.96346, 2.90596],
                },
                collision: Bounds {
                    min: [-0.35, -0.525, -0.35],
                    max: [0.35, 8.505, 0.35],
                },
                parts: &[Bounds {
                    min: [-0.35, -0.525, -0.35],
                    max: [0.35, 8.505, 0.35],
                }],
            },
            Style {
                name: "Stump",
                paint: super::Paint::Wood,
                visual: Bounds {
                    min: [-0.50622, -0.5, -0.50653],
                    max: [0.5055, 1.08761, 0.50519],
                },
                collision: Bounds {
                    min: [-0.39, -0.56, -0.39],
                    max: [0.39, 1.28, 0.39],
                },
                parts: &[Bounds {
                    min: [-0.39, -0.56, -0.39],
                    max: [0.39, 1.28, 0.39],
                }],
            },
            Style {
                name: "Medium",
                paint: super::Paint::Wood,
                visual: Bounds {
                    min: [-1.00856, -0.375, -1.66258],
                    max: [1.33641, 6.79779, 1.38907],
                },
                collision: Bounds {
                    min: [-0.25, -0.4, -0.25],
                    max: [0.25, 6.4, 0.25],
                },
                parts: &[Bounds {
                    min: [-0.25, -0.4, -0.25],
                    max: [0.25, 6.4, 0.25],
                }],
            },
            Style {
                name: "Small",
                paint: super::Paint::Wood,
                visual: Bounds {
                    min: [-0.89094, -0.25, -1.31628],
                    max: [1.10655, 4.33747, 1.45298],
                },
                collision: Bounds {
                    min: [-0.17, -0.3, -0.17],
                    max: [0.17, 4.2, 0.17],
                },
                parts: &[Bounds {
                    min: [-0.17, -0.3, -0.17],
                    max: [0.17, 4.2, 0.17],
                }],
            },
        ],
    },
    Spec {
        source: 37,
        name: "Cherry blossom tree",
        styles: &[
            Style {
                name: "Pink large",
                paint: super::Paint::Pink,
                visual: Bounds {
                    min: [-4.41097, -0.7868, -6.22102],
                    max: [4.76776, 11.4087, 7.47042],
                },
                collision: Bounds {
                    min: [-0.5, -1.03527, -0.57388],
                    max: [0.5, 8.07527, 1.13388],
                },
                parts: &[Bounds {
                    min: [-0.5, -1.03527, -0.57388],
                    max: [0.5, 8.07527, 1.13388],
                }],
            },
            Style {
                name: "Stump",
                paint: super::Paint::Wood,
                visual: Bounds {
                    min: [-0.56798, -0.6, -0.56798],
                    max: [0.56798, 1.27669, 0.56798],
                },
                collision: Bounds {
                    min: [-0.48, -0.475, -0.455],
                    max: [0.48, 1.075, 0.505],
                },
                parts: &[Bounds {
                    min: [-0.48, -0.475, -0.455],
                    max: [0.48, 1.075, 0.505],
                }],
            },
            Style {
                name: "Pink medium",
                paint: super::Paint::Pink,
                visual: Bounds {
                    min: [-3.37309, -0.6, -5.45335],
                    max: [3.85777, 8.67985, 5.30876],
                },
                collision: Bounds {
                    min: [-0.38, -0.77429, -0.39677],
                    max: [0.38, 6.09429, 0.89677],
                },
                parts: &[Bounds {
                    min: [-0.38, -0.77429, -0.39677],
                    max: [0.38, 6.09429, 0.89677],
                }],
            },
            Style {
                name: "Pink small",
                paint: super::Paint::Pink,
                visual: Bounds {
                    min: [-2.86453, -0.44633, -3.53296],
                    max: [2.89163, 5.91486, 3.8157],
                },
                collision: Bounds {
                    min: [-0.25, -0.50519, -0.29582],
                    max: [0.25, 3.69119, 0.52982],
                },
                parts: &[Bounds {
                    min: [-0.25, -0.50519, -0.29582],
                    max: [0.25, 3.69119, 0.52982],
                }],
            },
            Style {
                name: "White large",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-4.41097, -0.7868, -6.22102],
                    max: [4.76776, 11.4087, 7.47042],
                },
                collision: Bounds {
                    min: [-0.5, -1.03527, -0.57388],
                    max: [0.5, 8.07527, 1.13388],
                },
                parts: &[Bounds {
                    min: [-0.5, -1.03527, -0.57388],
                    max: [0.5, 8.07527, 1.13388],
                }],
            },
            Style {
                name: "White medium",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-3.37309, -0.6, -5.45335],
                    max: [3.85777, 8.67985, 5.30876],
                },
                collision: Bounds {
                    min: [-0.38, -0.77429, -0.39677],
                    max: [0.38, 6.09429, 0.89677],
                },
                parts: &[Bounds {
                    min: [-0.38, -0.77429, -0.39677],
                    max: [0.38, 6.09429, 0.89677],
                }],
            },
            Style {
                name: "White small",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-2.86453, -0.44633, -3.53296],
                    max: [2.89163, 5.91486, 3.8157],
                },
                collision: Bounds {
                    min: [-0.25, -0.50519, -0.29582],
                    max: [0.25, 3.69119, 0.52982],
                },
                parts: &[Bounds {
                    min: [-0.25, -0.50519, -0.29582],
                    max: [0.25, 3.69119, 0.52982],
                }],
            },
        ],
    },
    Spec {
        source: 51,
        name: "Flagpole",
        styles: &[
            Style {
                name: "Finnish",
                paint: super::Paint::Blue,
                visual: Bounds {
                    min: [-0.46765, -0.4, -3.78],
                    max: [0.46765, 11.08, 0.54],
                },
                collision: Bounds {
                    min: [-0.5, -0.55, -0.5],
                    max: [0.5, 11.2, 0.5],
                },
                parts: &[
                    Bounds {
                        min: [-0.18, 0.0, -0.18],
                        max: [0.18, 11.2, 0.18],
                    },
                    Bounds {
                        min: [-0.5, -0.55, -0.5],
                        max: [0.5, 0.45, 0.5],
                    },
                ],
            },
            Style {
                name: "Chequered",
                paint: super::Paint::Black,
                visual: Bounds {
                    min: [-0.46765, -0.4, -3.78],
                    max: [0.46765, 11.08, 0.54],
                },
                collision: Bounds {
                    min: [-0.5, -0.55, -0.5],
                    max: [0.5, 11.2, 0.5],
                },
                parts: &[
                    Bounds {
                        min: [-0.18, 0.0, -0.18],
                        max: [0.18, 11.2, 0.18],
                    },
                    Bounds {
                        min: [-0.5, -0.55, -0.5],
                        max: [0.5, 0.45, 0.5],
                    },
                ],
            },
            Style {
                name: "Red",
                paint: super::Paint::Red,
                visual: Bounds {
                    min: [-0.46765, -0.4, -3.78],
                    max: [0.46765, 11.08, 0.54],
                },
                collision: Bounds {
                    min: [-0.5, -0.55, -0.5],
                    max: [0.5, 11.2, 0.5],
                },
                parts: &[
                    Bounds {
                        min: [-0.18, 0.0, -0.18],
                        max: [0.18, 11.2, 0.18],
                    },
                    Bounds {
                        min: [-0.5, -0.55, -0.5],
                        max: [0.5, 0.45, 0.5],
                    },
                ],
            },
            Style {
                name: "Orange",
                paint: super::Paint::Orange,
                visual: Bounds {
                    min: [-0.46765, -0.4, -3.78],
                    max: [0.46765, 11.08, 0.54],
                },
                collision: Bounds {
                    min: [-0.5, -0.55, -0.5],
                    max: [0.5, 11.2, 0.5],
                },
                parts: &[
                    Bounds {
                        min: [-0.18, 0.0, -0.18],
                        max: [0.18, 11.2, 0.18],
                    },
                    Bounds {
                        min: [-0.5, -0.55, -0.5],
                        max: [0.5, 0.45, 0.5],
                    },
                ],
            },
            Style {
                name: "Yellow",
                paint: super::Paint::Yellow,
                visual: Bounds {
                    min: [-0.46765, -0.4, -3.78],
                    max: [0.46765, 11.08, 0.54],
                },
                collision: Bounds {
                    min: [-0.5, -0.55, -0.5],
                    max: [0.5, 11.2, 0.5],
                },
                parts: &[
                    Bounds {
                        min: [-0.18, 0.0, -0.18],
                        max: [0.18, 11.2, 0.18],
                    },
                    Bounds {
                        min: [-0.5, -0.55, -0.5],
                        max: [0.5, 0.45, 0.5],
                    },
                ],
            },
            Style {
                name: "Green",
                paint: super::Paint::Green,
                visual: Bounds {
                    min: [-0.46765, -0.4, -3.78],
                    max: [0.46765, 11.08, 0.54],
                },
                collision: Bounds {
                    min: [-0.5, -0.55, -0.5],
                    max: [0.5, 11.2, 0.5],
                },
                parts: &[
                    Bounds {
                        min: [-0.18, 0.0, -0.18],
                        max: [0.18, 11.2, 0.18],
                    },
                    Bounds {
                        min: [-0.5, -0.55, -0.5],
                        max: [0.5, 0.45, 0.5],
                    },
                ],
            },
            Style {
                name: "Blue",
                paint: super::Paint::Blue,
                visual: Bounds {
                    min: [-0.46765, -0.4, -3.78],
                    max: [0.46765, 11.08, 0.54],
                },
                collision: Bounds {
                    min: [-0.5, -0.55, -0.5],
                    max: [0.5, 11.2, 0.5],
                },
                parts: &[
                    Bounds {
                        min: [-0.18, 0.0, -0.18],
                        max: [0.18, 11.2, 0.18],
                    },
                    Bounds {
                        min: [-0.5, -0.55, -0.5],
                        max: [0.5, 0.45, 0.5],
                    },
                ],
            },
            Style {
                name: "Purple",
                paint: super::Paint::Purple,
                visual: Bounds {
                    min: [-0.46765, -0.4, -3.78],
                    max: [0.46765, 11.08, 0.54],
                },
                collision: Bounds {
                    min: [-0.5, -0.55, -0.5],
                    max: [0.5, 11.2, 0.5],
                },
                parts: &[
                    Bounds {
                        min: [-0.18, 0.0, -0.18],
                        max: [0.18, 11.2, 0.18],
                    },
                    Bounds {
                        min: [-0.5, -0.55, -0.5],
                        max: [0.5, 0.45, 0.5],
                    },
                ],
            },
            Style {
                name: "Black",
                paint: super::Paint::Black,
                visual: Bounds {
                    min: [-0.46765, -0.4, -3.78],
                    max: [0.46765, 11.08, 0.54],
                },
                collision: Bounds {
                    min: [-0.5, -0.55, -0.5],
                    max: [0.5, 11.2, 0.5],
                },
                parts: &[
                    Bounds {
                        min: [-0.18, 0.0, -0.18],
                        max: [0.18, 11.2, 0.18],
                    },
                    Bounds {
                        min: [-0.5, -0.55, -0.5],
                        max: [0.5, 0.45, 0.5],
                    },
                ],
            },
            Style {
                name: "White",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-0.46765, -0.4, -3.78],
                    max: [0.46765, 11.08, 0.54],
                },
                collision: Bounds {
                    min: [-0.5, -0.55, -0.5],
                    max: [0.5, 11.2, 0.5],
                },
                parts: &[
                    Bounds {
                        min: [-0.18, 0.0, -0.18],
                        max: [0.18, 11.2, 0.18],
                    },
                    Bounds {
                        min: [-0.5, -0.55, -0.5],
                        max: [0.5, 0.45, 0.5],
                    },
                ],
            },
        ],
    },
    Spec {
        source: 70,
        name: "Office block",
        styles: &[
            Style {
                name: "Facade A",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-6.0, -22.0, -6.0],
                    max: [6.0, 20.0, 6.0],
                },
                collision: Bounds {
                    min: [-6.0, -21.53197, -6.0],
                    max: [6.0, 20.0, 6.0],
                },
                parts: &[Bounds {
                    min: [-6.0, -21.53197, -6.0],
                    max: [6.0, 20.0, 6.0],
                }],
            },
            Style {
                name: "Facade B",
                paint: super::Paint::Straw,
                visual: Bounds {
                    min: [-6.0, -22.0, -6.0],
                    max: [6.0, 20.0, 6.0],
                },
                collision: Bounds {
                    min: [-6.0, -21.53197, -6.0],
                    max: [6.0, 20.0, 6.0],
                },
                parts: &[Bounds {
                    min: [-6.0, -21.53197, -6.0],
                    max: [6.0, 20.0, 6.0],
                }],
            },
        ],
    },
    Spec {
        source: 71,
        name: "Narrow office block",
        styles: &[
            Style {
                name: "Facade A",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-3.0, -22.0, -3.0],
                    max: [3.0, 13.87212, 3.0],
                },
                collision: Bounds {
                    min: [-3.0, -21.53197, -3.0],
                    max: [3.0, 13.93244, 3.0],
                },
                parts: &[Bounds {
                    min: [-3.0, -21.53197, -3.0],
                    max: [3.0, 13.93244, 3.0],
                }],
            },
            Style {
                name: "Facade B",
                paint: super::Paint::Straw,
                visual: Bounds {
                    min: [-3.0, -22.049, -3.0],
                    max: [3.0, 13.9, 3.0],
                },
                collision: Bounds {
                    min: [-3.0, -21.53197, -3.0],
                    max: [3.0, 13.93244, 3.0],
                },
                parts: &[Bounds {
                    min: [-3.0, -21.53197, -3.0],
                    max: [3.0, 13.93244, 3.0],
                }],
            },
        ],
    },
    Spec {
        source: 72,
        name: "Short office block",
        styles: &[
            Style {
                name: "Facade A",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-6.0, -22.0, -6.0],
                    max: [6.0, 10.80818, 6.0],
                },
                collision: Bounds {
                    min: [-6.0, -21.53197, -6.0],
                    max: [6.0, 10.80818, 6.0],
                },
                parts: &[Bounds {
                    min: [-6.0, -21.53197, -6.0],
                    max: [6.0, 10.80818, 6.0],
                }],
            },
            Style {
                name: "Facade B",
                paint: super::Paint::Straw,
                visual: Bounds {
                    min: [-6.0, -22.0, -6.0],
                    max: [6.0, 10.80818, 6.0],
                },
                collision: Bounds {
                    min: [-6.0, -21.53197, -6.0],
                    max: [6.0, 10.80818, 6.0],
                },
                parts: &[Bounds {
                    min: [-6.0, -21.53197, -6.0],
                    max: [6.0, 10.80818, 6.0],
                }],
            },
        ],
    },
    Spec {
        source: 73,
        name: "Booth",
        styles: &[Style {
            name: "Default",
            paint: super::Paint::White,
            visual: Bounds {
                min: [-2.49303, -20.00154, -2.49303],
                max: [2.49303, 4.9, 2.49303],
            },
            collision: Bounds {
                min: [-2.0, -20.00154, -2.0],
                max: [2.0, 4.9, 2.0],
            },
            parts: &[Bounds {
                min: [-2.0, -20.00154, -2.0],
                max: [2.0, 4.9, 2.0],
            }],
        }],
    },
    Spec {
        source: 74,
        name: "House",
        styles: &[
            Style {
                name: "Red",
                paint: super::Paint::Red,
                visual: Bounds {
                    min: [-4.0554, -4.0, -4.61352],
                    max: [2.93, 5.99921, 4.61352],
                },
                collision: Bounds {
                    min: [-4.03, -0.455, -4.5],
                    max: [2.91158, 5.98739, 4.5],
                },
                parts: &[
                    Bounds {
                        min: [-2.55, -0.45, -4.5],
                        max: [2.55, 4.05, 4.5],
                    },
                    Bounds {
                        min: [-4.03, -0.455, -1.1],
                        max: [-2.03, 4.295, 1.1],
                    },
                    Bounds {
                        min: [-1.11158, 2.39261, -4.5],
                        max: [2.91158, 5.98739, 4.5],
                    },
                    Bounds {
                        min: [-2.91158, 2.39261, -4.5],
                        max: [1.11158, 5.98739, 4.5],
                    },
                ],
            },
            Style {
                name: "Blue",
                paint: super::Paint::Blue,
                visual: Bounds {
                    min: [-4.0554, -4.0, -4.61352],
                    max: [2.93, 5.99921, 4.61352],
                },
                collision: Bounds {
                    min: [-4.03, -0.455, -4.5],
                    max: [2.91158, 5.98739, 4.5],
                },
                parts: &[
                    Bounds {
                        min: [-2.55, -0.45, -4.5],
                        max: [2.55, 4.05, 4.5],
                    },
                    Bounds {
                        min: [-4.03, -0.455, -1.1],
                        max: [-2.03, 4.295, 1.1],
                    },
                    Bounds {
                        min: [-1.11158, 2.39261, -4.5],
                        max: [2.91158, 5.98739, 4.5],
                    },
                    Bounds {
                        min: [-2.91158, 2.39261, -4.5],
                        max: [1.11158, 5.98739, 4.5],
                    },
                ],
            },
            Style {
                name: "Yellow",
                paint: super::Paint::Yellow,
                visual: Bounds {
                    min: [-4.0554, -4.0, -4.61352],
                    max: [2.93, 5.99921, 4.61352],
                },
                collision: Bounds {
                    min: [-4.03, -0.455, -4.5],
                    max: [2.91158, 5.98739, 4.5],
                },
                parts: &[
                    Bounds {
                        min: [-2.55, -0.45, -4.5],
                        max: [2.55, 4.05, 4.5],
                    },
                    Bounds {
                        min: [-4.03, -0.455, -1.1],
                        max: [-2.03, 4.295, 1.1],
                    },
                    Bounds {
                        min: [-1.11158, 2.39261, -4.5],
                        max: [2.91158, 5.98739, 4.5],
                    },
                    Bounds {
                        min: [-2.91158, 2.39261, -4.5],
                        max: [1.11158, 5.98739, 4.5],
                    },
                ],
            },
            Style {
                name: "Grey",
                paint: super::Paint::Grey,
                visual: Bounds {
                    min: [-4.0554, -4.0, -4.61352],
                    max: [2.93, 5.99921, 4.61352],
                },
                collision: Bounds {
                    min: [-4.03, -0.455, -4.5],
                    max: [2.91158, 5.98739, 4.5],
                },
                parts: &[
                    Bounds {
                        min: [-2.55, -0.45, -4.5],
                        max: [2.55, 4.05, 4.5],
                    },
                    Bounds {
                        min: [-4.03, -0.455, -1.1],
                        max: [-2.03, 4.295, 1.1],
                    },
                    Bounds {
                        min: [-1.11158, 2.39261, -4.5],
                        max: [2.91158, 5.98739, 4.5],
                    },
                    Bounds {
                        min: [-2.91158, 2.39261, -4.5],
                        max: [1.11158, 5.98739, 4.5],
                    },
                ],
            },
        ],
    },
    Spec {
        source: 77,
        name: "Stand",
        styles: &[
            Style {
                name: "Open",
                paint: super::Paint::Blue,
                visual: Bounds {
                    min: [-5.0, -22.0, -8.1817],
                    max: [5.0, 8.01251, 8.1817],
                },
                collision: Bounds {
                    min: [-5.0, -22.0, -8.1817],
                    max: [5.0, 8.01251, 8.1817],
                },
                parts: &[Bounds {
                    min: [-5.0, -22.0, -8.1817],
                    max: [5.0, 8.01251, 8.1817],
                }],
            },
            Style {
                name: "Covered",
                paint: super::Paint::Blue,
                visual: Bounds {
                    min: [-5.0, -22.0, -8.1817],
                    max: [5.0, 10.71035, 8.1817],
                },
                collision: Bounds {
                    min: [-5.0, -22.0, -8.1817],
                    max: [5.0, 10.71035, 8.1817],
                },
                parts: &[Bounds {
                    min: [-5.0, -22.0, -8.1817],
                    max: [5.0, 10.71035, 8.1817],
                }],
            },
        ],
    },
    Spec {
        source: 79,
        name: "Round office block",
        styles: &[
            Style {
                name: "Facade A",
                paint: super::Paint::White,
                visual: Bounds {
                    min: [-8.5, -21.53197, -8.5],
                    max: [8.5, 20.0, 8.5],
                },
                collision: Bounds {
                    min: [-8.5, -21.53197, -8.5],
                    max: [8.5, 20.0, 8.5],
                },
                parts: &[Bounds {
                    min: [-8.5, -21.53197, -8.5],
                    max: [8.5, 20.0, 8.5],
                }],
            },
            Style {
                name: "Facade B",
                paint: super::Paint::Straw,
                visual: Bounds {
                    min: [-8.5, -21.53197, -8.5],
                    max: [8.5, 20.0, 8.5],
                },
                collision: Bounds {
                    min: [-8.5, -21.53197, -8.5],
                    max: [8.5, 20.0, 8.5],
                },
                parts: &[Bounds {
                    min: [-8.5, -21.53197, -8.5],
                    max: [8.5, 20.0, 8.5],
                }],
            },
        ],
    },
    Spec {
        source: 81,
        name: "Round booth",
        styles: &[Style {
            name: "Default",
            paint: super::Paint::White,
            visual: Bounds {
                min: [-3.52565, -20.0, -3.52565],
                max: [3.52565, 4.9, 3.52565],
            },
            collision: Bounds {
                min: [-2.92821, -20.0, -2.92821],
                max: [2.92821, 4.9, 2.92821],
            },
            parts: &[Bounds {
                min: [-2.92821, -20.0, -2.92821],
                max: [2.92821, 4.9, 2.92821],
            }],
        }],
    },
    Spec {
        source: 82,
        name: "Large house",
        styles: &[
            Style {
                name: "Red",
                paint: super::Paint::Red,
                visual: Bounds {
                    min: [-5.4, -4.0, -7.11352],
                    max: [2.93, 5.99921, 7.11352],
                },
                collision: Bounds {
                    min: [-5.4, -4.0, -7.0],
                    max: [2.55, 5.99921, 7.0],
                },
                parts: LARGE_HOUSE_PARTS,
            },
            Style {
                name: "Blue",
                paint: super::Paint::Blue,
                visual: Bounds {
                    min: [-5.4, -4.0, -7.11352],
                    max: [2.93, 5.99921, 7.11352],
                },
                collision: Bounds {
                    min: [-5.4, -4.0, -7.0],
                    max: [2.55, 5.99921, 7.0],
                },
                parts: LARGE_HOUSE_PARTS,
            },
            Style {
                name: "Yellow",
                paint: super::Paint::Yellow,
                visual: Bounds {
                    min: [-5.4, -4.0, -7.11352],
                    max: [2.93, 5.99921, 7.11352],
                },
                collision: Bounds {
                    min: [-5.4, -4.0, -7.0],
                    max: [2.55, 5.99921, 7.0],
                },
                parts: LARGE_HOUSE_PARTS,
            },
            Style {
                name: "Grey",
                paint: super::Paint::Grey,
                visual: Bounds {
                    min: [-5.4, -4.0, -7.11352],
                    max: [2.93, 5.99921, 7.11352],
                },
                collision: Bounds {
                    min: [-5.4, -4.0, -7.0],
                    max: [2.55, 5.99921, 7.0],
                },
                parts: LARGE_HOUSE_PARTS,
            },
        ],
    },
    Spec {
        source: 83,
        name: "Small stand",
        styles: &[Style {
            name: "Default",
            paint: super::Paint::Blue,
            visual: Bounds {
                min: [-1.91824, -22.0, -3.93],
                max: [2.05085, 2.77071, 3.93],
            },
            collision: Bounds {
                min: [-1.89697, -22.0, -4.2],
                max: [2.01085, 3.17859, 4.2],
            },
            parts: &[Bounds {
                min: [-1.89697, -22.0, -4.2],
                max: [2.01085, 3.17859, 4.2],
            }],
        }],
    },
    Spec {
        source: 93,
        name: "Gantry",
        styles: &[
            Style {
                name: "Standard",
                paint: super::Paint::Grey,
                visual: Bounds {
                    min: [-1.0, -0.5, -9.6],
                    max: [1.0, 12.2, 9.6],
                },
                collision: Bounds {
                    min: [-0.8, -0.5, -9.79],
                    max: [0.8, 12.2, 9.79],
                },
                parts: &[
                    Bounds {
                        min: [-0.6, -0.5, -9.79],
                        max: [0.6, 12.2, -8.59],
                    },
                    Bounds {
                        min: [-0.6, -0.5, 8.59],
                        max: [0.6, 12.2, 9.79],
                    },
                    Bounds {
                        min: [-0.8, 7.93, -9.6],
                        max: [0.8, 12.03, 9.6],
                    },
                ],
            },
            Style {
                name: "Wide",
                paint: super::Paint::Grey,
                visual: Bounds {
                    min: [-1.0, -0.5, -10.9],
                    max: [1.0, 12.2, 10.9],
                },
                collision: Bounds {
                    min: [-0.8, -0.5, -11.1],
                    max: [0.8, 12.2, 11.1],
                },
                parts: &[
                    Bounds {
                        min: [-0.6, -0.5, -11.1],
                        max: [0.6, 12.2, -9.9],
                    },
                    Bounds {
                        min: [-0.6, -0.5, 9.9],
                        max: [0.6, 12.2, 11.1],
                    },
                    Bounds {
                        min: [-0.8, 7.93, -10.9],
                        max: [0.8, 12.03, 10.9],
                    },
                ],
            },
            Style {
                name: "Extra wide",
                paint: super::Paint::Grey,
                visual: Bounds {
                    min: [-1.0, -0.5, -12.4],
                    max: [1.0, 12.2, 12.4],
                },
                collision: Bounds {
                    min: [-0.8, -0.5, -12.6],
                    max: [0.8, 12.2, 12.6],
                },
                parts: &[
                    Bounds {
                        min: [-0.6, -0.5, -12.6],
                        max: [0.6, 12.2, -11.4],
                    },
                    Bounds {
                        min: [-0.6, -0.5, 11.4],
                        max: [0.6, 12.2, 12.6],
                    },
                    Bounds {
                        min: [-0.8, 7.93, -12.4],
                        max: [0.8, 12.03, 12.4],
                    },
                ],
            },
        ],
    },
    Spec {
        source: 104,
        name: "Log",
        styles: &[
            Style {
                name: "Single log",
                paint: super::Paint::Wood,
                visual: Bounds {
                    min: [-0.29618, 0.0563, -2.87631],
                    max: [0.31513, 0.64866, 2.87631],
                },
                collision: Bounds {
                    min: [-0.34, 0.01, -2.95],
                    max: [0.34, 0.69, 2.95],
                },
                parts: &[Bounds {
                    min: [-0.34, 0.01, -2.95],
                    max: [0.34, 0.69, 2.95],
                }],
            },
            Style {
                name: "Log pile",
                paint: super::Paint::Wood,
                visual: Bounds {
                    min: [-1.52313, -0.01586, -2.93251],
                    max: [1.54728, 2.45044, 2.91506],
                },
                collision: Bounds {
                    min: [-1.53, -0.01, -2.95],
                    max: [1.53, 1.85, 2.95],
                },
                parts: &[
                    Bounds {
                        min: [-0.88, 0.09, -2.95],
                        max: [0.88, 1.85, 2.95],
                    },
                    Bounds {
                        min: [-1.53, -0.01, -2.95],
                        max: [-0.67, 0.85, 2.95],
                    },
                    Bounds {
                        min: [0.67, -0.01, -2.95],
                        max: [1.53, 0.85, 2.95],
                    },
                ],
            },
        ],
    },
    Spec {
        source: 40,
        name: "Traffic sign",
        styles: &[
            Style {
                name: "Warning",
                paint: super::Red,
                visual: Bounds {
                    min: [-0.10335, -0.2, -0.67501],
                    max: [0.06566, 3.04889, 0.67501],
                },
                collision: Bounds {
                    min: [-0.08282, -0.03822, -0.06],
                    max: [0.03718, 3.03899, 0.06],
                },
                parts: &[Bounds {
                    min: [-0.08282, -0.03822, -0.06],
                    max: [0.03718, 3.03899, 0.06],
                }],
            },
            Style {
                name: "Direction",
                paint: super::Blue,
                visual: Bounds {
                    min: [-0.07, -0.2, -0.7975],
                    max: [0.07, 3.04889, 0.7975],
                },
                collision: Bounds {
                    min: [-0.08282, -0.03822, -0.06],
                    max: [0.03718, 3.03899, 0.06],
                },
                parts: &[Bounds {
                    min: [-0.08282, -0.03822, -0.06],
                    max: [0.03718, 3.03899, 0.06],
                }],
            },
            Style {
                name: "Restriction",
                paint: super::Red,
                visual: Bounds {
                    min: [-0.10335, -0.2, -0.62379],
                    max: [0.06566, 3.04889, 0.62379],
                },
                collision: Bounds {
                    min: [-0.08282, -0.03822, -0.06],
                    max: [0.03718, 3.03899, 0.06],
                },
                parts: &[Bounds {
                    min: [-0.08282, -0.03822, -0.06],
                    max: [0.03718, 3.03899, 0.06],
                }],
            },
            Style {
                name: "No entry",
                paint: super::Red,
                visual: Bounds {
                    min: [-0.10335, -0.2, -0.62379],
                    max: [0.06566, 3.04889, 0.62379],
                },
                collision: Bounds {
                    min: [-0.08282, -0.03822, -0.06],
                    max: [0.03718, 3.03899, 0.06],
                },
                parts: &[Bounds {
                    min: [-0.08282, -0.03822, -0.06],
                    max: [0.03718, 3.03899, 0.06],
                }],
            },
        ],
    },
    Spec {
        source: 46,
        name: "Road cone",
        styles: &[
            Style {
                name: "Orange",
                paint: super::Orange,
                visual: Bounds {
                    min: [-0.48, -0.0, -0.48],
                    max: [0.48, 1.19763, 0.48],
                },
                collision: Bounds {
                    min: [-0.48, 0.0, -0.48],
                    max: [0.48, 1.19763, 0.48],
                },
                parts: &[Bounds {
                    min: [-0.48, 0.0, -0.48],
                    max: [0.48, 1.19763, 0.48],
                }],
            },
            Style {
                name: "White",
                paint: super::White,
                visual: Bounds {
                    min: [-0.48, -0.0, -0.48],
                    max: [0.48, 1.19763, 0.48],
                },
                collision: Bounds {
                    min: [-0.48, 0.0, -0.48],
                    max: [0.48, 1.19763, 0.48],
                },
                parts: &[Bounds {
                    min: [-0.48, 0.0, -0.48],
                    max: [0.48, 1.19763, 0.48],
                }],
            },
            Style {
                name: "Green",
                paint: super::Green,
                visual: Bounds {
                    min: [-0.48, -0.0, -0.48],
                    max: [0.48, 1.19763, 0.48],
                },
                collision: Bounds {
                    min: [-0.48, 0.0, -0.48],
                    max: [0.48, 1.19763, 0.48],
                },
                parts: &[Bounds {
                    min: [-0.48, 0.0, -0.48],
                    max: [0.48, 1.19763, 0.48],
                }],
            },
            Style {
                name: "Blue",
                paint: super::Blue,
                visual: Bounds {
                    min: [-0.48, -0.0, -0.48],
                    max: [0.48, 1.19763, 0.48],
                },
                collision: Bounds {
                    min: [-0.48, 0.0, -0.48],
                    max: [0.48, 1.19763, 0.48],
                },
                parts: &[Bounds {
                    min: [-0.48, 0.0, -0.48],
                    max: [0.48, 1.19763, 0.48],
                }],
            },
        ],
    },
    Spec {
        source: 90,
        name: "Humped bridge",
        styles: &[
            Style {
                name: "Standard",
                paint: super::Grey,
                visual: Bounds {
                    min: [-6.0, -18.5, -18.0],
                    max: [6.0, 5.27755, 18.0],
                },
                collision: Bounds {
                    min: [-6.0, -18.5, -18.0],
                    max: [6.0, 5.27755, 18.0],
                },
                parts: &[
                    Bounds {
                        min: [-5.2, -0.8, -17.0],
                        max: [5.2, 4.0, 17.0],
                    },
                    Bounds {
                        min: [-5.8, -18.5, 6.9],
                        max: [5.8, 3.1, 8.7],
                    },
                    Bounds {
                        min: [-5.8, -18.5, -8.7],
                        max: [5.8, 3.1, -6.9],
                    },
                    Bounds {
                        min: [-6.0, -0.8, -18.0],
                        max: [6.0, 5.27755, 18.0],
                    },
                ],
            },
            Style {
                name: "Wide",
                paint: super::Grey,
                visual: Bounds {
                    min: [-7.3, -18.5, -18.0],
                    max: [7.3, 5.27755, 18.0],
                },
                collision: Bounds {
                    min: [-7.3, -18.5, -18.0],
                    max: [7.3, 5.27755, 18.0],
                },
                parts: &[
                    Bounds {
                        min: [-6.5, -0.8, -17.0],
                        max: [6.5, 4.0, 17.0],
                    },
                    Bounds {
                        min: [-7.1, -18.5, 6.9],
                        max: [7.1, 3.1, 8.7],
                    },
                    Bounds {
                        min: [-7.1, -18.5, -8.7],
                        max: [7.1, 3.1, -6.9],
                    },
                    Bounds {
                        min: [-7.3, -0.8, -18.0],
                        max: [7.3, 5.27755, 18.0],
                    },
                ],
            },
            Style {
                name: "Extra wide",
                paint: super::Grey,
                visual: Bounds {
                    min: [-8.8, -18.5, -18.0],
                    max: [8.8, 5.27755, 18.0],
                },
                collision: Bounds {
                    min: [-8.8, -18.5, -18.0],
                    max: [8.8, 5.27755, 18.0],
                },
                parts: &[
                    Bounds {
                        min: [-8.0, -0.8, -17.0],
                        max: [8.0, 4.0, 17.0],
                    },
                    Bounds {
                        min: [-8.6, -18.5, 6.9],
                        max: [8.6, 3.1, 8.7],
                    },
                    Bounds {
                        min: [-8.6, -18.5, -8.7],
                        max: [8.6, 3.1, -6.9],
                    },
                    Bounds {
                        min: [-8.8, -0.8, -18.0],
                        max: [8.8, 5.27755, 18.0],
                    },
                ],
            },
        ],
    },
    Spec {
        source: 91,
        name: "Flat bridge",
        styles: &[
            Style {
                name: "Standard",
                paint: super::Grey,
                visual: Bounds {
                    min: [-6.0, -18.5, -18.0],
                    max: [6.0, 1.17755, 18.0],
                },
                collision: Bounds {
                    min: [-6.0, -18.5, -18.0],
                    max: [6.0, 1.17755, 18.0],
                },
                parts: &[
                    Bounds {
                        min: [-5.2, -0.8, -17.0],
                        max: [5.2, 0.02, 17.0],
                    },
                    Bounds {
                        min: [-5.8, -18.5, 6.9],
                        max: [5.8, -0.3, 8.7],
                    },
                    Bounds {
                        min: [-5.8, -18.5, -8.7],
                        max: [5.8, -0.3, -6.9],
                    },
                    Bounds {
                        min: [-6.0, -1.2, -18.0],
                        max: [6.0, 1.17755, 18.0],
                    },
                ],
            },
            Style {
                name: "Wide",
                paint: super::Grey,
                visual: Bounds {
                    min: [-7.3, -18.5, -18.0],
                    max: [7.3, 1.17755, 18.0],
                },
                collision: Bounds {
                    min: [-7.3, -18.5, -18.0],
                    max: [7.3, 1.17755, 18.0],
                },
                parts: &[
                    Bounds {
                        min: [-6.5, -0.8, -17.0],
                        max: [6.5, 0.02, 17.0],
                    },
                    Bounds {
                        min: [-7.1, -18.5, 6.90001],
                        max: [7.1, -0.3, 8.70002],
                    },
                    Bounds {
                        min: [-7.1, -18.5, -8.70002],
                        max: [7.1, -0.3, -6.90001],
                    },
                    Bounds {
                        min: [-7.3, -1.2, -18.0],
                        max: [7.3, 1.17755, 18.0],
                    },
                ],
            },
            Style {
                name: "Extra wide",
                paint: super::Grey,
                visual: Bounds {
                    min: [-8.8, -18.5, -18.0],
                    max: [8.8, 1.17755, 18.0],
                },
                collision: Bounds {
                    min: [-8.8, -18.5, -18.0],
                    max: [8.8, 1.17755, 18.0],
                },
                parts: &[
                    Bounds {
                        min: [-8.0, -0.8, -17.0],
                        max: [8.0, 0.02, 17.0],
                    },
                    Bounds {
                        min: [-8.6, -18.5, 6.90001],
                        max: [8.6, -0.3, 8.70002],
                    },
                    Bounds {
                        min: [-8.6, -18.5, -8.70002],
                        max: [8.6, -0.3, -6.90001],
                    },
                    Bounds {
                        min: [-8.8, -1.2, -18.0],
                        max: [8.8, 1.17755, 18.0],
                    },
                ],
            },
        ],
    },
    Spec {
        source: 92,
        name: "Pedestrian bridge",
        styles: &[
            Style {
                name: "Blue",
                paint: super::Blue,
                visual: Bounds {
                    min: [-1.52, -18.5, -20.0],
                    max: [1.52, 7.4, 20.0],
                },
                collision: Bounds {
                    min: [-1.66157, -10.0, -20.37797],
                    max: [1.66157, 7.53016, 20.37797],
                },
                parts: &[
                    Bounds {
                        min: [-1.66157, -10.0, -10.00156],
                        max: [1.66157, 7.5, -9.42293],
                    },
                    Bounds {
                        min: [-1.66157, -10.0, 9.42293],
                        max: [1.66157, 7.5, 10.00156],
                    },
                    Bounds {
                        min: [-1.66157, 4.74692, -9.925],
                        max: [1.66157, 7.41195, 9.925],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, -20.37797],
                        max: [1.66157, 7.53016, -8.62203],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, 8.62203],
                        max: [1.66157, 7.53016, 20.37797],
                    },
                ],
            },
            Style {
                name: "Red",
                paint: super::Red,
                visual: Bounds {
                    min: [-1.52, -18.5, -20.0],
                    max: [1.52, 7.4, 20.0],
                },
                collision: Bounds {
                    min: [-1.66157, -10.0, -20.37797],
                    max: [1.66157, 7.53016, 20.37797],
                },
                parts: &[
                    Bounds {
                        min: [-1.66157, -10.0, -10.00156],
                        max: [1.66157, 7.5, -9.42293],
                    },
                    Bounds {
                        min: [-1.66157, -10.0, 9.42293],
                        max: [1.66157, 7.5, 10.00156],
                    },
                    Bounds {
                        min: [-1.66157, 4.74692, -9.925],
                        max: [1.66157, 7.41195, 9.925],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, -20.37797],
                        max: [1.66157, 7.53016, -8.62203],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, 8.62203],
                        max: [1.66157, 7.53016, 20.37797],
                    },
                ],
            },
            Style {
                name: "Yellow",
                paint: super::Yellow,
                visual: Bounds {
                    min: [-1.52, -18.5, -20.0],
                    max: [1.52, 7.4, 20.0],
                },
                collision: Bounds {
                    min: [-1.66157, -10.0, -20.37797],
                    max: [1.66157, 7.53016, 20.37797],
                },
                parts: &[
                    Bounds {
                        min: [-1.66157, -10.0, -10.00156],
                        max: [1.66157, 7.5, -9.42293],
                    },
                    Bounds {
                        min: [-1.66157, -10.0, 9.42293],
                        max: [1.66157, 7.5, 10.00156],
                    },
                    Bounds {
                        min: [-1.66157, 4.74692, -9.925],
                        max: [1.66157, 7.41195, 9.925],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, -20.37797],
                        max: [1.66157, 7.53016, -8.62203],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, 8.62203],
                        max: [1.66157, 7.53016, 20.37797],
                    },
                ],
            },
            Style {
                name: "White",
                paint: super::White,
                visual: Bounds {
                    min: [-1.52, -18.5, -20.0],
                    max: [1.52, 7.4, 20.0],
                },
                collision: Bounds {
                    min: [-1.66157, -10.0, -20.37797],
                    max: [1.66157, 7.53016, 20.37797],
                },
                parts: &[
                    Bounds {
                        min: [-1.66157, -10.0, -10.00156],
                        max: [1.66157, 7.5, -9.42293],
                    },
                    Bounds {
                        min: [-1.66157, -10.0, 9.42293],
                        max: [1.66157, 7.5, 10.00156],
                    },
                    Bounds {
                        min: [-1.66157, 4.74692, -9.925],
                        max: [1.66157, 7.41195, 9.925],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, -20.37797],
                        max: [1.66157, 7.53016, -8.62203],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, 8.62203],
                        max: [1.66157, 7.53016, 20.37797],
                    },
                ],
            },
            Style {
                name: "Black",
                paint: super::Black,
                visual: Bounds {
                    min: [-1.52, -18.5, -20.0],
                    max: [1.52, 7.4, 20.0],
                },
                collision: Bounds {
                    min: [-1.66157, -10.0, -20.37797],
                    max: [1.66157, 7.53016, 20.37797],
                },
                parts: &[
                    Bounds {
                        min: [-1.66157, -10.0, -10.00156],
                        max: [1.66157, 7.5, -9.42293],
                    },
                    Bounds {
                        min: [-1.66157, -10.0, 9.42293],
                        max: [1.66157, 7.5, 10.00156],
                    },
                    Bounds {
                        min: [-1.66157, 4.74692, -9.925],
                        max: [1.66157, 7.41195, 9.925],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, -20.37797],
                        max: [1.66157, 7.53016, -8.62203],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, 8.62203],
                        max: [1.66157, 7.53016, 20.37797],
                    },
                ],
            },
            Style {
                name: "Green",
                paint: super::Green,
                visual: Bounds {
                    min: [-1.52, -18.5, -20.0],
                    max: [1.52, 7.4, 20.0],
                },
                collision: Bounds {
                    min: [-1.66157, -10.0, -20.37797],
                    max: [1.66157, 7.53016, 20.37797],
                },
                parts: &[
                    Bounds {
                        min: [-1.66157, -10.0, -10.00156],
                        max: [1.66157, 7.5, -9.42293],
                    },
                    Bounds {
                        min: [-1.66157, -10.0, 9.42293],
                        max: [1.66157, 7.5, 10.00156],
                    },
                    Bounds {
                        min: [-1.66157, 4.74692, -9.925],
                        max: [1.66157, 7.41195, 9.925],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, -20.37797],
                        max: [1.66157, 7.53016, -8.62203],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, 8.62203],
                        max: [1.66157, 7.53016, 20.37797],
                    },
                ],
            },
            Style {
                name: "Orange",
                paint: super::Orange,
                visual: Bounds {
                    min: [-1.52, -18.5, -20.0],
                    max: [1.52, 7.4, 20.0],
                },
                collision: Bounds {
                    min: [-1.66157, -10.0, -20.37797],
                    max: [1.66157, 7.53016, 20.37797],
                },
                parts: &[
                    Bounds {
                        min: [-1.66157, -10.0, -10.00156],
                        max: [1.66157, 7.5, -9.42293],
                    },
                    Bounds {
                        min: [-1.66157, -10.0, 9.42293],
                        max: [1.66157, 7.5, 10.00156],
                    },
                    Bounds {
                        min: [-1.66157, 4.74692, -9.925],
                        max: [1.66157, 7.41195, 9.925],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, -20.37797],
                        max: [1.66157, 7.53016, -8.62203],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, 8.62203],
                        max: [1.66157, 7.53016, 20.37797],
                    },
                ],
            },
            Style {
                name: "Purple",
                paint: super::Purple,
                visual: Bounds {
                    min: [-1.52, -18.5, -20.0],
                    max: [1.52, 7.4, 20.0],
                },
                collision: Bounds {
                    min: [-1.66157, -10.0, -20.37797],
                    max: [1.66157, 7.53016, 20.37797],
                },
                parts: &[
                    Bounds {
                        min: [-1.66157, -10.0, -10.00156],
                        max: [1.66157, 7.5, -9.42293],
                    },
                    Bounds {
                        min: [-1.66157, -10.0, 9.42293],
                        max: [1.66157, 7.5, 10.00156],
                    },
                    Bounds {
                        min: [-1.66157, 4.74692, -9.925],
                        max: [1.66157, 7.41195, 9.925],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, -20.37797],
                        max: [1.66157, 7.53016, -8.62203],
                    },
                    Bounds {
                        min: [-1.66157, 0.26984, 8.62203],
                        max: [1.66157, 7.53016, 20.37797],
                    },
                ],
            },
        ],
    },
    Spec {
        source: 94,
        name: "Ramp",
        styles: &[
            Style {
                name: "Grey",
                paint: super::Grey,
                visual: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                collision: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                parts: &[
                    Bounds {
                        min: [-10.0, -0.8, -5.0],
                        max: [10.0, 6.0, 5.0],
                    },
                    Bounds {
                        min: [-9.8, -22.0, -4.8],
                        max: [9.8, -0.8, 4.8],
                    },
                ],
            },
            Style {
                name: "Green",
                paint: super::Green,
                visual: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                collision: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                parts: &[
                    Bounds {
                        min: [-10.0, -0.8, -5.0],
                        max: [10.0, 6.0, 5.0],
                    },
                    Bounds {
                        min: [-9.8, -22.0, -4.8],
                        max: [9.8, -0.8, 4.8],
                    },
                ],
            },
            Style {
                name: "Blue",
                paint: super::Blue,
                visual: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                collision: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                parts: &[
                    Bounds {
                        min: [-10.0, -0.8, -5.0],
                        max: [10.0, 6.0, 5.0],
                    },
                    Bounds {
                        min: [-9.8, -22.0, -4.8],
                        max: [9.8, -0.8, 4.8],
                    },
                ],
            },
            Style {
                name: "Red",
                paint: super::Red,
                visual: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                collision: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                parts: &[
                    Bounds {
                        min: [-10.0, -0.8, -5.0],
                        max: [10.0, 6.0, 5.0],
                    },
                    Bounds {
                        min: [-9.8, -22.0, -4.8],
                        max: [9.8, -0.8, 4.8],
                    },
                ],
            },
            Style {
                name: "Orange",
                paint: super::Orange,
                visual: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                collision: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                parts: &[
                    Bounds {
                        min: [-10.0, -0.8, -5.0],
                        max: [10.0, 6.0, 5.0],
                    },
                    Bounds {
                        min: [-9.8, -22.0, -4.8],
                        max: [9.8, -0.8, 4.8],
                    },
                ],
            },
            Style {
                name: "Yellow",
                paint: super::Yellow,
                visual: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                collision: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                parts: &[
                    Bounds {
                        min: [-10.0, -0.8, -5.0],
                        max: [10.0, 6.0, 5.0],
                    },
                    Bounds {
                        min: [-9.8, -22.0, -4.8],
                        max: [9.8, -0.8, 4.8],
                    },
                ],
            },
            Style {
                name: "Purple",
                paint: super::Purple,
                visual: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                collision: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                parts: &[
                    Bounds {
                        min: [-10.0, -0.8, -5.0],
                        max: [10.0, 6.0, 5.0],
                    },
                    Bounds {
                        min: [-9.8, -22.0, -4.8],
                        max: [9.8, -0.8, 4.8],
                    },
                ],
            },
            Style {
                name: "White",
                paint: super::White,
                visual: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                collision: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                parts: &[
                    Bounds {
                        min: [-10.0, -0.8, -5.0],
                        max: [10.0, 6.0, 5.0],
                    },
                    Bounds {
                        min: [-9.8, -22.0, -4.8],
                        max: [9.8, -0.8, 4.8],
                    },
                ],
            },
            Style {
                name: "Black",
                paint: super::Black,
                visual: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                collision: Bounds {
                    min: [-10.0, -22.0, -5.0],
                    max: [10.0, 6.0, 5.0],
                },
                parts: &[
                    Bounds {
                        min: [-10.0, -0.8, -5.0],
                        max: [10.0, 6.0, 5.0],
                    },
                    Bounds {
                        min: [-9.8, -22.0, -4.8],
                        max: [9.8, -0.8, 4.8],
                    },
                ],
            },
        ],
    },
    Spec {
        source: 100,
        name: "Boat",
        styles: &[Style {
            name: "Default",
            paint: super::White,
            visual: Bounds {
                min: [-2.1045, -1.4, -5.39258],
                max: [2.1045, 3.1409, 5.30742],
            },
            collision: Bounds {
                min: [-2.1045, -1.4, -5.39258],
                max: [2.1045, 3.1409, 5.30742],
            },
            parts: &[Bounds {
                min: [-2.1045, -1.4, -5.39258],
                max: [2.1045, 3.1409, 5.30742],
            }],
        }],
    },
    Spec {
        source: 101,
        name: "Pier",
        styles: &[Style {
            name: "Default",
            paint: super::Wood,
            visual: Bounds {
                min: [-1.5, -10.0, -4.0],
                max: [1.5, 2.1, 4.0],
            },
            collision: Bounds {
                min: [-1.5, -10.0, -4.0],
                max: [1.5, 2.1, 4.0],
            },
            parts: &[Bounds {
                min: [-1.5, -10.0, -4.0],
                max: [1.5, 2.1, 4.0],
            }],
        }],
    },
];
