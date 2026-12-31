//! The Render Settings and Output Module templates the user made in After Effects, as
//! BAE's ("Import from After Effects").

use std::collections::BTreeMap;

use bae_app::Resources;
use bae_prefs::ae::{OutputTemplate, RenderTemplate, TemplateSpan, Values};

use super::templates::{Library, Output, Render, Store, is_built_in};
use super::*;

/// The user's templates of an After Effects.
#[derive(Clone, Debug, Default)]
pub struct AeTemplates {
    render: BTreeMap<String, Render>,
    outputs: BTreeMap<String, Output>,
    /// Those BAE cannot have, and why.
    pub left: Vec<(String, &'static str)>,
}

/// The names of templates that were added.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub render: Vec<String>,
    pub outputs: Vec<String>,
}

impl Added {
    pub fn is_empty(&self) -> bool {
        self.render.is_empty() && self.outputs.is_empty()
    }
}

impl AeTemplates {
    /// The templates in `values` that are not AE's own.
    pub fn read(values: &Values) -> Self {
        let mut all = Self::default();
        let users = |name: &str, output| !name.starts_with("_HIDDEN") && !is_built_in(name, output);
        for t in values.render_templates().unwrap_or_default() {
            if users(&t.name, false) {
                match render(&t) {
                    Ok(settings) => _ = all.render.insert(t.name, settings),
                    Err(why) => all.left.push((t.name, why)),
                }
            }
        }
        for t in values.output_templates().unwrap_or_default() {
            if users(&t.name, true) {
                match output(&t) {
                    Ok(settings) => _ = all.outputs.insert(t.name, settings),
                    Err(why) => all.left.push((t.name, why)),
                }
            }
        }
        all
    }

    /// The names of the Render Settings templates, then of the Output Module ones.
    pub fn names(&self) -> [Vec<&str>; 2] {
        [
            self.render.keys().map(String::as_str).collect(),
            self.outputs.keys().map(String::as_str).collect(),
        ]
    }

    pub fn is_empty(&self) -> bool {
        self.render.is_empty() && self.outputs.is_empty()
    }

    /// Adds them to the user's; one with a name that is taken gets another.
    pub fn add(&self, resources: &Resources) -> Result<Added, String> {
        let store = store(resources)?;
        let mut library = library(&store)?;
        let mut added = Added::default();
        for (name, settings) in &self.render {
            let name = free(name, &|n| library.render.contains_key(n));
            library.render.insert(name.clone(), settings.clone());
            added.render.push(name);
        }
        for (name, settings) in &self.outputs {
            let name = free(name, &|n| library.outputs.contains_key(n));
            library.outputs.insert(name.clone(), settings.clone());
            added.outputs.push(name);
        }
        store.replace(library)?;
        Ok(added)
    }
}

/// Takes the templates `added` away again.
pub fn take_away(added: &Added, resources: &Resources) -> Result<(), String> {
    let store = store(resources)?;
    let mut library = library(&store)?;
    for name in &added.render {
        library.forget(false, name);
    }
    for name in &added.outputs {
        library.forget(true, name);
    }
    store.replace(library)
}

fn store(resources: &Resources) -> Result<Arc<Store>, String> {
    let store = resources.get::<Arc<Store>>().cloned();
    let store = store.ok_or_else(|| tr("Please wait.").to_owned())?;
    store.load();
    Ok(store)
}

fn library(store: &Store) -> Result<Library, String> {
    let library = store.snapshot();
    let library = library.ok_or_else(|| tr("Please wait.").to_owned())?;
    Ok((*library).clone())
}

fn free(name: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let mut free = name.to_owned();
    let mut n = 2;
    while taken(&free) {
        free = format!("{name} {n}");
        n += 1;
    }
    free
}

fn render(t: &RenderTemplate) -> Result<Render, &'static str> {
    let switch = |ae: u8| match ae {
        0 => SwitchUse::Off,
        1 => SwitchUse::Checked,
        _ => SwitchUse::Current,
    };
    let seconds = |s: f64| Time::from_seconds(s);
    Ok(Render {
        span: match t.span {
            TemplateSpan::Composition => Span::Composition,
            TemplateSpan::WorkArea => Span::WorkArea,
            TemplateSpan::Custom(start, length) => {
                Span::Custom(seconds(start), seconds(start + length))
            }
        },
        resolution: QueueResolution::from_steps(t.resolution.map(u32::from))
            .ok_or("Invalid resolution.")?,
        depth: None,
        proxy_use: match t.proxies {
            0 => ProxyUse::None,
            1 => ProxyUse::All,
            3 => ProxyUse::CompsOnly,
            _ => ProxyUse::Current,
        },
        motion_blur: switch(t.motion_blur),
        frame_blending: switch(t.frame_blending),
        layers: LayerSwitchUse {
            quality: match t.quality {
                0 => Some(bae_anim::LayerQuality::Wireframe),
                1 => Some(bae_anim::LayerQuality::Draft),
                2 => Some(bae_anim::LayerQuality::Best),
                _ => None,
            },
            effects: switch(t.effects),
            solo: t.solo != 0,
            guides: t.guides != 0,
        },
        frame_rate: t.frame_rate.map(FrameRate::from_fps),
        skip_existing: t.skip_existing,
    })
}

