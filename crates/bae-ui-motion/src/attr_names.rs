//! What the attributes are called that are no property of the Timeline: the
//! switches, the settings of a comp, an item or the project. For the texts that
//! say what was changed ([`crate::attr_display_name`]).

use bae_model::PrimType;

/// The English name of `attr` of a prim of type `prim_type`, `None` for what
/// [`crate::common::attr_label`] knows.
pub(crate) fn of(prim_type: Option<&PrimType>, attr: &str) -> Option<&'static str> {
    let of_comp = prim_type == Some(&PrimType::COMP);
    if attr.starts_with("default_camera:") {
        return Some("Default Camera");
    }
    if attr.starts_with("file:") || attr.starts_with("sequence:") {
        return Some("File");
    }
    if attr.starts_with(bae_model::essential::OVERRIDE_PREFIX) {
        return Some("Essential Properties");
    }
    if prim_type == Some(&PrimType::MOTION_TRACKER) && attr != "name" {
        return Some("Motion Tracker Options");
    }
    if attr.starts_with("model:") && prim_type == Some(&PrimType::ASSET) {
        return Some("Model");
    }
    if attr.starts_with("pressure:") {
        return Some("Stroke Options");
    }
    Some(match attr {
        // A layer's switches and columns.
        "enabled" if prim_type == Some(&PrimType::LAYER) => "Video",
        "enabled" => "Enabled",
        "audio_enabled" => "Audio",
        "solo" => "Solo",
        "locked" => "Locked",
        "shy" => "Shy",
        "collapse_transformation" => "Collapse Transformations",
        "quality" => "Quality",
        "sampling" => "Sampling",
        "effects_enabled" => "Effects",
        "frame_blending" => "Frame Blending",
        "motion_blur" => "Motion Blur",
        "adjustment_layer" => "Adjustment Layer",
        "three_d" => "3D Layer",
        "guide" => "Guide Layer",
        "environment_layer" => "Environment Layer",
        "blend_mode" => "Blend Mode",
        "preserve_transparency" => "Preserve Transparency",
        "track_matte" | "track_matte_layer" => "Track Matte",
        "parent" => "Parent & Link",
        "markers_locked" => "Lock Markers",
        "label" => "Label",
        "comment" => "Comment",
        "name" | "essential_name" => "Name",
        "source" => "Source",
        "kind" | "camera:type" | "operator" | "selector_type" | "star_type" | "one_node" => "Type",
        "light:type" => "Light Type",
        "in_point" => "In Point",
        "out_point" => "Out Point",
        "start_time" => "Start Time",
        "stretch" => "Stretch",
        "duration" => "Duration",
        "time_remap_enabled" => "Time Remap",
        "auto_orient" => "Auto-Orientation",
        "transform:separate_dimensions" => "Separate Dimensions",
        "transform:scale_unlinked"
        | "animator:scale_unlinked"
        | "repeater:scale_unlinked"
        | "size_unlinked"
        | "feather_unlinked" => "Constrain Proportions",
        "text:per_char_3d" => "Per-character 3D",
        "solid_color" => "Solid Color",
        // Masks and shapes.
        "mode" if prim_type == Some(&PrimType::MASK) => "Mask Mode",
        "text:path_mask_mode" => "Mask Mode",
        "mesh:shape" => "Shape",
        "inverted" => "Inverted",
        "feather_falloff" => "Feather Falloff",
        "roto_bezier" => "RotoBezier",
        "direction" => "Shape Direction",
        "dashes" => "Dashes",
        "color_stops" | "opacity_stops" => "Colors",
        "trim:start" => "Start",
        "trim:end" => "End",
        "trim:offset" | "repeater:offset" => "Offset",
        "trim:mode" | "merge:mode" => "Mode",
        "repeater:copies" | "offset:copies" => "Copies",
        "offset:copy_offset" => "Copy Offset",
        "offset:line_join" => "Line Join",
        "offset:miter_limit" => "Miter Limit",
        "offset:amount" | "pucker_bloat:amount" => "Amount",
        "repeater:composite" => "Composite",
        "repeater:anchor_point" => "Anchor Point",
        "repeater:position" => "Position",
        "repeater:scale" => "Scale",
        "repeater:rotation" => "Rotation",
        "repeater:start_opacity" => "Start Opacity",
        "repeater:end_opacity" => "End Opacity",
        "round_corners:radius" => "Radius",
        "twist:angle" => "Angle",
        "twist:center" => "Twist Center",
        "zig_zag:size" => "Size",
        "zig_zag:detail" => "Ridges per segment",
        "zig_zag:points" => "Points",
        // Comps.
        "width" if of_comp || prim_type == Some(&PrimType::ASSET) => "Width",
        "height" => "Height",
        "frame_rate" => "Frame Rate",
        "pixel_aspect" => "Pixel Aspect Ratio",
        "bg_color" => "Background Color",
        "display_start_time" => "Start Timecode",
        "drop_frame" => "Drop Frame",
        "work_area_start" | "work_area_duration" => "Work Area",
        "resolution" => "Resolution",
        "renderer" => "Renderer",
        "draft_3d" => "Draft 3D",
        "hide_shy_layers" => "Hide Shy Layers",
        "hide_locked_masks" => "Hide Locked Masks",
        "shutter_angle" => "Shutter Angle",
        "shutter_phase" => "Shutter Phase",
        "motion_blur_samples" => "Samples Per Frame",
        "motion_blur_adaptive_limit" => "Adaptive Sample Limit",
        "preserve_resolution" => "Preserve resolution when nested",
        "preserve_frame_rate" => "Preserve frame rate when nested",
        "poster_time" => "Poster Time",
        "guides" | "guide_colors" => "Guides",
        // Footage.
        "alpha_mode" | "premultiply_color" | "invert_alpha" => "Alpha Interpretation",
        "preserve_rgb" => "Preserve RGB",
        "color_space" => "Color Space",
        "loop" => "Loop",
        "linear_light" => "Interpret As Linear Light",
        "has_audio" | "has_video" => "File",
        // The project.
        "bit_depth" => "Color Depth",
        "working_space" => "Working Space",
        "linearize" => "Linearize Working Space",
        "blend_colors_using_gamma_1" => "Blend Colors Using 1.0 Gamma",
        "time_display" => "Time Display Style",
        "expression_engine" => "Expressions Engine",
        // Markers, strokes and pins.
        "time" => "Time",
        "chapter" | "cue_point_name" | "frame_target" | "url" | "segment" => "Marker",
        "protected_region" => "Protected Region",
        "diameter" => "Diameter",
        "hardness" => "Hardness",
        "angle" => "Angle",
        "flow" => "Flow",
        "spacing" => "Spacing",
        "channels" | "channel" => "Channel",
        "tool" | "erase" | "timing" => "Stroke Options",
        "pin_type" => "Pin Type",
        "rest" => "Position",
        "mesh" => "Mesh",
        "scale" => "Scale",
        "confidence" => "Confidence",
        "target" | "target_attr" => "Essential Properties",
        "match_name" | "plugin:id" | "plugin:version" | "state" | "definition" => "Effect",
        "extent" => "Extent",
        "in_front" => "In Front",
        "attach_point" | "attach_offset" => "Attach Point",
        "feature_center" => "Feature Center",
        "feature_size" => "Feature Size",
        "search_offset" => "Search Offset",
        "search_size" => "Search Size",
        "clone:source" => "Clone Source",
        "clone:offset" => "Offset",
        "clone:time" | "clone:time_shift" => "Clone Time Shift",
        "clone:lock_time" => "Lock Source Time",
        _ => return None,
    })
}

