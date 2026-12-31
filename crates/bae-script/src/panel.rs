//! Project operations available to installed web panels. Never route a page's
//! JSON to the menu dispatcher, an agent tool, or a script entry point.

use crate::ProjectAccess;
use bae_model::{CommandError, DynCommand, Stage, Transaction};
use serde::Deserialize;
use serde_json::{Value as Json, json};
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// Every built-in command has an explicit decision. Unknown commands are
/// refused; the registry test reports the ones still needing a review.
pub fn classify(id: &str) -> Option<Result<(), &'static str>> {
    Some(match id {
        "attr.set"
        | "attr.set_at"
        | "attr.set_many"
        | "camera.create_orbit_null"
        | "camera.set_settings"
        | "comp.create"
        | "comp.create_from_items"
        | "comp.crop"
        | "comp.insert_time"
        | "comp.lift_work_area"
        | "comp.set_poster_time"
        | "comp.set_settings"
        | "comp.set_switch"
        | "comp.set_work_area"
        | "comp.trim_to_work_area"
        | "content.delete"
        | "content.reorder"
        | "effect.duplicate"
        | "effect.remove"
        | "effect.remove_all"
        | "effect.reorder"
        | "effect.set_enabled"
        | "folder.create"
        | "item.delete"
        | "item.duplicate"
        | "item.move"
        | "key.set"
        | "layer.apply_scene_edits"
        | "layer.auto_orient"
        | "layer.delete"
        | "layer.duplicate"
        | "layer.freeze_frame"
        | "layer.freeze_on_last_frame"
        | "layer.precompose"
        | "layer.reorder"
        | "layer.sequence"
        | "layer.set_attr"
        | "layer.set_name"
        | "layer.set_parent"
        | "layer.set_track_matte"
        | "layer.shift_time"
        | "layer.solo_only"
        | "layer.split"
        | "layer.time_remap"
        | "layer.time_reverse"
        | "layer.time_stretch"
        | "layer.trim"
        | "light.control_with_camera"
        | "light.set_settings"
        | "marker.delete"
        | "marker.lock"
        | "marker.move"
        | "marker.update_from_source"
        | "mask.create"
        | "path.delete_vertex"
        | "path.edit_whole"
        | "path.insert_vertex"
        | "path.set_vertices"
        | "shape.add"
        | "shape.add_dash"
        | "shape.add_item"
        | "shape.convert_to_path"
        | "shape.group"
        | "shape.remove_dash"
        | "shape.set_paint"
        | "shape.ungroup"
        | "solid.set_settings" => Ok(()),
        "attr.bake_expression" | "attr.set_expression" | "attr.set_expressions" | "script.run" => {
            Err("Scripts can request resources outside panel permissions")
        }
        "ae.import"
        | "ai.import"
        | "asset.relink"
        | "asset.set_file"
        | "asset.set_files"
        | "audio.create_amplitude_layer"
        | "data.create_keyframes"
        | "effect.apply_preset"
        | "essential.replace_media"
        | "footage.interpret"
        | "item.import"
        | "item.import_photoshop"
        | "item.import_replace_usage"
        | "item.new"
        | "item.reload_files"
        | "item.reload_photoshop"
        | "item.replace_file"
        | "item.set_proxy"
        | "item.set_proxy_enabled"
        | "layer.add_artwork"
        | "layer.create_mesh"
        | "layer.create_shapes_from_vector"
        | "layer.paste_artwork"
        | "layer.set_model_clip"
        | "package.collect"
        | "package.pack"
        | "package.scan"
        | "package.unpack"
        | "roto.freeze"
        | "vision.delete_unused_fills"
        | "vision.fill_layer"
        | "vision.reference_frame" => Err("Requires files, footage, a proxy or a render"),
        "layer.convert_to_editable_text"
        | "layer.create"
        | "layer.create_many"
        | "text.add_selector"
        | "text.animate"
        | "text.convert_kind"
        | "text.convert_orientation"
        | "text.create"
        | "text.create_animator"
        | "text.create_masks"
        | "text.create_shapes"
        | "text.paste_formatting"
        | "text.per_character_3d"
        | "text.remove_animators"
        | "text.set_box"
        | "text.set_path"
        | "text.set_style"
        | "text.set_text" => Err("May supply fonts, text documents or other resources"),
        "content.duplicate"
        | "content.paste"
        | "effect.paste"
        | "item.paste"
        | "item.set_metadata"
        | "key.edit"
        | "key.paste"
        | "key.paste_many"
        | "layer.paste"
        | "layer.slip"
        | "layer.styles"
        | "marker.add"
        | "marker.edit"
        | "prim.create"
        | "prim.set_references"
        | "project.set_settings" => Err("Can import arbitrary attributes or serialized state"),
        "opinion.move"
        | "opinion.move_up"
        | "proposal.accept"
        | "proposal.reject"
        | "proposal.use_proposed"
        | "sublayer.create"
        | "sublayer.merge"
        | "sublayer.set_edit_target"
        | "version.revert" => Err("Changes edit authority, versions or the layer stack"),
        "attr.clear"
        | "attr.constrain"
        | "attr.set_animated"
        | "camera.create_stereo_rig"
        | "effect.apply"
        | "effect.renumber_params"
        | "effect.reset"
        | "essential.add"
        | "essential.add_comment"
        | "essential.add_group"
        | "essential.move"
        | "essential.remove"
        | "essential.rename"
        | "key.delete"
        | "key.ease"
        | "key.exponential_scale"
        | "key.move"
        | "key.remove"
        | "key.reverse"
        | "key.set_interpolation"
        | "layer.create_3d_instance"
        | "layer.null_controllers"
        | "light.create_environment_background"
        | "tracker.apply"
        | "transform.separate_dimensions" => {
            Err("Requires unrestricted property, effect or expression access")
        }
        "camera_tracker.attach"
        | "camera_tracker.record"
        | "mask.auto_trace"
        | "paint.add_stroke"
        | "paint.extend_stroke"
        | "paint.set_span"
        | "puppet.add_pin"
        | "puppet.delete_pins"
        | "puppet.set_mesh"
        | "roto.span"
        | "roto.stroke"
        | "tracker.add_point"
        | "tracker.configure"
        | "tracker.create"
        | "tracker.record"
        | "tracker.record_stabilization"
        | "tracker.reset" => Err("May carry external tracking, brush or mask data"),
        "item.consolidate"
        | "item.reduce"
        | "item.remove_unused"
        | "item.replace_usage"
        | "item.replace_with_precomp"
        | "layer.replace_source"
        | "layer.unprecompose"
        | "prim.delete"
        | "prim.move"
        | "prim.rename" => Err("Project-wide cleanup or low-level model operations"),
        _ => return None,
    })
}

