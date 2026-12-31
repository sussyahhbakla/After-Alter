// Run with node --test crates/bae-cep/tests/node.test.cjs. The JS here is
// the code injected into a WebView, with a mock WebView transport.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const test = require("node:test");
const vm = require("node:vm");

function page(platform, root, web = {}) {
  const p = platform === "win32" ? path.win32 : path.posix;
  const pageFolder = p.join(root, "listener");
  const chunk = p.join(root, "assets", "shared.cjs");
  class Request {
    open(method, url) {
      this.url = url;
    }
    send(body) {
      const args = JSON.parse(body);
      let result = { err: 3 };
      if (this.url.endsWith("/util/env")) result = { err: 0, data: web.variables || {} };
      if (web.program && this.url.includes("/process/")) result = web.program(this.url.split("/").pop(), args);
      if (this.url.endsWith("/util/zlib")) {
        const zlib = require("node:zlib");
        result = { data: zlib[args.op + "Sync"](Buffer.from(args.data, "base64")).toString("base64") };
      }
      if (this.url.endsWith("/net/lookup")) result = { data: [{ address: "127.0.0.1", family: 4 }] };
      else if (this.url.includes("/net/") && web.net) result = web.net(this.url.split("/").pop(), args);
      if (this.url.includes("/files/")) result = web.files(this.url.split("/").pop(), args);
      if (this.url.includes("/fd/")) result = web.fdRequest(this.url.split("/").pop(), args);
      const text = web.reads && web.reads[args.path];
      if (text !== undefined && this.url.endsWith("/fs/stat")) result = { err: 0, data: { isFile: true } };
      if (text !== undefined && this.url.endsWith("/fs/readFile")) result = { err: 0, data: text };
      if (args.path === chunk) {
        if (this.url.endsWith("/fs/stat")) result = { err: 0, data: { isFile: true } };
        if (this.url.endsWith("/fs/readFile")) {
          result = { err: 0, data: 'require("cluster"); require("node:net"); module.exports = require("constants").R_OK;' };
        }
      }
      this.status = 200;
      this.responseText = JSON.stringify(result);
    }
  }
  const ctx = {
    BAE_CONSTANTS: { platform, cwd: root, extensionFolder: root, pageFolder, pageFile: p.join(pageFolder, "index.html") },
    XMLHttpRequest: Request, setTimeout, clearTimeout, setInterval, clearInterval,
    TextEncoder, TextDecoder, URL, URLSearchParams, queueMicrotask, performance, btoa, atob, AbortController, ...web,
  };
  ctx.window = ctx;
  for (const file of ["node.js", "node_more.js"]) {
    vm.runInNewContext(fs.readFileSync(path.join(__dirname, "../src", file), "utf8"), ctx);
  }
  ctx.require.window = ctx;
  return ctx.require;
}

test("a server is closed once the last who connected has gone, as in Node", async () => {
  const asked = [], net = op => { asked.push(op); return op === "listen" ? { id: 1, local: { address: "127.0.0.1", port: 9 } } : {}; };
  const load = page("darwin", "/panel", { net }), said = [], turn = () => new Promise(done => setTimeout(done, 5));
  const server = load("net").createServer(peer => peer.on("data", () => {}).on("close", () => said.push("the peer")));
  server.listen(9);
  load.window.__baeSocket({ id: 1, socket: { id: 2, local: {}, peer: {} } });
  await turn();
  server.getConnections((error, count) => said.push(count));
  server.close(() => said.push("closed"));
  await turn();
  assert.deepEqual(said, [1]);
  load.window.__baeSocket({ id: 2, end: true });
  await turn();
  assert.deepEqual(said, [1, "the peer", "closed"]);
  // Nobody there: at once.
  const other = load("net").createServer();
  other.listen(9); other.close(() => said.push("the other"));
  await turn();
  assert.equal(said.at(-1), "the other");
});

// A bundler's page calls its own things what it likes, `ipc`, `process`, `global`: a name of ours that it could not take
// ended its script ("Cannot assign to read only property", "has already been declared").
test("a page may take every name BAE puts into it, and BAE's own go on", () => {
  const files = { "/panel/a.txt": "text", "/panel/m.js": "module.exports = [typeof process, typeof Buffer, typeof require, require('path').sep, Buffer.from('ab').toString('hex')];" };
  class Request {
    open(method, url) { this.url = url; }
    setRequestHeader() {}
    send(body) {
      const args = JSON.parse(body || "{}"), text = files[args.path];
      let result = { err: 3 };
      if (text !== undefined && this.url.endsWith("/fs/stat")) result = { err: 0, data: { isFile: true } };
      if (text !== undefined && this.url.endsWith("/fs/readFile")) result = { err: 0, data: /base64/i.test(args.encoding) ? Buffer.from(text).toString("base64") : text };
      this.status = 200;
      this.responseText = JSON.stringify(result);
    }
  }
  const ctx = {
    BAE_CONSTANTS: { platform: "darwin", cwd: "/panel", extensionFolder: "/panel", pageFolder: "/panel", pageFile: "/panel/index.html", extensionId: "a", extensions: [], hostOrigin: "" },
    XMLHttpRequest: Request, setTimeout, clearTimeout, setInterval, clearInterval, TextEncoder, TextDecoder, URL, URLSearchParams, queueMicrotask,
    performance, btoa, atob, AbortController, fetch() {}, addEventListener() {}, localStorage: {}, navigator: {},
    document: { addEventListener() {}, createElement: () => ({ style: {} }) }, location: { href: "file:///panel/index.html", protocol: "file:" },
  };
  ctx.window = ctx;
  const before = new Set(Object.getOwnPropertyNames(ctx));
  for (const file of ["bridge.js", "cep.js", "node.js", "node_more.js"]) vm.runInNewContext(fs.readFileSync(path.join(__dirname, "../src", file), "utf8"), ctx);
  const ours = Object.getOwnPropertyNames(ctx).filter(name => !before.has(name));
  assert.deepEqual([...ours].sort(), ["Buffer", "__adobe_cep__", "__baeSocket", "__bae_cep", "__dirname", "__filename", "cep", "cep_node", "clearImmediate",
    "global", "module", "process", "require", "setImmediate"]);
  for (const name of ours) {
    const how = Object.getOwnPropertyDescriptor(ctx, name);
    assert.ok(how.configurable && how.writable, name);
  }
  const load = ctx.require, taken = ours.filter(name => !name.startsWith("__bae") && name !== "__adobe_cep__");
  vm.runInNewContext(`"use strict"; for (const name of ${JSON.stringify(taken)}) window[name] = "mine";`, ctx);
  vm.runInNewContext(taken.map(name => `const ${name} = "the page's";`).join("\n"), ctx);
  assert.deepEqual([...load("/panel/m.js")], ["object", "function", "function", "/", "6162"]);
  assert.equal(load("fs").readFileSync("/panel/a.txt", "utf8"), "text");
  assert.equal(ctx.process, "mine");
});

