//! What other sites and the servers of this computer answer to a panel's page.
//!
//! In After Effects 26.2 the page of every extension reads it whether the server allows that
//! (`Access-Control-Allow-Origin`) or not, and most who write a server for their own panel do not.
//! On a Mac the system has a switch for `file:` pages. WebView2 has only one that opens all it
//! shows, the pages of others in frames too, which could then reach the extension's page and with
//! it Node. So there the browser stops at each answer (`Fetch.requestPaused` of its protocol for
//! tools), and one to the page itself goes on with the permission added: for requests without
//! cookies, as the permission is `*`.

use serde_json::{Value, json};

/// Stops at the headers of every answer.
pub const ENABLE: (&str, &str) = (
    "Fetch.enable",
    r#"{"patterns":[{"urlPattern":"http://*","requestStage":"Response"},{"urlPattern":"https://*","requestStage":"Response"}]}"#,
);
/// Says which frame is the page itself: [`main_frame`].
pub const FRAMES: (&str, &str) = ("Page.getFrameTree", "{}");
pub const PAUSED: &str = "Fetch.requestPaused";

/// The page's own frame, of the answer to [`FRAMES`].
pub fn main_frame(answer: &str) -> Option<String> {
    let answer: Value = serde_json::from_str(answer).ok()?;
    Some(answer["frameTree"]["frame"]["id"].as_str()?.to_owned())
}

