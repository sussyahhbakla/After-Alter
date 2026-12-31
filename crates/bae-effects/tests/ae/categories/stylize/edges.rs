// Roughen Edges draws its own random field, so its pictures differ from AE's pixel by
// pixel. What can be compared is how much is left at each distance from the edge: of the
// alpha, and for Photocopy Color of the layer's own red.

/// Alpha, or red, on average along each line around the rectangle of the probe, from 8
/// pixels outside it to 14 inside.
fn rough_profile(pixels: &[[u8; 4]], channel: usize) -> Vec<f64> {
    let [w, _] = harness::SIZE;
    let (left, top, right, bottom) = (80_i32, 30_i32, 176_i32, 98_i32);
    let ring = |inside: i32| {
        let (x0, y0, x1, y1) = (left + inside, top + inside, right - 1 - inside, bottom - 1 - inside);
        let rows = (x0..=x1).flat_map(|x| [(x, y0), (x, y1)]);
        let columns = (y0 + 1..y1).flat_map(|y| [(x0, y), (x1, y)]);
        let values = rows.chain(columns);
        let (mut sum, mut count) = (0.0, 0.0);
        for (x, y) in values {
            sum += f64::from(pixels[(y as u32 * w + x as u32) as usize][channel]) / 255.0;
            count += 1.0;
        }
        sum / count
    };
    (-8..15).map(ring).collect()
}

#[test]
fn roughen_edges_leaves_as_much_as_ae() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ae/golden");
    let mut wrong = Vec::new();
    for case in harness::golden_cases() {
        let Some(kind) = case.name.strip_prefix("s2_roughen_type") else {
            continue;
        };
        let channel = if kind == "8" { 0 } else { 3 };
        let ae = harness::read_png(&golden.join(format!("{}.png", case.name)), case.bpc).unwrap();
        let ours = rough_profile(&harness::render(&gpu, &case), channel);
        let ae = rough_profile(&ae, channel);
        let off: Vec<f64> = ours.iter().zip(&ae).map(|(a, b)| a - b).collect();
        let worst = off.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        let all = off.iter().sum::<f64>().abs() / off.len() as f64;
        eprintln!("type {kind}: at most {worst:.3} at one distance, {all:.3} over all");
        if worst > 0.16 || all > 0.035 {
            wrong.push(format!("type {kind}: {ours:.2?}, AE {ae:.2?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