// AE 26.2.1's answers.
test("what a panel sends another arrives as what it says", () => {
  class Request { open() {} setRequestHeader() {} send() {} }
  const ctx = { BAE_CONSTANTS: { extensionId: "a", extensions: [], hostEnvironment: "{}" }, XMLHttpRequest: Request, console, addEventListener() {}, setTimeout, clearTimeout,
    document: { addEventListener() {}, createElement: () => ({ style: {} }) }, location: { href: "file:///panel/index.html", protocol: "file:" }, navigator: {} };
  ctx.window = ctx;
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, "../src/bridge.js"), "utf8"), ctx);
  const got = [];
  ctx.__adobe_cep__.addEventListener("t", e => got.push(typeof e.data + " " + (typeof e.data === "string" ? e.data : JSON.stringify(e.data))));
  for (const data of ['{"a":1}', "[1,2]", "5", "true", '"q"', "null", "plain", "{bad", "", "{a:1}", "undefined", "1e3", "<x/>"]) ctx.__bae_cep.dispatch({ type: "t", data });
  assert.deepEqual(got, ['object {"a":1}', "object [1,2]", "number 5", "boolean true", "string q", "object null", "string plain", "string {bad", "string ", "string {a:1}", "string undefined", "number 1000", "string <x/>"]);
});

// What Node 17.7.2 says of the same.
test("a module's timers are Node's, and the page can stop them", async () => {
  const number = set => (...args) => +set(...args);
  const file = "/panel/lib/timers.js", source = `
    const said = [], timers = require("timers");
    const once = setTimeout(function (a) { said.push(["ran", a, this === once, once._destroyed]); }, 5, "x");
    said.push(once.constructor.name, once.hasRef(), once.unref() === once, once.hasRef(), once.ref() === once, typeof +once,
      once._idleTimeout, once._repeat, once._destroyed, once.refresh() === once);
    let turns = 0;
    const often = setInterval(() => { if (++turns === 2) clearInterval(often); }, 1);
    said.push(often._repeat);
    const never = () => said.push("never");
    const a = setTimeout(never, 5); said.push(a.close() === a, a._destroyed, a.hasRef(), a.refresh() === a);
    const b = setTimeout(never, 5); clearTimeout(+b);
    const c = setTimeout(never, 5); clearInterval(String(+c));
    [undefined, null, {}, "x"].forEach(clearTimeout); clearImmediate(); clearImmediate(null);
    const soon = setImmediate(x => said.push(["soon", x]), 7);
    said.push(soon.constructor.name, soon.hasRef(), soon.unref() === soon, soon.hasRef(), typeof +soon, soon.refresh, soon.close);
    const not = setImmediate(never); clearImmediate(not); said.push(not._destroyed);
    for (const call of [() => setTimeout("x", 1), () => setInterval(), () => setImmediate(5)]) {
      try { call(); } catch (error) { said.push([error.name, error.code, error.message].join(" ")); }
    }
    let again = 0;
    const more = setTimeout(() => { if (++again < 3) more.refresh(); }, 2);
    module.exports = { said, end: () => [turns, again, often._destroyed], late: setTimeout(never, 20), later: call => setTimeout(call, 1) };`;
  const web = { reads: { [file]: source }, setTimeout: number(setTimeout), setInterval: number(setInterval), clearTimeout, clearInterval };
  const load = page("darwin", "/panel", web), { said, end, late, later } = load(file);
  clearTimeout(+late);
  await new Promise(done => setTimeout(done, 80));
  const bad = "TypeError ERR_INVALID_CALLBACK Callback must be a function. Received ";
  const all = [...said], ran = all.filter(Array.isArray).map(one => JSON.stringify(one)).sort();
  assert.deepEqual(ran, ['["ran","x",true,false]', '["soon",7]']);
  assert.deepEqual(all.filter(one => !Array.isArray(one)), ["Timeout", true, true, false, true, "number", 5, null, false, true, 1,
    true, true, true, true, "Immediate", true, true, false, "number", undefined, undefined, true, bad + "'x'", bad + "undefined", bad + "5"]);
  assert.deepEqual([...end()], [2, 3, true]);
  // Who puts other timers in their place gets the module's, too.
  load.window.setTimeout = call => ["watched", typeof call];
  assert.deepEqual([...later(() => 1)], ["watched", "function"]);
});

for (const [platform, root] of [["win32", "C:\\测试\\CEP"], ["darwin", "/测试/CEP"]]) {
  test(platform + " loads bundled relative modules and distinguishes missing APIs from missing files", () => {
    const load = page(platform, root);
    assert.equal(load("../assets/shared.cjs"), 4);
    assert.equal(load("node:cluster"), load("cluster"));
    assert.equal(load("net").createServer().listening, false);
    assert.equal(load("cluster").isPrimary, true);
    assert.equal(load("cluster").worker, undefined);
    assert.equal(load("constants").O_CREAT, platform === "win32" ? 256 : 512);
    assert.throws(() => load("../assets/missing.cjs"), { code: "MODULE_NOT_FOUND" });
    const Stream = load("stream").Stream;
    const from = new Stream(), to = new Stream();
    const writes = [];
    to.write = (chunk) => writes.push(chunk);
    to.end = () => writes.push(null);
    from.pipe(to);
    from.emit("data", "ok");
    from.emit("end");
    from.emit("data", "late");
    assert.deepEqual(writes, ["ok", null]);
  });
}

