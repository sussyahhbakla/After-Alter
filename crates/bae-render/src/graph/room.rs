//! Pictures larger than a graphics card makes them.
//!
//! The effects of a layer draw in the layer's own pixels, and a pre-comp with Collapse
//! Transformations is one picture of all that shows: at 9 % of its size a layer with tiles
//! around it needs eleven times the comp's width. After Effects draws up to 30000 pixels to a
//! side, cards 16384. Such a layer is drawn once more in pixels twice, three times … as
//! large, all of its pictures alike; where it lies in the comp stays as it was. Most are shown
//! much smaller anyway, and look the same.
use super::*;

/// How large a picture of a frame may be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// Texels to a side: what the graphics card makes.
    pub side: u32,
    /// Texels in all: what a picture may take of its memory.
    pub texels: u64,
    /// The same where a coarser picture looks no different, as the layer is shown smaller:
    /// a blur and an effect's opacity have four pictures of a layer at the same time.
    pub unseen: u64,
    /// The whole frame is drawn so many times coarser and enlarged: something on the way was
    /// too large all the same.
    pub coarser: u32,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            side: u32::MAX,
            texels: u64::MAX,
            unseen: u64::MAX,
            coarser: 1,
        }
    }
}

/// Pixels of a picture for each of the frame (to a side) with which it looks as it would with
/// more: with one it is softer.
const FINE_ENOUGH: f64 = 2.0;

/// So many times coarser at most: a picture that is still too large then is not worth it.
pub(crate) const COARSEST: u32 = 64;

impl Room {
    /// How many times as wide as it may be the picture of `node` is: up to 1 there is room.
    fn needed_by(&self, node: &Node) -> f64 {
        let side = f64::from(self.side.max(1));
        let [w, h] = match &node.kind {
            NodeKind::Source(source) => {
                let asked = &source.request;
                [asked.roi.width(), asked.roi.height()].map(|n| f64::from(n) * asked.scale)
            }
            // (No more than what is drawn of it, in a quarter of the bytes. An atlas has a
            // texel around each.)
            NodeKind::Mask(mask) => {
                let [x0, y0, x1, y1] = mask.window;
                let merged = (!mask.is_single()).then_some([x1 - x0, y1 - y0]);
                let sizes = mask.rasters.iter().map(MaskRaster::texels).chain(merged);
                let most = sizes.flatten().max().unwrap_or(0);
                return f64::from(most + 2) / side;
            }
            // (These make theirs as large as they like.)
            NodeKind::ShadowMap(_) => return 0.0,
            _ => [node.rect.width(), node.rect.height()].map(f64::from),
        };
        (w.max(h) / side).max((w * h / self.texels.max(1) as f64).sqrt())
    }

    /// Whether the picture of `node` may be too large. (Asked of every node: most are far from
    /// it.)
    #[inline]
    pub(super) fn lacks(&self, node: &Node) -> bool {
        let [w, h] = [node.rect.width(), node.rect.height()];
        let plain = !matches!(node.kind, NodeKind::Source(_) | NodeKind::Mask(_));
        let small =
            w.max(h) <= self.side && u64::from(w) * u64::from(h) <= self.texels.min(self.unseen);
        !(plain && small) && self.where_nobody_sees_it().needed_by(node) > 1.0
    }

    fn where_nobody_sees_it(&self) -> Room {
        Room {
            texels: self.texels.min(self.unseen),
            ..*self
        }
    }

    /// The next try after one `times` as coarse whose pictures were `over` times too large.
    fn next(times: f64, over: f64) -> Option<f64> {
        let next = (times * over).ceil().max(times + 1.0);
        (next <= f64::from(COARSEST)).then_some(next)
    }
}

/// `rect` in units `times` as large.
fn coarser(rect: IRect, times: f64) -> IRect {
    units(&rect.to_rect(), times)
}

/// How many times as large as its pixels `layer` is drawn, as far as its place says so.
fn enlarged(layer: &RenderLayer) -> f64 {
    if layer.matrix_3d.is_some() || comp_space_effects(layer) {
        return 1.0;
    }
    let samples = layer.motion_samples.iter().map(|s| &s.transform);
    let places = samples.chain([&layer.transform]);
    places
        .map(|t| crate::geom::axis_scales(t).max_element())
        .fold(0.0, f64::max)
}

/// Where `node` is, in units of `scale`.
pub(super) fn rect_at(node: &Node, scale: f64) -> IRect {
    match node.pixel_scale == scale {
        true => node.rect,
        false => coarser(node.rect, scale / node.pixel_scale),
    }
}

