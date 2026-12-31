import unittest

import oldest_macos

# As `dyld_info -fixups` says it.
FIXUPS = """
/Applications/BAE.app/Contents/MacOS/bae [arm64]:
    -fixups:
        segment         section          address             type   target
        __DATA_CONST    __const          0x102884038           bind  AVFoundation/_AVVideoCodecTypeAppleProRes4444
        __DATA_CONST    __const          0x102884040           bind  AVFoundation/_AVVideoCodecTypeAppleProRes4444XQ
        __DATA_CONST    __objc_classrefs 0x102884048           bind  AppKit/_OBJC_CLASS_$_NSGlassEffectView
        __DATA_CONST    __const          0x102884050           bind  Metal/_MTLNewThing [weak-import]
        __DATA_CONST    __got            0x102884058           bind  libSystem.B.dylib/_close
        __DATA          __la_symbol_ptr  0x1028A0020      lazy-bind  CoreAudio/_AudioHardwareDestroyProcessTap
        __DATA          __data           0x1028A0040         rebase  0x100001234
"""


class OldestMacOS(unittest.TestCase):
    def test_what_a_program_needs(self):
        self.assertEqual(oldest_macos.needed(FIXUPS), {
            "AVVideoCodecTypeAppleProRes4444": True, "AVVideoCodecTypeAppleProRes4444XQ": True,
            "@NSGlassEffectView": True, "AudioHardwareDestroyProcessTap": False,
        })

    def test_since_when_there_is_what(self):
        header = """
AVF_EXPORT AVVideoCodecType const AVVideoCodecTypeAppleProRes4444 /* @"ap4h" */ API_AVAILABLE(macos(10.13), ios(11.0));
AVF_EXPORT AVVideoCodecType const AVVideoCodecTypeAppleProRes4444XQ /* @"ap4x" */ API_AVAILABLE(macos(15.0), ios(18.0)) API_UNAVAILABLE(watchos);
extern OSStatus
AudioHardwareDestroyProcessTap(AudioObjectID inTapID) API_AVAILABLE(macos(14.2)) API_UNAVAILABLE(ios);
API_AVAILABLE(macos(26.0))
@interface NSGlassEffectView : NSView
@end
API_AVAILABLE(macos(15.0))
@interface NSObject (NSKeyValueSharedObserverRegistration)
- (void)setSharedObservers:(nullable NSKeyValueSharedObserversSnapshot *)sharedObservers;
@end
extern OSStatus NewOne(CFTypeRef CFRelease, VTSession VTOldOne) CF_REFINED_FOR_SWIFT API_AVAILABLE(macos(14.0));
"""
        names = {"AVVideoCodecTypeAppleProRes4444", "AVVideoCodecTypeAppleProRes4444XQ", "AudioHardwareDestroyProcessTap",
                 "@NSGlassEffectView", "@NSObject", "CFRelease", "VTOldOne", "NewOne"}
        self.assertEqual(oldest_macos.since(header, names), {
            "AVVideoCodecTypeAppleProRes4444": (10, 13), "AVVideoCodecTypeAppleProRes4444XQ": (15, 0),
            "AudioHardwareDestroyProcessTap": (14, 2), "@NSGlassEffectView": (26, 0), "NewOne": (14, 0),
        })

    def test_the_system_it_was_compiled_for(self):
        self.assertEqual(oldest_macos.built_for("Load command 9\n      cmd LC_BUILD_VERSION\n  cmdsize 32\n platform 1\n    minos 11.0\n      sdk 27.2\n"), (11, 0))
        self.assertIsNone(oldest_macos.built_for("Load command 9\n      cmd LC_UUID\n"))


if __name__ == "__main__":
    unittest.main()
