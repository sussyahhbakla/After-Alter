//! The Chinese.

pub(crate) const ZH: &[(&str, &str)] = &[
    // What goes wrong.
    (
        "This is not a BAE plug-in: there is no bae-plugin.toml in it.",
        "这不是 BAE 插件：里面没有 bae-plugin.toml。",
    ),
    ("The file cannot be read: {what}", "这个文件读不了：{what}"),
    (
        "Not installed: “{what}” in it is a kind of file no plug-in may have.",
        "没有安装：里面的“{what}”不是插件可以带的文件。",
    ),
    (
        "Not installed: not every system can have a file named “{what}”.",
        "没有安装：文件名“{what}”在有的系统上不能用。",
    ),
    (
        "Not installed: it is larger than a plug-in may be.",
        "没有安装：超过了插件的大小上限。",
    ),
    (
        "Not installed: the plug-in does not load. For its author: {what}",
        "没有安装：这个插件加载不了。给作者看的原因：{what}",
    ),
    (
        "Not installed: an effect of it could go round and round without end, and take the graphics card with it. For its author: {what}",
        "没有安装：里面的一个效果可能一直转圈停不下来，把显卡卡死。给作者看的原因：{what}",
    ),
    (
        "Not installed: it is for BAE {what}.",
        "没有安装：它要 BAE {what}。",
    ),
    (
        "Not installed: it needs BAE {what} or newer.",
        "没有安装：需要 BAE {what} 以上。",
    ),
    (" This is {what}.", "这里是 {what}。"),
    (
        "Not installed: it is only for {what}.",
        "没有安装：它只能在 {what} 上用。",
    ),
    (
        "Not installed: “{what}” is an id of BAE's own.",
        "没有安装：“{what}”是 BAE 自己用的编号。",
    ),
    (
        "Not installed: it is a program of its own (native code), and BAE installs none yet.",
        "没有安装：它带自己的程序（原生代码），BAE 现在还不装这一类。",
    ),
    (
        "Not installed: it carries code, so you have to approve it first.",
        "没有安装：它带代码，要你先同意。",
    ),
    ("“{what}” is not installed.", "没有安装“{what}”。"),
    (
        "There is no version of “{what}” to go back to.",
        "“{what}”没有上一版可以退回。",
    ),
    ("{name} is {version} again.", "{name} 已换回 {version}。"),
    (
        "{name} is {version} again. {before} does not come by itself any more.",
        "{name} 已退回 {version}。{before} 不会再自动装上。",
    ),
    (
        "{name}: {version} is there, installed is {before}. Pictures may look different with it. To have it: bae plugin update {id}",
        "{name}：有 {version}，现在装的是 {before}。换上以后画面可能会变，要装就运行 bae plugin update {id}",
    ),
    (
        "Somebody put this plug-in there by hand, BAE does not delete it: {what}",
        "这个插件是手动放进去的，BAE 不会替你删：{what}",
    ),
    (
        "The plug-in market is not there right now. Try again later.",
        "插件市场现在打不开，过一会儿再试。",
    ),
    (
        "The plug-in market has no “{what}” for this BAE.",
        "插件市场里没有适合这个 BAE 的“{what}”。",
    ),
    (
        "The list of the plug-in market is not the real one. It was not used.",
        "插件市场的目录不是真的，没有使用。",
    ),
    (
        "The list of the plug-in market cannot be read: {what}",
        "插件市场的目录读不了：{what}",
    ),
    (
        "The plug-in market needs a newer BAE. Update BAE first.",
        "插件市场需要新一点的 BAE，请先更新 BAE。",
    ),
    (
        "Not installed: what was downloaded is not what the plug-in market has. It was deleted.",
        "没有安装：下载到的和插件市场里的不是同一个文件，已经删掉。",
    ),
    ("Not listed. {what}", "没有上架。{what}"),
    (
        "For the plug-in market the package still needs: {what}",
        "要放进插件市场，这个包还缺：{what}",
    ),
    ("The download was stopped.", "已停止下载。"),
    (
        "The plug-in market does not answer. {what}",
        "连不上插件市场。{what}",
    ),
    (
        "The file is not there any more. Look again later.",
        "这个文件已经不在了，过一会儿再来看。",
    ),
    (
        "Another BAE is installing something. Try again in a moment.",
        "另一个 BAE 正在安装，过一会儿再试。",
    ),
    ("There is not enough disk space.", "磁盘空间不够。"),
    (
        "BAE may not write into this folder: {what}",
        "BAE 没有权限写进这个文件夹：{what}",
    ),
    ("It did not work: {what}", "没有成功：{what}"),
    // Repositories on GitHub.
    (
        "An address with a name or a password in it is not taken. Only public repositories can be installed from, without signing in.",
        "地址里带着用户名或密码，不能用。只能装公开的仓库，不需要登录。",
    ),
    (
        "BAE installs only from repositories on github.com: owner/repository. This is not one: {what}",
        "只能从 github.com 上的仓库安装，写成 作者/仓库。这个不是：{what}",
    ),
    (
        "GitHub has no {what} that everybody can see. Is the name right, is the repository public, is there such a version?",
        "GitHub 上看不到 {what}：可能名字不对、仓库不公开，或者没有这一版。",
    ),
    (
        "Nothing was released in {what} yet, so there is nothing to install.",
        "{what} 还没有发布过 Release，没有东西可装。",
    ),
    ("GitHub does not answer. {what}", "连不上 GitHub。{what}"),
    (
        "Not installed: the release says there is a package, and there is none.",
        "没有安装：这个 Release 说有安装包，其实没有。",
    ),
    (
        "Not installed: the release is called {what}",
        "没有安装：这个 Release 叫 {what}",
    ),
    (
        ", the plug-in in it says it is {what}. Its author has to mend that.",
        "，里面的插件写的却是 {what}，要作者改。",
    ),
    (
        "Not installed: the package is not what its release says it is. It was deleted.",
        "没有安装：安装包和它的 Release 里写的不一样，已经删掉。",
    ),
    (
        "Not installed: the plug-in is for a newer BAE. Update BAE first.",
        "没有安装：这个插件要新一点的 BAE，请先更新 BAE。",
    ),
    (
        "Not installed: “{what}” is in the plug-in market. Install it from there.",
        "没有安装：“{what}”已经在插件市场里，请从市场安装。",
    ),
    (
        "Not installed: “{what}” is installed already, from ",
        "没有安装：“{what}”已经装过，来自",
    ),
    ("a file", "文件"),
    ("the plug-in market", "插件市场"),
    (". Remove that one first.", "。请先卸载那一个。"),
    (
        "Not installed: it was withdrawn. {what}",
        "没有安装：它已被撤下。{what}",
    ),
    ("Its repository was {what}", "它的仓库原来是 {what}"),
    (
        " and is {what} now: somebody else's. It is not updated from there unless you want it.",
        "，现在变成了别人的 {what}。你不同意就不从那里更新。",
    ),
    (
        "It is {repository}'s, from GitHub. Nobody at BAE has looked at it.",
        "它来自 GitHub 上的 {repository}，没有经过我们检查。",
    ),
    (
        crate::github::MAY_HANG,
        "没检查过的效果，第一次画的时候有可能把显卡卡死，先把工程存好。",
    ),
    (
        "Put both files into the release: people install from the repository by the small one.",
        "两个文件一起放进 Release：别人从你的仓库安装，靠的是小的那个。",
    ),
    // What a plug-in could do.
    ("See nothing of your project", "看不到你的工程"),
    ("Read the open project", "读取打开的工程"),
    (
        "Read and change the open project (Undo takes it back)",
        "读取和修改打开的工程（可以撤销）",
    ),
    (
        "Read the files in the project's folder",
        "读取工程文件夹里的文件",
    ),
    (
        "Write files into the project's folder",
        "往工程文件夹里写文件",
    ),
    ("Read the footage of the project", "读取工程用到的素材"),
    ("Read files you choose for it", "读取你为它选的文件"),
    ("Write files where you choose", "把文件写到你选的位置"),
    (
        "Read every file on this computer",
        "读取这台电脑上的任何文件",
    ),
    (
        "Write and delete files anywhere on this computer",
        "在这台电脑的任何位置写入和删除文件",
    ),
    (
        "Connect to {what} and send data there",
        "连接 {what}，并往那里发送数据",
    ),
    ("Read the clipboard", "读取剪贴板"),
    ("Put something on the clipboard", "往剪贴板里放东西"),
    ("Read and change the clipboard", "读取和修改剪贴板"),
    ("Render frames of the project", "渲染工程里的画面"),
    (
        "Start other programs on this computer: they can do everything you can",
        "启动这台电脑上的其他程序：你能做的它们都能做",
    ),
    (
        "Use the graphics card directly, past BAE",
        "绕过 BAE 直接使用显卡",
    ),
    // `bae plugin`.
    (
        "{name} {version} is installed.",
        "已安装 {name} {version}。",
    ),
    (
        "{name} {version} was installed already.",
        "{name} {version} 本来就装着。",
    ),
    (
        "{name} is {version} now, it was {before}.",
        "{name} 已从 {before} 换成 {version}。",
    ),
    (
        "BAE loads it when it starts. One that is open finds it with Preferences > Plug-in & Script Folders > Search Again.",
        "BAE 启动时会加载它。BAE 已经开着的，在“首选项 > 插件和脚本文件夹”里点“重新查找”。",
    ),
    (
        "It is a program of its own and can do everything you can. It says that it will:",
        "它是独立的程序，你能做的它都能做。它自己说会：",
    ),
    ("It carries a script, which could:", "它带有脚本，能够："),
    ("To install it, approve that:", "同意的话，用这条命令安装："),
    (
        "{name} is removed. Projects that use it keep what they have of it.",
        "已卸载 {name}。用到它的工程不受影响，参数都还在。",
    ),
    (
        "{name} comes with BAE. It stays there and is not loaded any more.",
        "{name} 是 BAE 自带的，不能卸载，已经停用。",
    ),
    (
        "{name} {version} comes with BAE.",
        "{name} {version} 是 BAE 自带的，不用安装。",
    ),
    (
        "{id} is loaded again from the next start on.",
        "从下次启动起，重新加载 {id}。",
    ),
    (
        "{id} stays installed and is not loaded from the next start on.",
        "{id} 还装着，从下次启动起不再加载。",
    ),
    (
        "{name} was withdrawn and is not loaded any more: {why}",
        "{name} 已被撤下，不再加载：{why}",
    ),
    ("This is the list of {date}.", "这是 {date} 的目录。"),
    (" (installed: {version})", "（已装 {version}）"),
    ("Nothing was found.", "没有找到。"),
    (
        "{name}: {version} is there, installed is {before}.",
        "{name}：有 {version}，现在装的是 {before}。",
    ),
    ("Everything is up to date.", "都是最新的。"),
    (
        "{name} {version} is listed in {file}",
        "{name} {version} 已写进 {file}",
    ),
    ("By", "作者："),
    ("It is disabled.", "它已停用。"),
    (
        "Its files were changed after it was installed.",
        "安装以后它的文件被改动过。",
    ),
    ("It carries no code.", "它不带代码。"),
];