impl Builder<'_, '_> {
    /// How many times too large for `room` the largest picture is that `from` are made of, and
    /// which one that is.
    fn needs(&self, room: &Room, from: &[NodeId]) -> (f64, Option<NodeId>) {
        let mut seen = FxHashSet::default();
        let mut next = from.to_vec();
        let mut most = (0.0, None);
        while let Some(id) = next.pop() {
            if !seen.insert(id) {
                continue;
            }
            let node = &self.nodes[id.index()];
            let over = room.needed_by(node);
            if over > most.0 {
                most = (over, Some(id));
            }
            node.kind.for_each_input(|id| next.push(id));
        }
        most
    }

    /// How many times too large for `room` what `op` is drawn from is (its matte is another
    /// layer's).
    fn op_needs(&self, room: &Room, op: &LayerOp) -> f64 {
        let mut from = Vec::new();
        let picture = LayerOp {
            matte: None,
            ..op.clone()
        };
        picture.for_each_input(&mut |id| from.push(id));
        self.needs(room, &from).0
    }

    /// Plans layer `index` of `comp` ([`Self::plan_layer_at`]), in coarser pixels where a
    /// picture of it would be too large, and in finer ones than a comp has that is drawn coarser
    /// itself, where the layer is enlarged in it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plan_layer(
        &mut self,
        comp: &RenderComp,
        index: usize,
        canvas: IRect,
        scale: f64,
        depth: usize,
        visiting: &mut Vec<usize>,
        pass: LayerPass,
    ) -> Result<Option<LayerOp>, RenderError> {
        let outer = (std::mem::take(&mut self.crowded), self.cut);
        let (allowed, widened) = (self.allowed, self.widened);
        let layer = &comp.layers[index];
        // What is in the layer is seen as large as that is.
        let within = match &layer.content {
            LayerContent::Comp(_) => allowed / enlarged(layer).max(1e-6),
            _ if !layer.effects.is_empty() => allowed / enlarged(layer).max(1e-6),
            _ => allowed,
        };
        self.allowed = within;
        let planned = self.plan_layer_at(comp, index, canvas, scale, depth, visiting, pass);
        self.allowed = allowed;
        let crowded = std::mem::replace(&mut self.crowded, outer.0);
        if !crowded && widened <= 1.0 {
            return planned;
        }
        self.plan_layer_again(
            planned, crowded, outer, within, comp, index, canvas, scale, depth, visiting, pass,
        )
    }

    /// The rest of [`Self::plan_layer`] for a layer that may be too large, or is in a comp drawn
    /// coarser. (`outer`: [`Self::crowded`] and [`Self::cut`] as they were before it.)
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn plan_layer_again(
        &mut self,
        planned: Result<Option<LayerOp>, RenderError>,
        crowded: bool,
        (outer, cut): (bool, Option<Cut>),
        within: f64,
        comp: &RenderComp,
        index: usize,
        canvas: IRect,
        scale: f64,
        depth: usize,
        visiting: &mut Vec<usize>,
        pass: LayerPass,
    ) -> Result<Option<LayerOp>, RenderError> {
        let (allowed, widened) = (self.allowed, self.widened);
        let first = match planned {
            Ok(Some(op)) => op,
            planned => {
                // (What is planned up to an effect is an input of whoever asked.)
                self.crowded |= crowded;
                return planned;
            }
        };
        let reach = self.reach;
        // In pixels of so many of what they would be with room for all.
        let again = |b: &mut Self, visiting: &mut Vec<usize>, times: f64| {
            let by = times / widened;
            b.cut = cut.map(|cut| Cut {
                drawn: coarser(cut.drawn, by),
                canvas: coarser(cut.canvas, by),
                ..cut
            });
            (b.widened, b.allowed) = (times, within);
            let seen = coarser(canvas, by);
            let planned = b.plan_layer_at(comp, index, seen, scale * by, depth, visiting, pass);
            (b.widened, b.allowed) = (widened, allowed);
            (b.crowded, b.reach) = (outer, reach);
            planned
        };
        // No coarser than the canvas shows it; and how much coarser nobody sees: with two of
        // its pixels, at least, for one of the frame.
        let fine = (widened / self.magnified.max(1e-6))
            .floor()
            .clamp(1.0, widened);
        let seen = |b: &Self| allowed / b.magnified.max(1e-6) / FINE_ENOUGH;
        let (mut times, mut op) = (fine, first.clone());
        if times < widened {
            match again(self, visiting, times)? {
                Some(finer) => op = finer,
                None => return Ok(None),
            }
        }
        loop {
            let over = self.op_needs(&self.room, &op);
            let unseen = self.op_needs(&self.room.where_nobody_sees_it(), &op);
            if unseen <= 1.0 {
                break;
            }
            if matches!(pass, LayerPass::Composite | LayerPass::BeforeStyles)
                && let Some(apart) = self.moved_apart(comp, index)
            {
                self.cut = cut;
                let op = self.plan_layer(&apart, index, canvas, scale, depth, visiting, pass);
                self.crowded |= outer;
                self.reach = reach;
                return op;
            }
            times = if over > 1.0 {
                let Some(next) = Room::next(times, over) else {
                    // The effects that have no room are left out.
                    self.crowded = true;
                    return Ok(Some(first));
                };
                next
            } else {
                let next = Room::next(times, unseen).unwrap_or(times);
                let next = next.min((seen(self) + 1e-6).floor());
                if next <= times || pass == LayerPass::Shadow {
                    break;
                }
                next
            };
            match again(self, visiting, times)? {
                Some(coarse) => op = coarse,
                None => return Ok(None),
            }
        }
        if let OpInput::Image(picture) = op.input {
            let shows = times > seen(self).max(fine) + 1e-6;
            if shows && pass != LayerPass::Shadow {
                self.coarse.insert(picture, comp.layers[index].path.clone());
            } else {
                // (The same picture may have been too coarse where it was to be before.)
                self.coarse.remove(&picture);
            }
        }
        // How it lies in the comp and what of it shows are as they were.
        Ok(Some(LayerOp {
            bounds: first.bounds,
            matte: first.matte,
            ..op
        }))
    }

    /// `comp` with layer `index` taken apart at an effect that makes its picture smaller
    /// ([`Effect::moved`]): what is drawn before it can be coarser then, and what comes after it
    /// is as fine as ever. The effect is the place of a collapsed pre-comp in another.
    fn moved_apart(&mut self, comp: &RenderComp, index: usize) -> Option<RenderComp> {
        let layer = &comp.layers[index];
        let planned = self.plan_effects(layer);
        let on_the_comp = comp_space_effects(layer);
        let content = match on_the_comp {
            true => None,
            false => self.plan_content(layer, false).ok().flatten(),
        };
        let size = match content {
            None if on_the_comp => comp.rect(),
            None | Some(Content::VectorSurface) => return None,
            Some(Content::Solid { rect, .. } | Content::Fill { rect, .. }) => rect,
            Some(Content::Source(source, _) | Content::Mix(source, _)) => source.bounds().to_rect(),
            Some(Content::Comp(inner)) => inner.rect(),
        }
        .round_out();
        // (In space a pre-comp keeps its frame, and what the effect puts outside it.)
        let in_space = !on_the_comp && layer.matrix_3d.is_some();
        if in_space || [size.x0, size.y0] != [0, 0] {
            return None;
        }
        // (In whole pixels of the comp, whatever is drawn.)
        let frame = self.effect_frame(comp, layer, size, 1.0);
        let (at, moved) = planned.iter().rev().find_map(|(effect, instance)| {
            let params = frame.params(instance);
            let samples = self.parameter_samples(&**effect, instance, &frame, &params);
            let params = EffectParams {
                parameter_samples: &samples,
                ..params
            };
            let moved = effect.moved(&params)?;
            let limited = |limit: &crate::input::EffectLimit| limit.effect == instance.path;
            let shown = |to: &DAffine2| crate::geom::axis_scales(to).max_element();
            let smaller = moved
                .shutter
                .iter()
                .chain([&moved.to])
                .all(|to| shown(to) < 1.0);
            let sharp = self.native_motion_blur || moved.shutter.is_empty();
            let good = smaller && sharp && !layer.effect_limits.iter().any(limited);
            let at = layer.effects.iter().position(|e| e.path == instance.path)?;
            good.then_some((at, moved))
        })?;
        let still = |samples: &Arc<[crate::LayerSample]>| -> Arc<[crate::LayerSample]> {
            let here = crate::LayerSample {
                transform: DAffine2::IDENTITY,
                matrix_3d: None,
            };
            samples.iter().map(|_| here).collect()
        };
        // What there is before that effect: the layer where it is in the comp or, when its
        // effects draw in its own pixels, as it is.
        let mut before = RenderLayer {
            visible: true,
            active: true,
            inert: false,
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            preserve_transparency: false,
            track_matte: None,
            layer_styles: None,
            effects: layer.effects[..at].to_vec(),
            ..layer.clone()
        };
        let mut after = RenderLayer {
            masks: Vec::new(),
            effects: layer.effects[at + 1..].to_vec(),
            continuous: true,
            extrusion: 0.0,
            read_as: None,
            ..layer.clone()
        };
        let placed = if on_the_comp { &mut after } else { &mut before };
        placed.transform = DAffine2::IDENTITY;
        placed.matrix_3d = None;
        placed.motion_samples = still(&layer.motion_samples);
        let mut inner = comp.clone();
        inner.layers.iter_mut().for_each(|l| l.visible = false);
        let mover = RenderLayer {
            content: LayerContent::Comp(Arc::new({
                inner.layers[index] = before;
                inner
            })),
            transform: moved.to,
            opacity: moved.opacity,
            motion_samples: (moved.shutter.iter())
                .map(|&transform| crate::LayerSample {
                    transform,
                    matrix_3d: None,
                })
                .collect(),
            matrix_3d: None,
            blend_mode: BlendMode::Normal,
            preserve_transparency: false,
            track_matte: None,
            layer_styles: None,
            effects: Vec::new(),
            effect_limits: Vec::new(),
            ..after.clone()
        };
        after.content = LayerContent::Comp(Arc::new(RenderComp {
            width: size.width(),
            height: size.height(),
            layers: vec![mover],
            camera: None,
            lights: Vec::new(),
            motion_blur: None,
            ..comp.clone()
        }));
        let mut apart = comp.clone();
        apart.layers[index] = after;
        Some(apart)
    }

    /// [`Self::layer_image`], in coarser pixels where a picture of it would be too large.
    pub(super) fn layer_image_in_room(
        &mut self,
        comp: &RenderComp,
        layer: &RenderLayer,
        stage: &LayerStage,
        scale: f64,
        depth: usize,
    ) -> Result<Option<NodeId>, RenderError> {
        let outer = std::mem::take(&mut self.crowded);
        let planned = self.layer_image(comp, layer, stage.clone(), scale, depth);
        let crowded = std::mem::replace(&mut self.crowded, outer);
        let first = match planned {
            Ok(Some(node)) if crowded => node,
            planned => return planned,
        };
        let (mut times, mut node) = (1.0, first);
        loop {
            let (over, _) = self.needs(&self.room, &[node]);
            if over <= 1.0 {
                break;
            }
            let Some(next) = Room::next(times, over) else {
                self.crowded = true;
                return Ok(Some(first));
            };
            times = next;
            let widened = self.widened;
            self.widened = widened * times;
            let again = self.layer_image(comp, layer, stage.clone(), scale * times, depth);
            (self.widened, self.crowded) = (widened, outer);
            let again = again?;
            match again {
                Some(again) => node = again,
                None => return Ok(None),
            }
        }
        if times > (self.allowed / FINE_ENOUGH).max(1.0) + 1e-6 {
            self.coarse.insert(node, layer.path.clone());
        } else {
            self.coarse.remove(&node);
        }
        Ok(Some(node))
    }

    /// The frame, `rect` of `comp`, `times` as coarse and enlarged.
    pub(super) fn coarser_frame(
        &mut self,
        comp: &RenderComp,
        rect: IRect,
        scale: f64,
        times: u32,
    ) -> Result<NodeId, RenderError> {
        if times <= 1 {
            return self.composite(comp, rect, scale, 0, false);
        }
        let times = f64::from(times);
        let picture = self.composite(comp, coarser(rect, times), scale * times, 0, false)?;
        let key = self.nodes[picture.index()].key;
        // (Not drawn as a layer is, whose edges are soft.)
        Ok(self.push(Node {
            kind: NodeKind::Mix(MixNode {
                layer: comp.path.clone(),
                base: picture,
                over: picture,
                alpha: None,
                coverage: MixCoverage::Weight(1.0),
            }),
            rect,
            pixel_scale: scale,
            key: hash_of(&("coarser frame", key, rect, scale.to_bits())),
            cacheable: false,
        }))
    }

    /// How much coarser than `times` the frame `output` has to be drawn for all of its
    /// pictures to have room, and the layer that needs it: the graphics card does not make one
    /// of them that is no layer's own, as what an adjustment layer reads. `None`: it is good,
    /// or nothing helps.
    pub(super) fn too_large(
        &self,
        output: NodeId,
        times: u32,
        comp: &RenderComp,
    ) -> Option<(u32, PrimPath)> {
        let room = Room {
            texels: u64::MAX,
            ..self.room
        };
        if !self.crowded || room.lacks(&self.nodes[output.index()]) {
            return None;
        }
        let (over, which) = self.needs(&room, &[output]);
        let which = which.filter(|_| over > 1.0)?;
        let times = Room::next(f64::from(times), over)?;
        let layer = self.owners[which.index()].clone();
        Some((times as u32, layer.unwrap_or_else(|| comp.path.clone())))
    }

    /// The layers in the frame `output` that are visibly coarser than they would be.
    pub(super) fn drawn_coarser(&self, output: NodeId) -> Vec<PrimPath> {
        if self.coarse.is_empty() {
            return Vec::new();
        }
        let mut seen = FxHashSet::default();
        let mut next = vec![output];
        let mut layers = std::collections::BTreeSet::new();
        while let Some(id) = next.pop() {
            if seen.insert(id) {
                layers.extend(self.coarse.get(&id).cloned());
                self.nodes[id.index()]
                    .kind
                    .for_each_input(|id| next.push(id));
            }
        }
        layers.into_iter().collect()
    }
}