/// How a request the browser stopped at goes on: the call for it, with its parameters. `event`:
/// the parameters of [`PAUSED`]; `page`: [`main_frame`].
pub fn goes_on(event: &str, page: &str) -> Option<(&'static str, String)> {
    let event: Value = serde_json::from_str(event).ok()?;
    let mut go = json!({ "requestId": event["requestId"].as_str()? });
    let Some(status) = event["responseStatusCode"].as_u64() else {
        // It failed, which the page is told.
        return Some(("Fetch.continueRequest", go.to_string()));
    };
    let request = &event["request"];
    let asked = |name: &str| {
        let headers = request["headers"].as_object()?;
        let (_, value) = headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name))?;
        value.as_str()
    };
    let headers = event["responseHeaders"].as_array();
    let headers = headers.map(Vec::as_slice).unwrap_or_default();
    let named = |header: &Value, name: &str| {
        header["name"]
            .as_str()
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    };
    // What crosses to another site names where it comes from; a `file:` page's own code asks
    // nobody but others.
    let by_code = ["Fetch", "XHR", "EventSource", "Preflight"];
    let by_code = by_code.iter().any(|kind| event["resourceType"] == *kind);
    let from = asked("Origin").or(by_code.then_some("null"));
    let from = from.filter(|_| event["frameId"] == page);
    let allowed = |from: &str| {
        headers.iter().any(|h| {
            named(h, "Access-Control-Allow-Origin") && (h["value"] == "*" || h["value"] == from)
        })
    };
    let before = asked("Access-Control-Request-Method").filter(|_| request["method"] == "OPTIONS");
    // The browser asks first whether it may (`before`): then all of the answer counts.
    if from.is_some_and(|from| before.is_some() || !allowed(from)) {
        let kept = |h: &&Value| {
            h["name"].as_str().is_some_and(|n| {
                !n.to_ascii_lowercase()
                    .starts_with("access-control-allow-origin")
            })
        };
        let mut headers: Vec<Value> = headers.iter().filter(kept).cloned().collect();
        let mut add = |name: &str, value: &str| headers.push(json!({"name": name, "value": value}));
        add("Access-Control-Allow-Origin", "*");
        add("Access-Control-Expose-Headers", "*");
        if let Some(method) = before {
            add("Access-Control-Allow-Methods", method);
            if let Some(names) = asked("Access-Control-Request-Headers") {
                add("Access-Control-Allow-Headers", names);
            }
        }
        go["responseCode"] = json!(if before.is_some() { 204 } else { status });
        go["responseHeaders"] = json!(headers);
    }
    Some(("Fetch.continueResponse", go.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paused(frame: &str, method: &str, asked: Value, status: Value, headers: Value) -> String {
        json!({"requestId": "r1", "frameId": frame, "resourceType": "Fetch",
            "request": {"url": "http://127.0.0.1:8188/x", "method": method, "headers": asked},
            "responseStatusCode": status, "responseHeaders": headers})
        .to_string()
    }

    fn went_on(event: &str) -> (&'static str, Value) {
        let (method, with) = goes_on(event, "page").unwrap();
        (method, serde_json::from_str(&with).unwrap())
    }

    #[test]
    fn the_page_reads_what_a_server_answers() {
        let plain = json!([{"name": "Content-Type", "value": "text/plain"}, {"name": "Set-Cookie", "value": "a=1"}]);
        let asked = json!({"Origin": "null"});
        let event = paused("page", "GET", asked.clone(), json!(404), plain.clone());
        let (method, with) = went_on(&event);
        assert_eq!(
            (method, &with["responseCode"]),
            ("Fetch.continueResponse", &json!(404))
        );
        assert_eq!(
            with["responseHeaders"],
            json!([
                {"name": "Content-Type", "value": "text/plain"}, {"name": "Set-Cookie", "value": "a=1"},
                {"name": "Access-Control-Allow-Origin", "value": "*"},
                {"name": "Access-Control-Expose-Headers", "value": "*"},
            ])
        );
        // One for somebody else is no permission.
        let other = json!([{"name": "access-control-allow-origin", "value": "https://a.example"}]);
        let event = paused("page", "GET", asked.clone(), json!(200), other);
        let headers = went_on(&event).1["responseHeaders"].clone();
        assert_eq!(headers.as_array().unwrap().len(), 2);
        // A server that allows it keeps its own answer.
        for value in ["*", "null"] {
            let own = json!([{"name": "Access-Control-Allow-Origin", "value": value}]);
            let event = paused("page", "GET", asked.clone(), json!(200), own);
            assert_eq!(went_on(&event).1, json!({"requestId": "r1"}));
        }
    }

    #[test]
    fn the_question_before_a_request_is_answered() {
        let asked = json!({"Origin": "null", "Access-Control-Request-Method": "PUT",
            "Access-Control-Request-Headers": "authorization,content-type"});
        let event = paused("page", "OPTIONS", asked, json!(501), json!([]));
        let (_, with) = went_on(&event);
        assert_eq!(with["responseCode"], 204);
        let headers = with["responseHeaders"].to_string();
        for one in ["\"PUT\"", "\"authorization,content-type\"", "\"*\""] {
            assert!(headers.contains(one), "{headers}");
        }
    }

    #[test]
    fn pages_of_others_in_frames_get_nothing() {
        let asked = json!({"Origin": "null", "Access-Control-Request-Method": "PUT"});
        for method in ["GET", "OPTIONS"] {
            let event = paused("a frame", method, asked.clone(), json!(200), json!([]));
            assert_eq!(went_on(&event).1, json!({"requestId": "r1"}));
        }
        // Nor what the page loads without asking to read it.
        let event = paused("page", "GET", json!({}), json!(200), json!([]));
        let picture = event.replace("\"Fetch\"", "\"Image\"");
        assert_eq!(went_on(&picture).1, json!({"requestId": "r1"}));
        assert_eq!(went_on(&event).1["responseCode"], 200);
        let failed = paused(
            "page",
            "GET",
            json!({"Origin": "null"}),
            Value::Null,
            json!([]),
        );
        assert_eq!(went_on(&failed).0, "Fetch.continueRequest");
        let tree =
            r#"{"frameTree":{"frame":{"id":"page"},"childFrames":[{"frame":{"id":"a frame"}}]}}"#;
        assert_eq!(main_frame(tree).as_deref(), Some("page"));
    }
}