fn output(t: &OutputTemplate) -> Result<Output, &'static str> {
    let format = match (&*t.format, t.codec.as_deref()) {
        ("png!", _) => ExportFormat::Png,
        ("TIF ", _) => ExportFormat::Tiff,
        ("JPEG", _) => ExportFormat::Jpeg,
        ("TPIC", _) => ExportFormat::Targa,
        ("oEXR", _) => ExportFormat::Exr,
        ("H264", _) => ExportFormat::H264,
        ("MooV", Some("rle ")) => ExportFormat::QuickTimeAnimation,
        ("MooV", Some("apco")) => ExportFormat::ProResProxy,
        ("MooV", Some("apcs")) => ExportFormat::ProResLt,
        ("MooV", Some("apcn")) => ExportFormat::ProRes422,
        ("MooV", Some("apch")) => ExportFormat::ProRes,
        ("MooV", Some("ap4h")) => ExportFormat::ProRes4444,
        ("MooV", Some("ap4x")) => ExportFormat::ProRes4444Xq,
        ("MooV", Some("avc1")) => ExportFormat::QuickTimeH264,
        ("MooV", Some("hvc1")) => ExportFormat::QuickTimeHevc,
        _ => return Err("BAE does not write this format."),
    };
    let bits = match (t.depth, t.channels) {
        // (With alpha there are four channels, else three.)
        (24 | 32, _) => 8,
        (48 | 64, _) => 16,
        _ => 32,
    };
    let rate = t
        .bit_rate
        .map_or(DEFAULT_BIT_RATE_MBPS, |k| f64::from(k) / 1000.0);
    Ok(Output::from_ae(format, t.channels, bits, t.straight, rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_template(name: &str) -> RenderTemplate {
        RenderTemplate {
            name: name.into(),
            span: TemplateSpan::Custom(0.25, 1.5),
            resolution: [2, 2],
            quality: 1,
            effects: 0,
            proxies: 3,
            motion_blur: 2,
            frame_blending: 0,
            solo: 0,
            guides: 2,
            frame_rate: Some(12.5),
            skip_existing: true,
        }
    }

    #[test]
    fn render_settings_become_bae_s() {
        let r = render(&render_template("a")).unwrap();
        assert_eq!(
            r.span,
            Span::Custom(Time::from_seconds(0.25), Time::from_seconds(1.75))
        );
        assert_eq!(r.resolution, QueueResolution::Half);
        assert_eq!(r.proxy_use, ProxyUse::CompsOnly);
        assert_eq!(
            [r.motion_blur, r.frame_blending, r.layers.effects],
            [SwitchUse::Current, SwitchUse::Off, SwitchUse::Off]
        );
        assert_eq!(r.layers.quality, Some(bae_anim::LayerQuality::Draft));
        assert!(!r.layers.solo && r.layers.guides && r.skip_existing);
        assert!(
            r.frame_rate
                .is_some_and(|r| (r.as_f64() - 12.5).abs() < 1e-9)
        );
        let odd = RenderTemplate {
            resolution: [5, 3],
            ..render_template("b")
        };
        assert_eq!(
            render(&odd).unwrap().resolution,
            QueueResolution::Custom([5, 3])
        );
    }

    #[test]
    fn output_modules_become_bae_s() {
        let module = |format: &str, codec: Option<&str>| OutputTemplate {
            name: "a".into(),
            format: format.into(),
            codec: codec.map(Into::into),
            channels: 1,
            depth: 64,
            straight: true,
            bit_rate: None,
        };
        let png = output(&module("png!", None)).unwrap();
        let mut made = QueueOutput::new(ExportFormat::H264, "x".into(), Default::default());
        png.apply(&mut made);
        assert_eq!(made.format, ExportFormat::Png);
        assert_eq!((made.channels, made.bits), (Channels::RgbAlpha, 16));
        assert!(made.straight);
        let web = OutputTemplate {
            channels: 0,
            depth: 24,
            bit_rate: Some(12_500),
            ..module("H264", None)
        };
        output(&web).unwrap().apply(&mut made);
        assert_eq!(made.format, ExportFormat::H264);
        assert!((made.bit_rate_mbps - 12.5).abs() < 1e-9);
        output(&module("TPIC", None)).unwrap().apply(&mut made);
        assert_eq!(made.format, ExportFormat::Targa);
        assert!(output(&module("8BPS", None)).is_err());
        assert!(output(&module("MooV", Some("DXD3"))).is_err());
    }

    #[test]
    fn templates_are_added_and_taken_away() {
        let store = Arc::new(Store::new(None));
        let mut resources = Resources::default();
        resources.insert(store.clone());
        let mut all = AeTemplates::default();
        let settings = render(&render_template("Review")).unwrap();
        all.render.insert("Review".into(), settings);
        let first = all.add(&resources).unwrap();
        let second = all.add(&resources).unwrap();
        assert_eq!(first.render, ["Review"]);
        assert_eq!(second.render, ["Review 2"]);
        take_away(&second, &resources).unwrap();
        let library = store.snapshot().unwrap();
        assert_eq!(library.render.keys().collect::<Vec<_>>(), ["Review"]);
        take_away(&first, &resources).unwrap();
        assert!(store.snapshot().unwrap().render.is_empty());
    }
}
