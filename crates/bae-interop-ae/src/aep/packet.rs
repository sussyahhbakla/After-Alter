//! The project's XMP packet, which After Effects has after the file's body: scripts keep
//! things of their own in it (`app.project.xmpPacket`). BAE takes it over when there is
//! something in it that After Effects does not write itself (a few kilobytes of dates and
//! history in every project), and gives it back in an `.aep`.

use bae_model::{PrimTree, Value};

use super::path_names::{body_end, without};
use super::write::string;
use crate::Interchange;

/// `bae_motion::project_settings::XMP`.
pub(crate) const PACKET: &str = "ae:xmpPacket";

/// A packet larger than this is no script's settings (the history of files that were
/// copied into each other for years can be megabytes).
const LARGEST: usize = 512 << 10;

/// The namespaces After Effects writes itself, and BAE's.
const USUAL: [&str; 17] = [
    "adobe:ns:meta/",
    "http://www.w3.org/1999/02/22-rdf-syntax-ns#",
    "http://purl.org/dc/elements/1.1/",
    "http://ns.adobe.com/xap/1.0/",
    "http://ns.adobe.com/xap/1.0/mm/",
    "http://ns.adobe.com/xap/1.0/g/",
    "http://ns.adobe.com/xap/1.0/g/img/",
    "http://ns.adobe.com/xap/1.0/t/pg/",
    "http://ns.adobe.com/xap/1.0/sType/ResourceEvent#",
    "http://ns.adobe.com/xap/1.0/sType/ResourceRef#",
    "http://ns.adobe.com/xap/1.0/sType/Dimensions#",
    "http://ns.adobe.com/xmp/1.0/DynamicMedia/",
    "http://ns.adobe.com/creatorAtom/1.0/",
    "http://ns.adobe.com/photoshop/1.0/",
    "http://ns.adobe.com/tiff/1.0/",
    "http://ns.adobe.com/exif/1.0/",
    "http://ns.bae/aep/1.0/",
];

/// The packet of `file`, if something in it is not After Effects' own.
fn read(file: &[u8]) -> Option<String> {
    let file = without(file.to_vec());
    let packet = std::str::from_utf8(&file[body_end(&file)?..]).ok()?;
    let packet = packet.trim_end_matches('\0');
    let mut spaces = packet.split(" xmlns:").skip(1).filter_map(|s| {
        let quoted = s.split_once('=')?.1;
        quoted.get(1..)?.split(['"', '\'']).next()
    });
    let own = spaces.any(|uri| !USUAL.contains(&uri));
    (own && packet.len() <= LARGEST).then(|| packet.to_owned())
}

/// Puts the packet of `file` into `doc`, which was read from it.
pub(super) fn restore(doc: &mut Interchange, file: &[u8]) {
    let project = doc.prims.iter_mut().find(|t| t.name == "project");
    if let Some((project, packet)) = project.zip(read(file)) {
        super::set(&mut project.spec, PACKET, Value::String(packet));
    }
}

/// `file` with the packet of the project in `doc`, if it has one.
pub fn with_packet(doc: &Interchange, mut file: Vec<u8>) -> Vec<u8> {
    let project: Option<&PrimTree> = doc.prims.iter().find(|t| t.name == "project");
    let packet = project.and_then(|p| string(p, PACKET));
    if let Some(packet) = packet.filter(|p| !p.is_empty())
        && let Some(body) = body_end(&file)
    {
        file.truncate(body);
        file.extend(packet.as_bytes());
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(packet: &str) -> Vec<u8> {
        let mut file = b"RIFX\0\0\0\x04Egg!".to_vec();
        file.extend(packet.as_bytes());
        file
    }

    #[test]
    fn what_scripts_wrote_is_told_from_what_after_effects_writes() {
        let ae = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\"\n xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"@@><xmp:CreatorTool>x</xmp:CreatorTool></rdf:Description></rdf:RDF></x:xmpmeta>";
        assert_eq!(read(&file(&ae.replace("@@", ""))), None);
        assert_eq!(read(&file("")), None);
        assert_eq!(read(b"RIFX"), None);
        let script = ae.replace("@@", " xmlns:my=\"http://example.com/my/\"");
        assert_eq!(read(&file(&script)), Some(script));
    }
}