test("import checks are inert and unsupported operations fail at call time", async () => {
  const load = page("win32", "C:\\CEP");
  for (const [name, method] of [["dgram", "createSocket"], ["cluster", "fork"], ["https", "createServer"],
                                ["worker_threads", "Worker"], ["vm", "measureMemory"]]) {
    const mod = load(name);
    assert.equal(await Promise.resolve(mod), mod);
    assert.equal(load("node:" + name), mod);
    for (const key of ["__esModule", "default", "then", "toJSON", Symbol.iterator, Symbol.toStringTag]) {
      assert.equal(mod[key], undefined);
    }
    const detached = mod[method];
    assert.equal(typeof detached, "function");
    assert.equal(detached, mod[method]);
    assert.throws(detached, { code: "ERR_METHOD_NOT_IMPLEMENTED" });
    assert.throws(() => new detached(), { code: "ERR_METHOD_NOT_IMPLEMENTED" });
  }
  assert.equal(JSON.stringify(load("dgram")), "{}");
  assert.equal(load("worker_threads").isMainThread, true);
  assert.equal(load("tty").isatty(1), false);
  assert.equal(load("vm").runInThisContext("20 + 22"), 42);
  assert.equal(load("perf_hooks").performance, performance);
  assert.ok(load("module").builtinModules.includes("v8"));
});

test("streams decode UTF-8 across input boundaries and split CRLF once", async () => {
  const load = page("win32", "C:\\CEP");
  const { PassThrough, Readable } = load("stream");
  const input = new PassThrough();
  const lines = load("readline").createInterface({ input });
  const seen = [];
  lines.on("line", line => seen.push(line));
  const closed = new Promise(resolve => lines.on("close", resolve));
  const bytes = Buffer.from("文件\r\nsecond\nlast");
  Readable.from([bytes.subarray(0, 1), bytes.subarray(1, 7), bytes.subarray(7)]).pipe(input);
  await closed;
  assert.deepEqual(seen, ["文件", "second", "last"]);
});

test("zlib supports synchronous, callback and piped binary data", async () => {
  const load = page("win32", "C:\\CEP");
  const z = load("node:zlib");
  const { Readable, Writable } = load("stream");
  const bytes = load("buffer").Buffer.from([0, 1, 255]);
  assert.deepEqual(z.inflateRawSync(z.deflateRawSync(bytes)), bytes);
  const packed = await new Promise((resolve, reject) => {
    z.gzip(bytes, (error, b) => error ? reject(error) : resolve(b));
  });
  assert.deepEqual(z.gunzipSync(packed), bytes);
  const output = [];
  const sink = new Writable({ write(chunk, encoding, next) { output.push(...chunk); next(); } });
  const finished = new Promise(resolve => sink.on("finish", resolve));
  Readable.from([bytes, bytes]).pipe(z.createDeflate()).pipe(z.createInflate()).pipe(sink);
  await finished;
  assert.deepEqual(output, [...bytes, ...bytes]);
});

test("address classification, async lookup and HTTP responses", async () => {
  const load = page("darwin", "/CEP", {
    fetch: async (url, request) => {
      assert.equal(url.href, "https://example.invalid/hello");
      assert.equal(request.method, "POST");
      assert.equal(request.body.toString(), "你好");
      return { status: 201, headers: new Map([["x-test", "value"]]),
        arrayBuffer: async () => new TextEncoder().encode("ok") };
    },
  });
  const net = load("net");
  assert.deepEqual(["127.0.0.1", "::1", "1.2.3.256", "01.2.3.4", "localhost"].map(net.isIP), [4, 6, 0, 0, 0]);
  assert.equal((await load("dns").promises.lookup("localhost", { family: 4 })).address, "127.0.0.1");
  const result = await new Promise((resolve, reject) => {
    const req = load("https").request("https://example.invalid/hello", { method: "POST" }, response => {
      assert.equal(response.statusCode, 201);
      assert.equal(response.headers["x-test"], "value");
      response.setEncoding("utf8");
      response.on("data", resolve);
    });
    req.on("error", reject);
    req.write("你");
    req.end("好");
  });
  assert.equal(result, "ok");
});

// What bridge.js posts goes to `posted`.
function transport(posted = []) {
  return class {
    open() {}
    send(text) { posted.push(JSON.parse(text)); }
  };
}

test("suite listeners receive matching messages, never a callback on registration", async () => {
  const posted = [];
  function panel(id) {
    const ctx = { BAE_CONSTANTS: { extensionId: id }, setTimeout,
      document: { addEventListener() {} }, addEventListener() {}, XMLHttpRequest: transport(posted) };
    ctx.window = ctx;
    vm.runInNewContext(fs.readFileSync(path.join(__dirname, "../src/bridge.js"), "utf8"), ctx);
    return ctx;
  }
  const sender = panel("sender").__adobe_cep__;
  const receiver = panel("receiver");
  const type = "vulcan.SuiteMessage.example";
  const params = JSON.stringify({ type });
  const owner = { received: [] };
  function receive(message) { this.received.push(message.data); }
  const api = receiver.__adobe_cep__;
  api.invokeAsync("vulcanAddMessageListener", params, receive, owner);
  await new Promise(resolve => setTimeout(resolve, 0));
  assert.deepEqual(owner.received, []);
  function send(kind, data) {
    sender.invokeSync("vulcanDispatchMessage", JSON.stringify({ vulcanMessage: { type: kind, data } }));
    const message = posted.shift();
    assert.equal(message.op, "event");
    receiver.__bae_cep.dispatch(message.event);
  }
  send(type + "-other", "ignored");
  send(type, "one");
  send(type, "two");
  api.invokeAsync("vulcanRemoveMessageListener", params, receive, owner);
  send(type, "ignored");
  assert.deepEqual(owner.received, ["one", "two"]);
});

