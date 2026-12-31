"""Generates crates/bae-prefs/src/pages.rs from R1's AE 26 Preferences data.

    python3 -I crates/bae-prefs/gen/pages.py [docs/reference/ae/ui/preferences-dialog.json]

Every control becomes an item of `PAGES` (keys are `<page>.<control id>`), and
every English label with its Chinese text goes into `ZH`. Hand-made adaptations
(Choose Folder buttons bound to a path value, the macOS "Reveal in Finder" label,
dynamic defaults) are listed below.
"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SRC = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "docs/reference/ae/ui/preferences-dialog.json"
OUT = ROOT / "crates/bae-prefs/src/pages.rs"

# Read-only path displays become path values; their Choose button asks the host.
PATHS = {
    "project_template_path_display": ("project.project_template", "choose_project_template"),
    "auto_save_folder_display": ("project.auto_save_folder", "choose_auto_save_folder"),
    "disk_cache_folder_display": ("disk.disk_cache_folder", "choose_disk_cache_folder"),
}
CHOOSE = {button: key for key, button in PATHS.values()}
# Defaults AE computes from the machine.
DYNAMIC_DEFAULT = {"max_disk_cache_size_gb": 100, "ram_reserved_for_other_apps_gb": 6}
DYNAMIC_MAX = 1024
# English labels R1 recorded without Chinese text.
EXTRA_ZH = {"Setup...": "设置..."}
# BAE's own items (not in AE), first on their page: the UI language, switched
# without a restart. The label names the setting in both languages so it can be
# found whatever the current one is; languages are named in themselves. Then
# whether floating panels are windows of the system (always so in AE), and on
# Linux which of its two window systems the windows go through.
BAE_ITEMS = {
    "appearance": (
        'Item::P(choice("appearance.language", "Language / 语言", '
        '&[Opt::new("system", "Follow System"), Opt::new("zh-CN", "简体中文"), Opt::new("en", "English")], '
        '"system", Style::Dropdown)), '
        'Item::P(b("appearance.floating_panels_are_windows", '
        '"Floating Panels Are Separate Windows That Can Go to Another Screen (After Restart)", true)), '
        'Item::Only(Os::WithoutAe, &Item::Row(&[Item::P(choice("appearance.window_system", "Window System:", '
        '&[Opt::new("auto", "Automatic"), Opt::new("x11", "X11 (XWayland)"), Opt::new("wayland", "Wayland")], '
        '"auto", Style::Dropdown).hint("Floating panels can be windows of their own only with X11")), '
        'Item::Info("After a restart", "")]))',
        {
            "Language / 语言": "语言 / Language", "Follow System": "跟随系统", "简体中文": "简体中文", "English": "English",
            "Floating Panels Are Separate Windows That Can Go to Another Screen (After Restart)":
                "浮动面板用单独的窗口，能拖到副屏（重启生效）",
            "Window System:": "窗口系统:", "Automatic": "自动", "X11 (XWayland)": "X11 (XWayland)", "Wayland": "Wayland",
            "Floating panels can be windows of their own only with X11": "只有用 X11 时，浮动面板才能是单独的窗口",
            "After a restart": "重启生效",
        },
    ),
    # How much of the computer BAE takes (`bae_gpu::level`), and who has the graphics card's
    # memory. One line each; what needs more words says them under the pointer.
    "memory_cpu": (
        'Item::Group("Performance", &['
        'Item::Row(&[Item::P(choice("memory_cpu.performance_level", "Performance Level:", '
        '&[Opt::new("auto", "Automatic"), Opt::new("low", "Low"), Opt::new("medium", "Medium"), '
        'Opt::new("high", "High"), Opt::new("very_high", "Very High"), Opt::new("ultra", "Ultra"), '
        'Opt::new("custom", "Custom")], "auto", Style::Dropdown)), '
        'Item::Info("Previews and speed only", "")]), '
        'Item::Row(&[Item::P(graphics_card("memory_cpu.graphics_card", "Graphics Card:")), '
        'Item::Info("After a restart", "")]), '
        'Item::Preview("graphics_memory"), '
        'Item::Fold("Details", &['
        'Item::P(int("memory_cpu.max_gpu_memory_percent", "Maximum GPU Memory:", 80, 20, 95).unit("%")'
        '.hint("How much of the graphics card\'s memory previews may take")), '
        'Item::P(int("memory_cpu.preview_cache_mib", "GPU Preview Cache:", 512, 0, 32768).unit("MB")'
        '.hint("Graphics memory kept for layers that are drawn already")), '
        'Item::P(choice("memory_cpu.play_size", "Size While Playing:", '
        '&[Opt::new("full", "As in the Viewer"), Opt::new("hd", "Up to 1920 × 1080"), Opt::new("half_hd", "Up to 960 × 540")], '
        '"full", Style::Dropdown).hint("Larger comps are drawn smaller while they play")), '
        'Item::P(int("memory_cpu.frames_at_once", "Frames at Once:", 3, 1, 3)'
        '.hint("Frames of an export that are drawn at the same time")), '
        'Item::P(int("memory_cpu.plug_in_processes", "Plug-in Processes:", 8, 1, 8)'
        '.hint("Processes one plug-in may draw in at the same time")), '
        'Item::P(int("memory_cpu.movie_decoders", "Movie Decoders:", 6, 1, 6)'
        '.hint("Places in one movie that are read at the same time"))])])',
        {
            "Performance": "性能",
            "Performance Level:": "性能档位:",
            "Automatic": "自动",
            "Low": "低",
            "Medium": "中",
            "High": "高",
            "Very High": "超高",
            "Ultra": "极致",
            "Custom": "自定义",
            "now: {level}": "现在是：{level}",
            "Previews and speed only": "只影响预览和速度，导出都一样",
            "Graphics Card:": "显卡:",
            "After a restart": "重启生效",
            "GPU Memory:": "显存:",
            "Details": "细项",
            "Maximum GPU Memory:": "最大显存占用:",
            "How much of the graphics card's memory previews may take": "预览最多用多少显存，不影响成片",
            "GPU Preview Cache:": "显存预览缓存:",
            "Graphics memory kept for layers that are drawn already": "显存里至少留多少给画好的图层",
            "Size While Playing:": "播放时画面:",
            "As in the Viewer": "和查看器一样",
            "Up to 1920 × 1080": "最大 1920 × 1080",
            "Up to 960 × 540": "最大 960 × 540",
            "Larger comps are drawn smaller while they play": "更大的合成，播放时缩小了画",
            "Frames at Once:": "同时画几帧:",
            "Frames of an export that are drawn at the same time": "导出时一起画的帧数",
            "Plug-in Processes:": "插件进程:",
            "Processes one plug-in may draw in at the same time": "一个插件最多开几个进程一起画",
            "Movie Decoders:": "影片解码器:",
            "Places in one movie that are read at the same time": "一个影片最多同时读几处",
        },
    ),
}

# BAE's own page (AE has none), the last: id, title in English and Chinese, items, strings.
# The host fills the table and runs the buttons (apps/bae `folders`).
BAE_PAGES = [
    (
        "folders", "Plug-in & Script Folders", "插件和脚本文件夹",
        'Item::Table("BAE looks for plug-ins and scripts in these folders, the first first:", '
        '&["Folder", "What", "Found", "Whose"]), '
        'Item::Row(&[Item::Button("folders.add", "Add Folder..."), Item::Button("folders.remove", "Remove"), '
        'Item::Button("folders.open", "Open Folder"), Item::Button("folders.again", "Search Again")]), '
        'Item::Notes("Found, but not used:"), '
        'Item::Info("A folder you add can hold plug-ins and scripts, or be an After Effects that was copied here: '
        'then its Plug-ins, Scripts and Presets are used.", ""), '
        'Item::Info("Plug-ins with an installer (Sapphire, Red Giant) have to be installed with it: '
        'copying their files is not enough.", "")',
        {
            "BAE looks for plug-ins and scripts in these folders, the first first:":
                "BAE 按这个次序在这些文件夹里找插件和脚本：",
            "Folder": "文件夹", "What": "内容", "Found": "找到", "Whose": "来源",
            "Add Folder...": "添加文件夹...", "Remove": "移除", "Open Folder": "打开文件夹",
            "Search Again": "重新查找",
            "Found, but not used:": "找到了，但没用上：",
            "A folder you add can hold plug-ins and scripts, or be an After Effects that was copied here: "
            "then its Plug-ins, Scripts and Presets are used.":
                "添加的文件夹里可以放插件和脚本；也可以选拷贝过来的 AE 主文件夹，会用它里面的 Plug-ins、Scripts 和 Presets。",
            "Plug-ins with an installer (Sapphire, Red Giant) have to be installed with it: "
            "copying their files is not enough.":
                "带安装程序的插件（蓝宝石、Red Giant）要用它的安装程序装，只拷文件不行。",
        },
    ),
    # New versions of BAE (`apps/bae/src/updates.rs`).
    (
        "updates", "Updates", "更新",
        'Item::Group("New Versions", &['
        'Item::P(b("updates.check_automatically", "Check for new versions automatically", true)), '
        'Item::P(b("updates.download_in_background", "Download new versions in the background, then ask", true)'
        '.when(When::On("updates.check_automatically")).indent()), '
        'Item::P(b("updates.install_automatically", "Install them when BAE quits, without asking", false)'
        '.when(When::On("updates.check_automatically")).indent()), '
        'Item::Row(&[Item::Button("updates.check_now", "Check Now"), Item::Info("", "<UpdateStatus>")])]), '
        'Item::Group("Plug-ins", &['
        'Item::P(b("updates.plug_ins_automatically", "Update plug-ins that carry no code by themselves, once a day", true)'
        '.when(When::On("updates.check_automatically"))), '
        'Item::Info("Only versions that draw the same. The one before is kept: Window > Plug-in Market > Installed goes back to it.", "")]), '
        'Item::Info("This version:", "<Version>"), Item::Info("Last checked:", "<LastChecked>"), '
        'Item::Row(&[Item::Button("updates.github", "GitHub Downloads"), '
        'Item::Button("updates.site", "rimlight.studio Downloads")])',
        {
            "Plug-ins": "插件",
            "New Versions": "新版本",
            "Check for new versions automatically": "自动检查新版本",
            "Download new versions in the background, then ask": "在后台先下好，再问我要不要更新",
            "Install them when BAE quits, without asking": "不用问我，退出 BAE 时直接装好",
            "Check Now": "现在检查",
            "Update plug-ins that carry no code by themselves, once a day": "不带代码的插件自动更新，一天一次",
            "Only versions that draw the same. The one before is kept: Window > Plug-in Market > Installed goes back to it.":
                "只装画面不变的新版。上一版留着，在“窗口 > 插件市场 > 已安装”里可以退回。",
            "This version:": "当前版本：",
            "Last checked:": "上次检查：",
            "GitHub Downloads": "GitHub 下载页",
            "rimlight.studio Downloads": "rimlight.studio 下载页",
        },
    ),
    # What BAE is and where it is on the web; the host draws it (`apps/bae/src/ui/about.rs`).
    ("about", "About", "关于", 'Item::Preview("about")', {}),
]

# BAE's own groups (not in AE), last on their page. File Association: which
# app opens After Effects projects by default (the host fills
# <AepDefaultApp> and runs the buttons; docs/ui/settings.md). Windows lets
# only the user change it, in Settings, which the buttons open.
BAE_GROUPS = {
    # File > Collaborate: the name collaborators see (empty: the account name).
    "project": (
        'Item::Group("Collaboration", &['
        'Item::P(text("project.collaborator_name", "Your Name for Collaborators:", "")), '
        'Item::Info("Leave it empty to use your account name.", ""), '
        'Item::P(b("project.show_collaborator_pointers", "Show Collaborators\' Pointers", true)), '
        'Item::P(b("project.share_my_pointer", "Share My Pointer Position", true)), '
        # A team project folder's logs of collaborators away this long go
        # once another log holds them (bae-sync spec 4.7, 4.8).
        'Item::Row(&[Item::P(b("project.clean_departed_logs", "Clean Up Logs of Collaborators Away For:", true)), '
        'Item::P(int("project.departed_after_days", "Days Away", 3, 1, 365).unit("days")'
        '.when(When::On("project.clean_departed_logs")).quiet())]), '
        'Item::Info("The project folder keeps a log per collaborator. One is deleted only once '
        'another log holds all of it; whoever comes back carries on.", "")]), '
        # Window > Version History: automatic snapshots (bae-sync spec 5.5).
        'Item::Group("Version History", &['
        'Item::Row(&[Item::P(b("project.auto_snapshots", "Take an Automatic Snapshot Every:", true)), '
        'Item::P(int("project.auto_snapshot_minutes", "Snapshot Interval", 10, 1, 1440).unit("minutes")'
        '.when(When::On("project.auto_snapshots")).quiet())]), '
        'Item::P(choice("project.keep_snapshots", "Keep Automatic Snapshots:", '
        '&[Opt::new("thinned", "The Last Hour, Then One per Hour for a Day and One per Day for 30 Days"), '
        'Opt::new("all", "All")], "thinned", Style::Dropdown))])',
        {
            "Version History": "版本历史",
            "Take an Automatic Snapshot Every:": "自动快照间隔:",
            "Snapshot Interval": "快照间隔",
            "Keep Automatic Snapshots:": "保留自动快照:",
            "The Last Hour, Then One per Hour for a Day and One per Day for 30 Days":
                "最近 1 小时全部，之后 1 天内每小时一个、30 天内每天一个",
            "All": "全部",
            "Collaboration": "协作",
            "Your Name for Collaborators:": "协作者看到的您的名字:",
            "Leave it empty to use your account name.": "留空则使用您的账户名。",
            "Show Collaborators' Pointers": "显示协作者的鼠标",
            "Share My Pointer Position": "共享我的鼠标位置",
            "Clean Up Logs of Collaborators Away For:": "清理离开超过以下天数的协作者的日志:",
            "Days Away": "离开天数",
            "days": "天",
            "The project folder keeps a log per collaborator. One is deleted only once another log holds all of it; whoever comes back carries on.":
                "项目文件夹里每个协作者有自己的日志。别人的日志里已经有它的全部内容时才删；离开的人回来照样能接上。",
        },
    ),
    # What BAE does itself in the place of a plug-in that is installed: each can be given back to the
    # plug-in. One line each; the rest is said under the pointer. (For effects: bae-aex
    # `REPLACEMENTS`.)
    "previews": (
        'Item::Group("Built-in Replacements", &['
        'Item::P(b("previews.quick_search_by_bae", "Built-in Quick Search", true)'
        '.hint("In the place of FX Console, whose shortcut opens it. Off: the shortcut is free for FX Console and other plug-ins")), '
        'Item::P(b("previews.deep_glow_by_bae", "Deep Glow (Faster)", true)'
        '.hint("For previews and exports. What uses Lens Iris, Lens Dirt, Clamp Chroma or a mask layer is still drawn by the plug-in")), '
        'Item::P(b("previews.laforge_by_bae", "Slow Effects of LaForge (Faster)", true)'
        '.hint("For previews and exports: Crates Long Shadow. The project keeps the plug-in\'s effect"))])',
        {
            "Built-in Replacements": "内置替代",
            "Built-in Quick Search": "内置快速搜索",
            "In the place of FX Console, whose shortcut opens it. Off: the shortcut is free for FX Console and other plug-ins":
                "代替 FX Console，它的快捷键弹出的是这个。关掉以后，快捷键让给 FX Console 和别的插件",
            "Deep Glow (Faster)": "Deep Glow（更快）",
            "For previews and exports. What uses Lens Iris, Lens Dirt, Clamp Chroma or a mask layer is still drawn by the plug-in":
                "预览和导出都用它。用到 Lens Iris、Lens Dirt、Clamp Chroma 或遮罩图层的，仍由原插件画",
            "Slow Effects of LaForge (Faster)": "LaForge 里慢的效果（更快）",
            "For previews and exports: Crates Long Shadow. The project keeps the plug-in's effect":
                "预览和导出都用它，现在有 Crates Long Shadow。工程里存的还是插件的效果",
        },
    ),
    "startup_repair": (
        'Item::Group("File Association", &['
        'Item::Info("Opens After Effects Projects (.aep):", "<AepDefaultApp>"), '
        'Item::Row(&[Item::Button("startup_repair.aep_set_bae", "Set to BAE"), '
        'Item::Only(Os::WithAe, &Item::Button("startup_repair.aep_restore_ae", '
        '"Restore to After Effects"))]), '
        'Item::Only(Os::Windows, &Item::Info("Windows requires changing default apps in the '
        'system settings.", "")), '
        'Item::Only(Os::Windows, &Item::Info("In the page that opens, click .aep and choose an '
        'app.", ""))])',
        {
            "File Association": "文件关联",
            "Opens After Effects Projects (.aep):": "打开 After Effects 项目 (.aep) 的应用:",
            "Set to BAE": "设为 BAE",
            "Restore to After Effects": "恢复为 After Effects",
            "Windows requires changing default apps in the system settings.": "Windows 要求在系统设置中更改默认应用。",
            "In the page that opens, click .aep and choose an app.": "在打开的页面中点 .aep，选择应用。",
        },
    ),
}

# Controls AE 26.2 (macOS) has that R1's 26.0 data lacks, each after the control
# it follows: (page, control id) -> (item, {English: Chinese}).
AFTER = {
    ("startup_repair", "enable_home_screen"): (
        'Item::P(b("startup_repair.show_tip_of_the_day", "Show Tip of the Day", true)'
        '.ae("General Section/Show Tip of the Day"))',
        {"Show Tip of the Day": "显示每日提示"},
    ),
    # BAE's own (apps/bae `ae_import`).
    ("startup_repair", "migrate_previous_version_settings"): (
        'Item::Button("startup_repair.import_from_ae", "Import from After Effects..."), '
        'Item::Info("Takes over the preferences, keyboard shortcuts, workspaces and script panels of an After Effects on this computer, '
        'or of a copied one. It can be put back.", "")',
        {
            "Import from After Effects...": "从 After Effects 导入...",
            "Takes over the preferences, keyboard shortcuts, workspaces and script panels of an After Effects on this computer, or of a copied one. It can be put back.":
                "把这台电脑上（或从别处拷来的）After Effects 的首选项、快捷键、工作区和脚本面板搬过来，可以还原。",
        },
    ),
}

# BAE's own controls before an AE control: (page, control id) -> (item,
# {English: Chinese}). Appearance > Theme > Skin (docs/ui/skins.md): the UI's
# colors; Color Theme only applies to the Adobe skin. Settings draws the
# dropdown and the custom skin controls for it.
BEFORE = {
    ("appearance", "color_theme"): (
        'Item::P(text("appearance.skin", "Skin", "adobe"))',
        {"Skin": "皮肤"},
    ),
    ("audio", "audio_device_class"): (
        'Item::Only(Os::WithoutAe, &Item::Info("Sound System:", "<SoundSystem>"))',
        {"Sound System:": "音频系统:"},
    ),
}

zh = {}
same = set()
conflicts = []


def tr(en, cn):
    cn = cn or EXTRA_ZH.get(en, "")
    if cn == en and any(ch.isalpha() for ch in en):
        same.add(en)
    if not en or not cn or cn == en:
        # Nothing to translate (numbers, "3D", or text R1 saw in English).
        return
    if en in zh and zh[en] != cn:
        conflicts.append((en, zh[en], cn))
        return
    zh.setdefault(en, cn)


def s(text):
    return json.dumps(text, ensure_ascii=False)


def num(v):
    return isinstance(v, (int, float)) and not isinstance(v, bool)


def when(cond, page):
    if "all" in cond:
        return "When::All(&[" + ", ".join(when(c, page) for c in cond["all"]) + "])"
    key = f"{page}.{cond['control']}"
    v = cond["equals"]
    if v is True:
        return f"When::On({s(key)})"
    if v is False:
        return f"When::Off({s(key)})"
    return f"When::Is({s(key)}, {s(str(v))})"


def opts(options):
    out = []
    for o in options:
        tr(o.get("labelEn", ""), o.get("labelZh", ""))
        out.append(f"Opt::new({s(str(o['value']))}, {s(o.get('labelEn') or str(o['value']))})")
    return "&[" + ", ".join(out) + "]"


# BAE's defaults where they differ from R1's data: macOS shortcuts the system
# owns (Cmd+H, Cmd+Q, ...) stay the system's unless the user turns it off.
DEFAULTS = {"composition.use_system_shortcut_keys": True}
# Settings BAE shows but does not do yet: the dialog draws them greyed.
UNSUPPORTED = {"project.dynamic_link_highest_number"}
UNSUPPORTED_GROUPS = {"Mercury Transmit"}
# Labels naming AE's apps, in BAE's words (with their Chinese).
LABELS = {"RAM Available for [AE/Pr/AME/Au]:": ("RAM Available for BAE:", "BAE 可用的 RAM:")}
GROUP = None


def pref(page, c):
    """Rust expression for a stored control, or None."""
    t = c["type"]
    key = f"{page}.{c['id']}"
    label = c.get("labelEn", "")
    tr(label, c.get("labelZh", ""))
    if t == "checkbox":
        on = DEFAULTS.get(key, bool(c.get("default")))
        e = f"b({s(key)}, {s(label)}, {str(on).lower()})"
    elif t in ("number_input",):
        r = c.get("range", {})
        lo, hi, dv = r.get("min", 0), r.get("max", DYNAMIC_MAX), c.get("default")
        if not num(dv):
            dv = DYNAMIC_DEFAULT.get(c["id"], lo if num(lo) else 0)
        if not num(hi):
            hi = DYNAMIC_MAX
        if not num(lo):
            lo = 0
        if any(isinstance(x, float) for x in (lo, hi, dv)) and any(float(x) != int(x) for x in (lo, hi, dv)):
            dec = max(len(repr(float(x)).split(".")[1].rstrip("0") or "") for x in (lo, hi, dv))
            e = f"num({s(key)}, {s(label)}, {float(dv)!r}, {float(lo)!r}, {float(hi)!r}, {max(dec, 1)})"
        else:
            e = f"int({s(key)}, {s(label)}, {int(dv)}, {int(lo)}, {int(hi)})"
    elif t == "slider":
        r = c["range"]
        tr(c.get("leftLabelEn", ""), c.get("leftLabelZh", ""))
        tr(c.get("rightLabelEn", ""), c.get("rightLabelZh", ""))
        e = (f"slider({s(key)}, {s(label)}, {float(c['default'])!r}, {float(r['min'])!r}, {float(r['max'])!r}, "
             f"{s(c.get('leftLabelEn', ''))}, {s(c.get('rightLabelEn', ''))})")
    elif t in ("dropdown", "radio_group", "theme_picker"):
        if c.get("optionsRef") == "labelPalette17":
            e = f"label({s(key)}, {s(label)}, {int(c.get('default', 0))})"
        elif key == "audio.audio_default_output":
            e = f"audio_output({s(key)}, {s(label)}, {s(c['default'])})"
        else:
            options = c.get("options") or [{"value": c.get("default"), "labelEn": "System Default", "labelZh": "系统默认值"}]
            style = {"dropdown": "Style::Dropdown", "radio_group": "Style::Radio", "theme_picker": "Style::Theme"}[t]
            e = f"choice({s(key)}, {s(label)}, {opts(options)}, {s(str(c.get('default')))}, {style})"
    elif t == "timecode_input":
        e = f"timecode({s(key)}, {s(label)}, {s(c.get('default', '0:00:00:00'))})"
    elif t in ("color_swatch", "color_picker"):
        e = f"color({s(key)}, {s(label)}, {s(c['defaultColorHex'].lower())})"
    elif t == "text_input":
        tr(c.get("defaultEn", ""), c.get("defaultZh", ""))
        e = f"text({s(key)}, {s(label)}, {s(c.get('defaultEn', ''))})"
    else:
        return None
    unit = c.get("unitEn", "")
    if unit:
        tr(unit, c.get("unitZh", ""))
        e += f".unit({s(unit)})"
    if "enabledWhen" in c:
        e += f".when({when(c['enabledWhen'], page)})"
    elif ":" in c.get("inlineWith", ""):
        parent, value = c["inlineWith"].split(":", 1)
        e += f".when(When::Is({s(page + '.' + parent)}, {s(value)}))"
    if c.get("indented"):
        e += ".indent()"
    if c.get("inlineWith") or t == "radio_group":
        e += ".quiet()"
    if key in UNSUPPORTED or GROUP in UNSUPPORTED_GROUPS:
        e += ".unsupported()"
    return e + ae(c.get("preferencesKey"))


def ae(pk):
    """The call that names AE's key, in its preferences files."""
    return f".ae({s(pk['section'] + '/' + pk['key'])})" if pk else ""


