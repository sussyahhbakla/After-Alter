//! Reference impulses and buffer boundaries, without project or audio fixtures.
use super::{Stack, Step, outside::SoundBlock};
use bae_model::{AuthorId, CommandRegistry, PrimPath, Stage, Value, effect::param_attr};
use serde_json::json;

pub(super) fn processor(name: &str, values: &[f64]) -> Stack {
    let mut stage = Stage::new();
    let commands = CommandRegistry::with_builtins();
    let author = AuthorId::new("user:test").unwrap();
    let mut run = |id: &str, params| {
        commands.execute(&mut stage, &author, id, params).unwrap();
    };
    let fx = "/clip/effects/test";
    for (path, kind) in [
        ("/clip", "Layer"),
        ("/clip/effects", "Folder"),
        (fx, "Effect"),
    ] {
        run("prim.create", json!({"path":path,"prim_type":kind}));
    }
    run(
        "attr.set",
        json!({"path":fx,"attr":"match_name","value":Value::String(name.into())}),
    );
    for (i, &value) in values.iter().enumerate() {
        run(
            "attr.set",
            json!({"path":fx,"attr":param_attr(i as u32+1),"value":Value::Float(value)}),
        );
    }
    Stack::read(&stage, &PrimPath::new("/clip").unwrap())
}

pub(super) fn render(mut stack: Stack, input: &[[f32; 2]], block_size: usize) -> Vec<[f32; 2]> {
    let mut out = Vec::with_capacity(input.len());
    let rate = 48000;
    for (i, chunk) in input.chunks(block_size).enumerate() {
        let start = (i * block_size) as i64;
        let count = chunk.len() as i64;
        if let [Step::Block { effect, .. }] = stack.steps.as_mut_slice() {
            let block = SoundBlock {
                start,
                count,
                total: input.len() as i64,
                rate,
            };
            let data = effect
                .render(block, &mut |from, n| {
                    input[from as usize..(from + n) as usize]
                        .as_flattened()
                        .to_vec()
                })
                .unwrap();
            out.extend_from_slice(data.as_chunks::<2>().0);
        } else {
            assert!(stack.steps.is_empty());
            stack.rack.begin(
                start,
                start + count,
                rate,
                (start as f64 / f64::from(rate), 1.),
            );
            for (j, &sample) in chunk.iter().enumerate() {
                out.push(stack.rack.process(sample, rate, || {
                    crate::audio::sample_to_time(start + j as i64, rate)
                }));
            }
        }
    }
    out
}

fn impulse(name: &str, values: &[f64], at: usize, expected: &[(usize, f32)]) {
    let mut input = vec![[0.; 2]; (at + 1).max(expected.last().unwrap().0 + 2)];
    input[at] = [0.8, -0.4];
    let actual = render(processor(name, values), &input, 119);
    assert_eq!(actual, render(processor(name, values), &input, 4096));
    for &(n, value) in expected {
        assert!(
            (actual[n][0] - value).abs() <= 1. / 32768.,
            "{name} at {n}: {:?}",
            actual[n]
        );
    }
}

#[test]
fn delay_counts_the_current_slot_and_scales_feedback() {
    impulse(
        "ADBE Aud Delay",
        &[500., 100., 50.],
        0,
        &[(23998, 0.), (23999, 0.9), (47998, 0.45)],
    );
}
#[test]
fn distortion_uses_the_drive_curve_and_lower_bit_boundary() {
    impulse(
        "ADBE Aud Distortion",
        &[0., 25., 25., 100., 11., 3.],
        0,
        &[(0, 0.25)],
    );
}
#[test]
fn chorus_adds_the_fractional_voice() {
    impulse(
        "ADBE Aud_Flange",
        &[1., 2.5, 0., 0.],
        0,
        &[(48, 0.4), (96, 0.4), (144, 0.2)],
    );
}
#[test]
fn parametric_band_impulse_has_independent_bandwidth() {
    impulse("ADBE Param EQ", &[], 0, &[(0, 0.99619), (1, 0.293516)]);
}
#[test]
fn parallel_shelves_use_linear_boost() {
    impulse("ADBE Aud BT", &[50., 50.], 0, &[(0, 1.188075)]);
}
#[test]
fn low_pass_has_a_single_pole() {
    impulse("ADBE Aud HiLo", &[2.], 0, &[(0, 0.09307), (1, 0.164484)]);
}
#[test]
fn modulator_can_advance_across_a_buffer_boundary() {
    impulse(
        "ADBE Aud Modulator",
        &[],
        1200,
        &[(1180, 0.117065), (1181, 0.487571)],
    );
}
