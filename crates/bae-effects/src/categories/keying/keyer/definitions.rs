use crate::catalog::DefBuilder;

pub(super) fn keylight() -> DefBuilder {
    DefBuilder::stored("Keylight 906")
}

pub(super) fn cleaner() -> DefBuilder {
    DefBuilder::stored("ADBE KeyCleaner")
}

pub(super) fn soft() -> DefBuilder {
    DefBuilder::stored("ADBE RefineMatte2")
}

pub(super) fn hard() -> DefBuilder {
    DefBuilder::stored("ADBE RefineRBMatte")
}

pub(crate) fn options(m: &str, id: u32) -> Option<&'static [&'static str]> {
    Some(match (m, id) {
        ("Keylight 906", 2) => &[
            "Source",
            "Source Alpha",
            "Corrected Source",
            "Colour Correction Edges",
            "Screen Matte",
            "Inside Mask",
            "Outside Mask",
            "Combined Matte",
            "Status",
            "Intermediate Result",
            "Final Result",
        ],
        ("Keylight 906", 19) => &["None", "Source", "Hard Colour", "Soft Colour"],
        ("Keylight 906", 26) => &["None", "Source", "Hard Colour", "Soft Colour"],
        ("Keylight 906", 28) => &["Ignore", "Add To Inside Mask", "Normal"],
        ("Keylight 906", 41) => &["None", "Red", "Green", "Blue", "Cyan", "Magenta", "Yellow"],
        ("Keylight 906", 60) => &["None", "Red", "Green", "Blue", "Cyan", "Magenta", "Yellow"],
        ("Keylight 906", 71) => &["Colour", "Repeat", "Reflect", "Wrap"],
        ("Keylight 906", 72) => &["Colour", "Repeat", "Reflect", "Wrap"],
        ("ADBE RefineMatte2", 35) => &["关闭", "(-", "更详细", "更平滑（更慢）"],
        _ => return None,
    })
}