test("descriptors preserve flags, buffers, offsets and closed-handle errors", async () => {
  const calls = [];
  function fdRequest(op, args) {
    calls.push([op, args]);
    if (args.fd === -1) return { err: "EBADF" };
    return { data: { open: 3, read: "5Lit", write: 3 }[op] };
  }
  const load = page("win32", "C:\\CEP", { fdRequest });
  const lib = load("fs");
  const handle = await load("fs/promises").open("中文.bin", "wx+");
  assert.equal(handle.fd, 3);
  // The first thing: what the page before left open is closed.
  assert.equal(calls.shift()[0], "reset");
  assert.deepEqual(calls[0][1], { path: "C:\\CEP\\中文.bin", mode: 0o666, read: true, write: true, create: true,
    append: false, truncate: true, exclusive: true });
  const buffer = load("buffer").Buffer.from("[...]");
  const result = await handle.read(buffer, { offset: 1, length: 3, position: 42 });
  assert.equal(result.buffer, buffer);
  assert.equal(result.bytesRead, 3);
  assert.equal(buffer.toString(), "[中]");
  assert.equal(calls[1][1].position, 42);
  await new Promise((resolve, reject) => lib.write(handle.fd, buffer, 1, 3, null, (err, n, data) => {
    if (err) return reject(err);
    assert.equal(data, buffer);
    assert.equal(n, 3);
    resolve();
  }));
  assert.equal(calls[2][1].data, "5Lit");
  assert.throws(() => lib.readSync(handle.fd, buffer, 1, 6), { code: "ERR_OUT_OF_RANGE" });
  assert.throws(() => lib.openSync("file", "x"), { code: "ERR_INVALID_ARG_VALUE" });
  await handle.close();
  await assert.rejects(handle.read(), { code: "EBADF" });
  lib.openSync("test", lib.constants.O_RDWR | lib.constants.O_CREAT);
  assert.equal(calls.at(-1)[1].create, true);
  assert.equal(calls.at(-1)[1].truncate, false);
});

test("file streams close, pass binary chunks and propagate pipeline errors", async () => {
  const calls = [];
  function fdRequest(op, args) {
    calls.push([op, args]);
    if (op === "open") return args.path.endsWith("missing") ? { err: "ENOENT" } : { data: calls.length + 3 };
    if (op === "read") return { data: args.position === 1 ? "YQ==" : "Yg==" };
    if (op === "write") return { data: 1 };
    return { data: null };
  }
  const load = page("darwin", "/CEP", { fdRequest });
  const { Readable, PassThrough } = load("stream");
  const { pipeline } = load("stream/promises");
  const { createReadStream, createWriteStream } = load("fs");
  const input = createReadStream("in", { start: 1, end: 2, highWaterMark: 1 });
  const output = createWriteStream("out");
  await pipeline(input, new PassThrough(), output);
  assert.equal(input.bytesRead, 2);
  assert.equal(output.bytesWritten, 2);
  assert.deepEqual(calls.filter(([op]) => op === "write").map(([, args]) => args.data), ["YQ==", "Yg=="]);
  assert.equal(calls.filter(([op]) => op === "close").length, 2);
  await assert.rejects(pipeline(createReadStream("missing"), createWriteStream("out")), { code: "ENOENT" });
  const consumer = load("stream/consumers");
  assert.equal((await consumer.json(Readable.from(['{"text":', '"中文"}']))).text, "中文");
  assert.equal(load("stream").promises, load("stream/promises"));
});

// "files/<op>" on the real file system, as crates/bae-cep/src/files.rs answers.
function files(op, { path: at, to, recursive, force, mode }) {
  const kind = e => e.isSymbolicLink() ? "link" : e.isDirectory() ? "dir" : "file";
  try {
    if (op === "readdir") {
      return { data: fs.readdirSync(at, { withFileTypes: true }).map(e => ({ name: e.name, parent: "", kind: kind(e) })) };
    }
    if (op === "stat" || op === "lstat") {
      const s = fs[op + "Sync"](at);
      return { data: { kind: kind(s), size: s.size, mode: s.mode, atime: s.atimeMs, mtime: s.mtimeMs, ctime: s.ctimeMs,
        birthtime: s.birthtimeMs, unix: { dev: s.dev, ino: s.ino, nlink: s.nlink } } };
    }
    // (Some versions of Node say \\?\ before a path of Windows'.)
    if (op === "mkdir") return { data: fs.mkdirSync(at, { recursive })?.replace("\\\\?\\", "") ?? null };
    if (op === "rm") return { data: fs.rmSync(at, { recursive, force }) ?? null };
    if (op === "cp") return { data: fs.cpSync(at, to, { recursive, force: force !== false }) ?? null };
    if (op === "access") return { data: fs.accessSync(at, mode ?? 0) ?? null };
    if (op === "mkdtemp") return { data: fs.mkdtempSync(at) };
    return { data: fs[op + "Sync"](at, to) ?? null };
  } catch (error) {
    return { err: error.code };
  }
}

