#!/usr/bin/env python3
"""Writes crates/bae-i18n/src/pinyin.txt: the pinyin of the Chinese characters a search is typed
for, by which `bae_i18n::find` finds a name (macOS only: the readings are the system's).

A line is a syllable without its tone (ü as v, as it is typed) and the characters read so. After
the line "-" come the other readings of those with several.

Which characters: the 3755 commonest (GB 2312, level 1), and all the interface has."""
import ctypes
import pathlib
import re
import unicodedata

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "crates/bae-i18n/src/pinyin.txt"

# What the system reads otherwise than the words of the interface do (调色, 曝光, 重复 …).
FIRST = {
    "bao": "薄", "chang": "长", "chong": "重", "dan": "单弹", "diao": "调", "du": "度",
    "he": "和合", "hui": "会", "jiao": "角校", "jiang": "降", "jie": "解", "pu": "曝", "sai": "塞",
    "se": "色", "shu": "数", "wei": "为", "xi": "系", "xing": "行",
    "zang": "藏", "zhuan": "转",
}
# The other readings that are met with in names.
OTHER = {
    "bao": "曝", "bo": "薄", "can": "参", "cang": "藏", "chai": "差", "chan": "单", "chao": "朝",
    "chen": "称", "cheng": "盛", "chong": "种", "chuan": "传", "chuang": "幢", "da": "大", "dao": "倒",
    "de": "得地的", "di": "的地", "duo": "度", "e": "恶", "fou": "否", "fu": "复服", "gai": "盖",
    "geng": "更", "gu": "估", "hai": "还", "hang": "行", "hao": "号", "heng": "横", "hu": "和",
    "huo": "和", "ji": "系给", "jia": "夹", "jian": "间", "jue": "觉角", "ka": "卡", "ke": "可",
    "kuai": "会", "la": "落", "lao": "落", "le": "乐", "liang": "量", "liao": "了", "lu": "绿", "lei": "累",
    "lv": "率", "mai": "埋", "mei": "没", "mo": "没模", "mu": "模", "nian": "粘", "nong": "弄", "pian": "便",
    "piao": "漂", "ping": "屏", "qi": "期", "qia": "卡", "qiang": "强", "qiao": "壳", "qie": "切",
    "qu": "曲", "se": "塞", "sha": "厦", "shai": "色", "shan": "扇单", "shang": "上", "shao": "少",
    "shen": "什参", "sheng": "乘省", "shi": "似识", "shuai": "率", "shuo": "说", "tan": "弹",
    "tiao": "调", "tui": "推", "xi": "洗", "xiang": "降", "xiao": "校", "xie": "解血", "xing": "省",
    "xue": "血削", "yan": "咽", "yin": "殷", "yue": "乐", "za": "扎", "zai": "载", "zha": "扎",
    "zhang": "长", "zhao": "朝着", "zhe": "着", "zhong": "重", "zhuo": "着", "zi": "仔", "zuan": "钻",
    "zuo": "作",
}


def reader():
    cf = ctypes.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
    cf.CFStringCreateMutable.restype = ctypes.c_void_p
    cf.CFStringCreateMutable.argtypes = [ctypes.c_void_p, ctypes.c_long]
    cf.CFStringAppendCString.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_uint32]
    cf.CFStringTransform.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_bool]
    cf.CFStringGetCString.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_long, ctypes.c_uint32]
    to_latin = ctypes.c_void_p.in_dll(cf, "kCFStringTransformMandarinLatin")
    utf8 = 0x08000100

    def read(char):
        s = cf.CFStringCreateMutable(None, 0)
        cf.CFStringAppendCString(s, char.encode(), utf8)
        cf.CFStringTransform(s, None, to_latin, False)
        out = ctypes.create_string_buffer(64)
        cf.CFStringGetCString(s, out, 64, utf8)
        cf.CFRelease(ctypes.c_void_p(s))
        parts = unicodedata.normalize("NFD", out.value.decode()).replace("u\u0308", "v")
        # (ü with a tone: the tone may stand before the dots.)
        parts = re.sub("u[\u0300-\u030c]\u0308", "v", parts)
        return re.sub("[\u0300-\u036f]", "", parts)

    return read


def main():
    chars = {bytes([a, b]).decode("gb2312") for a in range(0xB0, 0xD8) for b in range(0xA1, 0xFF)
             if (a, b) <= (0xD7, 0xF9)}
    for pattern in ("crates/*/src/**/*.rs", "crates/*/src/**/*.tsv", "apps/*/src/**/*.rs"):
        for file in ROOT.glob(pattern):
            text = re.sub(r"(?m)^\s*//.*$", "", file.read_text(encoding="utf-8"))
            chars.update(re.findall("[\u4e00-\u9fff]", text))
    read = reader()
    first = {c: s for s, cs in FIRST.items() for c in cs}
    readings = {}
    for c in sorted(chars):
        s = first.get(c) or read(c)
        if re.fullmatch("[a-z]+", s):
            readings.setdefault(s, []).append(c)
        else:
            print("no reading:", c, s)
    lines = [s + "".join(cs) for s, cs in sorted(readings.items())]
    known = {c: s for s, cs in readings.items() for c in cs}
    other = {s: "".join(c for c in cs if known.get(c, s) != s) for s, cs in OTHER.items()}
    lines += ["-"] + [s + cs for s, cs in sorted(other.items()) if cs]
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(len(chars), "characters,", OUT.stat().st_size, "bytes")


main()
