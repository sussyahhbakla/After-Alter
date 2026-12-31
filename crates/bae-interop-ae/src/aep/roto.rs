//! Roto Brush (`ADBE Samurai`). Its parameters have names, not numbers: here is which of them
//! each one is, in the order of After Effects' own list (AE 26.2.1; the same in every project
//! looked at). The strokes drawn in After Effects are in a group of their own, and there is a
//! text of After Effects' between the effect's name and the effect: BAE uses neither, and keeps
//! both with the effect for the next `.aep`.

pub(super) const EFFECT: &str = "ADBE Samurai";
/// (Until 0.2.11 also what [`super::UNREAD`] says of a layer with a brush that has strokes.)
pub const STROKES: &str = "ADBE Samurai Strokes Group";
/// The effect's attributes with that text and with the inside of that group.
pub(super) const TEXT: &str = "ae:rotoText";
pub(super) const KEPT: &str = "ae:rotoStrokes";
/// Said of a brush with strokes when its project is opened.
pub(super) const NOT_USED: &str =
    "strokes drawn in After Effects: kept for its file, BAE does not use them";

pub(super) const PARAMS: [(&str, i32); 43] = [
    ("/propagation_method", 1),
    ("/fm_quality", 2),
    ("/roto brush propagation", 3),
    ("/winsize", 4),
    ("/viewsearchregion", 5),
    ("/use_adobecut_too", 6),
    ("/staticdamping", 7),
    ("/dynamicdamping", 8),
    ("/edgedetection", 9),
    ("/enfromulate", 10),
    ("/10", 11),
    ("/invertforegroundbackground", 12),
    ("/rmrefinematteenable", 13),
    ("/refine_rb_groupstart", 14),
    ("/spatialsmoothing2", 15),
    ("/spatialsoftness2", 16),
    ("/rmshiftedges", 17),
    ("/rmreducechatter", 18),
    ("/18", 19),
    ("/renderHB", 20),
    ("/baserefineedgeradius", 21),
    ("/rmrefinematte2enable", 22),
    ("/refine_hb_groupstart", 23),
    ("/HBspatialsmoothing", 24),
    ("/HBspatialsoftness2", 25),
    ("/HBspatialcontrast", 26),
    ("/HBspatialchoke", 27),
    ("/chatter_reduction2", 28),
    ("/rm2reducechatter", 29),
    ("/29", 30),
    ("/rmusemotionblur", 31),
    ("/mblur_groupstart", 32),
    ("/rmsamplesperframe", 33),
    ("/rmshutterangle", 34),
    ("/rmhigherquality", 35),
    ("/35", 36),
    ("/rmcleanedgecolors", 37),
    ("/decontam_groupstart", 38),
    ("/rmcleaningamount", 39),
    ("/rmextendedcleaning", 40),
    ("/rmadditionalcleaningradius", 41),
    ("/rmviewedgecleaningmap", 42),
    ("/42", 43),
];
