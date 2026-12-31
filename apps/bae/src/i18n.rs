//! UI language for the shell's own strings (menus, About, status bar).
//!
//! Translation lives in `bae_ui::i18n`; this module adds the shell's strings to its
//! table and picks the language from the environment. Keys are the English text;
//! Chinese follows the AE 2026 Simplified Chinese UI (`docs/glossary.md`).

pub use bae_ui::i18n::tr;
use bae_ui::i18n::{self, Lang};

/// Environment variable forcing the UI language: `zh` or `en`.
pub const LANG_ENV: &str = "BAE_LANG";

const ZH: &[(&str, &str)] = &[
    ("Import from After Effects", "从 After Effects 导入"),
    ("Settings of:", "从:"),
    (
        "The folder of an After Effects' settings, copied from another computer",
        "从别的电脑拷来的 After Effects 设置文件夹",
    ),
    (
        "After Effects is open. What was changed in it just now is written when it quits; this is what it wrote last.",
        "After Effects 正开着：刚改的设置要等它退出才写进文件，这里读到的是上次存下来的。",
    ),
    ("Reading...", "正在读取..."),
    ("To Import", "要搬的"),
    ("In Use Already", "已经在用，不用搬"),
    ("Workspaces", "工作区"),
    ("Where Script Panels Are", "脚本面板的位置"),
    ("Render Templates", "渲染设置和输出模块模板"),
    ("Recent Projects", "最近的项目"),
    ("{n} added", "加了 {n} 个"),
    ("{n} .aep", "{n} 个 .aep"),
    (
        "These After Effects projects are added to the recent projects on the Home screen and in File ▸ Open Recent. The files stay where they are.",
        "这些 AE 项目会加到主页和“文件 ▸ 打开最近的文件”里。文件还在原处，不动。",
    ),
    ("Only After Effects' own", "只有 AE 自带的"),
    (
        "You have made no Render Settings or Output Module templates in After Effects.",
        "你在 AE 里没有自己存过渲染设置或输出模块模板。",
    ),
    ("The render template “{name}”", "渲染模板“{name}”"),
    ("BAE does not have this resolution.", "BAE 没有这种分辨率"),
    ("BAE does not write this format.", "BAE 还不能输出这种格式"),
    ("The same as BAE's", "和 BAE 一样"),
    ("You changed none", "你没改过"),
    ("You changed {n}", "你改过 {n} 项"),
    (
        "You changed {n}; {others} defaults are different",
        "你改过 {n} 项，另有 {others} 项默认值不同",
    ),
    ("Label {n}: Color", "标签 {n} 的颜色"),
    ("Label {n}: Name", "标签 {n} 的名字"),
    ("Project Template", "项目模板"),
    ("Not in the Dialog", "不在首选项窗口里的"),
    (
        "Changed by You in After Effects ({n})",
        "你在 AE 里改过的（{n}）",
    ),
    (
        "After Effects' Defaults, Not Changed by You ({n})",
        "AE 的默认值，你没改过（{n}）",
    ),
    (
        "Not chosen from the start. Choose them to have BAE just as After Effects.",
        "默认不勾。想和 AE 完全一样，自己勾上。",
    ),
    (
        "For the Computer They Are From ({n})",
        "只适合原来那台电脑的（{n}）",
    ),
    (
        "Folders that are not there, and what fits another computer's disk.",
        "这台电脑上没有的文件夹，和按那台电脑的硬盘定的大小。",
    ),
    ("Setting", "设置"),
    ("The Same in Both ({n})", "一样的（{n}）"),
    ("In After Effects, Not in BAE", "AE 里有、BAE 没有的"),
    (
        "Mercury Transmit; buffer, sample rate and clock of the sound hardware; switching to the Advanced 3D renderer; what plug-ins and scripts keep for themselves, as licenses can be in it",
        "Mercury Transmit、声音硬件的缓冲区、采样率和时钟源、自动切换到高级 3D 渲染器，还有插件和脚本自己存的（里面可能有授权信息，不读）",
    ),
    ("Automatic", "自动"),
    ("{n} changed", "改了 {n} 项"),
    ("Favorite fonts", "收藏的字体"),
    (
        "BAE's font menu has no favorites yet.",
        "BAE 的字体菜单还没有收藏",
    ),
    (
        "What scripts and plug-ins keep for themselves",
        "脚本和插件自己存的设置",
    ),
    (
        "Licenses can be in it, so it is not read.",
        "里面可能有授权信息，不读",
    ),
    ("AE's own, none were changed", "AE 自带的，没有改过"),
    (
        "“{name}”, {n} commands changed",
        "“{name}”，改了 {n} 个命令",
    ),
    (
        "After Effects uses its own keyboard shortcuts, which are BAE's too.",
        "After Effects 用的是自带的快捷键，BAE 本来就一样。",
    ),
    (
        "They become a preset of their own in Edit ▸ Keyboard Shortcuts, where BAE's are still there.",
        "导入后在“编辑 ▸ 键盘快捷键”里是单独的一个预设，BAE 自带的还在。",
    ),
    ("Changed in After Effects", "你在 AE 里改过的"),
    ("Command", "命令"),
    ("In BAE Now", "现在"),
    ("After the Import", "导入后"),
    ("Shortcut: {command}", "快捷键：{command}"),
    ("{name} (After Effects)", "{name}（After Effects）"),
    ("{n} commands, as “{name}”", "{n} 个命令，存成“{name}”"),
    (
        "BAE cannot have this key as a shortcut.",
        "BAE 还不能用这个键做快捷键",
    ),
    ("BAE does not have this command.", "BAE 没有这个命令"),
    (
        "Put back, except what was changed again since the import: {what}.",
        "已还原。导入后你又改过的没有动：{what}。",
    ),
    ("Import: {name}", "导入：{name}"),
    ("None were changed or made", "没有改过或新建的"),
    ("None were open", "上次没有开着的"),
    ("{on} of {n}", "{n} 个里选了 {on} 个"),
    (
        "{on} of {n}, then “{name}” in front",
        "{n} 个里选了 {on} 个，导入后用“{name}”",
    ),
    ("{n} open: {panels}", "上次开着 {n} 个：{panels}"),
    (
        "{n}, from After Effects' folders",
        "{n} 个，直接用 AE 文件夹里的",
    ),
    (
        "{n}, in File ▸ Scripts and Window",
        "{n} 个，在“文件 ▸ 脚本”和“窗口”里",
    ),
    ("What", "什么"),
    ("Why", "为什么"),
    (
        "There are no settings of an After Effects on this computer. To take over those of another computer, copy this folder here and choose it:",
        "这台电脑上没有 After Effects 的设置。要搬别的电脑上的，把那边的这个文件夹拷过来，再点“选择文件夹...”：",
    ),
    ("{file} could not be read: {why}", "{file} 读不了：{why}"),
    (
        "BAE uses the plug-ins that are in After Effects' folders where they are.",
        "After Effects 文件夹里的插件，BAE 直接在原处使用，不用搬。",
    ),
    (
        "The scripts in After Effects' folders are in File ▸ Scripts, their panels in the Window menu.",
        "After Effects 文件夹里的脚本已经在“文件 ▸ 脚本”里，脚本面板在“窗口”菜单里。",
    ),
    (
        "Preferences ▸ Plug-in & Script Folders shows the folders; others can be added there.",
        "在“首选项 ▸ 插件和脚本文件夹”里能看到是哪些文件夹，也能添加别的。",
    ),
    (
        "After Effects keeps the workspaces that were made or changed; there are none.",
        "After Effects 只存改过的和自己新建的工作区，这里没有。",
    ),
    ("In use when After Effects quit", "AE 上次用的"),
    ("Made by you", "你自己存的"),
    ("After Effects' own, changed", "AE 自带，你改过"),
    (
        "They come into Window ▸ Workspace beside BAE's own, which stay as they are.",
        "导入后在“窗口 ▸ 工作区”里，BAE 原来的工作区不变。",
    ),
    (
        "BAE does not have these panels, their places go to the others: {panels}.",
        "这些面板 BAE 里没有，位置让给旁边的：{panels}。",
    ),
    (
        "No script panel was open in the workspace After Effects used last.",
        "After Effects 上次用的工作区里没有开着的脚本面板。",
    ),
    ("Open When After Effects Quit", "AE 退出时开着的"),
    ("BAE does not find this script.", "BAE 没找到这个脚本。"),
    (
        "They open beside the same panels as in After Effects.",
        "导入后打开，和 After Effects 里一样，跟同样的面板放在一起。",
    ),
    ("Imported from {name}", "已从 {name} 导入"),
    ("Put Back", "还原"),
    (
        "It can be put back later too: open this window again.",
        "以后也能还原：再打开这个窗口，下面有“还原”。",
    ),
    (
        "Goes back to how BAE was before the import from {name}.",
        "回到从 {name} 导入之前的样子。",
    ),
    ("Everything was imported.", "都搬过来了。"),
    ("Not Imported", "没搬的"),
    ("{n}; “{name}” is in front", "{n} 个，正在用“{name}”"),
    ("{panels}: where they were", "{panels}，在原来的位置"),
    ("Workspaces: the panel “{panel}”", "工作区里的“{panel}”面板"),
    (
        "BAE does not have this panel; its place went to the others.",
        "BAE 没有这个面板，位置让给了旁边的",
    ),
    ("The script panel “{panel}”", "脚本面板“{panel}”"),
    ("The way back to before the import", "还原用的记录"),
    ("BAE is as it was before the import.", "已还原到导入前。"),
    (
        "Put Back deletes the {n} workspaces that were imported, also what you changed in them since: {names}.",
        "还原会删掉导入的 {n} 个工作区，包括你后来改过的：{names}。",
    ),
    (
        "Not everything could be put back: {why}",
        "没能全部还原：{why}",
    ),
    (
        "There are no settings of After Effects in this folder. The right one has files like “Adobe After Effects 26.2 Prefs.txt” in it, or folders named for versions.",
        "这个文件夹里没有 After Effects 的设置。要选的文件夹里有“Adobe After Effects 26.2 设置.txt”这样的文件，或者有用版本号命名的文件夹。",
    ),
    ("Do Not Offer This Again", "不再提示"),
    (
        "{name} is on this computer. Its preferences, keyboard shortcuts and workspaces can be taken over.",
        "这台电脑上有 {name}。可以把它的首选项、快捷键和工作区搬过来。",
    ),
    (
        "The effect or its layer was deleted. Plug-in changes were not applied.",
        "效果或所在图层已删除，未写入插件窗口里的修改。",
    ),
    (
        "Someone else also changed “{parameter}”. The plug-in value was applied.",
        "“{parameter}”同时被别人改过，已用插件窗口里的值。",
    ),
    (
        crate::mcp_cli::NOT_LESS,
        "连到打开着的窗口的 AI 和你一样直接改工程，不能限制成只提方案或只读。要限制，就不开窗口，用 bae mcp 工程文件；要连窗口，就去掉 --permission。",
    ),
    (
        crate::mcp_cli::LOST,
        "工程里还有没存的改动，随这次运行一起丢掉了。脚本可以存盘：app.project.save(new File(路径))。",
    ),
    (
        crate::cep::ENDED,
        "这个面板的网页自己退出了好几次，不再打开。关掉面板再打开，可以重试。",
    ),
    ("Plug-in dialog failed.", "插件对话框调用失败。"),
    ("Opening plug-in dialog…", "正在打开插件窗口…"),
    (
        "A plug-in dialog is already open.",
        "已有插件窗口打开，请先关闭它。",
    ),
    (
        "Could not get the parent window for the plug-in.",
        "无法获取插件对话框的父窗口。",
    ),
    ("The plug-in returned no changes.", "插件未返回修改。"),
    (
        "The window of the plug-in “{name}” does not respond, and BAE cannot be used while it is open.\n\nEnd the plug-in? What you changed in its window is lost. Your project stays as it is and can be saved.",
        "插件“{name}”的窗口没有响应，它开着的时候 BAE 也用不了。\n\n要结束这个插件吗？在它窗口里改的会丢掉，工程不受影响，可以接着保存。",
    ),
    (
        "The plug-in “{name}” does not respond, and BAE gets no clicks or keys until it does.\n\nEnd the plug-in? Your project stays as it is and can be saved.",
        "插件“{name}”没有响应，它不动，BAE 就收不到点击和按键。\n\n要结束这个插件吗？工程不受影响，可以接着保存。",
    ),
    (
        "“{layer}” has too many shapes to be drawn: it is missing in the picture.",
        "“{layer}”的图形太多，画不出来，画面里没有这一层。",
    ),
    (
        "“{layer}” is less sharp here: it needs a larger picture than the graphics card has room for.",
        "“{layer}”要的图太大，显卡放不下，这里没有那么清楚。",
    ),
    ("Plug-ins", "插件"),
    ("Added by You", "自己添加"),
    (
        "Effects: {found} new, {gone} gone. Scripts in the menus: {scripts}.",
        "效果：新增 {found} 个，去掉 {gone} 个。菜单里的脚本：{scripts} 个。",
    ),
    // A user's edit of what an agent proposed (`EditNote`, status bar).
    (
        crate::ui::STAYED[0],
        "有 {count} 个合成里有你做的东西，留下来了",
    ),
    (crate::ui::STAYED[1], "有 {count} 个图层你改过，留下来了"),
    (crate::ui::STAYED[2], "有 {count} 样东西你正在用，留下来了"),
    (
        "Took over {agent}’s proposal for “{property}”",
        "已接手 {agent} 对“{property}”的提议",
    ),
    (
        "Took over {agent}’s proposal for “{property}” and {count} more",
        "已接手 {agent} 对“{property}”和另外 {count} 项的提议",
    ),
    (
        "“{property}” is overridden by “{layer}”: your change is hidden for now",
        "“{property}”被“{layer}”覆盖，你的修改暂时看不到",
    ),
    (
        "“{property}” and {count} more are overridden by other layers: your changes are hidden for now",
        "“{property}”和另外 {count} 项被其他层覆盖，你的修改暂时看不到",
    ),
    (
        "{name} is editing {layer} ▸ {property}",
        "{name} 正在编辑 {layer} ▸ {property}",
    ),
    (
        "Kept the current “{property}”: it changed after {agent} proposed it",
        "保留了现在的“{property}”：{agent} 提议之后它被改过",
    ),
    (
        "Kept the current “{property}” and {count} more: they changed after {agent} proposed them",
        "保留了现在的“{property}”和另外 {count} 项：{agent} 提议之后它们被改过",
    ),
    (
        "Composition viewer: render output appears here.",
        "合成查看器：渲染结果显示在这里。",
    ),
    ("Edit", "编辑"),
    ("Exit", "退出"),
    // Edit > Undo / Redo with nothing to undo (AE 26).
    ("Can’t Undo", "无法撤消"),
    ("Can’t Redo", "无法重做"),
    ("File", "文件"),
    ("Help", "帮助"),
    ("Quit BAE", "退出 BAE"),
    (
        "Restart BAE with installed plugins disabled for this session?",
        "重新启动 BAE，并在本次运行中停用已安装的插件？",
    ),
    ("Choose a Performance Level", "选一个性能档位"),
    ("Start Using BAE", "开始使用"),
    ("Automatic (recommended)", "自动（推荐）"),
    ("This computer: {level}", "这台电脑用“{level}”"),
    ("Keep my settings", "保留我现在的设置"),
    (
        "Exports are the same. You can change it in Preferences.",
        "导出都一样，以后在首选项里能改",
    ),
    (
        "No graphics card, or less than {b} GB",
        "没有独立显卡，或显存不到 {b} GB",
    ),
    ("Less than {b} GB of memory", "内存不到 {b} GB"),
    ("{a} to {b} GB", "{a} 到 {b} GB"),
    ("{a} GB and more", "{a} GB 以上"),
    ("No graphics card was found", "没有找到显卡"),
    ("{card}, {n} GB", "{card}，{n} GB"),
    ("{card}, {n} GB of memory", "{card}，{n} GB 内存"),
    ("Drawn layers", "画好的图层"),
    ("Decoded footage", "解码好的素材"),
    ("Most: {program}", "最多的是 {program}"),
    ("Other programs", "其他程序"),
    ("Free", "空闲"),
    ("Use a Lower Performance Level", "换成低一档"),
    (
        crate::shell::SOFTWARE_CARD,
        if cfg!(target_os = "linux") {
            "没有能用的显卡，BAE 让处理器来画，会慢很多。电脑上有显卡的话，请安装它的 Vulkan 驱动：vulkan-radeon（AMD）、vulkan-intel（Intel）或 nvidia-utils（NVIDIA）。"
        } else {
            "没有能用的显卡，BAE 让处理器来画，会慢很多。电脑上有显卡的话，请更新显卡驱动。"
        },
    ),
    (
        "The graphics card stopped responding. BAE reconnected to it; your project is unchanged and cached frames were dropped.",
        "显卡停止了响应。BAE 已重新连接显卡；工程没有改动，缓存的帧已清空。",
    ),
    (
        crate::graphics_card::OTHER_CARD,
        "显卡停止了响应，没有恢复。BAE 改用“{card}”继续；工程没有改动，缓存的帧已清空。",
    ),
    (
        crate::graphics_card::NO_OTHER_CARD,
        "显卡停止了响应，没有恢复。现在由处理器来画，会慢很多。工程没有改动：请保存工程，然后重新打开 BAE；还不行就重启电脑。",
    ),
    (
        crate::shell::GPU_GONE_KEPT,
        "显卡驱动停了，没存的改动已经留了一份，下次打开 BAE 时可以恢复。",
    ),
    (
        crate::shell::GPU_GONE_NOT_KEPT,
        "显卡驱动停了，BAE 只能退出。上次保存以后的改动没能存下来：{why}",
    ),
    (crate::shell::GPU_GONE, "显卡驱动停了，BAE 只能退出。"),
    (crate::shell::STYLES_LACK, "没有显卡：部分图层样式没有画。"),
    (
        crate::shell::NO_CARD,
        if cfg!(target_os = "linux") {
            "没有找到能用的显卡，BAE 打不开。需要安装显卡的 Vulkan 驱动：vulkan-radeon（AMD）、vulkan-intel（Intel）或 nvidia-utils（NVIDIA）。已经装好的话，请重启电脑：驱动更新后可能要重启才能用。没有显卡时可以装 vulkan-swrast，会慢很多。"
        } else {
            "没有找到能用的显卡，BAE 打不开。请更新显卡驱动，或者重启电脑再试。"
        },
    ),
    (
        "Not enough graphics memory: BAE draws with less at a time, which is slower, and leaves out what it cannot draw. Your project is safe and can be saved.",
        "显存不足：分几次画，会慢一些；画不出来的停在上一帧。工程没有受影响，可以照常保存。",
    ),
    (
        "The graphics card's memory is not enough: BAE uses the computer's memory as well, which is slower.",
        "显存不够，用了内存，会慢一些。",
    ),
    (
        "BAE could not start with the graphics card “{card}” and has gone back to Automatic (Preferences > Memory & CPU).",
        "用显卡“{card}”启动不了，BAE 已改回“自动”（首选项 > 内存和 CPU）。",
    ),
    (
        "Other programs have {others} of the graphics card's {total} of memory. BAE takes less for now and is slower.",
        "显卡的 {total} 显存，别的程序占了 {others}。BAE 先少用一些，会慢一点。",
    ),
    (
        "Other programs have {others} of the graphics card's {total} of memory, {program} the most ({most}). BAE takes less for now and is slower.",
        "显卡的 {total} 显存，别的程序占了 {others}，最多的是 {program}（{most}）。BAE 先少用一些，会慢一点。",
    ),
    ("Window", "窗口"),
    // Auto-save failures (`shell::run_autosave`).
    (
        "Auto-save could not save a copy of the project: {error}\n\nBAE tries again every minute until it can. The project itself is not affected; save it with File > Save.",
        "自动保存无法保存项目副本：{error}\n\nBAE 每分钟重试一次，直到成功。项目本身不受影响；可以用“文件 > 保存”保存。",
    ),
    (
        "Auto-save failed again: {error}",
        "自动保存再次失败：{error}",
    ),
    ("Auto-save works again.", "自动保存已恢复。"),
    (crate::autosave::SILENT, "项目所在的文件夹没有响应。"),
    (
        crate::autosave::ON_THIS_COMPUTER,
        "{error}自动保存已把副本存到这台电脑：{path}",
    ),
    (
        crate::autosave::LEFT_COPY,
        "上次写不进这个项目所在的文件夹，那段时间的改动存在这台电脑的一份副本里：\n\n{path}\n\n要打开这份副本吗？项目本身不会改变。",
    ),
    (
        crate::autosave::UNSAVED_COPY,
        "BAE 上次没有正常退出。没保存的修改在 {time} 存的一份副本里：\n\n{path}\n\n要打开这份副本吗？打开后是一个还没保存过的项目，不会覆盖任何文件。",
    ),
    (
        crate::autosave::UNSAVED_PROJECT,
        "BAE 上次没有正常退出，“{name}”还有没保存的修改：\n\n{path}\n\n打开这个项目就能恢复，现在打开吗？",
    ),
    (
        crate::autosave::CLOSED_COPY,
        "修改还没保存，BAE 就被系统关闭了。没保存的修改在 {time} 存的一份副本里：\n\n{path}\n\n要打开这份副本吗？打开后是一个还没保存过的项目，不会覆盖任何文件。",
    ),
    (
        crate::autosave::CLOSED_PROJECT,
        "“{name}”的修改还没保存，BAE 就被系统关闭了：\n\n{path}\n\n打开这个项目就能恢复，现在打开吗？",
    ),
    (
        crate::autosave::EARLIER_COPY,
        "更早一次使用时有修改一直没保存，它们在 {time} 存的一份副本里：\n\n{path}\n\n要打开这份副本吗？打开后是一个还没保存过的项目，不会覆盖任何文件。",
    ),
    (
        crate::autosave::EARLIER_PROJECT,
        "“{name}”有更早一次使用时留下、一直没保存的修改：\n\n{path}\n\n打开这个项目就能恢复，现在打开吗？",
    ),
    (
        crate::autosave::COPY_NOT_THERE,
        "上次没保存的修改在一份副本里，但它所在的磁盘或网络盘现在没有连接：\n\n{path}\n\n请先把它连接好，再打开这个项目，或者重新启动 BAE，那时 BAE 会问要不要打开这份副本。",
    ),
    (
        crate::emergency::NOT_KEPT,
        "修改还没保存，BAE 就被系统关闭了，也没能存下副本：{error}",
    ),
    (
        crate::emergency::NOT_FINISHED,
        "副本还没写完，BAE 就被结束了。",
    ),
    (crate::autosave::NOT_NEEDED, "不用了"),
    ("{name} (recovered)", "{name}（恢复）"),
    ("Open Copy", "打开副本"),
    ("Not Now", "以后再说"),
    (
        "Auto-save destination already in use: {path}",
        "自动保存位置已被占用：{path}",
    ),
    // Named versions and branches that cannot be read (`document::stored`).
    (
        "The named versions of this project cannot be read from “{file}”: {error}\n\nUntil that file can be read, BAE does not save named versions or branches, and leaves that file and the branches folder as they are. The project itself is saved as usual. Once the file can be read again (for example after the network drive reconnects or its permissions are fixed), save the project: the versions in the file and the ones made since are kept together.",
        "无法读取此项目的命名版本：“{file}”：{error}\n\n在这个文件能读取之前，BAE 不保存命名版本和分支，也不改动这个文件和 branches 文件夹。项目本身照常保存。文件能读取以后（例如网络盘重新连上、权限修好以后），保存一次项目：文件里的版本和这期间新建的版本会一起保留。",
    ),
    (
        "The branches of this project cannot be read from “{file}”: {error}\n\nUntil they can be read, BAE does not save branches or named versions, and leaves the branches folder and the named versions file as they are. The project itself is saved as usual. Once the files can be read again, save the project: the branches come back.",
        "无法读取此项目的分支：“{file}”：{error}\n\n在分支能读取之前，BAE 不保存分支和命名版本，也不改动 branches 文件夹和命名版本文件。项目本身照常保存。文件能读取以后，保存一次项目，分支就会回来。",
    ),
    (
        "Project saved. Named versions and branches were not saved: “{file}” cannot be read.",
        "项目已保存。命名版本和分支没有保存：无法读取“{file}”。",
    ),
    (
        "The named versions and branches can be read again and were saved with the project.",
        "命名版本和分支已能读取，并已随项目一起保存。",
    ),
    // CEP extension panels (`crate::cep`): AE's signature rule.
    ("Checking the extension’s signature…", "正在检查扩展的签名…"),
    (
        "This extension’s signature does not match ({}), so it is not loaded. After Effects loads it only when PlayerDebugMode is on.",
        "此扩展的签名不符（{}），因此未加载。After Effects 只在打开 PlayerDebugMode 时加载它。",
    ),
    // File > Import > File: the options of the import dialog (AE 26's terms).
    ("{} Sequence", "{} 序列"),
    ("Sequence not available", "序列不可用"),
    ("Sequence Options:", "序列选项:"),
    ("Import Options:", "导入选项:"),
    ("Import Folder", "导入文件夹"),
    ("All Acceptable Files", "所有可接受的文件"),
    ("All Files (*.*)", "所有文件 (*.*)"),
    ("All Files", "所有文件"),
    // Window ▸ Workspace (AE 26: 将“默认”重置为已保存的布局).
    (
        "Reset “{name}” to Saved Layout",
        "将“{name}”重置为已保存的布局",
    ),
    ("Workspace", "工作区"),
    ("Minimize", "最小化"),
    ("Settings...", "设置..."),
    (
        "The project template could not be opened. A blank project is created instead.",
        "无法打开项目模板，已改为新建空白项目。",
    ),
    ("App", "应用"),
    ("Full Screen", "全屏"),
    ("frame {ms} ms", "帧 {ms} 毫秒"),
    // About window
    ("debug", "调试版"),
    ("release", "发布版"),
    ("License: {license}", "许可证：{license}"),
    ("English", "English"),
    // File commands and their dialogs
    ("Open Project", "打开项目"),
    ("Opening project...", "正在打开项目..."),
    ("After Effects Project (.aep)", "After Effects 项目 (.aep)"),
    (
        "After Effects Project (.aep, .aepx, .aet)",
        "After Effects 项目 (.aep、.aepx、.aet)",
    ),
    (
        "After Effects XML Project (.aepx)",
        "After Effects XML 项目 (.aepx)",
    ),
    (
        "After Effects 25.x Project (.aep)",
        "After Effects 25.x 项目 (.aep)",
    ),
    ("{name} (25.x)", "{name}（25.x）"),
    (
        "Saved as After Effects 25.x.",
        "已保存为 After Effects 25.x 项目。",
    ),
    ("Motion Graphics Template (.mogrt)", "动态图形模板 (.mogrt)"),
    (
        "The template’s project was unpacked to “{folder}”.",
        "模板里的项目已解开到“{folder}”。",
    ),
    // Home screen (AE 26's com.adobe.ccx.start strings, zh_CN).
    ("New project", "新建项目"),
    ("Open project", "打开项目"),
    ("Animate your compositions", "将合成内容制成动画"),
    ("New file", "新文件"),
    ("New Team Project", "新建团队项目"),
    ("Open Team Project", "打开团队项目"),
    ("BAE has no team projects yet.", "BAE 目前还没有团队项目。"),
    ("Recent", "最近使用项"),
    ("Just now", "刚刚"),
    ("{n} min ago", "{n} 分钟前"),
    ("{n} hr ago", "{n} 小时前"),
    ("Yesterday", "昨天"),
    ("{n} days ago", "{n} 天前"),
    // Crash Repair Options at the launch after a crash (AE 26's words; BAE's
    // Safe Mode only leaves out installed plugins).
    ("Crash Repair Options", "崩溃修复选项"),
    (
        crate::ui::crash_repair::MESSAGE,
        "我们检测到您的上次会话发生崩溃。崩溃可能是由存在缺陷的增效工具引起。我们建议启动安全模式会话以诊断问题。在安全模式会话期间，不会加载已安装的增效工具。",
    ),
    (
        crate::ui::crash_repair::CARD_MESSAGE,
        "上次打开时显卡驱动停了，BAE 只能退出。",
    ),
    (
        crate::ui::crash_repair::COPY_SAVED,
        "您项目的副本保存在以下位置: {path}。",
    ),
    ("Start in Safe Mode", "以安全模式启动"),
    ("Continue", "继续"),
    ("Save As", "另存为"),
    // Dialogs for files on Linux, where nothing else says it.
    ("Open", "打开"),
    ("Select Folder", "选择文件夹"),
    (
        "The window for choosing a file did not open. On Linux another program shows it for \
         BAE.\n\nInstall the package “kdialog” and try again.",
        "选择文件的窗口没有打开。在 Linux 上，它由另一个程序为 BAE 显示。\n\n\
         请安装软件包“kdialog”，然后重试。",
    ),
    (
        "BAE cannot use that: it is not on this computer. “Network”, “Trash” and “Recent” are \
         lists of KDE's.\n\nChoose one of your folders, or one of a server that is mounted.",
        "BAE 无法使用这个位置：它不在本机上。“网络”、“回收站”和“最近”是 KDE 的列表。\n\n\
         请选择您自己的文件夹，或已挂载的服务器上的文件夹。",
    ),
    ("BAE Project", "BAE 项目"),
    // Windows Explorer: the default verb of `.bae` project folders.
    ("Open in BAE", "用 BAE 打开"),
    ("BAE Package", "BAE 打包项目"),
    (
        "BAE Project (.bae, .baez, project.json)",
        "BAE 项目（.bae、.baez、project.json）",
    ),
    ("Format:", "格式："),
    // AE 2026 zh_CN: SaveAlert.
    (
        "Save changes to “{}” before closing?",
        "是否在关闭前保存对“{}”所做的更改？",
    ),
    ("Don't Save", "不保存"),
    (
        "“{}” already exists. Do you want to replace it?",
        "“{}”已存在。要替换它吗？",
    ),
    (
        "The existing project is replaced. This cannot be undone.",
        "已有的项目会被替换，无法撤消。",
    ),
    ("Replace", "替换"),
    // Edit > Purge > All Cache... / All 3D Cache... (AE 26's Clear Disk Cache
    // and Clear 3D Cache dialogs).
    ("Clear Disk Cache", "清除磁盘缓存"),
    ("Clear 3D Cache", "清除 3D 缓存"),
    (
        "Are you sure you want to delete all files ({size}) from your disk cache?",
        "是否确实要将磁盘缓存中的所有文件 ({size}) 删除？",
    ),
    (
        "Are you sure you want to delete all files ({size}) from your 3D cache?",
        "是否确实要将所有文件 ({size}) 从 3D 缓存中删除？",
    ),
    (
        "Clear disk cache for all versions.",
        "清除所有版本的磁盘缓存。",
    ),
    (
        "Clear 3D cache for all versions.",
        "清除所有版本的 3D 缓存。",
    ),
    ("Saving project...", "正在保存项目…"),
    ("Saving project... ({step}/3)", "正在保存…（{step}/3）"),
    (
        "Auto-saving... ({seconds}s)",
        "正在自动保存…（{seconds} 秒）",
    ),
    ("Auto-saved.", "已自动保存。"),
    (
        "Saving project: {percent}% of {size}...",
        "正在保存项目：已完成 {percent}%，共 {size}…",
    ),
    ("Saving project ({size})...", "正在保存项目（{size}）…"),
    ("Save canceled.", "已取消保存。"),
    (
        "There is nothing here for “{name}” to do.",
        "“{name}”在这里没有可以做的。",
    ),
    ("BAE cannot do “{name}” yet.", "BAE 还不能执行“{name}”。"),
    ("Saved {time}", "已保存 {time}"),
    ("Saved.", "已保存。"),
    ("Auto-saved {time}", "已自动保存 {time}"),
    ("RAM Available for BAE:", "BAE 可用内存："),
    ("Memory Usage Details", "内存使用情况详细信息"),
    ("Resident Memory:", "驻留内存："),
    ("GPU Information", "GPU 信息"),
    ("Driver:", "驱动程序："),
    ("Maximum Texture Dimension:", "最大纹理尺寸："),
    ("No active GPU device.", "当前没有可用的 GPU 设备。"),
    // AE 2026 zh_CN: RevertCancelAlert
    (
        "Revert the project to the last saved version? All changes will be lost.",
        "是否将项目恢复到上次保存的版本？所有更改都将丢失。",
    ),
    // bae pack
    ("packed", "已打包"),
    ("asset file(s)", "个素材文件"),
    ("trimmed", "已裁片"),
    ("warning", "警告"),
    (
        "“{file}” already exists; use --overwrite to replace it.",
        "“{file}”已存在；要替换请加 --overwrite。",
    ),
    (
        "“{file}” would overwrite the project or one of its assets.",
        "“{file}”会覆盖项目本身或它的素材。",
    ),
    (
        "{n} asset file(s) are missing; nothing was written.",
        "缺少 {n} 个素材文件，没有写出任何文件。",
    ),
    // A shared project (`files`): before it goes away, and Save As onto one.
    (
        crate::files::UNSENT_QUESTION,
        "“{}”的部分更改可能没有同步到共享项目。关闭前要把这些更改另存为一个单独的项目吗？",
    ),
    (
        crate::files::WRITING_QUESTION,
        "BAE 还在把最后的更改写入共享项目“{}”。现在退出，这些更改可能无法送达。",
    ),
    (crate::files::QUIT_ANYWAY, "仍然退出"),
    (
        crate::files::RENDERING_QUESTION,
        "BAE 还在渲染“{}”。继续的话，渲染会停止。已经渲染好的部分会保留。",
    ),
    (crate::files::STOP_RENDERING, "停止渲染"),
    ("copy", "副本"),
    // Status bar: the kind of GPU
    ("Discrete GPU", "独立显卡"),
    ("Integrated GPU", "集成显卡"),
    ("Virtual GPU", "虚拟显卡"),
    ("Software Rendering", "软件渲染"),
    ("Other GPU", "其他显卡"),
    // Status bar: why the last command failed
    (
        "The last action failed: {reason}",
        "上一个操作失败：{reason}",
    ),
    (
        crate::ui::step_notice::MORE_LEFT,
        "{first}另外还有 {count} 个没有改。",
    ),
    // Plug-ins and scripts where BAE does not look for them
    (
        crate::misplaced::BESIDE_PLUG_INS,
        "找到 {n} 个插件放在 BAE 程序旁边，请移到旁边的 Plug-ins 文件夹。",
    ),
    (
        crate::misplaced::BESIDE_SCRIPTS,
        "找到 {n} 个脚本放在 BAE 程序旁边，请移到旁边的 Scripts 文件夹。",
    ),
    (
        crate::misplaced::PLUG_INS_WITH_SCRIPTS,
        "找到 {n} 个插件放在 Scripts 文件夹里，请移到 Plug-ins 文件夹。",
    ),
    (
        crate::misplaced::SCRIPTS_WITH_PLUG_INS,
        "找到 {n} 个脚本放在 Plug-ins 文件夹里，请移到 Scripts 文件夹。",
    ),
    (crate::misplaced::OPEN, "打开文件夹"),
    // Keys that KDE keeps for itself (Linux)
    (
        "KDE keeps one of BAE's keyboard shortcuts for itself",
        "BAE 有 1 个快捷键被 KDE 占用",
    ),
    (
        "KDE keeps {n} of BAE's keyboard shortcuts for itself",
        "BAE 有 {n} 个快捷键被 KDE 占用",
    ),
    ("Show Which", "看看是哪些"),
    (
        "These keys do not reach BAE, because KDE uses them itself:",
        "KDE 自己要用这些键，所以它们到不了 BAE：",
    ),
    (
        "{keys}: {command}. KDE has “{use}” there.",
        "{keys}：{command}。KDE 用它来做“{use}”。",
    ),
    (" {keys} does the same.", "按 {keys} 也一样。"),
    (
        "To have them in BAE, take them from KDE in its System Settings > Keyboard > Shortcuts, or give the commands other keys in Edit > Keyboard Shortcuts.",
        "想在 BAE 里用这些键，请到 KDE 的“系统设置 > 键盘 > 快捷键”里把它们去掉，或者在“编辑 > 键盘快捷键”里给这些命令换别的键。",
    ),
    ("Open System Settings", "打开系统设置"),
    // Plug-ins that could not be loaded: the line and the box behind it
    (crate::plugin_failures::ONE, "1 个插件没能载入"),
    (crate::plugin_failures::MANY, "{n} 个插件没能载入"),
    (crate::plugin_failures::DETAILS, "查看原因"),
    (
        crate::plugin_failures::INTRO,
        "BAE 会照常运行，只是用不了下面这些插件；用到它们的图层会显示成没有加这个效果的样子。",
    ),
    (
        crate::plugin_failures::BLOCKED,
        "它是下载来的，被 macOS 拦住了。请到“系统设置 > 隐私与安全性”里允许它，然后重新启动 BAE。",
    ),
    (
        crate::plugin_failures::CRASHED,
        "BAE 读取它的效果时它崩溃了。下次启动时会再试一次。",
    ),
    (
        crate::plugin_failures::GAVE_UP,
        "BAE 每次读取它的效果时它都崩溃，所以不再载入。更新这个插件或更新 BAE 后会再试；也可以到“首选项 > 插件和脚本文件夹”里点“重新查找”。",
    ),
    (
        crate::plugin_failures::SILENT,
        "BAE 读取它的效果时它一直没有回应，可能在等自己的授权，或者在等系统里卡住的部分。下次启动时会再试，排在别的插件后面。",
    ),
    (
        crate::plugin_failures::LACKS,
        "它没能启动。它要用 After Effects 的这些接口，BAE 还没有：{suites}。更新这个插件或更新 BAE 后会再试。",
    ),
    (
        crate::plugin_failures::RUNNER,
        "BAE 自己用来运行插件的程序（bae-aex-runner）没能启动，可能被杀毒软件删掉或拦住了。请在杀毒软件里允许它，重新解压一次 BAE，再打开。",
    ),
    (
        crate::plugin_failures::NO_WINE,
        "After Effects 的插件要用 Wine 运行，这台电脑还没装。请安装它（在终端里运行：sudo pacman -S wine），然后到“首选项 > 插件和脚本文件夹”里点“重新查找”，或者重新打开 BAE。",
    ),
    (
        crate::plugin_failures::WINE,
        "Wine 没能运行 BAE 自己用来运行插件的程序（bae-aex-runner.exe）：{says}。请更新或重新安装 Wine，然后到“首选项 > 插件和脚本文件夹”里点“重新查找”，或者重新打开 BAE。",
    ),
    (
        crate::plugin_failures::RUNTIME,
        "这台电脑上没有它要用的微软运行库：{files}。请到微软网站下载安装“Microsoft Visual C++ Redistributable”（x64），然后到“首选项 > 插件和脚本文件夹”里点“重新查找”，或者重新打开 BAE。",
    ),
    (
        crate::plugin_failures::FILES,
        "它要用的这些文件不在：{files}。如果插件是拷过来的，把原来和它放在一起的文件也拷过来，或者用它的安装程序装。然后到“首选项 > 插件和脚本文件夹”里点“重新查找”，或者重新打开 BAE。",
    ),
    (
        crate::plugin_failures::OUTDATED,
        "它要用的一个运行库太旧。请安装最新的“Microsoft Visual C++ Redistributable”（x64），并更新 Windows，然后重新打开 BAE。",
    ),
    (
        crate::plugin_failures::OTHER_COMPUTER,
        "它是给别的电脑用的：32 位系统，或者另一种处理器。请安装适合这台电脑的版本。",
    ),
    (
        crate::plugin_failures::RUNNER_GONE,
        "BAE 自己用来运行插件的程序（bae-aex-runner.exe）不在。请重新安装 BAE，再重新打开。",
    ),
    (
        crate::plugin_failures::FORBIDDEN,
        "Windows 或杀毒软件不让它运行。请在那里允许它（Windows 11 还要看“智能应用控制”），然后到“首选项 > 插件和脚本文件夹”里点“重新查找”，或者重新打开 BAE。",
    ),
    (
        crate::plugin_failures::NO_ACCESS,
        "BAE 没有权限读取它。请给你的账户读取这个文件或文件夹的权限，然后到“首选项 > 插件和脚本文件夹”里点“重新查找”。",
    ),
    (
        crate::plugin_failures::LEADS_NOWHERE,
        "它是一个替身，指向的东西现在不在。接上那个磁盘或服务器，然后到“首选项 > 插件和脚本文件夹”里点“重新查找”。",
    ),
    (
        crate::plugin_failures::CLOSED,
        "它自己的窗口（例如登录、授权）还没完成就关掉了。想让它再问一次，到“首选项 > 插件和脚本文件夹”里点“重新查找”。",
    ),
    (
        crate::plugin_failures::REFUSED,
        "它没能启动，说的是：{says}。请看它在 After Effects 里能不能用、有没有激活，或者用它的安装程序重新装一次。然后到“首选项 > 插件和脚本文件夹”里点“重新查找”，或者重新打开 BAE。",
    ),
    (
        crate::plugin_failures::REFUSED_WITH,
        "它没能启动，也没说原因（错误 {says}）。请看它在 After Effects 里能不能用、有没有激活，或者用它的安装程序重新装一次。然后到“首选项 > 插件和脚本文件夹”里点“重新查找”，或者重新打开 BAE。",
    ),
    (
        crate::plugin_failures::NO_EFFECT,
        "里面没有 BAE 能用的效果：可能是作别的用途的，或者文件坏了。",
    ),
    (
        crate::plugin_failures::MORE,
        "另外还有 {n} 个，全部列在“首选项 > 插件和脚本文件夹”里。",
    ),
    (
        crate::plugin_waits::ASKS,
        "插件 {plugin} 在等你回答：{says}",
    ),
    (
        crate::plugin_waits::IS_OPEN,
        "插件 {plugin} 开着一个窗口：{says}",
    ),
    (crate::plugin_waits::SILENT, "插件 {plugin} 开着一个窗口"),
    (crate::plugin_waits::OPEN, "打开窗口"),
    // Artwork from Illustrator that is not as it is there: the line and the box behind it
    (
        crate::unlike_illustrator::LINE,
        "和 Illustrator 里不一样：{objects}",
    ),
    (crate::unlike_illustrator::SHOW_ALL, "查看全部"),
    (
        crate::unlike_illustrator::INTRO,
        "从 Illustrator 传来的内容，有些和那边看到的不一样。",
    ),
    (crate::unlike_illustrator::MORE, "{objects}，还有 {n} 处"),
    (crate::unlike_illustrator::UNNAMED, "没有名字的对象"),
    (crate::unlike_illustrator::ALL, "整个文档"),
    (
        crate::unlike_illustrator::FONTS,
        "缺少这些字体，先用别的字体显示。",
    ),
    (
        "An opacity mask is missing (feathers and inner glows are made with one, too): all of the object is shown.",
        "不透明蒙版没有带过来（羽化、内发光也是用它做的），整个都显示出来了。",
    ),
    (
        "Its blending mode reaches only what is in the same group.",
        "混合模式只和同组的内容混合，和组下面的不混合。",
    ),
    (
        "The knockout group is an ordinary group.",
        "挖空组显示成了普通的组。",
    ),
    ("The pattern is grey.", "图案显示成了灰色。"),
    (
        "Illustrator keeps documents with very large artboards at a tenth of their size, and so it is here. At a scale of 1000 % it has its full size.",
        "画板特别大的文档，Illustrator 自己按十分之一的大小存，这里也是十分之一大。缩放到 1000% 就是原来的大小。",
    ),
    (
        "The blending modes in the pattern reach only what is in the pattern.",
        "图案里的混合模式只在图案里起作用，和下面的画面不混合。",
    ),
    (
        "The gradient mesh or freeform gradient is a single color.",
        "网格渐变或任意形状渐变只剩一种颜色。",
    ),
    (
        "Of clipping masks inside one another not all count.",
        "套在一起的剪切蒙版没有全部起作用。",
    ),
    ("The slanted picture is upright.", "斜切的图片没有斜切。"),
    (
        "The dashed gradient stroke is solid.",
        "渐变描边的虚线画成了实线。",
    ),
    (
        "The stretched stroke is equally wide all around.",
        "拉伸过的描边画成了一样粗。",
    ),
    ("A picture is missing.", "有图片没有带过来。"),
    ("Some letters could not be read.", "有些文字没能读出来。"),
    (
        "The fill and stroke of the text frame are missing.",
        "文字框自己的填色和描边没有带过来。",
    ),
    (
        "The columns or rows of the text are one.",
        "文字的分栏、分行变成了一栏。",
    ),
    (
        "The text frame is a rectangle.",
        "不规则的文字框变成了矩形。",
    ),
    (
        "Text runs across the object instead of around it.",
        "文字没有绕开这个对象。",
    ),
    (
        "Letters turned by themselves are upright.",
        "单独旋转的字没有旋转。",
    ),
    (
        "Underlines and strikethroughs are missing.",
        "下划线、删除线没有带过来。",
    ),
    ("Tab stops are in other places.", "制表符的位置不一样。"),
    (
        "Bullets and numbers are missing.",
        "项目符号、编号没有带过来。",
    ),
    (
        "OpenType features (ligatures, swashes, fractions, proportional metrics) are missing.",
        "OpenType 特性（连字、花体、分数、比例间距等）没有带过来。",
    ),
    (
        "The variable font has its default weight and width.",
        "可变字体用的是默认的粗细和宽窄。",
    ),
    (
        "The pattern on the text is black.",
        "文字的图案变成了黑色。",
    ),
    // Status bar: plugin problems (bae-plugin notices)
    (
        "Plugin {plugin} could not be loaded and is disabled: {detail}",
        "插件 {plugin} 无法加载，已停用：{detail}",
    ),
    (
        "Plugin {plugin} failed to render a frame: {detail}",
        "插件 {plugin} 渲染一帧时出错：{detail}",
    ),
    (
        "Plugin {plugin} crashed and will be restarted: {detail}",
        "插件 {plugin} 崩溃，将自动重启：{detail}",
    ),
    (
        "Plugin {plugin} stopped working and was disabled for this session: {detail}",
        "插件 {plugin} 多次出错，本次运行中已停用：{detail}",
    ),
    ("{plugin} says: {detail}", "{plugin} 说：{detail}"),
    (
        "{plugin} stopped while it drew the motion blur it makes itself. It is drawn without that blur until BAE is started again; how the layer moves is blurred as before.",
        "{plugin} 画自己的运动模糊时出错停了。这次运行里不画这层模糊，图层移动的模糊照旧。",
    ),
    (
        "{plugin} took {detail} of memory and was stopped before the computer ran out: try smaller settings.",
        "{plugin} 占了 {detail} 内存，为了不拖垮电脑已被结束。请把参数改小再试。",
    ),
    (
        "“{detail}” takes too long on this graphics card and could hang the computer. Its plug-in was switched off: Window > Plug-in Market > Installed.",
        "“{detail}”在这块显卡上太慢，可能卡住电脑，它的插件已停用。在“窗口 > 插件市场 > 已安装”里能看到。",
    ),
    ("Save Anyway", "仍然保存"),
];