test("folders are made, listed, copied and removed by Node's rules", async t => {
  const root = fs.mkdtempSync(path.join(require("node:os").tmpdir(), "bae-cep-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const at = name => path.join(root, name);
  const lib = page(process.platform, root, { files })("fs");
  assert.throws(() => lib.rmdirSync(at("none")), {
    code: "ENOENT", syscall: "rmdir", message: `ENOENT: no such file or directory, rmdir '${at("none")}'`,
  });
  assert.equal(lib.mkdirSync(at("a/b"), { recursive: true }), at("a"));
  assert.equal(lib.mkdirSync(at("a/b"), { recursive: true }), undefined);
  assert.throws(() => lib.mkdirSync(at("a/b")), { code: "EEXIST" });
  fs.writeFileSync(at("a/file.txt"), "text");
  assert.throws(() => lib.rmdirSync(at("a")), { code: "ENOTEMPTY" });
  assert.deepEqual([...lib.readdirSync(at("a"))], ["b", "file.txt"]);
  const [folder, file] = lib.readdirSync(at("a"), { withFileTypes: true });
  assert.deepEqual([folder.name, folder.isDirectory(), folder.isFile()], ["b", true, false]);
  assert.deepEqual([file.name, file.isFile(), file.isSymbolicLink(), file.path], ["file.txt", true, false, at("a")]);
  const about = lib.statSync(at("a/file.txt"));
  assert.deepEqual([about.size, about.isFile(), about.mtimeMs, about.ino],
    [4, true, fs.statSync(at("a/file.txt")).mtimeMs, fs.statSync(at("a/file.txt")).ino]);
  assert.equal(lib.statSync(at("none"), { throwIfNoEntry: false }), undefined);
  assert.deepEqual([lib.existsSync(at("a")), lib.existsSync(at("none"))], [true, false]);

  lib.cpSync(at("a"), at("copy"), { recursive: true, filter: from => !from.endsWith("file.txt") });
  assert.deepEqual(fs.readdirSync(at("copy")), ["b"]);
  lib.cpSync(at("a"), at("copy"), { recursive: true });
  assert.deepEqual(fs.readdirSync(at("copy")), ["b", "file.txt"]);
  assert.match(lib.mkdtempSync(at("tmp-")), /tmp-.{6}$/);
  await assert.rejects(lib.promises.rm(at("copy")), { code: /EISDIR/ });
  await lib.promises.rm(at("copy"), { recursive: true });
  await lib.promises.rm(at("copy"), { force: true });
  await new Promise((resolve, reject) => lib.rmdir(at("a/b"), error => error ? reject(error) : resolve()));
  assert.deepEqual(fs.readdirSync(at("a")), ["file.txt"]);
  const listed = [];
  for await (const entry of await lib.promises.opendir(at("a"))) listed.push(entry.name);
  assert.deepEqual(listed, ["file.txt"]);
});

test("a folder that is watched says what became of its files", async t => {
  const root = fs.mkdtempSync(path.join(require("node:os").tmpdir(), "bae-cep-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  // (It looks every second: here at once.)
  const soon = { setInterval: f => setInterval(f, 5) };
  const lib = page(process.platform, root, { files, ...soon })("fs");
  fs.writeFileSync(path.join(root, "a"), "1");
  const watcher = lib.watch(root);
  const next = () => new Promise(resolve => watcher.once("change", (...said) => resolve(said)));
  for (const [change, says] of [[() => fs.writeFileSync(path.join(root, "a"), "12"), ["change", "a"]],
                                [() => fs.writeFileSync(path.join(root, "b"), "1"), ["rename", "b"]],
                                [() => fs.rmSync(path.join(root, "a")), ["rename", "a"]]]) {
    const said = next();
    change();
    assert.deepEqual(await said, says);
  }
  watcher.close();
});

test("window visibility is local and updated before host callbacks", () => {
  const ctx = { BAE_CONSTANTS: { visible: false }, document: { addEventListener() {} }, addEventListener() {}, XMLHttpRequest: transport() };
  ctx.window = ctx;
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, "../src/bridge.js"), "utf8"), ctx);
  const api = ctx.__adobe_cep__;
  const type = "com.adobe.csxs.events.WindowVisibilityChanged";
  const values = [api.invokeSync("isWindowVisible")];
  api.addEventListener(type, () => values.push(api.invokeSync("isWindowVisible")));
  ctx.__bae_cep.hostEvent(type, "CSXS", true);
  ctx.__bae_cep.hostEvent(type, "CSXS", false);
  assert.deepEqual(values, ["false", "true", "false"]);
});

test("Windows' environment has names in any case", () => {
  const variables = { Path: "C:\\Windows", COMSPEC: "C:\\cmd.exe" };
  const { env } = page("win32", "C:\\CEP", { variables })("process");
  assert.deepEqual([env.PATH, env.ComSpec, env.none, "path" in env, "none" in env], ["C:\\Windows", "C:\\cmd.exe", undefined, true, false]);
  env.path = 7;
  delete env.comspec;
  assert.deepEqual(Object.assign({}, env), { Path: "7" });
  assert.equal(page("darwin", "/CEP", { variables })("process").env.PATH, undefined);
});

test("a program that leaves another behind has ended, and one stopped after a time is not waited for", async () => {
  const told = {}, asked = [];
  const on = kind => (pid, callback) => { told[kind] = callback; };
  const web = {
    program: (op, args) => { asked.push([op, args.signal]); return { err: 0, data: 5 }; },
    cep: { process: { stdout: on("stdout"), stderr: on("stderr"), onquit: on("quit") } },
    __bae_cep: { processClosed: on("closed") },
  };
  const cp = page("win32", "C:\\CEP", web)("child_process"), text = t => Buffer.from(t).toString("base64");
  const seen = [], child = cp.spawn("a");
  child.on("exit", (code, signal) => seen.push(["exit", code, signal])).on("close", code => seen.push(["close", code]));
  child.stdout.on("data", data => seen.push(data.toString()));
  told.quit({ code: 3, signal: null, open: true });
  told.stdout(text("more"));
  await new Promise(done => setTimeout(done, 5));
  assert.deepEqual(seen, [["exit", 3, null], "more"]);
  told.closed();
  await new Promise(done => setTimeout(done, 5));
  assert.deepEqual(seen.pop(), ["close", 3]);

  // Windows says 1 of one that was ended.
  const answer = new Promise(resolve => cp.exec("ping", { timeout: 5 }, (error, out) => resolve([error.killed, error.signal, error.code, out])));
  told.stdout(text("one"));
  await new Promise(done => setTimeout(done, 20));
  assert.deepEqual(asked.at(-1), ["signal", 15]);
  told.quit({ code: 1, signal: null, open: true });
  assert.deepEqual(await answer, [true, "SIGTERM", null, "one"]);
});

test("domains route emitter errors and intercept callback failures locally", () => {
  const load = page("win32", "C:\\CEP");
  const domain = load("domain");
  const owner = domain.create();
  const seen = [];
  owner.on("error", err => seen.push(err.message));
  const emitter = new (load("events"))();
  owner.add(emitter);
  emitter.emit("error", Error("first"));
  owner.remove(emitter);
  assert.throws(() => emitter.emit("error", Error("detached")), /detached/);
  const cb = owner.intercept(value => seen.push(domain.active === owner && value));
  cb(Error("second"));
  cb(null, "third");
  owner.run(() => { throw Error("fourth"); });
  assert.equal(domain.active, null);
  assert.deepEqual(seen, ["first", "second", "third", "fourth"]);
});

test("diagnostic channel publishers and subscribers share the same page", () => {
  const load = page("darwin", "/CEP");
  const api = load("diagnostics_channel"), topic = Symbol("test");
  const received = [];
  function listen(data, name) { received.push([data, name]); }
  const channel = api.channel(topic);
  channel.subscribe(listen);
  assert.equal(api.hasSubscribers(topic), true);
  load("node:diagnostics_channel").channel(topic).publish(12);
  assert.deepEqual(received, [[12, topic]]);
  channel.unsubscribe(listen);
  assert.equal(api.hasSubscribers(topic), false);
});

test("readline promises reads a line and reports a closed interface", async () => {
  const load = page("win32", "C:\\CEP");
  const input = new (load("stream").PassThrough)();
  const lines = load("readline/promises").createInterface({ input });
  const result = lines.question("text");
  input.end("line\r\n");
  assert.equal(await result, "line");
  await assert.rejects(lines.question("more"), { code: "ERR_USE_AFTER_CLOSE" });
});

test("Vulcan reports the local endpoint and responds to unavailable application queries", () => {
  const ctx = { BAE_CONSTANTS: { hostEnvironment: JSON.stringify({ appId: "AEFT", appVersion: "26.2.0", appLocale: "en_US" }),
    execPath: "/app/bae" }, document: { addEventListener() {} }, addEventListener() {}, XMLHttpRequest: transport() };
  ctx.window = ctx;
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, "../src/bridge.js"), "utf8"), ctx);
  const sync = ctx.__adobe_cep__.invokeSync;
  const query = (op, spec) => JSON.parse(sync("vulcan" + op + "Ex", JSON.stringify({ productSAPCodeSpecifier: spec }))).result;
  const target = JSON.stringify({ targetSpecifier: "aftereffects" });
  assert.equal(JSON.parse(sync("vulcanGetAppPath", target)).result, "/app/bae");
  assert.equal(JSON.parse(sync("vulcanLaunchApp", target)).result, false);
  assert.equal(query("IsAppInstalled", "ILST"), false);
  assert.equal(query("IsAppRunning", "AEFT-26"), true);
  assert.equal(query("IsAppRunning", "AEFT-2"), false);
  assert.equal(query("GetAppPath", "AEFT-26.2.0-en_US"), "/app/bae");
  assert.equal(query("GetAppPath", "AEFT-26-zh_CN"), "");
  assert.equal(query("LaunchApp", "ILST"), false);
  assert.deepEqual(JSON.parse(sync("vulcanGetTargetSpecifiersEx")), ["AEFT-26.2.0-en_US"]);
  assert.deepEqual(JSON.parse(sync("vulcanGetEndPoints")), [sync("vulcanGetSelfEndPoint")]);
});