// Generic property commands can otherwise give a loader (LUTs, fonts,
// footage, proxies...) a path even though the command itself opens no file.
// Admit only numeric transforms, effect parameters and selected switches.
fn numeric(edit: &Json, value: &Json) -> bool {
    let Some(attr) = edit["attr"].as_str() else {
        return false;
    };
    let allowed = matches!(
        attr,
        "transform:anchor"
            | "transform:position"
            | "transform:rotation"
            | "transform:scale"
            | "transform:opacity"
            | "transform:orientation"
    ) || bae_model::effect::param_id(attr).is_some();
    allowed
        && matches!(
            value["type"].as_str(),
            Some("float" | "int" | "bool" | "vec2" | "vec3" | "color")
        )
}

fn check(id: &str, cmd: &dyn DynCommand, params: &Json) -> Result<(), String> {
    crate::host::check_command(id, cmd, params)?;
    classify(id).ok_or("command unavailable to panels")??;
    if cmd.info().owner.is_some() || cmd.info().id != id {
        return Err("only built-in model commands are available".into());
    }
    // serde also decodes a struct from a positional array. Check precisely
    // the object representation that we inspected, including nested edits.
    if !params.is_object()
        || [
            bae_model::BY_ITSELF,
            bae_model::PREVIEW,
            bae_model::UNDO_GROUP,
            bae_model::UNDO_LABEL,
        ]
        .iter()
        .any(|key| params.get(*key).is_some())
    {
        return Err("expected command parameters without host controls".into());
    }
    let valid = match id {
        "attr.set" | "attr.set_at" => numeric(params, &params["value"]),
        "key.set" => numeric(params, &params["keyframe"]["value"]),
        "attr.set_many" => params["edits"]
            .as_array()
            .is_some_and(|edits| edits.iter().all(|edit| numeric(edit, &edit["value"]))),
        "layer.set_attr" => {
            matches!(
                params["attr"].as_str(),
                Some(
                    "enabled"
                        | "solo"
                        | "shy"
                        | "audio_enabled"
                        | "effects_enabled"
                        | "motion_blur"
                        | "guide"
                )
            ) && params["value"]["type"] == "bool"
                && params.get("sampling").is_none()
        }
        _ => true,
    };
    if !valid {
        return Err("property unavailable to panels".into());
    }
    Ok(())
}