/// Adds the shell strings to the translation table (without changing the
/// language).
pub fn register_tables() {
    i18n::register(ZH);
    // `bae render`'s messages (bae-render cannot reach the UI's table).
    i18n::register(bae_render::ZH);
    bae_host::register_words();
    i18n::register(crate::collab::ZH);
    i18n::register(crate::updates::ZH);
    i18n::register(crate::ui::about::ZH);
    i18n::register(crate::ui::downloads::ZH);
    i18n::register(crate::ui::report::ZH);
    i18n::register(crate::shell::given::ZH);
    #[cfg(target_os = "linux")]
    {
        i18n::register(crate::computer_linux::ZH);
        i18n::register(crate::shell::no_start_linux::ZH);
    }
    bae_update::register_words();
    i18n::register(bae_ui_collab::ZH);
}

/// Registers the shell strings and picks the system language: `BAE_LANG`, then
/// `LC_ALL` / `LC_MESSAGES` / `LANG`, then the system's preferred language (an
/// app opened from Finder or the Start menu has no locale variables).
pub fn init_from_env() {
    register_tables();
    let locale = [LANG_ENV, "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .or_else(system_locale)
        .unwrap_or_default();
    let lang = Lang::from_locale(&locale);
    i18n::set_system_lang(lang);
    set(lang);
}

/// Switches to the language Preferences > Appearance > Language picks
/// (`system`, `zh-CN`, `en`); the UI follows on the next frame.
pub fn apply_setting(value: &str) {
    set(i18n::lang_for_setting(value));
}

fn set(lang: Lang) {
    i18n::set_lang(lang);
    // New folders, comps, layers and shape contents are named in it (AE).
    bae_motion::names::set_chinese(lang == Lang::Zh);
}

/// The first of the user's preferred languages (macOS: System Settings >
/// Language & Region), e.g. `zh-Hans-CN`.
#[cfg(target_os = "macos")]
fn system_locale() -> Option<String> {
    let languages = objc2_foundation::NSLocale::preferredLanguages();
    languages.firstObject().map(|l| l.to_string())
}

/// The user's locale name (Windows: Settings > Time & language), e.g. `zh-CN`.
#[cfg(windows)]
fn system_locale() -> Option<String> {
    let mut name = [0u16; 85];
    // SAFETY: the buffer is LOCALE_NAME_MAX_LENGTH (85) UTF-16 units.
    let n = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut name) };
    (n > 1).then(|| String::from_utf16_lossy(&name[..n as usize - 1]))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn system_locale() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_menu_and_dialog_strings_have_chinese() {
        register_tables();
        // (Its module brings them to the program.)
        bae_ui_market::register_words();
        let mut strings: Vec<String> = crate::shell::file_menu_titles();
        strings.extend(
            [
                "File",
                "Exit",
                "Open Project",
                "Save As",
                "Open",
                "Select Folder",
                "BAE Project",
                "BAE Package",
                "BAE Project (.bae, .baez, project.json)",
                "All Acceptable Files",
                "After Effects Project (.aep)",
                "After Effects Project (.aep, .aepx, .aet)",
                "After Effects XML Project (.aepx)",
                "Motion Graphics Template (.mogrt)",
                "The template’s project was unpacked to “{folder}”.",
                "Opening project...",
                "Format:",
                "Save changes to “{}” before closing?",
                "Save",
                "Don't Save",
                "Cancel",
                "Could not open the project.",
                "Revert the project to the last saved version? All changes will be lost.",
                "Revert",
                "Crash Repair Options",
                crate::ui::crash_repair::MESSAGE,
                crate::ui::crash_repair::CARD_MESSAGE,
                crate::ui::crash_repair::COPY_SAVED,
                "Start in Safe Mode",
                "Continue",
                "Could not save the project.",
                "Untitled Project",
                "Layer “{name}” is locked. Unlock it first.",
                "The last action failed: {reason}",
                crate::ui::step_notice::MORE_LEFT,
                crate::autosave::FAILED,
                crate::autosave::FAILED_AGAIN,
                crate::autosave::WORKS_AGAIN,
                crate::autosave::SILENT,
                crate::autosave::ON_THIS_COMPUTER,
                crate::autosave::LEFT_COPY,
                crate::autosave::UNSAVED_COPY,
                crate::autosave::UNSAVED_PROJECT,
                crate::autosave::CLOSED_COPY,
                crate::autosave::CLOSED_PROJECT,
                crate::autosave::EARLIER_COPY,
                crate::autosave::EARLIER_PROJECT,
                crate::autosave::COPY_NOT_THERE,
                crate::emergency::NOT_KEPT,
                crate::emergency::NOT_FINISHED,
                crate::autosave::NOT_NEEDED,
                "{name} (recovered)",
                "Open Copy",
                "Not Now",
                crate::autosave::IN_USE,
                crate::document::stored::HISTORY_UNREADABLE,
                crate::document::stored::BRANCHES_UNREADABLE,
                crate::document::stored::SAVED_WITHOUT_VERSIONS,
                crate::document::stored::RECOVERED,
                "Save As...",
                crate::files::UNSENT_QUESTION,
                crate::files::WRITING_QUESTION,
                crate::files::QUIT_ANYWAY,
                crate::files::RENDERING_QUESTION,
                crate::files::STOP_RENDERING,
                crate::files::SHARED_TARGET,
                crate::collab::UNSENT_AFTER_STOP,
                crate::collab::CLOSE_FAILED,
                crate::collab::LEFT_FOLDER,
                crate::collab::LEFT_FOLDER_UNSENT,
                crate::document::READ_ONLY_SHARED,
                crate::collab::READ_ONLY,
                crate::collab::TOO_LARGE,
                crate::collab::HISTORY_TOO_LARGE,
                crate::collab::PENDING_DOWNLOAD,
                crate::collab::PRESENCE_TOO_LARGE,
                crate::collab::PRESENCE_TOO_LARGE_DETAIL,
                crate::collab::LIMIT_TOO_SMALL,
            ]
            .map(String::from),
        );
        strings.extend(
            [
                bae_plugin::NoticeKind::LoadFailed,
                bae_plugin::NoticeKind::RenderFailed,
                bae_plugin::NoticeKind::Crashed,
                bae_plugin::NoticeKind::Disabled,
                bae_plugin::NoticeKind::TooMuchMemory,
                bae_plugin::NoticeKind::TooSlow,
                bae_plugin::NoticeKind::Says,
                bae_plugin::NoticeKind::NoOwnBlur,
            ]
            .map(|kind| crate::ui::plugin_notice_template(kind).to_owned()),
        );
        {
            use crate::plugin_failures as p;
            let texts = [
                p::ONE,
                p::MANY,
                p::DETAILS,
                p::INTRO,
                p::BLOCKED,
                p::CRASHED,
                p::GAVE_UP,
                p::SILENT,
                p::LACKS,
                p::RUNNER,
                p::RUNTIME,
                p::FILES,
                p::OUTDATED,
                p::OTHER_COMPUTER,
                p::FORBIDDEN,
                p::NO_ACCESS,
                p::LEADS_NOWHERE,
                p::CLOSED,
                p::REFUSED,
                p::REFUSED_WITH,
                p::NO_EFFECT,
                p::MORE,
            ];
            strings.extend(texts.map(String::from));
            use crate::plugin_waits as w;
            strings.extend([w::ASKS, w::IS_OPEN, w::SILENT, w::OPEN, w::CLOSE].map(String::from));
        }
        {
            use crate::unlike_illustrator as u;
            let texts = [
                u::LINE,
                u::SHOW_ALL,
                u::INTRO,
                u::MORE,
                u::UNNAMED,
                u::ALL,
                u::FONTS,
            ];
            strings.extend(texts.map(String::from));
            let all = bae_interop_ai::Difference::ALL;
            strings.extend(all.iter().map(|d| d.text().to_owned()));
        }
        let missing: Vec<_> = strings
            .iter()
            .filter(|s| !i18n::has_translation(s))
            .collect();
        assert!(missing.is_empty(), "no Chinese for {missing:?}");
    }

    #[test]
    fn every_gpu_kind_has_chinese() {
        use bae_gpu::wgpu::DeviceType;
        i18n::register(ZH);
        for kind in [
            DeviceType::DiscreteGpu,
            DeviceType::IntegratedGpu,
            DeviceType::VirtualGpu,
            DeviceType::Cpu,
            DeviceType::Other,
        ] {
            let en = crate::ui::workspace_gpu_kind(kind);
            assert!(i18n::has_translation(en), "{en}");
        }
    }

    #[test]
    fn a_locked_layer_failure_names_the_layer() {
        let error = bae_model::CommandError::Model(bae_model::ModelError::LayerLocked {
            layer: bae_model::PrimPath::new("/comps/c/layers/a").unwrap(),
            name: "背景".into(),
        });
        let text = crate::ui::failure_notice(&error);
        assert!(text.contains("“背景”") && text.contains("locked"), "{text}");
        let other = crate::ui::failure_notice(&bae_model::CommandError::Failed("nope".into()));
        assert!(other.ends_with("nope"), "{other}");
    }

    #[test]
    fn edit_notices_name_the_agent_the_property_and_the_layer() {
        use bae_model::{EditNote, PrimPath, SublayerId};
        let stage = bae_model::Stage::new();
        let path = PrimPath::new("/comps/c/layers/a").unwrap();
        let taken = |attr: &str| EditNote::TakenOver {
            path: path.clone(),
            attr: attr.into(),
            proposal: SublayerId::new("agent/claude").unwrap(),
        };
        let one = crate::ui::edit_notice(&stage, &[taken("transform:position")]);
        assert_eq!(one, "Took over claude’s proposal for “Position”");
        let two = crate::ui::edit_notice(
            &stage,
            &[taken("transform:position"), taken("transform:opacity")],
        );
        assert!(two.ends_with("and 1 more"), "{two}");
        let hidden = crate::ui::edit_notice(
            &stage,
            &[EditNote::Hidden {
                path: path.clone(),
                attr: "transform:opacity".into(),
                by: SublayerId::new("anim/shot010").unwrap(),
            }],
        );
        assert!(
            hidden.contains("“Opacity”") && hidden.contains("“anim/shot010”"),
            "{hidden}"
        );
        let kept = |attr: &str| EditNote::Kept {
            path: path.clone(),
            attr: attr.into(),
            proposal: SublayerId::new("agent/claude").unwrap(),
        };
        let one = crate::ui::edit_notice(&stage, &[kept("transform:scale")]);
        assert_eq!(
            one,
            "Kept the current “Scale”: it changed after claude proposed it"
        );
        let two = crate::ui::edit_notice(
            &stage,
            &[kept("transform:scale"), kept("transform:opacity")],
        );
        assert!(two.contains("and 1 more"), "{two}");
        assert!(crate::ui::edit_notice(&stage, &[]).is_empty());
        let stayed = |holds: &[&PrimPath], used: &[&PrimPath]| EditNote::Stayed {
            proposal: SublayerId::new("agent/claude").unwrap(),
            holds: holds.iter().map(|p| (*p).clone()).collect(),
            used: used.iter().map(|p| (*p).clone()).collect(),
        };
        let said = |holds: &[&PrimPath], used: &[&PrimPath]| {
            crate::ui::edit_notice(&stage, &[stayed(holds, used)])
        };
        assert_eq!(
            said(&[&path, &path], &[]),
            "Layers kept, since you changed them: 2"
        );
        assert_eq!(said(&[], &[&path]), "Items kept, since you use them: 1");
        for key in crate::ui::STAYED {
            assert!(ZH.iter().any(|(k, _)| *k == key), "{key}");
        }
        for key in [
            "Took over {agent}’s proposal for “{property}”",
            "Took over {agent}’s proposal for “{property}” and {count} more",
            "“{property}” is overridden by “{layer}”: your change is hidden for now",
            "Kept the current “{property}”: it changed after {agent} proposed it",
            "Kept the current “{property}” and {count} more: they changed after {agent} proposed them",
            "{name} is editing {layer} ▸ {property}",
        ] {
            assert!(ZH.iter().any(|(k, _)| *k == key), "{key}");
        }
    }

    #[test]
    fn a_hidden_edit_offers_its_layer_only_when_the_user_may_write() {
        use bae_model::{EditNote, PrimPath, SublayerId};
        let mut stage = bae_model::Stage::new();
        let anim = SublayerId::new("anim/shot").unwrap();
        stage.create_sublayer(anim.clone(), 0).unwrap();
        let path = PrimPath::new("/comps/c/layers/a").unwrap();
        let hidden = EditNote::Hidden {
            path: path.clone(),
            attr: "transform:opacity".into(),
            by: anim.clone(),
        };
        let action = crate::ui::edit_notice_action(&stage, std::slice::from_ref(&hidden), true)
            .expect("an action");
        assert_eq!(action.label, "Edit in That Layer");
        assert_eq!(action.invocation.id, "opinion.move_up");
        let moves = &action.invocation.params["moves"];
        assert_eq!(moves.as_array().map(Vec::len), Some(1));
        assert_eq!(moves[0]["from"], "root");
        assert_eq!(moves[0]["to"], "anim/shot");
        // Every hidden edit of the step, in one invocation.
        let other = EditNote::Hidden {
            path: PrimPath::new("/comps/c/layers/b").unwrap(),
            attr: "transform:opacity".into(),
            by: anim.clone(),
        };
        let both = crate::ui::edit_notice_action(&stage, &[hidden.clone(), other.clone()], true)
            .expect("an action");
        assert_eq!(
            both.invocation.params["moves"].as_array().map(Vec::len),
            Some(2)
        );
        let text = crate::ui::edit_notice(&stage, &[hidden.clone(), other]);
        assert!(text.contains("and 1 more"), "{text}");
        assert!(
            crate::ui::edit_notice_action(&stage, std::slice::from_ref(&hidden), false).is_none(),
            "read-only"
        );
        let taken = EditNote::TakenOver {
            path,
            attr: "transform:position".into(),
            proposal: SublayerId::new("agent/claude").unwrap(),
        };
        assert!(
            crate::ui::edit_notice_action(&stage, &[taken, hidden], true).is_none(),
            "the notice is about the take-over"
        );
    }

    #[test]
    fn table_has_unique_keys() {
        let mut keys: Vec<_> = ZH.iter().map(|(k, _)| *k).collect();
        keys.sort_unstable();
        let before = keys.len();
        keys.dedup();
        assert_eq!(before, keys.len());
    }
}