test("creation masks affect only the requesting page", () => {
  let mode;
  const load = page("win32", "C:\\CEP", { fdRequest(op, args) {
    mode = args.mode;
    return { data: 3 };
  } });
  const process = load("process");
  assert.equal(process.umask("077"), 0);
  load("fs").openSync("private.txt", "w");
  assert.equal(mode, 0o600);
  assert.equal(process.umask(), 0o77);
  assert.equal(page("win32", "C:\\CEP")("process").umask(), 0);
  assert.throws(() => process.umask("xyz"), { code: "ERR_INVALID_ARG_VALUE" });
});

test("path variants preserve drive roots, UNC shares and POSIX literals on both hosts", () => {
  for (const [platform, root] of [["win32", "C:\\插件\\面板"], ["darwin", "/插件/面板"]]) {
    const load = page(platform, root);
    const native = load("path");
    assert.equal(native, platform === "win32" ? native.win32 : native.posix);
    for (const variant of ["win32", "posix"]) {
      const p = load("node:path/" + variant);
      const ref = path[variant];
      assert.equal(p, native[variant]);
      assert.equal(p.sep, ref.sep);
      for (const input of ["C:\\", "C:\\片段.jsx", "C:..\\项目", "\\文件", "/",
                            "\\\\files\\共享\\", "\\\\files\\共享\\..\\图.png", "/a/b\\c", "a/../b/", ".env", ".."]) {
        for (const op of ["normalize", "dirname", "basename", "extname", "isAbsolute"]) {
          assert.equal(p[op](input), ref[op](input), variant + "." + op + " " + input);
        }
        assert.deepEqual({ ...p.parse(input) }, ref.parse(input));
        assert.equal(p.format(p.parse(input)), ref.format(ref.parse(input)));
      }
    }
    const w = native.win32;
    assert.equal(w.join("\\", "test", "x"), "\\test\\x");
    assert.equal(w.resolve("C:\\插件\\bin", "\\temp"), "C:\\temp");
    assert.equal(w.resolve("\\\\files\\共享\\bin", "..", "..", "库"), "\\\\files\\共享\\库");
    assert.equal(w.relative("c:\\插件\\bin", "C:\\插件\\Bin\\库"), "库");
    assert.equal(w.relative("c:\\x", "D:\\a"), "D:\\a");
    assert.equal(w.toNamespacedPath("\\\\files\\共享\\a"), "\\\\?\\UNC\\files\\共享\\a");
    assert.equal(native.posix.join("/tmp", "a\\file"), "/tmp/a\\file");
  }
});

test("file URLs keep Windows hosts and POSIX backslashes", () => {
  const win = page("win32", "C:\\插件")("url");
  const share = "\\\\files\\共享\\A #%?.bin";
  assert.equal(win.pathToFileURL(share).hostname, "files");
  assert.equal(win.fileURLToPath(win.pathToFileURL(share)), share);
  assert.equal(win.fileURLToPath(win.pathToFileURL("D:\\示例\\a%20.bin")), "D:\\示例\\a%20.bin");
  const posix = page("darwin", "/插件")("url");
  assert.equal(posix.fileURLToPath(posix.pathToFileURL("/tmp/a\\b")), "/tmp/a\\b");
  assert.throws(() => posix.fileURLToPath("file://files/share/a"), { code: "ERR_INVALID_FILE_URL_HOST" });
  assert.throws(() => win.fileURLToPath("file:///D:/a%2Fb"), { code: "ERR_INVALID_FILE_URL_PATH" });
});

