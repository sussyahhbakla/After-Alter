//! The project's XMP packet in a project that goes to other people: who made it, its history and
//! where its files were go, what scripts keep there of their own stays.

use std::ops::Range;

/// `bae_motion::project_settings::XMP`.
pub(crate) const PACKET: &str = "ae:xmpPacket";

/// Namespaces that are all of them about the file and who had it: its numbers, history and what
/// it was made from, and the project's own path in what After Effects renders.
const GONE: [&str; 2] = [
    "http://ns.adobe.com/xap/1.0/mm/",
    "http://ns.adobe.com/creatorAtom/1.0/",
];

/// Single fields that name a person.
const PEOPLE: [(&str, &[&str]); 5] = [
    (
        "http://purl.org/dc/elements/1.1/",
        &["creator", "contributor", "publisher"],
    ),
    (
        "http://ns.adobe.com/photoshop/1.0/",
        &["AuthorsPosition", "CaptionWriter"],
    ),
    ("http://ns.adobe.com/xap/1.0/", &["Author"]),
    ("http://ns.adobe.com/xap/1.0/rights/", &["Owner"]),
    ("http://ns.adobe.com/pdf/1.3/", &["Author"]),
];

fn is_private(space: Option<&str>, name: &str) -> bool {
    space.is_some_and(|s| {
        GONE.contains(&s)
            || PEOPLE
                .iter()
                .any(|(of, names)| *of == s && names.contains(&name))
    })
}

/// `packet` without all that; texts that are nothing but a path keep the file's name
/// (`file_name`). One that cannot be read is none.
pub(crate) fn without_people(
    packet: &str,
    file_name: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let doc = roxmltree::Document::parse(packet).ok()?;
    let mut changes: Vec<(Range<usize>, String)> = Vec::new();
    for node in doc.descendants() {
        let tag = node.tag_name();
        if node.is_element() && is_private(tag.namespace(), tag.name()) {
            changes.push((node.range(), String::new()));
            continue;
        }
        for attr in node.attributes() {
            if is_private(attr.namespace(), attr.name()) {
                changes.push((attr.range(), String::new()));
            } else if let Some(name) = file_name(attr.value()) {
                changes.push((attr.range_value(), escaped(&name)));
            }
        }
        if node.is_text()
            && let Some(name) = node.text().map(str::trim).and_then(file_name)
        {
            changes.push((node.range(), escaped(&name)));
        }
    }
    changes.sort_by_key(|(range, _)| range.start);
    let (mut out, mut at) = (String::with_capacity(packet.len()), 0);
    for (range, new) in changes {
        // (Inside of what is gone already.)
        if range.start >= at {
            out.push_str(&packet[at..range.start]);
            out.push_str(&new);
            at = range.end;
        }
    }
    out.push_str(&packet[at..]);
    Some(out)
}

fn escaped(text: &str) -> String {
    (text.replace('&', "&amp;").replace('<', "&lt;")).replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_and_when_go_what_scripts_keep_stays() {
        let packet = concat!(
            "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n",
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n",
            "  <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" ",
            "xmlns:xmpMM=\"http://ns.adobe.com/xap/1.0/mm/\" xmlns:stEvt=\"http://ns.adobe.com/xap/1.0/sType/ResourceEvent#\" ",
            "xmlns:creatorAtom=\"http://ns.adobe.com/creatorAtom/1.0/\" xmlns:my=\"http://example.com/my/\" ",
            "xmpMM:DocumentID=\"xmp.did:SECRET1\" my:last=\"/Users/somebody/SECRET2/data.json\" my:kept=\"a &amp; b\">\n",
            "   <dc:creator><rdf:Seq><rdf:li>SECRET3</rdf:li></rdf:Seq></dc:creator>\n",
            "   <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">The title</rdf:li></rdf:Alt></dc:title>\n",
            "   <xmpMM:History><rdf:Seq><rdf:li stEvt:action=\"saved\" stEvt:instanceID=\"SECRET4\"/></rdf:Seq></xmpMM:History>\n",
            "   <creatorAtom:macAtom creatorAtom:posixProjectPath=\"/Users/somebody/SECRET5/a.aep\"/>\n",
            "   <my:list><rdf:Bag><rdf:li>one</rdf:li></rdf:Bag></my:list>\n",
            "  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
        );
        let name = |text: &str| {
            text.starts_with("/Users/")
                .then(|| text.rsplit('/').next().unwrap().to_owned())
        };
        let left = without_people(packet, &name).unwrap();
        assert!(!left.contains("SECRET"), "{left}");
        for kept in [
            "my:last=\"data.json\"",
            "my:kept=\"a &amp; b\"",
            "The title",
            "<rdf:li>one</rdf:li>",
        ] {
            assert!(left.contains(kept), "{kept}: {left}");
        }
        assert!(roxmltree::Document::parse(&left).is_ok(), "{left}");
        assert_eq!(without_people("no packet <", &name), None);
    }
}
