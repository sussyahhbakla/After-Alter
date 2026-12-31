//! What a panel says of itself in BAE's log, without what is nobody's business: people put that
//! log into public reports, and a panel's own messages can have a key or an address in them.

/// `text` with an ellipsis in place of what looks like a key, a token or a mail address. Paths of
/// files stay as they are.
pub fn quiet(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let between = |c: char| c.is_whitespace() || "\"'`<>(){}[],;|".contains(c);
    for part in text.split_inclusive(between) {
        let word = part.trim_end_matches(between);
        match is_path(word) {
            true => out.push_str(word),
            false => quiet_word(word, &mut out),
        }
        out.push_str(&part[word.len()..]);
    }
    out
}

/// A file's path, of any system. (Text in base 64 has a `/` too, but no dot.)
fn is_path(word: &str) -> bool {
    let drive = word.as_bytes().get(1) == Some(&b':');
    // (What is asked of a server is none, `/users?key=…`.)
    !word.contains('?')
        && (word.contains('\\')
            || word.starts_with(['/', '~'])
            || word.starts_with("file:")
            || (word.contains('/') && !word.contains("://") && (drive || word.contains('.'))))
}

fn quiet_word(word: &str, out: &mut String) {
    let word = &without_addresses(word);
    let web = word.contains("://");
    let joins = |c: char| matches!(c, '-' | '_') || !web && matches!(c, '+' | '/' | '=');
    let mut rest = word.as_str();
    while let Some(start) = rest.find(|c: char| c.is_ascii_alphanumeric()) {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || joins(c)));
        let (run, after) = rest.split_at(end.unwrap_or(rest.len()));
        rest = after;
        if is_encoded(run) || is_serial(run) {
            out.push('…');
            continue;
        }
        for piece in run.split_inclusive(|c: char| !c.is_ascii_alphanumeric()) {
            let name = piece.trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
            let long = name.len() >= 24 && name.bytes().any(|b| b.is_ascii_digit());
            out.push_str(if long { "…" } else { name });
            out.push_str(&piece[name.len()..]);
        }
    }
    out.push_str(rest);
}

/// As a token in base 64: long, of capitals, small letters and several digits, whatever joins them.
fn is_encoded(run: &str) -> bool {
    let count = |is: fn(&u8) -> bool| run.as_bytes().iter().filter(|b| is(b)).count();
    count(u8::is_ascii_alphanumeric) >= 32
        && count(u8::is_ascii_digit) >= 3
        && count(u8::is_ascii_uppercase) >= 3
        && count(u8::is_ascii_lowercase) >= 3
}

/// As a serial number, `AB12-CD34-EF56`: three groups or more, each with a digit or all capitals.
fn is_serial(run: &str) -> bool {
    let groups: Vec<&[u8]> = run.split('-').map(str::as_bytes).collect();
    let one = |g: &&[u8]| {
        (4..=12).contains(&g.len())
            && g.iter().all(u8::is_ascii_alphanumeric)
            && (g.iter().any(u8::is_ascii_digit) || g.iter().all(u8::is_ascii_uppercase))
    };
    groups.len() >= 3 && groups.iter().all(one) && run.bytes().any(|b| b.is_ascii_digit())
}

/// Mail addresses in `word` as an ellipsis each.
fn without_addresses(word: &str) -> String {
    let (mut out, mut rest) = (String::new(), word);
    while let Some(at) = rest.find('@') {
        let of_name = |c: char| c.is_ascii_alphanumeric() || "._%+-".contains(c);
        let start = rest[..at].rfind(|c| !of_name(c)).map_or(0, |i| {
            i + rest[i..].chars().next().map_or(1, char::len_utf8)
        });
        let after = &rest[at + 1..];
        let of_place = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
        let end = after.find(|c| !of_place(c)).unwrap_or(after.len());
        let place = after[..end].trim_end_matches('.');
        let named = place
            .split_once('.')
            .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty());
        // (`@JSXBIN@ES@2.0@` is none.)
        if start < at && named && !after[end..].starts_with('@') {
            out.push_str(&rest[..start]);
            out.push('…');
            rest = &after[place.len()..];
        } else {
            out.push_str(&rest[..=at]);
            rest = after;
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_addresses_are_not_said() {
        for (said, quiet_) in [
            ("token=9f86d081884c7d659a2feaa0c55ad015", "token=…"),
            (
                "Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmN-Hl0w5N_XgL0n3I9PlFUP0THsR8",
                "Bearer ….….…",
            ),
            (
                "key: \"AB12-CD34-EF56-GH78\" is wrong",
                "key: \"…\" is wrong",
            ),
            ("machine 550e8400-e29b-41d4-a716-446655440000", "machine …"),
            (
                "no licence for somebody.else+ae@mail.example.com.",
                "no licence for ….",
            ),
            (
                "GET https://api.example.com/v1/users?key=a1b2c3d4e5f6a7b8c9d0e1f2 401",
                "GET https://api.example.com/v1/users?key=… 401",
            ),
            (
                "GET /v1/users?key=a1b2c3d4e5f6a7b8c9d0e1f2",
                "GET /v1/users?key=…",
            ),
            ("activate('ABCDEFGHIJKLMNOPQRSTUVWX12345')", "activate('…')"),
            (
                "data Zm9vYmFyMTIzNDU2Nzg5MGFiY2RlZg/x+Zm9vYmFyMTIzNA==",
                "data …",
            ),
            (
                "@JSXBIN@ES@2.0@MyBbyBn0AEJAnASzGjSjFjTjVjMjUByBrzACfXzEjC",
                "@JSXBIN@ES@2.0@…",
            ),
        ] {
            assert_eq!(quiet(said), quiet_, "{said}");
        }
    }

    #[test]
    fn what_helps_to_find_the_error_stays() {
        for said in [
            "TypeError: timeout.unref is not a function (client.js:176:17)",
            "TypeError at line 50: undefined is not an object (/Users/somebody/Library/Application Support/Adobe/CEP/extensions/com.a.b2/jsx/projectManager.jsx)",
            r"could not load D:\Panels\9a806efb67081646403e598c0653bb3c\styles.css",
            "<link> could not load 9a806efb67081646403e598c0653bb3c/styles.css",
            "asked for $.__bodymovin.bm_compsManager.updateData()",
            "asked for applyCurveToAllTheSelectedKeyframes([0.66, 0, 0.34, 1])",
            "listen EADDRINUSE: address already in use 127.0.0.1:7240",
            "读取合成失败：After Effects 2026-12-30 08:15:00",
            "module @babel/runtime@7.24.0 and step-1234-after-effects",
        ] {
            assert_eq!(quiet(said), said);
        }
    }
}