def item(page, c):
    t = c["type"]
    cid = c["id"]
    label = c.get("labelEn", "")
    tr(label, c.get("labelZh", ""))
    if cid in {"media_cache_database_choose", "media_cache_choose"}:
        key = "disk." + cid.removesuffix("_choose") + "_folder"
        return f'Item::Row(&[Item::Button({s("choose:" + key)}, {s(label)}), Item::P(path({s(key)}, {s(label)}).quiet(){ae(c.get("preferencesKey"))})])'
    if cid in PATHS:
        key = PATHS[cid][0]
        e = f"path({s(key)}, {s(label)}).quiet()"
        if "enabledWhen" in c:
            e += f".when({when(c['enabledWhen'], page)})"
        return f"Item::P({e}{ae(c.get('preferencesKey'))})"
    if t == "label_color_entry":
        i = c["index"]
        color = f"color({s(f'{page}.label_color_{i}')}, \"\", {s(c['defaultColorHex'].lower())}){ae(c['preferencesKey'])}"
        name = f"text({s(f'{page}.label_name_{i}')}, \"\", {s(label)}){ae(c.get('nameKey'))}"
        return f"Item::Row(&[Item::P({color}), Item::P({name})])"
    if t in ("button", "icon_button", "link"):
        bid = f"choose:{CHOOSE[cid]}" if cid in CHOOSE else f"{page}.{cid}"
        b = f"Item::Button({s(bid)}, {s(label)})"
        if "enabledWhen" in c:
            b = f"Item::When({when(c['enabledWhen'], page)}, &{b})"
        if cid == "reveal_preferences_in_explorer":
            tr("Reveal Preferences in Finder", "在访达中显示首选项")
            mac = f"Item::Button({s(bid)}, {s('Reveal Preferences in Finder')})"
            tr("Show Preferences in Folder", "在文件夹中显示首选项")
            folder = f"Item::Button({s(bid)}, {s('Show Preferences in Folder')})"
            return (
                f"Item::Only(Os::Windows, &{b}), Item::Only(Os::Mac, &{mac}), "
                f"Item::Only(Os::WithoutAe, &{folder})"
            )
        return b
    if t == "readonly_text":
        value = str(c.get("default", ""))
        if label in LABELS:
            label, cn = LABELS[label]
            tr(label, cn)
        return f"Item::Info({s(label)}, {s(value)})"
    if t == "table":
        cols = []
        for col in c.get("columns", []):
            tr(col.get("labelEn", ""), col.get("labelZh", ""))
            cols.append(s(col.get("labelEn", "")))
        t_item = f"Item::Table({s(label)}, &[{', '.join(cols)}])"
        if "enabledWhen" in c:
            t_item = f"Item::When({when(c['enabledWhen'], page)}, &{t_item})"
        return t_item
    if t == "code_preview":
        return f"Item::Preview({s(page)})"
    e = pref(page, c)
    if e is None:
        raise SystemExit(f"unknown control type {t} ({page}.{cid})")
    if c.get("visibleOnWindows") is False:
        return f"Item::Only(Os::Mac, &Item::P({e}))"
    # (The classes are those of Windows.)
    if cid == "audio_device_class":
        return f"Item::Only(Os::WithAe, &Item::P({e}))"
    return f"Item::P({e})"


