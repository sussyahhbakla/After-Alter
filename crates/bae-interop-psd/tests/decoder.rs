use bae_interop_psd::{
    Samples, bounds, decode, decode_as_saved, decode_shown, format::PsdFile, layer_key, resolve,
};
use bae_model::psd::{LayerImage, LayerKey, PixelMask};

#[test]
fn raster_masks_preserve_soft_edges_and_the_group_origin() {
    let file = PsdFile::from_bytes(include_bytes!("fixtures/art.psd")).unwrap();
    let mut sel = LayerImage {
        key: LayerKey::Id(2),
        canvas: false,
        mask: PixelMask::AsSaved,
    };
    let base = decode(&file, Some(sel)).unwrap();
    let alpha = 230. / 255.;
    assert_eq!(base.rgba[0][3], 0.);
    assert!((base.rgba[1][3] - alpha * 128. / 255.).abs() < 1e-6);
    sel.mask = PixelMask::Disabled;
    assert!((decode(&file, Some(sel)).unwrap().rgba[0][3] - alpha).abs() < 1e-6);
    sel.key = LayerKey::Id(4);
    sel.mask = PixelMask::Group {
        origin: [1, 1],
        size: [3, 2],
        inverted: false,
        density: 65535,
    };
    let group = decode(&file, Some(sel)).unwrap();
    assert_eq!(group.rgba[0], [1.; 4]);
    assert_eq!(group.rgba[4][3], 0.);
    assert!((group.rgba[3][3] - 128. / 255.).abs() < 1e-6);
}

#[test]
fn layer_precision_alpha_and_bounds_survive_both_containers() {
    for (bytes, red) in [
        (include_bytes!("fixtures/ink16.psd").as_slice(), 0.12345),
        (include_bytes!("fixtures/ink32.psb").as_slice(), 1.5),
    ] {
        let file = PsdFile::from_bytes(bytes).unwrap();
        let layer = resolve(&file, LayerKey::Id(37)).unwrap();
        assert_eq!(layer.name(), "Ink");
        assert_eq!(layer.opacity, 192);
        let mut sel = LayerImage {
            key: layer_key(layer, 0),
            canvas: false,
            mask: Default::default(),
        };
        assert_eq!(bounds(&file, Some(sel)).unwrap().left, 1);
        let raw = decode(&file, Some(sel)).unwrap();
        assert_eq!(raw.width, 1);
        assert!((raw.rgba[0][0] - red).abs() < 0.00002);
        assert!((raw.rgba[0][3] - 0.75).abs() < 0.00002);
        sel.canvas = true;
        let placed = decode(&file, Some(sel)).unwrap();
        assert_eq!(placed.rgba, vec![[0.; 4], raw.rgba[0]]);
        // The composite (alpha 0.75) comes un-matted from white at 16 and 32 bit.
        let merged = decode(&file, None).unwrap();
        assert_eq!(merged.width, 2);
        let unmatte = |v: f32| (v - 0.25) / 0.75;
        let expected = [unmatte(red).max(0.), 0., unmatte(0.5), 0.75];
        for (got, want) in merged.rgba[1].iter().zip(expected) {
            assert!((got - want).abs() < 0.0001, "{:?}", merged.rgba[1]);
        }
        assert!(resolve(&file, LayerKey::Id(12)).is_err());
    }
}

/// What is handed on in the samples of the file is what the floats say, and only that which is
/// worked out of several samples comes as floats.
#[test]
fn pictures_come_as_they_were_saved() {
    let files: [(&[u8], &[u32]); 3] = [
        (include_bytes!("fixtures/art.psd"), &[2, 4]),
        (include_bytes!("fixtures/ink16.psd"), &[37]),
        (include_bytes!("fixtures/ink32.psb"), &[37]),
    ];
    let mut kinds = Vec::new();
    for (bytes, layers) in files {
        let file = PsdFile::from_bytes(bytes).unwrap();
        let mut selections = vec![None];
        for id in layers {
            for canvas in [false, true] {
                for mask in [PixelMask::AsSaved, PixelMask::Disabled] {
                    let key = LayerKey::Id(*id);
                    selections.push(Some(LayerImage { key, canvas, mask }));
                }
            }
        }
        for selection in selections {
            let floats = decode(&file, selection).unwrap();
            let saved = decode_as_saved(&file, selection).unwrap();
            assert_eq!([saved.width, saved.height], [floats.width, floats.height]);
            let (kind, same) = match &saved.rgba {
                Samples::Eight(px) => {
                    let as_float = px.iter().map(|p| p.map(|v| f32::from(v) / 255.));
                    (8, as_float.eq(floats.rgba.iter().copied()))
                }
                Samples::Sixteen(px) => {
                    let as_float = |v| f32::from(u16::from_ne_bytes(v)) / 65535.;
                    let as_float = px.iter().map(|p| p.map(as_float));
                    (16, as_float.eq(floats.rgba.iter().copied()))
                }
                Samples::Floats(px) => (32, *px == floats.rgba),
            };
            assert!(same, "{selection:?} in {kind} bits");
            kinds.push(kind);
            // The part where the layer is has all that is on the canvas.
            {
                let (part, [x, y]) = decode_shown(&file, selection).unwrap();
                let bytes = |rgba: &Samples| -> Vec<Vec<u8>> {
                    match rgba {
                        Samples::Eight(px) => px.iter().map(|p| p.to_vec()).collect(),
                        Samples::Sixteen(px) => px.iter().map(|p| p.concat()).collect(),
                        Samples::Floats(px) => {
                            let bytes = |p: &[f32; 4]| p.map(f32::to_ne_bytes).concat();
                            px.iter().map(bytes).collect()
                        }
                    }
                };
                let (all, part_of) = (bytes(&saved.rgba), bytes(&part.rgba));
                for (i, pixel) in all.iter().enumerate() {
                    let at = [i as u32 % saved.width, i as u32 / saved.width];
                    let within = at[0].checked_sub(x).filter(|x| *x < part.width);
                    let below = at[1].checked_sub(y).filter(|y| *y < part.height);
                    match within.zip(below) {
                        Some((x, y)) => assert_eq!(&part_of[(y * part.width + x) as usize], pixel),
                        None => assert!(pixel.iter().all(|b| *b == 0), "left out at {at:?}"),
                    }
                }
            }
        }
    }
    for kind in [8, 16, 32] {
        assert!(kinds.contains(&kind), "none in {kind} bits: {kinds:?}");
    }
}

