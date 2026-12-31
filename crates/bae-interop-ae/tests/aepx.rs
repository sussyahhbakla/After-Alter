//! After Effects' XML projects (`.aepx`): the same project as an `.aep`, so each of the
//! `.aep` files of `tests/aep` must come back whole from the XML it is written as.

use std::io::Read as _;
use std::path::Path;

use bae_interop_ae::{aep, read_project_bytes};

/// Every `.aep` of `tests/aep`, unpacked.
fn projects() -> Vec<(String, Vec<u8>)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/aep");
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|f| f.to_string_lossy().ends_with(".aep.gz"))
        .collect();
    all.sort();
    all.into_iter()
        .map(|path| {
            let mut bytes = Vec::new();
            flate2::read::GzDecoder::new(std::fs::File::open(&path).unwrap())
                .read_to_end(&mut bytes)
                .unwrap();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, bytes)
        })
        .collect()
}

fn leaf(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = [&id[..], &(data.len() as u32).to_be_bytes(), data].concat();
    if data.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn list(kind: &[u8; 4], inside: &[Vec<u8>]) -> Vec<u8> {
    leaf(b"LIST", &[&kind[..], &inside.concat()].concat())
}

fn file(inside: &[Vec<u8>], after: &str) -> Vec<u8> {
    let mut out = leaf(b"RIFX", &[&b"Egg!"[..], &inside.concat()].concat());
    out.extend(after.as_bytes());
    out
}

#[test]
fn every_project_comes_back_whole_from_its_xml() {
    let all = projects();
    assert!(all.len() > 90, "{} projects", all.len());
    for (name, bytes) in all {
        let xml = aep::to_aepx(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(aep::is_aepx(&xml) && !aep::is_aep(&xml), "{name}");
        let back = aep::from_aepx(&xml).unwrap_or_else(|e| panic!("{name}: {e}"));
        let at = back.iter().zip(&bytes).position(|(a, b)| a != b);
        assert!(back == bytes, "{name}: other from byte {at:?} on");
    }
}

/// The elements as After Effects 12 to 26 write them, each beside the chunk it is in an
/// `.aep` of the same project.
#[test]
fn the_elements_are_the_chunks_of_an_aep() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<AfterEffectsProject xmlns="http://www.adobe.com/products/aftereffects" majorVersion="1" minorVersion="0">
	<svap bdata="0b120e04"/>
	<head bdata="005d001d0b120e04800000000000001000000108"/>
	<Pefl>
	</Pefl>
	<qtlg bdata="00"/>
	<string>{"lutInterpolationMethod":1}</string>
	<ProjectXMPMetadata><![CDATA[<?xpacket begin="" id="x"?>
<a>1 &amp; 2</a>]]></ProjectXMPMetadata>
	<Fold>
		<Item>
			<!-- not After Effects' -->
			<string>A &lt;b&gt; &amp; &quot;c&quot; &#x41;&#66;</string>
			<string/>
			<dats>
				<numS>
					<string>70000</string>
				</numS>
			</dats>
			<FEE>
				<ppSn>
					<string>150.000000000</string>
				</ppSn>
			</FEE>
			<Pin>
				<Als2>
					<fileReference ascendcount_base="1" ascendcount_target="3" fullpath="D:\a &amp; b\c.jpg" platform="Win" server_name="pc" server_volume_name="HDD" target_is_folder="0"/>
				</Als2>
				<Als2>
					<fileReference ascendcount_base="2" ascendcount_target="1" fullpath="/Users/a/b" platform="MacPOSIX" server_name="" server_volume_name="" target_is_folder="1"/>
				</Als2>
			</Pin>
			<tdsn>
				<string>-_0_/-</string>
			</tdsn>
			<tdsn>
				<string/>
			</tdsn>
			<btdk bdata="0A0B0c"/>
			<LItm/>
		</Item>
	</Fold>
</AfterEffectsProject>
"#;
    let head = [
        0, 0x5d, 0, 0x1d, 0x0b, 0x12, 0x0e, 4, 0x80, 0, 0, 0, 0, 0, 0, 0x10, 0, 0, 1, 8,
    ];
    let expected = file(
        &[
            leaf(b"svap", &[0x0b, 0x12, 0x0e, 4]),
            leaf(b"head", &head),
            list(b"Pefl", &[]),
            leaf(b"qtlg", &[0]),
            leaf(b"Utf8", br#"{"lutInterpolationMethod":1}"#),
            list(
                b"Fold",
                &[list(
                    b"Item",
                    &[
                        leaf(b"Utf8", br#"A <b> & "c" AB"#),
                        leaf(b"Utf8", b""),
                        list(b"dats", &[leaf(b"numS", &70000_u32.to_be_bytes())]),
                        list(b"FEE ", &[leaf(b"ppSn", &150_f64.to_be_bytes())]),
                        list(
                            b"Pin ",
                            &[
                                list(b"Als2", &[leaf(b"alas", br#"{"ascendcount_base":1,"ascendcount_target":3,"fullpath":"D:\\a & b\\c.jpg","platform":1,"server_name":"pc","server_volume_name":"HDD","target_is_folder":false}"#)]),
                                list(b"Als2", &[leaf(b"alas", br#"{"ascendcount_base":2,"ascendcount_target":1,"fullpath":"/Users/a/b","platform":2,"server_name":"","server_volume_name":"","target_is_folder":true}"#)]),
                            ],
                        ),
                        leaf(b"tdsn", &leaf(b"Utf8", b"-_0_/-")),
                        leaf(b"tdsn", &leaf(b"Utf8", b"")),
                        list(b"btdk", &[vec![0x0a, 0x0b, 0x0c]]),
                        list(b"LItm", &[]),
                    ],
                )],
            ),
        ],
        "<?xpacket begin=\"\" id=\"x\"?>\n<a>1 &amp; 2</a>",
    );
    assert!(aep::is_aepx(xml.as_bytes()));
    let read = aep::from_aepx(xml.as_bytes()).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&read),
        String::from_utf8_lossy(&expected)
    );
    // The same with the line ends of Windows and a byte order mark, as an editor or Git leaves it.
    let windows = format!("\u{feff}{}", xml.replace('\n', "\r\n"));
    assert!(aep::is_aepx(windows.as_bytes()));
    assert_eq!(aep::from_aepx(windows.as_bytes()).unwrap(), expected);
    // Written again, it is laid out like that too.
    let own = xml
        .replace("\t\t\t<!-- not After Effects' -->\n", "")
        .replace("&quot;c&quot; &#x41;&#66;", "\"c\" AB")
        .replace("0A0B0c", "0a0b0c")
        .replace("<LItm/>", "<LItm>\n\t\t\t</LItm>");
    let written = String::from_utf8(aep::to_aepx(&expected).unwrap()).unwrap();
    assert_eq!(written, own);
}

/// Texts with what XML has no place for, or would change, come back as they were.
#[test]
fn odd_texts_come_back() {
    for text in [
        "a\rb",
        "a\r\nb\n",
        "\u{3}line",
        "  spaces  ",
        "]]>",
        "\u{1f600} \u{ffff}",
        "&amp;",
        "\t",
    ] {
        let whole = file(&[leaf(b"Utf8", text.as_bytes())], "]]> <x/>");
        let xml = aep::to_aepx(&whole).unwrap();
        assert_eq!(aep::from_aepx(&xml).unwrap(), whole, "{text:?}");
    }
    // Not even text: as data.
    let whole = file(&[leaf(b"Utf8", &[0xff, 0, 1])], "");
    assert_eq!(
        aep::from_aepx(&aep::to_aepx(&whole).unwrap()).unwrap(),
        whole
    );
}

/// Half a project is not opened as if it were all of it; an `.aep` is not either.
#[test]
fn a_file_that_was_cut_off_is_refused() {
    let (_, bytes) = projects()
        .into_iter()
        .find(|p| p.0 == "t13.aep.gz")
        .unwrap();
    let xml = aep::to_aepx(&bytes).unwrap();
    assert!(aep::from_aepx(&xml).is_ok());
    for part in [2, 3, 5] {
        let cut = &xml[..xml.len() / part];
        assert!(
            aep::is_aepx(cut) && aep::from_aepx(cut).is_err(),
            "1/{part}"
        );
    }
    let end = xml.len() - "</AfterEffectsProject>\n".len();
    assert!(aep::from_aepx(&xml[..end]).is_err());
}

#[test]
fn other_xml_is_no_project() {
    for other in [
        "",
        "<",
        "<html><body>AfterEffectsProject</body></html>",
        "<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        "{\"a\":1}",
        "RIFX",
    ] {
        assert!(!aep::is_aepx(other.as_bytes()), "{other}");
        assert!(aep::from_aepx(other.as_bytes()).is_err(), "{other}");
    }
    // Deeper than any project: refused, and the stack holds.
    let deep = format!("<AfterEffectsProject>{}", "<Sfdr>".repeat(200_000));
    assert!(aep::from_aepx(deep.as_bytes()).is_err());
}

/// The name says nothing about which of the two a file is: what is in it does.
#[test]
fn a_project_is_read_from_either() {
    let (_, bytes) = projects()
        .into_iter()
        .find(|p| p.0 == "t13.aep.gz")
        .unwrap();
    let xml = aep::to_aepx(&bytes).unwrap();
    let read = |name: &str, bytes: &[u8]| read_project_bytes(Path::new(name), bytes).unwrap();
    let expected = serde_json::to_value(read("t13.aep", &bytes).prims).unwrap();
    for name in ["t13.aepx", "t13.aep", "t13.xml"] {
        let from_xml = serde_json::to_value(read(name, &xml).prims).unwrap();
        assert!(from_xml == expected, "{name}");
    }
}