def group_items(page, g):
    global GROUP
    GROUP = g["titleEn"]
    controls = g["controls"]
    rendered = {c["id"]: item(page, c) for c in controls}
    # Inline controls go on the line of the control they follow.
    inline = {}
    for c in controls:
        target = c.get("inlineWith")
        if target:
            inline.setdefault(target.split(":")[0], []).append(c["id"])
    skip = {i for ids in inline.values() for i in ids}
    layout = g.get("layout")
    has_col = any("column" in c or "layoutColumn" in c for c in controls)
    out = []
    cols = {}
    for c in controls:
        cid = c["id"]
        if cid in skip:
            continue
        e = rendered[cid]
        if (page, cid) in BEFORE:
            extra, strings = BEFORE[(page, cid)]
            out.append(extra)
            for en, cn in strings.items():
                tr(en, cn)
        if cid in inline:
            e = "Item::Row(&[" + ", ".join([e] + [rendered[i] for i in inline[cid]]) + "])"
        col = c.get("column") or c.get("layoutColumn")
        if has_col and col is not None:
            if not cols:
                out.append("__COLS__")
            cols.setdefault(str(col), []).append(e)
        else:
            out.append(e)
            if (page, cid) in AFTER:
                extra, strings = AFTER[(page, cid)]
                out.append(extra)
                for en, cn in strings.items():
                    tr(en, cn)
    if cols:
        order = sorted(cols, key=lambda k: {"left": "0", "right": "1"}.get(k, k))
        cols_item = "Item::Cols(&[" + ", ".join("&[" + ", ".join(cols[k]) + "]" for k in order) + "])"
        out = [cols_item if e == "__COLS__" else e for e in out]
    if layout == "horizontal_row" and not cols:
        out = ["Item::Row(&[" + ", ".join(out) + "])"]
    elif layout == "two_column_grid" and not cols:
        out = ["Item::Row(&[" + ", ".join(out[i:i + 2]) + "])" for i in range(0, len(out), 2)]
    return out


