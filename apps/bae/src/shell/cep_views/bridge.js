// Installed at document start in every frame by the host. A panel cannot
// opt back into peer connections, which have no origin in its manifest.
(() => {
    for (const name of ["RTCPeerConnection", "webkitRTCPeerConnection"])
        Object.defineProperty(window, name, {value: undefined, configurable: false, writable: false});
    const post = (path, data) => fetch(location.protocol + "//" + location.host + path,
        {method: "POST", body: JSON.stringify(data)});
    const request = async data => {
        const response = await post("/__bae", data);
        if (!response.ok) throw Error("Panel unavailable");
        const {error, result} = await response.json();
        if (error !== undefined) throw Error(error);
        return result;
    };
    window.bae = Object.freeze({
        query: (name, params = {}) => request({op: "query", name, params}),
        run: steps => request({op: "run", steps}),
        on(name, callback) {
            if (name !== "projectChanged") throw Error("Unknown panel event");
            const listener = event => callback(event.detail);
            addEventListener(name, listener);
            return () => removeEventListener(name, listener);
        }
    });
    addEventListener("focusin", ({target}) =>
        post("/__focus", target.isContentEditable || target.matches("input,textarea,select")));
    addEventListener("focusout", () => post("/__focus", false));
})();