/// A batch can only be constructed after every command has passed inspection.
pub struct Batch(Vec<(Arc<dyn DynCommand>, Json)>);

impl Batch {
    /// Run in the document's single guarded transaction, propagating errors
    /// so that even earlier successful steps are rolled back.
    pub fn run(self, tx: &mut Transaction<'_>) -> Result<Json, CommandError> {
        self.0
            .into_iter()
            .map(|(command, params)| command.run_json(tx, params))
            .collect::<Result<Vec<_>, _>>()
            .map(Json::Array)
    }
}

/// Access to the open document, never to the shell's menu or file handlers.
pub trait Host {
    /// Resolve an id in the document registry.
    fn command(&self, id: &str) -> Option<Arc<dyn DynCommand>>;
    /// What is currently visible, including when viewing a saved version.
    fn stage(&self) -> &Stage;
    /// Read one prim from that stage.
    fn prim(&self, params: Json) -> Result<Json, String>;
    /// One undo step, subject to the document's current write restrictions.
    fn apply(&mut self, label: &str, batch: Batch) -> Result<Json, String>;
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    id: String,
    params: Json,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    Run {
        steps: Vec<Step>,
    },
    Query {
        name: String,
        #[serde(default)]
        params: Json,
    },
}

/// The host supplies the installed grants and title independently of the
/// request, after checking that the calling view is still current.
pub fn dispatch(
    host: &mut impl Host,
    project: ProjectAccess,
    render: bool,
    label: &str,
    request: Json,
    selection: impl FnOnce() -> Json,
) -> Result<Json, String> {
    if project == ProjectAccess::None {
        return Err("project read permission required".into());
    }
    match serde_json::from_value(request).map_err(|e| e.to_string())? {
        Request::Run { steps } => {
            if project != ProjectAccess::Write {
                return Err("project write permission required".into());
            }
            if steps.is_empty() || steps.len() > 4096 {
                return Err("expected 1 to 4096 commands".into());
            }
            let mut batch = Vec::with_capacity(steps.len());
            for Step { id, params } in steps {
                let cmd = host.command(&id).ok_or("unknown command")?;
                check(&id, &*cmd, &params)?;
                batch.push((cmd, params));
            }
            host.apply(label, Batch(batch))
        }
        Request::Query { name, params } => {
            use bae_motion::query;
            match name.as_str() {
                "selection.get" => Ok(selection()),
                "comp.list" => Ok(json!(query::comps(host.stage()))),
                "comp.layers" => {
                    let path = serde_json::from_value(params["comp"].clone())
                        .map_err(|e| e.to_string())?;
                    query::comp_info(host.stage(), &path).ok_or("unknown composition")?;
                    Ok(json!(query::comp_layers(host.stage(), &path)))
                }
                "prim.get" => {
                    let mut prim = host.prim(params)?;
                    filenames(&mut prim, false);
                    Ok(prim)
                }
                "render.frame" if !render => Err("render permission required".into()),
                _ => Err("unknown panel query".into()),
            }
        }
    }
}

// Only the copy returned to a panel. Proxies are assets too. Fonts can be
// nested in text runs and keyframes, and a string effect parameter can be a
// LUT. Never resolve a path, even when it came from another OS.
fn filenames(value: &mut Json, file: bool) {
    match value {
        Json::String(s) if file => {
            if let Some(i) = s.rfind(['/', '\\']) {
                s.drain(..=i);
            }
        }
        Json::Array(items) => {
            for item in items {
                filenames(item, file);
            }
        }
        Json::Object(fields) => {
            let file = match fields.get("type").and_then(Json::as_str) {
                Some("prim_ref" | "asset_ref" | "bytes") => return,
                Some("text_document") => false,
                _ => file,
            };
            for (name, child) in fields {
                let path = name.starts_with("file:")
                    || name.starts_with("proxy")
                    || name.starts_with("font")
                    || name.starts_with("param:");
                filenames(
                    child,
                    path || (file
                        && !matches!(name.as_str(), "source" | "expression" | "overrides")),
                );
            }
        }
        _ => {}
    }
}