def main():
    data = json.loads(SRC.read_text(encoding="utf-8"))
    tr(data["dialog"]["titleEn"], data["dialog"]["titleZh"])
    for b in data["dialog"]["buttons"]:
        tr(b["labelEn"], b["labelZh"])
    pages = []
    for p in data["pages"]:
        pid = p["id"]
        tr(p["labelEn"], p["labelZh"])
        for pal in (p.get("sharedDropdownOptions") or {}).values():
            for o in pal:
                tr(o["labelEn"], o["labelZh"])
        items = []
        if pid in BAE_ITEMS:
            extra, strings = BAE_ITEMS[pid]
            items.append(extra)
            for en, cn in strings.items():
                tr(en, cn)
        for g in p["groups"]:
            tr(g["titleEn"], g["titleZh"])
            inner = group_items(pid, g)
            sub = [c for c in g["controls"] if c.get("subgroupEn")]
            for c in sub:
                tr(c["subgroupEn"], c.get("subgroupZh", ""))
            items.append(f"Item::Group({s(g['titleEn'])}, &[{', '.join(inner)}])")
        if pid in BAE_GROUPS:
            extra, strings = BAE_GROUPS[pid]
            items.append(extra)
            for en, cn in strings.items():
                tr(en, cn)
        for c in p.get("footerControls") or []:
            tr(c.get("labelEn", ""), c.get("labelZh", ""))
            items.append(f"Item::Info({s(c['labelEn'])}, \"\")")
        pages.append(f"Page {{ id: {s(pid)}, title: {s(p['labelEn'])}, items: &[{', '.join(items)}] }}")
    for pid, en, cn, items, strings in BAE_PAGES:
        tr(en, cn)
        for a, b in strings.items():
            tr(a, b)
        pages.append(f"Page {{ id: {s(pid)}, title: {s(en)}, items: &[{items}] }}")
    rs = [
        "// @generated by crates/bae-prefs/gen/pages.py from",
        "// docs/reference/ae/ui/preferences-dialog.json (R1, AE 26.0 on Windows). Do not edit;",
        "// change the generator or the data and run it again.",
        "",
        "#![cfg_attr(rustfmt, rustfmt_skip)]",
        "",
        "use crate::schema::*;",
        "",
        "/// The 16 pages of AE 26's Preferences dialog, in order, then BAE's own.",
        "pub static PAGES: &[Page] = &[",
        *[f"    {p}," for p in pages],
        "];",
        "",
        "/// Chinese text of every English label in [`PAGES`] (AE's zh_CN UI).",
        "pub const ZH: &[(&str, &str)] = &[",
        *[f"    ({s(en)}, {s(cn)})," for en, cn in sorted(zh.items())],
        "];",
        "",
        "/// Labels AE's Chinese UI shows in English (theme names, units, a few titles).",
        "pub const SAME_IN_ZH: &[&str] = &[",
        *[f"    {s(en)}," for en in sorted(same - set(zh))],
        "];",
        "",
    ]
    OUT.write_text("\n".join(rs), encoding="utf-8", newline="\n")
    for en, a, b in conflicts:
        print(f"note: {en!r} is {a!r} and also {b!r}; kept the first", file=sys.stderr)
    print(f"wrote {OUT.relative_to(ROOT)}: {len(pages)} pages, {len(zh)} strings")


main()