pub(crate) const ZH: &[(&str, &str)] = &[
    ("Default Camera", "默认摄像机"),
    ("Per-character 3D", "逐字 3D 化"),
    ("Shape Direction", "形状方向"),
    ("Twist Center", "扭转中心"),
    ("Preserve frame rate when nested", "在嵌套时保留帧速率"),
    ("Poster Time", "海报时间"),
    ("Alpha Interpretation", "Alpha 的解释方式"),
    ("Color Depth", "颜色深度"),
    ("Expressions Engine", "表达式引擎"),
    ("Start Time", "开始时间"),
    ("Model", "模型"),
    ("Interpret As Linear Light", "解释为线性光"),
    // What has no name anywhere: a parameter of an effect that is not here, a
    // setting only After Effects uses.
    ("a parameter", "一个参数"),
    ("a setting", "一项设置"),
];

#[cfg(test)]
mod tests {
    use bae_model::schema;

    /// Every attribute of what people can change has a Chinese name: none is
    /// shown as the program writes it.
    #[test]
    fn every_attribute_has_a_name_in_chinese() {
        // With every table of the app's: they are where the words are first used.
        let mut app = bae_app::AppBuilder::new();
        app.add_module(crate::MotionUiModule);
        // (Storyboards and edits: in no window yet.)
        const LATER: [&str; 7] = [
            "Artboard", "Board", "Panel", "Shot", "Sequence", "Track", "Clip",
        ];
        // (In AE's own words in both languages; what is said in Chinese is not in a table.)
        const AS_IT_IS: [&str; 2] = ["RotoBezier", "Cycles"];
        let mut raw = Vec::new();
        for s in schema::SCHEMAS {
            if LATER.contains(&s.prim_type.as_str()) {
                continue;
            }
            for a in schema::attr_defs(&s.prim_type) {
                let name = crate::attr_name_of(Some(&s.prim_type), None, a.name);
                if !bae_ui::i18n::has_translation(&name) && !AS_IT_IS.contains(&name.as_str()) {
                    raw.push(format!("{} {}: {name}", s.prim_type, a.name));
                }
            }
        }
        assert!(raw.is_empty(), "{raw:#?}");
    }
}
