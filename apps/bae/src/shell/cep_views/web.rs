//! Installed BAE panels share positioning with CEP, never its file access,
//! browser configuration, protocols, ExtendScript or Node bridge.
use super::{Page, cep_cut};
use crate::cep::{self, WebPage};
use bae_script::ProjectAccess;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TrySendError};
use wry::http::{Request, Response};
use wry::{RequestAsyncResponder, WebView};

type Call = (Vec<u8>, RequestAsyncResponder);
pub(super) struct Bridge {
    pub(super) page: Arc<WebPage>,
    calls: Receiver<Call>,
    text: Arc<AtomicBool>,
    revision: Option<u64>,
    #[cfg(windows)]
    keys: Receiver<&'static str>,
}

impl Bridge {
    pub(super) fn revoked(&self) -> bool {
        self.page.revoked.load(Ordering::Acquire)
    }
}

fn asset(root: &Path, path: &str) -> Option<(Vec<u8>, &'static str)> {
    let relative = cep::percent_decode(path.strip_prefix('/')?);
    bae_plugin::id::check_package_path(&relative).ok()?;
    let mut file = root.to_owned();
    for component in relative.split('/') {
        // Windows also treats trailing dots and spaces specially.
        if component.ends_with(['.', ' ']) {
            return None;
        }
        file.push(component);
        let info = file.symlink_metadata().ok()?;
        if info.is_symlink() {
            return None;
        }
        #[cfg(windows)]
        if std::os::windows::fs::MetadataExt::file_attributes(&info) & 0x400 != 0 {
            return None;
        }
    }
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > 16 << 20 {
        return None;
    }
    Some((std::fs::read(&file).ok()?, cep::content_type(&file)))
}

fn policy(origins: &[String]) -> String {
    let local = if cfg!(windows) {
        "'self'"
    } else {
        "bae-panel:"
    };
    let allowed = origins.join(" ");
    format!(
        "default-src 'none'; script-src {local}; style-src {local} 'unsafe-inline'; \
        img-src {local} data: {allowed}; connect-src {local} {allowed}; font-src {local}; \
        base-uri 'none'; form-action 'none'; frame-src 'none'; worker-src 'none'; object-src 'none'"
    )
}

#[test]
fn panel_assets_stay_inside_the_package() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/examples/stagger");
    assert!(asset(&root, "/index.html").is_some());
    for bad in [
        "/%2e%2e/align-to-grid/bae-plugin.toml",
        "//host/share",
        "/%5c%5chost",
        "/C%3a/file",
    ] {
        assert!(asset(&root, bad).is_none());
    }
}

fn reply(status: u16, mime: &str, bytes: Vec<u8>, csp: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header("Content-Type", mime)
        .header("Access-Control-Allow-Origin", "*")
        .header("Content-Security-Policy", csp)
        .header("X-Content-Type-Options", "nosniff")
        .header("X-DNS-Prefetch-Control", "off")
        .header("Cache-Control", "no-store")
        .body(bytes)
        .expect("validated HTTPS origins")
}

// WebView2 can send a speculative request before NavigationStarting cancels
// the navigation. Install this filter before loading any package code.
#[cfg(windows)]
fn filter(web: &WebView, local: String, page: Arc<WebPage>) -> wry::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
    };
    use webview2_com::{WebResourceRequestedEventHandler, take_pwstr};
    use windows_core::{PWSTR, w};
    use wry::WebViewExtWindows;

    // SAFETY: the WebView, handler and environment belong to this UI thread.
    unsafe {
        let view = web.webview();
        let denied =
            web.environment()
                .CreateWebResourceResponse(None, 403, w!("Forbidden"), w!(""))?;
        view.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let allowed = || -> windows_core::Result<bool> {
                let mut uri = PWSTR::null();
                args.Request()?.Uri(&mut uri)?;
                let url = take_pwstr(uri);
                if url.starts_with(&local) {
                    return Ok(true); // wry routes the package to serve().
                }
                let mut kind = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT;
                args.ResourceContext(&mut kind)?;
                Ok(kind != COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT
                    && !page.revoked.load(Ordering::Acquire)
                    && page.permissions.network.iter().any(|site| {
                        let origin = site.strip_suffix(":443").unwrap_or(site);
                        url.get(..origin.len())
                            .is_some_and(|s| s.eq_ignore_ascii_case(origin))
                            && url.as_bytes().get(origin.len()) == Some(&b'/')
                    }))
            };
            if !allowed().unwrap_or(false) {
                args.SetResponse(&denied)?;
            }
            Ok(())
        }));
        let mut token = 0;
        view.add_WebResourceRequested(&handler, &mut token)?;
    }
    Ok(())
}

