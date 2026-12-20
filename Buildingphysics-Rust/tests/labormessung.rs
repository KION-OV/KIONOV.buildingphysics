//! Caballol et al., doi:10.5281/zenodo.18846230 (CC BY 4.0).
//! Only the frequency-independent level transfer is being checked here.
use kionov_buildingphysics::engine::acoustic::receiving_level;
#[test]
fn laboratory() {
    let mut rdr = csv::Reader::from_reader(&include_bytes!("../Validierung/Labor.csv")[..]);
    let mut first = std::collections::BTreeMap::new();
    let mut mae = 0.;
    let mut max = 0f64;
    let mut n = 0;
    for row in rdr.deserialize::<(u8, u32, f64, f64, f64, f64, f64, f64)>() {
        let (series, hz, l1, l2, _, s, a, r) = row.unwrap();
        let predicted = receiving_level(l1, r, s, a);
        assert!((predicted - l2).abs() < 1e-8);
        if series == 1 {
            first.insert(hz, r);
        } else {
            let cross = receiving_level(l1, first[&hz], s, a) - l2;
            println!("{hz} Hz M01->M02 {cross:.6} dB");
            mae += cross.abs();
            max = max.max(cross.abs());
        }
        n += 1;
    }
    assert_eq!((n, first.len()), (42, 21));
    println!("MAE {:.6} dB max {:.6} dB", mae / 21., max);
}