test("module resolution decodes file URLs and stops at the share root", () => {
  const root = "\\\\files\\共享\\面板";
  const load = page("win32", root);
  const url = load("url").pathToFileURL(root + "\\listener\\index.cjs");
  const nested = load("module").createRequire(url);
  assert.equal(nested("../assets/shared.cjs"), 4);
  assert.deepEqual(Array.from(nested.resolve.paths("sample")), [
    root + "\\listener\\node_modules", root + "\\node_modules", "\\\\files\\共享\\node_modules",
  ]);
});

// Panels keep their code encrypted, and give it to the module class themselves.
test("loaders make modules of their own", () => {
  const root = "/插件", there = { [root + "/a.secret"]: "cba", [root + "/lib/b.js"]: "exports.here = __dirname;", [root + "/c.json"]: "{", [root + "/d.node"]: "x" };
  const load = page("darwin", root, {
    program: undefined,
    files: undefined,
    reads: there,
  });
  const Module = load("module");
  assert.equal(typeof Module, "function");
  assert.equal(Module.Module, Module);
  const made = new Module("made", null);
  made.filename = root + "/made.js";
  made.paths = Module._nodeModulePaths(root);
  made._compile("module.exports = [require('path').join('a', 'b'), require('./lib/b').here, __filename, typeof require.extensions]", made.filename);
  assert.deepEqual(Array.from(made.exports), ["a/b", root + "/lib", root + "/made.js", "object"]);
  Module._extensions[".secret"] = (module, filename) => { module.exports = there[filename].split("").reverse().join(""); };
  assert.equal(load(root + "/a"), "abc");
  assert.equal(load.resolve("./a", { paths: [root] }), root + "/a.secret");
  assert.throws(() => load(root + "/c"), /c\.json: /);
  assert.throws(() => load(root + "/d"), { code: "ERR_DLOPEN_FAILED" });
  const { Script } = load("vm"), one = new Script("1+2", { produceCachedData: true });
  assert.equal(one.runInThisContext(), 3);
  assert.equal(new Script("1+2", { cachedData: one.cachedData }).cachedDataRejected, false);
  // Compiled by V8 elsewhere (bytenode): said, not run as nothing.
  assert.equal(new Script("", { cachedData: new Uint8Array(9) }).cachedDataRejected, true);
});

// What express and many more ask as they load (`depd`): who called? WebKit says it in a text only.
test("callers are known where the engine has them as text", () => {
  class Told extends Error {
    constructor(text) {
      super(text);
      this.stack = ["calls@user-script:2:1:1", "captureStackTrace@user-script:2:9:9", "asks@file:///CEP/a%20b/depd.js:3:5",
        "@file:///CEP/index.js:7:9", "global code@file:///CEP/index.html:1:2"].join("\n");
    }
  }
  Told.captureStackTrace = Told.prepareStackTrace = undefined;
  page("darwin", "/CEP", { Error: Told });
  const taken = {};
  Told.captureStackTrace(taken);
  assert.match(taken.stack, /^asks@/);
  Told.prepareStackTrace = (object, sites) => sites;
  Told.captureStackTrace(taken);
  const about = Array.from(taken.stack, s => [s.getFileName(), s.getLineNumber(), s.getColumnNumber(), s.getFunctionName(), s.isEval()]);
  assert.deepEqual(about, [["/CEP/a b/depd.js", 3, 5, "asks", false], ["/CEP/index.js", 7, 9, null, false], ["/CEP/index.html", 1, 2, null, false]]);
  assert.equal(String(taken.stack[0]), "asks (/CEP/a b/depd.js:3:5)");
  const asks = { name: "asks" };
  Told.captureStackTrace(taken, asks);
  assert.equal(taken.stack[0].getFileName(), "/CEP/index.js");
});

// What a page calls and BAE has not is named, once, in BAE's log: the error alone may be kept
// by the page, or say no more than "o[...] is not a function".
test("what is missing is named", () => {
  const posted = [];
  const ctx = { BAE_CONSTANTS: { extensionId: "a" }, document: { addEventListener() {} }, addEventListener() {}, setTimeout,
    XMLHttpRequest: transport(posted) };
  ctx.window = ctx;
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, "../src/bridge.js"), "utf8"), ctx);
  const load = page("darwin", "/CEP", { __bae_cep: ctx.__bae_cep });
  assert.throws(() => load("child_process").fork("a.js"), { code: "ERR_METHOD_NOT_IMPLEMENTED" });
  assert.throws(() => load("child_process").fork("b.js"), /child_process\.fork/);
  assert.throws(() => load("tls").connect(1), /tls\.connect/);
  assert.equal(ctx.__adobe_cep__.invokeSync("noSuchCommand", ""), "");
  assert.equal(ctx.__adobe_cep__.imsFetchAccounts(), "");
  assert.deepEqual(posted.map(m => m.message.replace(/, which the page called$/, "")), ["BAE has no child_process.fork", "BAE has no tls.connect",
    'BAE has no invokeSync("noSuchCommand")', "BAE has no __adobe_cep__.imsFetchAccounts"]);
});

// What a user sends us is the log: a panel that stays empty has to leave there why.
test("what goes wrong in a page is told, each thing once", () => {
  const posted = [], heard = {}, shown = [];
  const ctx = { BAE_CONSTANTS: { hostOrigin: "bae-cep://localhost", extensionFolder: "/x" }, document: { addEventListener() {} },
    addEventListener: (kind, listener) => (heard[kind] = heard[kind] || []).push(listener), XMLHttpRequest: transport(posted),
    fetch() {}, setTimeout, location: { href: "file:///x/index.html", protocol: "file:" }, localStorage: {},
    console: { error: (...args) => shown.push(args), warn() {}, log() {} } };
  ctx.window = ctx;
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, "../src/bridge.js"), "utf8"), ctx);
  const send = (kind, event) => heard[kind].forEach(listener => listener(event));
  const error = Object.assign(new TypeError("no list"), { stack: "TypeError: no list\n    at open (file:///x/js/app.js:12:7)" });
  send("unhandledrejection", { reason: { code: 7, inner: error, retry() {} } });
  send("unhandledrejection", { reason: error });
  send("error", { target: { tagName: "SCRIPT", src: "file:///x/js/vendor.js" } });
  send("error", { message: "Uncaught SyntaxError: 'gc'", filename: "file:///x/js/panel.js", lineno: 1, target: ctx });
  ctx.console.error("cannot start:", error, { step: 2 });
  ctx.console.error("cannot start:", error, { step: 2 });
  const told = posted.filter(one => one.op === "pageError").map(one => one.message);
  assert.deepEqual(told, [
    'unhandled rejection: {"code":7,"inner":"TypeError: no list","retry":"function"}',
    "unhandled rejection: TypeError: no list (app.js:12:7)",
    "<script> could not load js/vendor.js",
    "Uncaught SyntaxError: 'gc' (panel.js:1)",
    'console.error: cannot start: TypeError: no list (app.js:12:7) {"step":2}',
  ]);
  assert.equal(shown.length, 2);
  for (let i = 0; i < 99; i++) ctx.console.warn("again " + i);
  const last = posted.filter(one => one.op === "pageError");
  assert.equal(last.length, 60);
  assert.match(last[59].message, /no more of this page is logged/);
});

