//! Bit-level regressions for rounding, terrain sampling and RNG order.
use reverserally_game::{
    physics::{math, records::Definition, rng::RandomState, surfaces, terrain::Heightmap},
    reference::unhex,
};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../fixtures/native-foundations-v1.json")).unwrap()
}
fn array(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}
fn uint(v: &Value) -> u32 {
    v.as_u64().unwrap().try_into().unwrap()
}
fn float(v: &Value) -> f32 {
    f32::from_bits(uint(v))
}
fn vector(v: &Value) -> [f32; 3] {
    std::array::from_fn(|i| float(&v[i]))
}
fn check(actual: &[f32], expected: &Value, label: &str) {
    let expected: Vec<_> = array(expected).iter().map(uint).collect();
    assert_eq!(
        actual.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
        expected,
        "{label}"
    );
}
#[test]
fn reference_math_bits() {
    let fixture = fixture();
    for (i, case) in array(&fixture["math"]).iter().enumerate() {
        let (a, b) = (vector(&case["a"]), vector(&case["b"]));
        let cross = math::cross(a, b);
        check(
            &[
                math::xyz(a, b),
                math::yxz(a, b),
                cross[0],
                cross[1],
                cross[2],
                math::sqrt(float(&case["root"])),
                math::sin(float(&case["angle"])),
                math::cos(float(&case["angle"])),
            ],
            &case["expected"],
            &format!("math {i}"),
        );
    }
}
#[test]
fn reference_rng_and_scenery_cadence_bits() {
    let fixture = fixture();
    for case in array(&fixture["rng"]) {
        let (mut rng, state) = RandomState::from_seed(uint(&case["seed"]));
        assert_eq!(state, uint(&case["state"]));
        check(&rng.table, &case["table"], "rng table");
        let draws: Vec<_> = (0..array(&case["draws"]).len())
            .map(|_| rng.take())
            .collect();
        check(&draws, &case["draws"], "rng wraps");
        rng.scenery(
            &array(&case["kinds"])
                .iter()
                .map(|v| uint(v) as u8)
                .collect::<Vec<_>>(),
        );
        assert_eq!(u32::from(rng.cursor), uint(&case["cursor"]));
        assert_eq!(rng.take().to_bits(), uint(&case["next"]));
    }
}
#[test]
fn reference_height_normals_edge_and_slope_bits() {
    let fixture = fixture();
    for (i, case) in array(&fixture["terrain"]).iter().enumerate() {
        let heights = unhex(case["heights"].as_str().unwrap()).unwrap();
        let terrain = Heightmap::new(&heights, float(&case["size"])).unwrap();
        for (j, q) in array(&case["queries"]).iter().enumerate() {
            let point = vector(&q["point"]);
            let (p, n) = terrain.query(point).unwrap();
            check(
                &[
                    p[0],
                    p[1],
                    p[2],
                    n[0],
                    n[1],
                    n[2],
                    terrain.height(point, false),
                    terrain.height(point, true),
                ],
                &q["expected"],
                &format!("terrain {i} query {j}"),
            );
        }
    }
}
#[test]
fn reference_all_material_coefficients_bits() {
    let fixture = fixture();
    let case = &fixture["surfaces"];
    let definition =
        Definition::from_bytes(&unhex(case["definition"].as_str().unwrap()).unwrap()).unwrap();
    for i in 0..48 {
        assert_eq!(
            surfaces::index(i),
            uint(&case["indices"][usize::from(i)]) as usize
        );
        assert_eq!(
            surfaces::coefficient(&definition, i, 0x2c)
                .unwrap()
                .to_bits(),
            uint(&case["grip"][usize::from(i)])
        );
        assert_eq!(
            surfaces::coefficient(&definition, i, 0x64)
                .unwrap()
                .to_bits(),
            uint(&case["slowdown"][usize::from(i)])
        );
    }
}
