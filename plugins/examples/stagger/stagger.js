const move = document.querySelector("#move");
const statusLine = document.querySelector("output");
const zh = navigator.language.startsWith("zh");
move.textContent = zh ? "依次错开 0.1 秒" : "Stagger by 0.1 s";
bae.on("projectChanged", () => statusLine.textContent = zh ? "工程已更改" : "Project changed");
move.onclick = async () => {
    try {
        const {layers} = await bae.query("selection.get");
        if (layers.length < 2) throw Error(zh ? "请至少选两层" : "Select two or more layers");
        await bae.run(layers.slice(1).map((layer, i) => ({
            id: "layer.shift_time",
            params: {layers: [layer], delta: 70560000 * (i + 1)}
        })));
    } catch (e) {
        statusLine.textContent = e.message;
    }
};