pub(super) fn create(
    window: &winit::window::Window,
    [x, y, w, h]: [f64; 4],
    page: Arc<WebPage>,
    wake: Arc<dyn Fn() + Send + Sync>,
    cache: &Path,
) -> wry::Result<(WebView, Bridge)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let host = format!("p{}.localhost", NEXT.fetch_add(1, Ordering::Relaxed));
    let entry = format!("{host}/{}", cep::encoded(&page.entry));
    let prefix = if cfg!(windows) {
        "http://bae-panel."
    } else {
        "bae-panel://"
    };
    let navigation = format!("{prefix}{entry}");
    #[cfg(windows)]
    let local = format!("{prefix}{host}/");
    let (tx, calls) = mpsc::sync_channel::<Call>(32);
    let text = Arc::new(AtomicBool::new(false));
    let focus = text.clone();
    let registered = page.clone();
    let csp = policy(&page.permissions.network);
    #[cfg(windows)]
    let key_wake = wake.clone();
    let serve = move |request: Request<Vec<u8>>, responder: RequestAsyncResponder| {
        if !registered.revoked.load(Ordering::Acquire)
            && request
                .uri()
                .authority()
                .is_some_and(|a| a.as_str() == host)
        {
            let path = request.uri().path();
            if request.method() == "GET"
                && let Some((bytes, mime)) = asset(&registered.root, path)
            {
                return responder.respond(reply(200, mime, bytes, &csp));
            }
            if request.method() == "POST" && request.body().len() <= 1 << 20 {
                if path == "/__focus" {
                    focus.store(request.body() == b"true", Ordering::Release);
                    return responder.respond(reply(200, "text/plain", Vec::new(), &csp));
                }
                if path == "/__bae" {
                    return match tx.try_send((request.into_body(), responder)) {
                        Ok(()) => wake(),
                        Err(
                            TrySendError::Full((_, reply)) | TrySendError::Disconnected((_, reply)),
                        ) => reply.respond(super::response(None)),
                    };
                }
            }
        }
        responder.respond(super::response(None))
    };
    cep_cut::before_the_first();
    let mut context = wry::WebContext::new(Some(cache.join("panels")));
    let builder = wry::WebViewBuilder::new_with_web_context(&mut context);
    #[cfg(windows)]
    let builder = {
        use wry::WebViewBuilderExtWindows as _;
        builder.with_browser_accelerator_keys(false)
    };
    #[cfg(not(windows))]
    let builder = builder.with_url(format!("bae-panel://{entry}"));
    let web = builder
        .with_incognito(true)
        .with_devtools(false)
        .with_focused(false)
        .with_bounds(wry::Rect {
            position: wry::dpi::LogicalPosition::new(x, y).into(),
            size: wry::dpi::LogicalSize::new(w, h).into(),
        })
        .with_navigation_handler(move |url| url.split('#').next() == Some(&navigation))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_initialization_script_for_main_only(include_str!("bridge.js"), false)
        .with_asynchronous_custom_protocol("bae-panel".into(), move |_, req, res| serve(req, res))
        .build_as_child(window)?;
    #[cfg(windows)]
    let keys = {
        filter(&web, local, page.clone())?;
        web.load_url(&format!("{prefix}{entry}"))?;
        let (send, keys) = mpsc::sync_channel(16);
        let editing = text.clone();
        super::pass_on_alt_f4(
            &web,
            Some(Box::new(move |id| {
                if editing.load(Ordering::Acquire) || send.try_send(id).is_err() {
                    return false;
                }
                key_wake();
                true
            })),
        );
        keys
    };
    Ok((
        web,
        Bridge {
            page,
            calls,
            text,
            revision: None,
            #[cfg(windows)]
            keys,
        },
    ))
}

impl super::super::Shell {
    pub(in crate::shell) fn run_panel_messages(
        &mut self,
        #[cfg_attr(not(windows), allow(unused_variables))]
        event_loop: &winit::event_loop::ActiveEventLoop,
        drawn: bool,
    ) {
        if self.cep.views.is_empty() {
            return;
        }
        #[cfg(windows)]
        let mut keys = Vec::new();
        let stage = self.document.stage().revision();
        for (panel, view) in &mut self.cep.views {
            let Page::Panel(p) = &mut view.loaded else {
                continue;
            };
            if p.revoked() {
                continue;
            }
            if p.text.load(Ordering::Acquire) {
                self.cep.text_focus.insert(panel.clone());
            } else {
                self.cep.text_focus.remove(panel);
            }
            #[cfg(windows)]
            keys.extend(p.keys.try_iter());
            let access = p.page.permissions.project.unwrap_or(ProjectAccess::Read);
            if drawn && view.drawn && access != ProjectAccess::None {
                let current = self.document.stage();
                let previous = p.revision.replace(current.revision());
                if previous != Some(current.revision()) {
                    let full = current
                        .changes_since(previous.unwrap_or(current.revision()))
                        .is_none();
                    if previous.is_some() {
                        let _ = view.webview.evaluate_script(&format!("dispatchEvent(new CustomEvent('projectChanged',{{detail:{{full:{full}}}}}))"));
                    }
                }
            }
            for (bytes, answer) in p.calls.try_iter().take(32) {
                if p.revoked() {
                    answer.respond(super::response(None));
                    continue;
                }
                let request: Value = serde_json::from_slice(&bytes).unwrap_or_default();
                let selection =
                    if access != ProjectAccess::None && request["name"] == "selection.get" {
                        let s = self
                            .app
                            .resource::<bae_ui_motion::SharedSession>()
                            .map(|s| super::super::agent_selection(&s.lock()))
                            .unwrap_or_default();
                        bae_agent::selection_json(self.document.stage(), &s)
                    } else {
                        Value::Null
                    };
                let result = match bae_script::panel::dispatch(
                    &mut self.document,
                    access,
                    p.page.permissions.render,
                    &p.page.title,
                    request,
                    || selection,
                ) {
                    Ok(value) => json!({"result":value}),
                    Err(error) => json!({"error":error}),
                };
                answer.respond(super::response(Some((
                    result.to_string().into_bytes(),
                    "application/json",
                ))));
            }
        }
        if self.document.stage().revision() != stage {
            self.request_redraw();
        }
        #[cfg(windows)]
        for id in keys {
            let frame = self.workspace.step_back(id);
            self.dispatch(event_loop, bae_ui::Invocation::new(id));
            if let Some(frame) = frame {
                self.workspace.step_forward(frame);
            }
        }
    }
}
