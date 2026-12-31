//! Resolve paint servers and walk drawable elements in document order.
use super::*;
impl<'a> Reader<'a, '_> {
    fn paint_server(&self, value: &str) -> Option<Node<'a>> {
        let id = value.strip_prefix("url(#")?.strip_suffix(')')?;
        self.ids.get(id).copied()
    }
    fn gradient(&mut self, g: Node<'a>, bounds: Rect, m: Affine) -> Result<Brush> {
        let mut chain = vec![g];
        while let Some(href) = reference(*chain.last().unwrap()) {
            let Some(&base) = self
                .ids
                .get(href)
                .filter(|b| chain.len() < 16 && !chain.contains(b))
            else {
                self.skip("gradient href");
                break;
            };
            chain.push(base);
        }
        let attr = |k: &str| chain.iter().find_map(|n| n.attribute(k));
        if attr("spreadMethod").is_some_and(|s| s != "pad") {
            self.skip("spreadMethod");
        }
        let user = attr("gradientUnits") == Some("userSpaceOnUse");
        let mut rect = self.view;
        let mut m = m;
        if !user {
            rect = Rect::new(0., 0., 1., 1.);
            m *= Affine::translate(bounds.origin().to_vec2())
                * Affine::scale_non_uniform(bounds.width().max(1e-6), bounds.height().max(1e-6));
        }
        let transform = m * transform(attr("gradientTransform").unwrap_or(""))?;
        if !transform.is_finite() || transform.determinant().abs() < 1e-14 {
            return Err(BAD);
        }
        let at = |key: &str, default: &str, base: f64, size: f64| {
            let v = attr(key).unwrap_or(default);
            number(v).map(|p| if v.ends_with('%') { base + p * size } else { p })
        };
        let x = |k: &str, d: &str| at(k, d, rect.x0, rect.width());
        let y = |k: &str, d: &str| at(k, d, rect.y0, rect.height());
        let (kind, start, end) = match g.tag_name().name() {
            "linearGradient" => (
                GradientKind::Linear,
                Point::new(x("x1", "0%")?, y("y1", "0%")?),
                Point::new(x("x2", "100%")?, y("y2", "0%")?),
            ),
            "radialGradient" => {
                let (cx, cy) = (x("cx", "50%")?, y("cy", "50%")?);
                let diagonal = rect.width().hypot(rect.height()) / std::f64::consts::SQRT_2;
                let r = at("r", "50%", 0., diagonal)?;
                if r <= 0. {
                    return Err(BAD);
                }
                let dx = x("fx", attr("cx").unwrap_or("50%"))? - cx;
                let dy = y("fy", attr("cy").unwrap_or("50%"))? - cy;
                (
                    GradientKind::Radial {
                        highlight_length: (100. * dx.hypot(dy) / r).min(100.),
                        highlight_angle: dy.atan2(dx).to_degrees(),
                    },
                    Point::new(cx, cy),
                    Point::new(cx + r, cy),
                )
            }
            _ => return Err(BAD),
        };
        let mut stops = Vec::new();
        let mut last = 0f32;
        let stops_node = chain
            .iter()
            .find(|n| n.children().any(|s| s.has_tag_name("stop")))
            .ok_or(BAD)?;
        for stop in stops_node.children().filter(|n| n.has_tag_name("stop")) {
            let s = self.style(stop, &Style::new())?;
            let mut color = color(s.get("stop-color").copied().unwrap_or("black"))?;
            color[3] *= number(s.get("stop-opacity").copied().unwrap_or("1"))?.clamp(0., 1.) as f32;
            last = (number(stop.attribute("offset").unwrap_or("0"))? as f32).clamp(last, 1.);
            stops.push(GradientStop {
                offset: last,
                color,
            });
        }
        if let [one] = stops.as_slice() {
            return Ok(Brush::Solid(one.color));
        }
        Ok(Brush::Gradient(Gradient {
            kind,
            start,
            end,
            stops,
            transform,
        }))
    }

    pub(super) fn walk(
        &mut self,
        n: Node<'a>,
        m: Affine,
        parent: &Style<'a>,
        depth: u8,
        out: &mut Vec<AiItem>,
    ) -> Result<()> {
        let view = self.view;
        let result = self.element(n, m, parent, depth, out);
        self.view = view;
        if result == Err(BAD) {
            self.skip(n.tag_name().name());
            return Ok(());
        }
        result
    }
    fn element(
        &mut self,
        n: Node<'a>,
        mut m: Affine,
        parent: &Style<'a>,
        depth: u8,
        out: &mut Vec<AiItem>,
    ) -> Result<()> {
        if depth >= 48 {
            return Err(LARGE);
        }
        self.charge(32 + n.attributes().map(|a| a.value().len() / 8).sum::<usize>())?;
        let tag = n.tag_name().name();
        let ignored = "clipPath style defs title desc metadata linearGradient radialGradient";
        if ignored.split_ascii_whitespace().any(|key| key == tag) {
            return Ok(());
        }
        let style = self.style(n, parent)?;
        let get = |k: &str, d: &'a str| style.get(k).copied().unwrap_or(d);
        if get("display", "") == "none" || get("visibility", "") == "hidden" {
            return Ok(());
        }
        let view = self.view;
        let dim = |key: &str, default: f64| {
            let Some(v) = n.attribute(key) else {
                return Ok(default);
            };
            let percent = if matches!(key, "y" | "cy" | "ry" | "height" | "y1" | "y2") {
                view.height()
            } else {
                view.width()
            };
            number(v).map(|p| if v.ends_with('%') { percent * p } else { p })
        };
        let num = |k: &str| dim(k, 0.);
        let opacity = number(get("opacity", "1"))
            .unwrap_or_else(|_| {
                self.skip("opacity");
                1.
            })
            .clamp(0., 1.);
        m *= transform(n.attribute("transform").unwrap_or("")).unwrap_or_else(|_| {
            self.skip("transform");
            Affine::IDENTITY
        });
        if depth > 0 && matches!(tag, "svg" | "symbol") {
            let (_, child, fit) = viewport(n, Some(view), self.skipped)?;
            self.view = child;
            m *= Affine::translate((num("x")?, num("y")?)) * fit;
        }
        if !m.is_finite() || m.as_coeffs().iter().any(|c| c.abs() > 1e8) {
            return Err(BAD);
        }
        let mut clip = None;
        if let Some(value) = style.get("clip-path").filter(|c| **c != "none") {
            let shape = self
                .paint_server(value)
                .filter(|n| {
                    n.has_tag_name("clipPath")
                        && !n.has_attribute("transform")
                        && n.attribute("clipPathUnits") != Some("objectBoundingBox")
                })
                .and_then(|n| n.first_element_child());
            let full = shape.is_some_and(|r| {
                let len = |k: &str| number(r.attribute(k).unwrap_or("0")).unwrap_or_default();
                let (x, y) = (len("x"), len("y"));
                r.has_tag_name("rect")
                    && !r.has_attribute("transform")
                    && !n.has_attribute("transform")
                    && len("rx") == 0.
                    && len("ry") == 0.
                    && Rect::new(x, y, x + len("width"), y + len("height")).contains_rect(view)
            });
            if !full {
                let mut paths = Vec::new();
                let at_top = depth == 0
                    || depth == 1
                        && !parent.contains_key("opacity")
                        && !parent.contains_key("clip-path");
                if at_top
                    && matches!(tag, "g" | "svg")
                    && let Some(s) = shape.filter(|s| s.next_sibling_element().is_none())
                {
                    self.walk(s, m, &Style::new(), depth + 1, &mut paths)?;
                }
                if let Some(AiItem::Path(p)) = paths.pop() {
                    clip = Some(p.subpaths)
                } else {
                    self.skip("clip-path");
                }
            }
        }
        let name = n.attribute("id").map(|s| s.chars().take(128).collect());
        if matches!(tag, "svg" | "g" | "use" | "symbol" | "switch" | "a") {
            let mut group = AiGroup::new(name);
            group.opacity = opacity;
            group.clip = clip;
            if tag == "use" {
                let target = reference(n).and_then(|id| self.ids.get(id)).copied();
                if let Some(t) = target {
                    m *= Affine::translate((num("x")?, num("y")?));
                    if matches!(t.tag_name().name(), "svg" | "symbol") {
                        let w = dim("width", view.width())?;
                        self.view = Rect::new(0., 0., w, dim("height", view.height())?);
                    }
                    self.walk(t, m, &style, depth + 1, &mut group.items)?;
                } else {
                    self.skip("use");
                }
            } else {
                for child in n.children().filter(|c| c.is_element()) {
                    if !child.has_tag_name("symbol") {
                        self.walk(child, m, &style, depth + 1, &mut group.items)?;
                    }
                    if tag == "switch" && !group.items.is_empty() {
                        break;
                    }
                }
                group.items.reverse();
            }
            if depth == 0 && opacity == 1.0 && group.clip.is_none() {
                out.extend(group.items);
            } else if !group.items.is_empty() {
                out.push(AiItem::Group(group));
            }
            return Ok(());
        }
        let mut p = match tag {
            "path" => {
                let d = n.attribute("d").unwrap_or("");
                self.charge(d.len() / 3)?;
                if d.contains(['A', 'a'])
                    && (d.contains(['e', 'E'])
                        || d.len() > 65536
                        || d.split(|c: char| !c.is_ascii_digit() && c != '.').any(|v| {
                            v.parse::<f64>()
                                .is_ok_and(|v| v > 1e7 || v > 0. && v < 1e-5)
                        }))
                {
                    return Err(BAD);
                }
                BezPath::from_svg(d).map_err(|_| BAD)?
            }
            "rect" => {
                let (x, y) = (num("x")?, num("y")?);
                let (w, h) = (num("width")?, num("height")?);
                let rx = dim("rx", num("ry")?)?.min(w / 2.);
                let ry = dim("ry", num("rx")?)?.min(h / 2.);
                let (r, sy) = if rx.min(ry) > 0. {
                    (rx, ry / rx)
                } else {
                    (0., 1.)
                };
                Affine::translate((x, y))
                    * Affine::scale_non_uniform(1., sy)
                    * Rect::new(0., 0., w, h / sy).to_rounded_rect(r).to_path(0.1)
            }
            "circle" | "ellipse" => {
                let r = num("r")?;
                let r = (dim("rx", r)?, dim("ry", r)?);
                Ellipse::new((num("cx")?, num("cy")?), r, 0.).to_path(0.1)
            }
            "line" => {
                kurbo::Line::new((num("x1")?, num("y1")?), (num("x2")?, num("y2")?)).to_path(0.1)
            }
            "polyline" | "polygon" => {
                let data = n.attribute("points").ok_or(BAD)?;
                self.charge(data.len() / 3)?;
                if data.contains(['a', 'A']) {
                    return Err(BAD);
                }
                let close = if tag == "polygon" { "Z" } else { "" };
                BezPath::from_svg(&format!("M{data}{close}")).map_err(|_| BAD)?
            }
            other => {
                self.skip(other);
                return Ok(());
            }
        };
        self.charge(p.elements().len())?;
        if !p.is_finite() {
            return Err(BAD);
        }
        let bounds = p.bounding_box();
        p.apply_affine(m);
        if !p.is_finite() {
            return Err(BAD);
        }
        let mut path = AiPath::new(bae_vector::path::from_bez_path(&p));
        path.name = name;
        path.opacity = opacity;
        for (key, default, alpha) in [
            ("stroke", "none", "stroke-opacity"),
            ("fill", "black", "fill-opacity"),
        ] {
            let value = get(key, default);
            let brush = match value {
                "none" => continue,
                v if v.starts_with("url(") => self
                    .paint_server(v)
                    .ok_or(BAD)
                    .and_then(|g| self.gradient(g, bounds, m)),
                "currentColor" => color(get("color", "black")).map(Brush::Solid),
                v => color(v).map(Brush::Solid),
            };
            let brush = match brush {
                Err(BAD) => {
                    self.skip(key);
                    continue;
                }
                b => b?,
            };
            let kind = if key == "stroke" {
                let width = number(get("stroke-width", "1"))? * m.determinant().abs().sqrt();
                if width <= 0. {
                    continue;
                }
                let cap = match get("stroke-linecap", "") {
                    "round" => LineCap::Round,
                    "square" => LineCap::Projecting,
                    _ => LineCap::Butt,
                };
                let join = match get("stroke-linejoin", "") {
                    "round" => LineJoin::Round,
                    "bevel" => LineJoin::Bevel,
                    _ => LineJoin::Miter,
                };
                let scale = m.determinant().abs().sqrt();
                let dash = get("stroke-dasharray", "none");
                let mut dashes = list(if dash == "none" { "" } else { dash })?;
                if dashes.iter().any(|v| *v < 0.) || dashes.iter().all(|v| *v == 0.) {
                    dashes.clear();
                }
                for d in &mut dashes {
                    *d *= scale;
                }
                if !dashes.len().is_multiple_of(2) {
                    dashes.extend_from_within(..);
                }
                if dashes.len() > 6 && matches!(brush, Brush::Gradient(_)) {
                    self.skip("stroke-dasharray");
                }
                let dash_offset = number(get("stroke-dashoffset", "0"))? * scale;
                let miter_limit = number(get("stroke-miterlimit", "4"))?.max(1.);
                PaintKind::Stroke(StrokeStyle {
                    width,
                    cap,
                    join,
                    dashes,
                    dash_offset,
                    miter_limit,
                    ..Default::default()
                })
            } else {
                PaintKind::Fill(if get("fill-rule", "") == "evenodd" {
                    FillRule::EvenOdd
                } else {
                    FillRule::NonZero
                })
            };
            path.paints.push(Paint {
                kind,
                brush,
                opacity: number(get(alpha, "1"))?.clamp(0., 1.),
                blend: Default::default(),
                composite: Default::default(),
            });
        }
        for child in n.children().filter(|n| n.is_element()) {
            self.skip(child.tag_name().name());
        }
        if !path.paints.is_empty() && !path.subpaths.is_empty() {
            out.push(AiItem::Path(path));
        }
        Ok(())
    }
}
