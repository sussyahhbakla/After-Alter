// Values written out, and what old packages look for, as Node has them: asked of ours by node.test.cjs, whose
// answers have to be those of values.json. From Node 17.7.2, the one of After Effects 26.2's panels:
//   node --no-deprecation -e 'console.log(JSON.stringify(require("./values.js")(require), null, 1))' > values.json
function written(require) {
  const u=require("util"), i=u.inspect;
  class A { constructor(){this.x=1} get y(){return 2} };
  class B extends A { toString(){return "I am B"} };
  const c={n:1}; c.me=c;
  const n=Object.create(null); n.k=1;
  const sp=[1,,,4]; sp.more="z";
  const fn=function named(){}; fn.p=1;
  const e=new RangeError("bad"); e.stack=""; e.code="E";
  const deep={a:{b:{c:{d:1}},l:[[[[1]]]]}};
  const g={get a(){return 1}, set a(v){}, get b(){return 1}, set c(v){}};
  return [
    i("x"), i("it's"), i("a'b\"c"), i("a'b\"c`d\n\x01\\"), i({a:"b",c:[1,"d"]}), i([]), i({}), i(undefined), i(null), i(-0), i(5n), i(Symbol("q")),
    i(new Map([["a",{b:1}]])), i(new Set([1,"b"])), i(new Map()), i(()=>1), i(fn), i(A), i(B), i(new A()), i(new B()), i(async()=>1),
    i(function*z(){}), i(c), i(n), i(sp), i(new Uint8Array([1,2,3])), i(new Uint8Array([1,2,3]).buffer), i(e), i(deep), i(deep,{depth:0}),
    i(deep,false,null), i(deep,{depth:null}), i(g), i({[Symbol("s")]:1,"a-b":2,$c:3,_d:4}), i(new Date(0)), i(/a/g), i(new Date(NaN)),
    i(Object("str")), i(Object(3)), i({f(){},g:class{},h:()=>{}}), i(Array.from({length:120},(_, k)=>"item"+k)).slice(-30),
    i({url:"https://example.com/a/long/path",method:"GET",headers:{accept:"application/json","content-type":"text/plain"},body:null}),
    i({a:{b:1,c:{d:2,e:{f:3}}}}),
    i({text:"line one of some length here\nline two of some length here\nline three of some length here\nline four of some length here\nand five"}),
    i([{a:1,b:2},{a:3,b:4}]), i({a:[],b:{},c:new Map(),d:""}), i({[u.inspect.custom](d,o){return "own "+d+" "+typeof o.depth}}),
    i({in:{[u.inspect.custom](d){return {depth:d}}}}), i(Buffer.from("hello")), i(Buffer.alloc(60)), i(true), i({u:undefined,n:null}),
    i(new (class extends Array{})(3)), i(new (class Foo extends Map{})([[1,2]])), i(Object.assign([1],{k:1})), u.format("%s","x"),
    u.format("a","b",{c:"d"}), u.format({c:"d"},"e"), u.format("%j %O",{a:1},"s"), u.format(), u.format(""), u.format("%d%%",5), u.format("50%%"),
    u.format(null,undefined), u.format("%s",{a:{b:1}}), u.format("%s",new B()), u.format("%s %s",[1,2],null), u.format("%d %i %f","4.5","4.5","4.5"),
    u.format("%d",{}), u.format("%s"), u.format("%x",1), u.format("%s",()=>1), u.format("%s",-0), u.format("%c red","color:red"),
    u.format("a",new Date(0)), u.format("%s", 5n), u.format("%i",7n), u.format("%s",Symbol("a")), u.format("", "b"), u.format("%j",undefined),
  ];
}

function names(require) {
  const { Writable } = require("stream");
  const said = [], failed = call => { try { call(); } catch (error) { said.push([error.name, error.code, error.message].join(" ")); } };
  const util = require("util"), crypto = require("crypto"), { Console } = require("console"), zlib = require("zlib");
  said.push(util._extend({ a: 1 }, { b: 2 }), util._extend({ a: 1 }, null), util._errnoException(-2, "open", "x").message,
    util._exceptionWithHostPort(-2, "connect", "1.2.3.4", 80).message, util._exceptionWithHostPort(-2, "connect", "/a").message);
  said.push(crypto.generateKeySync("aes", { length: 256 }).symmetricKeySize, crypto.generateKeySync("hmac", { length: 100 }).export().length, crypto.fips);
  failed(() => crypto.generateKeySync("x", { length: 1 })); failed(() => crypto.generateKeySync("aes", { length: 1 })); failed(() => new Console());
  let text = "";
  const to = new Writable({ write(chunk, encoding, next) { text += chunk; next(); } }), own = Console(to);
  own.group("a"); own.log("b %d", 3, { x: 1 }); own.groupEnd(); own.count(); own.count("k"); own.count(); own.assert(false, "no", 4); own.assert(true); own.assert(false);
  own.error("e\nf"); own.dir({ y: [1] }); own.groupCollapsed(); own.warn("in\nside"); own.groupEnd(); own.info(); own.countReset(); own.count();
  said.push(text, zlib.codes, require("perf_hooks").constants, require("dns").NOTFOUND, require("dns").CANCELLED, require("path").win32._makeLong("C:\\a"),
    crypto.constants.SSL_OP_NO_SSLv3 | crypto.constants.SSL_OP_NO_TLSv1, require("constants").SSL_OP_ALL, require("tls").DEFAULT_CIPHERS.length,
    Object.keys(require("v8").getHeapStatistics()).join(" "), require("worker_threads").getEnvironmentData("none") === undefined);
  return said;
}

module.exports = require => ({ written: written(require), names: names(require) });