#[test]
fn aep_adjustments_cover_the_canvas_without_painting_empty_layers() {
    use bae_interop_psd::format::{LayerRecord, PsdBuilder, TaggedBlock};
    let mut file = PsdBuilder::new(4, 3).build().unwrap();
    let sel = LayerImage {
        key: LayerKey::Index(0),
        canvas: false,
        mask: PixelMask::AfterEffects,
    };
    file.layers_mut().push(LayerRecord::default());
    assert_eq!(decode(&file, Some(sel)).unwrap().rgba, [[0.; 4]]);
    for tag in [*b"curv", *b"hue2", *b"levl", *b"grdm"] {
        file.layers_mut()[0].blocks = vec![TaggedBlock::new(tag, vec![])];
        let (shown, origin) = decode_shown(&file, Some(sel)).unwrap();
        assert_eq!((shown.width, shown.height, origin), (4, 3, [0, 0]));
        let pixels = decode(&file, Some(sel)).unwrap();
        assert_eq!(pixels.rgba, [[0., 0., 0., 1.]; 12]);
        let plain = LayerImage {
            mask: PixelMask::AsSaved,
            ..sel
        };
        assert_eq!(decode(&file, Some(plain)).unwrap().rgba, [[0.; 4]]);
    }
    let mut file = PsdFile::from_bytes(include_bytes!("fixtures/art.psd")).unwrap();
    let layer = file
        .layers_mut()
        .iter_mut()
        .find(|l| l.layer_id() == Some(2))
        .unwrap();
    layer.rect = Default::default();
    layer.blocks.push(TaggedBlock::new(*b"curv", vec![]));
    let masked = decode(
        &file,
        Some(LayerImage {
            key: LayerKey::Id(2),
            ..sel
        }),
    )
    .unwrap();
    assert_eq!(masked.rgba[masked.width as usize + 1][3], 0.);
    assert!((masked.rgba[masked.width as usize + 2][3] - 128. / 255.).abs() < 1e-6);
}

#[test]
fn aep_fills_use_descriptors_only_when_no_raster_was_saved() {
    use bae_interop_psd::format::{
        Descriptor, LayerRecord, PsdBuilder, TaggedBlock, VersionedDescriptor,
        descriptor::Value as D,
    };
    let mut file = PsdBuilder::new(8, 4).build().unwrap();
    let sel = LayerImage {
        key: LayerKey::Index(0),
        canvas: true,
        mask: PixelMask::AfterEffects,
    };
    let rgb = |r| {
        D::Descriptor(
            Descriptor::new("RGBC")
                .with("Rd  ", D::Double(r))
                .with("Grn ", D::Double(0.))
                .with("Bl  ", D::Double(255.)),
        )
    };
    let fill = |tag, desc| LayerRecord {
        blocks: vec![TaggedBlock::new(
            tag,
            VersionedDescriptor::new(desc).to_bytes(),
        )],
        ..Default::default()
    };
    let solid = Descriptor::new("null").with("Clr ", rgb(255.));
    file.layers_mut().push(fill(*b"SoCo", solid));
    assert_eq!(
        decode(&file, Some(sel)).unwrap().rgba,
        [[1., 0., 1., 1.]; 32]
    );
    let stop = |pos, r| {
        D::Descriptor(
            Descriptor::new("Clrt")
                .with("Clr ", rgb(r))
                .with("Lctn", D::Integer(pos)),
        )
    };
    let gradient = Descriptor::new("Grdn")
        .with("Clrs", D::List(vec![stop(0, 0.), stop(4096, 255.)]))
        .with("Intr", D::Double(4096.));
    let desc = Descriptor::new("null")
        .with("Angl", D::Double(90.))
        .with("Grad", D::Descriptor(gradient));
    file.layers_mut()[0] = fill(*b"GdFl", desc);
    let p = decode(&file, Some(sel)).unwrap();
    assert_eq!(p.rgba[0], [1., 0., 1., 1.]);
    assert_eq!(p.rgba[8], [0.796875, 0., 1., 1.]);
    assert_eq!(p.rgba[16], [0.5, 0., 1., 1.]);
    let mut art = PsdFile::from_bytes(include_bytes!("fixtures/art.psd")).unwrap();
    let sel = LayerImage {
        key: LayerKey::Id(2),
        ..sel
    };
    let before = decode(&art, Some(sel)).unwrap();
    art.layers_mut()
        .iter_mut()
        .find(|l| l.layer_id() == Some(2))
        .unwrap()
        .blocks
        .extend(file.layers()[0].blocks.clone());
    assert_eq!(decode(&art, Some(sel)).unwrap().rgba, before.rgba);
}