test("net takes a socket file or a pipe where Node does", async () => {
  const asked = [];
  class Request {
    open(method, url) { this.url = url; }
    send(body) {
      const op = this.url.split("/net/")[1], args = JSON.parse(body);
      if (args.path || args.port) asked.push([op, args]);
      this.status = 200;
      this.responseText = JSON.stringify(op === "listen" ? { id: 1, local: args.path } : op === "connect" ? { err: "ENOENT" } : {});
    }
  }
  const net = page("win32", "C:\\CEP", { XMLHttpRequest: Request })("net"), pipe = "\\\\.\\pipe\\kbar";
  const server = net.createServer();
  await new Promise(resolve => server.listen(pipe, resolve));
  assert.equal(server.address(), pipe);
  const failed = await new Promise(resolve => net.connect({ path: pipe }).on("error", resolve));
  assert.equal(failed.message, "connect ENOENT " + pipe);
  assert.deepEqual([failed.code, failed.errno, failed.syscall, failed.address], ["ENOENT", -4058, "connect", pipe]);
  net.connect("8080").on("error", () => {});
  await new Promise(resolve => setTimeout(resolve, 5));
  assert.deepEqual(asked.map(([op, args]) => [op, args.path || args.port]), [["listen", pipe], ["connect", pipe], ["connect", 8080]]);
});

// Node 17.7.2: lists, constants and checks are there, what only Node uses says so when it is
// called, and any other name is an error.
test("process.binding gives old packages what they read", () => {
  const load = page("win32", "C:\\CEP"), process = load("process");
  const util = process.binding("util");
  assert.notEqual(process.binding("util"), util);
  assert.equal(process.binding("constants"), process.binding("constants"));
  assert.deepEqual([util.isDate(new Date()), util.isRegExp({}), util.isUint8Array(new Uint8Array(1)), util.isPromise(Promise.resolve())], [true, false, true, true]);
  const { os, fs: files } = process.binding("constants");
  assert.deepEqual([os.signals.SIGTERM, os.UV_UDP_REUSEADDR, files.O_RDONLY, files.S_IFDIR], [15, 4, 0, 16384]);
  const uv = process.binding("uv");
  assert.equal(uv.errname(uv.UV_ENOENT), "ENOENT");
  // (Packages take the modules' names from here, or run a module's source again.)
  const natives = process.binding("natives"), made = { exports: {} };
  assert.ok("path" in natives && !("express" in natives));
  new Function("module", "require", natives.path)(made, load);
  assert.equal(made.exports, load("path"));
  assert.throws(() => process.binding("nothing"), { name: "Error", message: "No such module: nothing" });
  assert.throws(() => process.binding("toString"), { message: "No such module: toString" });
  assert.throws(() => process.binding("tcp_wrap").TCP(), /process\.binding\('tcp_wrap'\)\.TCP/);
});

// After Effects 26.2, CEP 12: names.txt.
test("everything After Effects' pages have is there", () => {
  const names = fs.readFileSync(path.join(__dirname, "names.txt"), "utf8").split("\n").filter(line => line && !line.startsWith("#"));
  for (const platform of ["darwin", "win32"]) {
    const posted = [];
    const ctx = { BAE_CONSTANTS: { hostOrigin: "bae-cep://localhost", extensionFolder: "/x" }, document: { addEventListener() {} }, addEventListener() {},
      XMLHttpRequest: transport(posted), fetch() {}, setTimeout, location: { href: "bae-cep://localhost/x", protocol: "bae-cep:" }, localStorage: {} };
    ctx.window = ctx;
    for (const file of ["bridge.js", "cep.js"]) vm.runInNewContext(fs.readFileSync(path.join(__dirname, "../src", file), "utf8"), ctx);
    const load = page(platform, platform === "win32" ? "C:\\CEP" : "/CEP");
    const roots = { "__adobe_cep__": ctx.__adobe_cep__, cep: ctx.cep };
    const missing = [];
    for (const line of names) {
      const [root, list] = line.split(": ");
      const [of, only] = root.split("@");
      if (only && only !== platform) continue;
      const [, binding] = /^binding\((.*)\)$/.exec(of) || [];
      const api = binding ? load("process").binding(binding)
        : of.split(".").slice(1).reduce((o, key) => o && o[key], roots[of.split(".")[0]] || load(of.split(".")[0]));
      for (const name of list.split(" ")) if (!api || !(name in api) && api[name] === undefined) missing.push(of + "." + name);
    }
    assert.deepEqual(missing, [], platform);
  }
});

test("values are written out, and names of old packages answer, as in Node 17.7.2", () => {
  const load = page("darwin", "/CEP", { crypto: require("node:crypto").webcrypto });
  const code = fs.readFileSync(path.join(__dirname, "values.js"), "utf8"), wanted = JSON.parse(fs.readFileSync(path.join(__dirname, "values.json"), "utf8"));
  const module = {};
  new Function("module", code)(module);
  const found = JSON.parse(JSON.stringify(module.exports(load)));
  for (const list in wanted) wanted[list].forEach((one, at) => assert.deepEqual(found[list][at], one, list + " " + at));
  // Packages ask whether these are there before they ask servers for Brotli, which BAE does not read.
  assert.equal(load("zlib").createBrotliDecompress, undefined);
});
