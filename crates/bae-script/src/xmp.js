// `new ExternalObject("lib:AdobeXMPScript")`: Adobe's XMP library for scripts (XMPMeta,
// XMPConst, XMPDateTime, XMPUtils, XMPIterator), which After Effects brings along and most
// scripts that keep their settings in the project use. Written after Adobe's XMP
// Specification and the JavaScript Tools Guide. It is compiled when a script asks for it.
(function (g) {
  "use strict";
  var RDF = "http://www.w3.org/1999/02/22-rdf-syntax-ns#", XML = "http://www.w3.org/XML/1998/namespace";
  var META = "adobe:ns:meta/", TOOLKIT = "BetterEffects";
  var NAMES = {
    NS_DC: ["dc", "http://purl.org/dc/elements/1.1/"],
    NS_IPTC_CORE: ["Iptc4xmpCore", "http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/"],
    NS_RDF: ["rdf", RDF],
    NS_XML: ["xml", XML],
    NS_XMP: ["xmp", "http://ns.adobe.com/xap/1.0/"],
    NS_XMP_RIGHTS: ["xmpRights", "http://ns.adobe.com/xap/1.0/rights/"],
    NS_XMP_MM: ["xmpMM", "http://ns.adobe.com/xap/1.0/mm/"],
    NS_XMP_BJ: ["xmpBJ", "http://ns.adobe.com/xap/1.0/bj/"],
    NS_XMP_NOTE: ["xmpNote", "http://ns.adobe.com/xmp/note/"],
    NS_PDF: ["pdf", "http://ns.adobe.com/pdf/1.3/"],
    NS_PDFX: ["pdfx", "http://ns.adobe.com/pdfx/1.3/"],
    NS_PDFX_ID: ["pdfxid", "http://www.npes.org/pdfx/ns/id/"],
    NS_PDFA_SCHEMA: ["pdfaSchema", "http://www.aiim.org/pdfa/ns/schema#"],
    NS_PDFA_PROPERTY: ["pdfaProperty", "http://www.aiim.org/pdfa/ns/property#"],
    NS_PDFA_TYPE: ["pdfaType", "http://www.aiim.org/pdfa/ns/type#"],
    NS_PDFA_FIELD: ["pdfaField", "http://www.aiim.org/pdfa/ns/field#"],
    NS_PDFA_ID: ["pdfaid", "http://www.aiim.org/pdfa/ns/id/"],
    NS_PDFA_EXTENSION: ["pdfaExtension", "http://www.aiim.org/pdfa/ns/extension/"],
    NS_PHOTOSHOP: ["photoshop", "http://ns.adobe.com/photoshop/1.0/"],
    NS_PS_ALBUM: ["album", "http://ns.adobe.com/album/1.0/"],
    NS_EXIF: ["exif", "http://ns.adobe.com/exif/1.0/"],
    NS_EXIF_AUX: ["aux", "http://ns.adobe.com/exif/1.0/aux/"],
    NS_TIFF: ["tiff", "http://ns.adobe.com/tiff/1.0/"],
    NS_PNG: ["png", "http://ns.adobe.com/png/1.0/"],
    NS_SWF: ["swf", "http://ns.adobe.com/swf/1.0/"],
    NS_JPEG: ["jpeg", "http://ns.adobe.com/jpeg/1.0/"],
    NS_JP2K: ["jp2k", "http://ns.adobe.com/jp2k/1.0/"],
    NS_CAMERA_RAW: ["crs", "http://ns.adobe.com/camera-raw-settings/1.0/"],
    NS_DM: ["xmpDM", "http://ns.adobe.com/xmp/1.0/DynamicMedia/"],
    NS_ADOBE_STOCK_PHOTO: ["bmsp", "http://ns.adobe.com/StockPhoto/1.0/"],
    NS_ASF: ["asf", "http://ns.adobe.com/asf/1.0/"],
    NS_WAV: ["wav", "http://ns.adobe.com/xmp/wav/1.0/"],
    NS_CREATOR_ATOM: ["creatorAtom", "http://ns.adobe.com/creatorAtom/1.0/"],
    TYPE_IDENTIFIER_QUAL: ["xmpidq", "http://ns.adobe.com/xmp/Identifier/qual/1.0/"],
    TYPE_DIMENSIONS: ["stDim", "http://ns.adobe.com/xap/1.0/sType/Dimensions#"],
    TYPE_TEXT: ["xmpT", "http://ns.adobe.com/xap/1.0/t/"],
    TYPE_PAGEDFILE: ["xmpTPg", "http://ns.adobe.com/xap/1.0/t/pg/"],
    TYPE_GRAPHICS: ["xmpG", "http://ns.adobe.com/xap/1.0/g/"],
    TYPE_IMAGE: ["xmpGImg", "http://ns.adobe.com/xap/1.0/g/img/"],
    TYPE_FONT: ["stFnt", "http://ns.adobe.com/xap/1.0/sType/Font#"],
    TYPE_RESOURCE_EVENT: ["stEvt", "http://ns.adobe.com/xap/1.0/sType/ResourceEvent#"],
    TYPE_RESOURCE_REF: ["stRef", "http://ns.adobe.com/xap/1.0/sType/ResourceRef#"],
    TYPE_ST_VERSION: ["stVer", "http://ns.adobe.com/xap/1.0/sType/Version#"],
    TYPE_ST_JOB: ["stJob", "http://ns.adobe.com/xap/1.0/sType/Job#"],
    TYPE_MANIFEST_ITEM: ["stMfs", "http://ns.adobe.com/xap/1.0/sType/ManifestItem#"]
  };
  var URI = 2, HAS_QUALIFIER = 16, IS_QUALIFIER = 32, HAS_LANG = 64, HAS_TYPE = 128, STRUCT = 256, ARRAY = 512,
    ORDERED = 1024, ALTERNATIVE = 2048, ALT_TEXT = 4096, SCHEMA = 0x80000000 | 0;
  var Const = {
    STRING: "string", INTEGER: "integer", NUMBER: "number", BOOLEAN: "boolean", XMPDATE: "xmpdate",
    PROP_VALUE_IS_URI: URI, PROP_HAS_QUALIFIERS: HAS_QUALIFIER, PROP_IS_QUALIFIER: IS_QUALIFIER, PROP_HAS_LANG: HAS_LANG,
    PROP_HAS_TYPE: HAS_TYPE, PROP_IS_STRUCT: STRUCT, PROP_IS_ARRAY: ARRAY, ARRAY_IS_UNORDERED: ARRAY,
    ARRAY_IS_ORDERED: ARRAY | ORDERED, ARRAY_IS_ALTERNATIVE: ARRAY | ORDERED | ALTERNATIVE,
    ARRAY_IS_ALT_TEXT: ARRAY | ORDERED | ALTERNATIVE | ALT_TEXT, PROP_IS_ALIAS: 0x10000, PROP_HAS_ALIASES: 0x20000,
    PROP_IS_INTERNAL: 0x40000, PROP_IS_STABLE: 0x100000, PROP_IS_DERIVED: 0x200000,
    ITERATOR_JUST_CHILDREN: 0x100, ITERATOR_JUST_LEAFNODES: 0x200, ITERATOR_JUST_LEAFNAMES: 0x400,
    ITERATOR_INCLUDE_ALIASES: 0x800, ITERATOR_OMIT_QUALIFIERS: 0x1000,
    SERIALIZE_OMIT_PACKET_WRAPPER: 0x10, SERIALIZE_READ_ONLY_PACKET: 0x20, SERIALIZE_USE_COMPACT_FORMAT: 0x40,
    SERIALIZE_INCLUDE_THUMBNAIL_PAD: 0x100, SERIALIZE_EXACT_PACKET_LENGTH: 0x200, SERIALIZE_WRITE_ALIAS_COMMENTS: 0x400,
    APPEND_ALL_PROPERTIES: 1, APPEND_REPLACE_OLD_VALUES: 2, APPEND_DELETE_EMPTY_VALUES: 4,
    REMOVE_ALL_PROPERTIES: 1, REMOVE_INCLUDE_ALIASES: 0x800,
    OPEN_FOR_READ: 1, OPEN_FOR_UPDATE: 2, OPEN_ONLY_XMP: 4, OPEN_STRICTLY: 16, OPEN_USE_SMART_HANDLER: 32,
    OPEN_USE_PACKET_SCANNING: 64, OPEN_LIMITED_SCANNING: 128, CLOSE_UPDATE_SAFELY: 1,
    UNKNOWN: 0x20202020, FILE_UNKNOWN: 0x20202020
  };
  var uris = {}, prefixes = {};
  for (var name in NAMES) {
    Const[name] = NAMES[name][1];
    prefixes[NAMES[name][0]] = NAMES[name][1];
    uris[NAMES[name][1]] = NAMES[name][0];
  }
  prefixes.x = META;
  uris[META] = "x";
  function has(o, k) { return Object.prototype.hasOwnProperty.call(o, k); }
  // (All of them have this number in After Effects.)
  function XMPError(message) { var e = new Error("XMP Exception: " + message); e.number = 1000; return e; }
  function register(uri, prefix) {
    uri = String(uri);
    if (has(uris, uri)) return uris[uri] + ":";
    prefix = String(prefix).replace(/:$/, "");
    if (!uri || !/^[^\s:<>&"'\/]+$/.test(prefix)) throw XMPError("Bad namespace prefix or URI");
    var free = prefix;
    for (var i = 1; has(prefixes, free); i++) free = prefix + "_" + i + "_";
    uris[uri] = free;
    prefixes[free] = uri;
    return free + ":";
  }
  function known(uri) {
    uri = String(uri);
    if (!has(uris, uri)) throw XMPError("Unregistered schema namespace URI");
    return uris[uri];
  }

  // What a packet holds is a tree: a property has text, or members (a structure's fields, an
  // array's items), and qualifiers (`xml:lang`).
  function Node(name, value, options) {
    this.name = name;
    this.value = value;
    this.options = options || 0;
    this.kids = [];
    this.about = [];
  }
  function find(list, name) {
    for (var i = 0; i < list.length; i++) if (list[i].name === name) return list[i];
    return null;
  }
  function language(node) { var q = find(node.about, "xml:lang"); return q ? q.value : undefined; }
  function optionsOf(node) {
    var o = node.options;
    if (node.about.length) o |= HAS_QUALIFIER;
    if (find(node.about, "xml:lang")) o |= HAS_LANG;
    if (find(node.about, "rdf:type")) o |= HAS_TYPE;
    return o;
  }

  // ---- XML ----
  var ENTITIES = {amp:"&", lt:"<", gt:">", quot:"\"", apos:"'"};
  function plain(text) {
    return text.indexOf("&") < 0 ? text : text.replace(/&(#x[0-9a-fA-F]+|#[0-9]+|[a-z]+);/g, function (all, name) {
      if (name.charAt(0) !== "#") return has(ENTITIES, name) ? ENTITIES[name] : all;
      var code = name.charAt(1) === "x" ? parseInt(name.slice(2), 16) : parseInt(name.slice(1), 10);
      return code > 0xffff ? String.fromCharCode(0xd800 + (code - 0x10000 >> 10), 0xdc00 + (code - 0x10000 & 0x3ff)) : String.fromCharCode(code);
    });
  }
  // Elements as {uri, name, attrs: [{uri, name, value}], kids, text}.
  function parse(source) {
    var at = 0, root = null, open = [], scope = {xml: XML};
    var tag = /<(?:!--[\s\S]*?-->|!\[CDATA\[([\s\S]*?)\]\]>|\?[\s\S]*?\?>|!DOCTYPE[^>]*>|\/([^\s>]+)\s*>|([^\s\/>]+)((?:\s+[^\s=\/>]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>)/g;
    function resolve(full, spaces, attribute) {
      var colon = full.indexOf(":"), prefix = colon < 0 ? "" : full.slice(0, colon);
      var uri = prefix === "" ? attribute ? "" : spaces[""] || "" : spaces[prefix];
      if (uri === undefined) throw XMPError("XML parsing failure");
      return {uri: uri || "", name: colon < 0 ? full : full.slice(colon + 1), prefix: prefix};
    }
    for (var m; (m = tag.exec(source)) !== null;) {
      if (open.length) open[open.length - 1].text += plain(source.slice(at, m.index));
      at = tag.lastIndex;
      if (m[1] !== undefined) {
        if (open.length) open[open.length - 1].text += m[1];
      } else if (m[2] !== undefined) {
        if (!open.length || open[open.length - 1].full !== m[2]) throw XMPError("XML parsing failure");
        scope = open.pop().outer;
      } else if (m[3] !== undefined) {
        var outer = scope, list = [], pair, attribute = /([^\s=]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g;
        while ((pair = attribute.exec(m[4] || "")) !== null) {
          var value = plain(pair[2] !== undefined ? pair[2] : pair[3]);
          if (/^xmlns(:|$)/.test(pair[1])) {
            if (scope === outer) { scope = {}; for (var k in outer) scope[k] = outer[k]; }
            var prefix = pair[1].slice(6);
            scope[prefix] = value;
            if (value && prefix && !has(uris, value)) register(value, prefix);
          } else list.push([pair[1], value]);
        }
        var element = resolve(m[3], scope, false);
        element.full = m[3]; element.outer = outer; element.kids = []; element.text = ""; element.attrs = [];
        for (var i = 0; i < list.length; i++) {
          var a = resolve(list[i][0], scope, true);
          a.value = list[i][1];
          element.attrs.push(a);
        }
        if (open.length) open[open.length - 1].kids.push(element);
        else if (root === null) root = element;
        if (m[5]) scope = outer; else open.push(element);
      }
    }
    if (open.length) throw XMPError("XML parsing failure");
    return root;
  }
  function attr(element, uri, name) {
    for (var i = 0; i < element.attrs.length; i++)
      if (element.attrs[i].uri === uri && element.attrs[i].name === name) return element.attrs[i].value;
    return undefined;
  }
  function is(element, uri, name) { return element.uri === uri && element.name === name; }
  function full(e) { return known(e.uri) + ":" + e.name; }
  function descriptions(element) {
    if (is(element, RDF, "RDF")) return element;
    for (var i = 0; i < element.kids.length; i++) {
      var found = descriptions(element.kids[i]);
      if (found) return found;
    }
    return null;
  }
  // The attributes that are fields, not RDF's own words.
  function fields(element, into) {
    for (var i = 0; i < element.attrs.length; i++) {
      var a = element.attrs[i];
      if (a.uri && a.uri !== RDF && a.uri !== XML) into.push(new Node(full(a), a.value));
    }
    for (i = 0; i < element.kids.length; i++) into.push(property(element.kids[i], full(element.kids[i])));
  }
  function property(element, name) {
    var node = new Node(name, ""), lang = attr(element, XML, "lang"), i;
    var inner = element.kids.length === 1 ? element.kids[0] : null, kinds = {Bag: ARRAY, Seq: ARRAY | ORDERED, Alt: ARRAY | ORDERED | ALTERNATIVE};
    var resource = attr(element, RDF, "resource"), whole = attr(element, RDF, "parseType") === "Resource" ? element
      : inner && is(inner, RDF, "Description") ? inner : null;
    if (inner && inner.uri === RDF && has(kinds, inner.name)) {
      node.options = kinds[inner.name];
      node.value = "";
      for (i = 0; i < inner.kids.length; i++) node.kids.push(property(inner.kids[i], "[]"));
      if (inner.name === "Alt" && node.kids.length && language(node.kids[0]) !== undefined) node.options |= ALT_TEXT;
    } else if (resource !== undefined) {
      node.value = resource;
      node.options = URI;
      fields(element, node.about);
    } else if (whole || element.kids.length || extra(element)) {
      fields(whole || element, node.kids);
      var value = find(node.kids, "rdf:value") || (whole && attr(whole, RDF, "value") !== undefined ? new Node("rdf:value", attr(whole, RDF, "value")) : null);
      if (value) {
        // A value with qualifiers.
        for (i = 0; i < node.kids.length; i++) if (node.kids[i] !== value) node.about.push(node.kids[i]);
        node.value = value.value; node.options = value.options; node.kids = value.kids;
        for (i = 0; i < value.about.length; i++) node.about.push(value.about[i]);
      } else node.options = STRUCT;
      if (whole && whole !== element) lang = lang === undefined ? attr(whole, XML, "lang") : lang;
    } else node.value = element.text;
    if (lang !== undefined) node.about.unshift(new Node("xml:lang", lang.toLowerCase() === "x-default" ? "x-default" : lang));
    return node;
  }
  function extra(element) {
    for (var i = 0; i < element.attrs.length; i++) if (element.attrs[i].uri && element.attrs[i].uri !== RDF && element.attrs[i].uri !== XML) return true;
    return false;
  }

  // ---- Paths: `dc:creator[1]`, `xmpDM:Tracks[1]/xmpDM:markers`, `dc:title[?xml:lang="de"]` ----
  function steps(uri, path) {
    path = String(path);
    if (!path) throw XMPError("Empty property name");
    var list = [], re = /\/?(?:\[([^\]]+)\]|([?@]?)([^\/\[\]]+))/g, m;
    while ((m = re.exec(path)) !== null) {
      if (m[1] !== undefined) list.push({item: m[1]});
      else {
        var name = m[3], colon = name.indexOf(":");
        if (colon < 0) name = known(uri) + ":" + name;
        else if (!has(prefixes, name.slice(0, colon))) throw XMPError("Unregistered namespace prefix");
        list.push({name: name, qualifier: m[2] !== ""});
      }
    }
    return list;
  }
  function itemAt(node, item) {
    var kids = node.kids, m;
    if (/^\d+$/.test(item)) return kids[item - 1] || null;
    if (item === "last()") return kids[kids.length - 1] || null;
    if ((m = /^\?xml:lang\s*=\s*["'](.*)["']$/.exec(item)) !== null) {
      for (var i = 0; i < kids.length; i++) if (String(language(kids[i])).toLowerCase() === m[1].toLowerCase()) return kids[i];
    } else if ((m = /^\??([^=\s]+)\s*=\s*["'](.*)["']$/.exec(item)) !== null) {
      for (i = 0; i < kids.length; i++) {
        var field = find(item.charAt(0) === "?" ? kids[i].about : kids[i].kids, m[1]);
        if (field && field.value === m[2]) return kids[i];
      }
    }
    return null;
  }
  // The property at `path`; with `make`, those that are not there come to be.
  function walk(meta, uri, path, make, kind) {
    known(uri);
    var list = steps(uri, path), schema = null, node = null, of = null;
    for (var s = 0; s < meta._all.length; s++) if (meta._all[s].uri === uri) schema = meta._all[s];
    if (!schema) {
      if (!make) return null;
      schema = {uri: String(uri), kids: []};
      meta._all.push(schema);
    }
    of = schema.kids;
    for (var i = 0; i < list.length; i++) {
      var step = list[i], next, last = i === list.length - 1;
      if (step.item !== undefined) {
        if (!node) throw XMPError("Bad path");
        next = itemAt(node, step.item);
        if (!next && make && node.options & ARRAY && (step.item === "last()" || Number(step.item) === node.kids.length + 1)) node.kids.push(next = new Node("[]", ""));
      } else {
        of = node === null ? schema.kids : step.qualifier ? node.about : node.kids;
        next = find(of, step.name);
        if (!next && make) {
          if (node !== null && !step.qualifier && !(node.options & STRUCT)) {
            if (node.options & ARRAY || node.value !== "" && node.value !== null) throw XMPError("Named children only allowed for schemas and structs");
            node.options |= STRUCT;
          }
          of.push(next = new Node(step.name, ""));
          if (last && kind) next.options = kind;
        }
      }
      if (!next) return null;
      next._of = node;
      node = next;
    }
    return node;
  }
  function removed(meta, uri, path) {
    var node = walk(meta, uri, path), of = null;
    if (!node) return;
    if (node._of) of = node._of.about.indexOf(node) >= 0 ? node._of.about : node._of.kids;
    else for (var s = 0; s < meta._all.length; s++) if (meta._all[s].uri === uri) of = meta._all[s].kids;
    of.splice(of.indexOf(node), 1);
    for (s = meta._all.length - 1; s >= 0; s--) if (!meta._all[s].kids.length) meta._all.splice(s, 1);
  }

  // ---- Values ----
  function XMPProperty(node, uri, path, type) {
    this.namespace = uri;
    this.options = optionsOf(node) | (/\/\?[^\/]*$/.test(path) ? IS_QUALIFIER : 0);
    this.path = path;
    this.value = typed(node, type);
    this.locale = language(node) || "";
  }
  XMPProperty.prototype.toString = function () { return String(this.value); };
  function typed(node, type) {
    if (node.options & (STRUCT | ARRAY)) return "";
    var text = node.value;
    switch (type) {
      case Const.INTEGER: return parseInt(text, 10);
      case Const.NUMBER: return Number(text);
      case Const.BOOLEAN: return /^(true|t|on|yes|1)$/i.test(text);
      case Const.XMPDATE: return new XMPDateTime(text);
    }
    return text;
  }
  function asText(value, type) {
    if (value === null || value === undefined) return "";
    if (value instanceof XMPDateTime) return value.toString();
    if (value instanceof Date) return new XMPDateTime(value).toString();
    if (typeof value === "boolean" || type === Const.BOOLEAN) return value && value !== "False" ? "True" : "False";
    return String(value);
  }
  function put(node, value, options, type) {
    options = Number(options) || 0;
    if (options & (STRUCT | ARRAY)) {
      if (options & ALT_TEXT) options |= ALTERNATIVE;
      if (options & ALTERNATIVE) options |= ORDERED;
      node.options = options & (STRUCT | ARRAY | ORDERED | ALTERNATIVE | ALT_TEXT);
      node.value = "";
    } else {
      node.value = asText(value, type);
      node.options = options & URI;
      node.kids = [];
    }
  }

  function XMPMeta(packet) {
    if (!(this instanceof XMPMeta)) return arguments.length ? new XMPMeta(packet) : new XMPMeta();
    Object.defineProperty(this, "_all", {value: [], writable: true, enumerable: false});
    if (arguments.length && packet === undefined) { var bad = new TypeError("Bad argument"); bad.number = 19; throw bad; }
    if (packet === undefined || packet === null || packet === "") return;
    if (packet instanceof Array) {
      for (var i = 0, chars = ""; i < packet.length; i++) chars += String.fromCharCode(packet[i] & 255);
      try { packet = decodeURIComponent(escape(chars)); } catch (e) { packet = chars; }
    }
    var root = parse(String(packet));
    root = root && descriptions(root);
    if (!root) return; // (No packet: an empty one, as in After Effects.)
    for (i = 0; i < root.kids.length; i++) {
      var found = [];
      fields(root.kids[i], found);
      for (var j = 0; j < found.length; j++) {
        var uri = prefixes[found[j].name.slice(0, found[j].name.indexOf(":"))], schema = null;
        for (var s = 0; s < this._all.length; s++) if (this._all[s].uri === uri) schema = this._all[s];
        if (!schema) this._all.push(schema = {uri: uri, kids: []});
        schema.kids.push(found[j]);
      }
    }
  }
  XMPMeta.version = TOOLKIT;
  XMPMeta.registerNamespace = register;
  XMPMeta.deleteNamespace = function (uri) { if (has(uris, uri)) { delete prefixes[uris[uri]]; delete uris[uri]; } };
  XMPMeta.getNamespacePrefix = function (uri) { return has(uris, uri) ? uris[uri] + ":" : ""; };
  XMPMeta.getNamespaceURI = function (prefix) { prefix = String(prefix).replace(/:$/, ""); return has(prefixes, prefix) ? prefixes[prefix] : ""; };
  XMPMeta.dumpNamespaces = function () {
    var out = "Dumping namespace prefix to URI map\n", list = [];
    for (var p in prefixes) list.push(p);
    list.sort();
    for (var i = 0; i < list.length; i++) out += "   " + list[i] + ":  =>  " + prefixes[list[i]] + "\n";
    return out;
  };
  function shown(uri, path) { return /^[^\/\[]*:/.test(path) ? String(path) : known(uri) + ":" + path; }
  function field(uri, name) { return "/" + (String(name).indexOf(":") < 0 ? known(uri) + ":" : "") + name; }
  function qualifier(uri, name) { return "/?" + (String(name).indexOf(":") < 0 ? known(uri) + ":" : "") + name; }
  function item(path, index) { return path + "[" + (index === -1 ? "last()" : index) + "]"; }
  function speaks(uri, path, generic, specific) {
    return {uri: uri, path: path, generic: String(generic || "").toLowerCase(), specific: String(specific || "x-default")};
  }
  XMPMeta.prototype = {
    constructor: XMPMeta,
    getProperty: function (uri, path, type) {
      var node = walk(this, uri, path);
      return node ? new XMPProperty(node, String(uri), shown(uri, path), type) : undefined;
    },
    setProperty: function (uri, path, value, options, type) { put(walk(this, uri, path, true, Number(options) & (STRUCT | ARRAY)), value, options, type); },
    doesPropertyExist: function (uri, path) { return walk(this, uri, path) !== null; },
    deleteProperty: function (uri, path) { removed(this, uri, path); },
    getStructField: function (uri, path, of, name) { return this.getProperty(uri, path + field(of, name)); },
    setStructField: function (uri, path, of, name, value, options) { this.setProperty(uri, path + field(of, name), value, options); },
    doesStructFieldExist: function (uri, path, of, name) { return this.doesPropertyExist(uri, path + field(of, name)); },
    deleteStructField: function (uri, path, of, name) { removed(this, uri, path + field(of, name)); },
    getQualifier: function (uri, path, of, name) { return this.getProperty(uri, path + qualifier(of, name)); },
    setQualifier: function (uri, path, of, name, value, options) {
      if (!walk(this, uri, path)) throw XMPError("Specified property does not exist");
      this.setProperty(uri, path + qualifier(of, name), value, options);
    },
    doesQualifierExist: function (uri, path, of, name) { return this.doesPropertyExist(uri, path + qualifier(of, name)); },
    deleteQualifier: function (uri, path, of, name) { removed(this, uri, path + qualifier(of, name)); },
    countArrayItems: function (uri, path) {
      var node = walk(this, uri, path);
      if (node && !(node.options & ARRAY)) throw XMPError("The named property is not an array");
      return node ? node.kids.length : 0;
    },
    getArrayItem: function (uri, path, index) { return this.getProperty(uri, item(path, index)); },
    setArrayItem: function (uri, path, index, value, options) { put(walk(this, uri, item(path, index), true), value, options); },
    doesArrayItemExist: function (uri, path, index) { return this.doesPropertyExist(uri, item(path, index)); },
    deleteArrayItem: function (uri, path, index) { removed(this, uri, item(path, index)); },
    appendArrayItem: function (uri, path, value, options, kind) {
      var array = walk(this, uri, path);
      if (!array) {
        if (!(Number(kind) & ARRAY)) throw XMPError("Explicit arrayOptions required to create new array");
        array = walk(this, uri, path, true, ARRAY);
        put(array, null, kind);
      } else if (!(array.options & ARRAY)) throw XMPError("The named property is not an array");
      var made = new Node("[]", "");
      put(made, value, options);
      array.kids.push(made);
    },
    insertArrayItem: function (uri, path, index, value, options) {
      var array = walk(this, uri, path), made = new Node("[]", "");
      if (!array || !(array.options & ARRAY)) throw XMPError("Specified array does not exist");
      put(made, value, options);
      array.kids.splice(index === -1 ? array.kids.length : Math.max(0, index - 1), 0, made);
    },
    // The text in the language asked for, else in the same one of another country, else the
    // default, else the first.
    getLocalizedText: function (uri, path, generic, specific) {
      var node = walk(this, uri, path), ask = speaks(uri, path, generic, specific);
      if (!node || !node.kids.length) return undefined;
      var kids = node.kids, best = null, i, l;
      for (i = 0; i < kids.length && !best; i++) if (String(language(kids[i])).toLowerCase() === ask.specific.toLowerCase()) best = kids[i];
      for (i = 0; i < kids.length && !best && ask.generic; i++) {
        l = String(language(kids[i])).toLowerCase();
        if (l === ask.generic || l.indexOf(ask.generic + "-") === 0) best = kids[i];
      }
      for (i = 0; i < kids.length && !best; i++) if (language(kids[i]) === "x-default") best = kids[i];
      best = best || kids[0];
      return new XMPProperty(best, String(uri), item(shown(uri, path), kids.indexOf(best) + 1));
    },
    setLocalizedText: function (uri, path, generic, specific, value) {
      var node = walk(this, uri, path), ask = speaks(uri, path, generic, specific), i, found = null;
      if (!node) {
        node = walk(this, uri, path, true, ARRAY);
        node.options = ARRAY | ORDERED | ALTERNATIVE | ALT_TEXT;
      }
      function add(lang, first) {
        var made = new Node("[]", String(value));
        made.about.push(new Node("xml:lang", lang));
        if (first) node.kids.unshift(made); else node.kids.push(made);
      }
      var kids = node.kids, common = null, near = [], l, was;
      for (i = 0; i < kids.length; i++) {
        l = String(language(kids[i])).toLowerCase();
        if (l === ask.specific.toLowerCase()) found = kids[i];
        if (l === "x-default") common = kids[i];
        else if (ask.generic && (l === ask.generic || l.indexOf(ask.generic + "-") === 0)) near.push(kids[i]);
      }
      if (!found && near.length === 1) found = near[0];
      if (found) {
        // The default goes with the text it was the same as, and the others with the default.
        was = found.value;
        for (i = 0; i < kids.length; i++)
          if ((found === common || kids[i] === common) && kids[i].value === was) kids[i].value = String(value);
        found.value = String(value);
      } else {
        if (common && kids.length === 1) common.value = String(value);
        if (!kids.length && ask.specific !== "x-default") add("x-default");
        add(ask.specific, ask.specific === "x-default");
      }
    },
    iterator: function (options, uri, path) { return new XMPIterator(this, options, uri, path); },
    sort: function () {
      function by(a, b) { return a.name < b.name ? -1 : a.name > b.name ? 1 : 0; }
      function sorted(node) {
        if (!(node.options & ARRAY)) node.kids.sort(by);
        for (var i = 0; i < node.kids.length; i++) sorted(node.kids[i]);
      }
      this._all.sort(function (a, b) { return uris[a.uri] < uris[b.uri] ? -1 : 1; });
      for (var s = 0; s < this._all.length; s++) sorted({options: 0, kids: this._all[s].kids});
    },
    dumpObject: function () {
      var out = "Dumping XMPMeta object \"\"  (0x0)\n";
      var KINDS = [[ALT_TEXT, "isLangAlt"], [ALTERNATIVE, "isAlt"], [ORDERED, "isOrdered"], [ARRAY, "isArray"], [STRUCT, "isStruct"],
        [HAS_TYPE, "hasType"], [HAS_LANG, "hasLang"], [IS_QUALIFIER, "isQual"], [HAS_QUALIFIER, "hasQual"], [URI, "URI"]];
      function line(node, name, deep, more) {
        var o = optionsOf(node) | more, words = [];
        for (var i = 0; i < KINDS.length; i++) if (o & KINDS[i][0]) words.push(KINDS[i][1]);
        out += "\n" + new Array(deep + 1).join("   ") + name + (o & (STRUCT | ARRAY) ? "" : " = \"" + node.value + "\"") +
          (o ? "  (0x" + o.toString(16).toUpperCase() + " : " + words.join(" ") + ")" : "");
        for (i = 0; i < node.about.length; i++) line(node.about[i], "? " + node.about[i].name, deep + 2, IS_QUALIFIER);
        for (i = 0; i < node.kids.length; i++) line(node.kids[i], node.options & ARRAY ? "[" + (i + 1) + "]" : node.kids[i].name, deep + 1, 0);
      }
      for (var s = 0; s < this._all.length; s++) {
        out += "\n   " + uris[this._all[s].uri] + ":  " + this._all[s].uri + "  (0x80000000 : schema)";
        for (var i = 0; i < this._all[s].kids.length; i++) line(this._all[s].kids[i], this._all[s].kids[i].name, 2, 0);
        out += "\n";
      }
      return out;
    },
    serialize: function (options, padding, indent, newline, base) {
      options = Number(options) || 0;
      var compact = !!(options & Const.SERIALIZE_USE_COMPACT_FORMAT), NL = newline === undefined || newline === "" ? "\n" : String(newline);
      var IN = indent === undefined || indent === "" ? compact ? " " : "   " : String(indent), out = [], start = new Array((Number(base) || 0) + 1).join(IN);
      function text(s) { return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;"); }
      function quoted(s) { return text(s).replace(/"/g, "&quot;").replace(/\t/g, "&#x9;").replace(/\n/g, "&#xA;").replace(/\r/g, "&#xD;"); }
      function put(deep, s) { out.push(start + new Array(deep + 1).join(IN) + s); }
      function simple(node) { return !(node.options & (STRUCT | ARRAY | URI)) && !node.about.length; }
      function spaces(node, into) {
        var prefix = node.name.slice(0, node.name.indexOf(":"));
        if (prefix && prefix !== "xml" && prefix !== "rdf" && has(prefixes, prefix)) into[prefix] = true;
        for (var i = 0; i < node.kids.length; i++) spaces(node.kids[i], into);
        for (i = 0; i < node.about.length; i++) spaces(node.about[i], into);
      }
      function write(node, name, deep) {
        var lang = language(node), others = [], i, open = name + (lang !== undefined ? " xml:lang=\"" + quoted(lang) + "\"" : "");
        for (i = 0; i < node.about.length; i++) if (node.about[i].name !== "xml:lang") others.push(node.about[i]);
        if (others.length) {
          put(deep, "<" + open + " rdf:parseType=\"Resource\">");
          inside(node, "rdf:value", deep + 1, "rdf:value");
          for (i = 0; i < others.length; i++) write(others[i], others[i].name, deep + 1);
          put(deep, "</" + name + ">");
        } else inside(node, open, deep, name);
      }
      function inside(node, open, deep, name) {
        var i;
        if (node.options & ARRAY) {
          var kind = node.options & ALTERNATIVE ? "rdf:Alt" : node.options & ORDERED ? "rdf:Seq" : "rdf:Bag";
          put(deep, "<" + open + ">");
          if (node.kids.length) {
            put(deep + 1, "<" + kind + ">");
            for (i = 0; i < node.kids.length; i++) write(node.kids[i], "rdf:li", deep + 2);
            put(deep + 1, "</" + kind + ">");
          } else put(deep + 1, "<" + kind + "/>");
          put(deep, "</" + name + ">");
        } else if (node.options & STRUCT) {
          var all = true;
          for (i = 0; i < node.kids.length; i++) all = all && simple(node.kids[i]);
          if (compact && all && node.kids.length) {
            put(deep, "<" + open);
            for (i = 0; i < node.kids.length; i++) put(deep + 1, node.kids[i].name + "=\"" + quoted(node.kids[i].value) + "\"" + (i === node.kids.length - 1 ? "/>" : ""));
          } else if (!node.kids.length) put(deep, "<" + open + " rdf:parseType=\"Resource\"/>");
          else {
            put(deep, "<" + open + " rdf:parseType=\"Resource\">");
            for (i = 0; i < node.kids.length; i++) write(node.kids[i], node.kids[i].name, deep + 1);
            put(deep, "</" + name + ">");
          }
        } else if (node.options & URI) put(deep, "<" + open + " rdf:resource=\"" + quoted(node.value) + "\"/>");
        else if (node.value === "") put(deep, "<" + open + "/>");
        else put(deep, "<" + open + ">" + text(node.value) + "</" + name + ">");
      }
      var wrapped = !(options & Const.SERIALIZE_OMIT_PACKET_WRAPPER), i, s;
      if (wrapped) put(0, "<?xpacket begin=\"\ufeff\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>");
      put(0, "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"" + TOOLKIT + "\">");
      put(1, "<rdf:RDF xmlns:rdf=\"" + RDF + "\">");
      if (!this._all.length) put(2, "<rdf:Description rdf:about=\"\"/>");
      else if (compact) {
        var used = {}, list = [], attrs = [], rest = [];
        for (s = 0; s < this._all.length; s++) for (i = 0; i < this._all[s].kids.length; i++) {
          spaces(this._all[s].kids[i], used);
          (simple(this._all[s].kids[i]) ? attrs : rest).push(this._all[s].kids[i]);
        }
        put(2, "<rdf:Description rdf:about=\"\"");
        for (var p in used) list.push("xmlns:" + p + "=\"" + prefixes[p] + "\"");
        for (i = 0; i < attrs.length; i++) list.push(attrs[i].name + "=\"" + quoted(attrs[i].value) + "\"");
        for (i = 0; i < list.length; i++) put(i < list.length - attrs.length ? 4 : 3, list[i] + (i === list.length - 1 ? rest.length ? ">" : "/>" : ""));
        for (i = 0; i < rest.length; i++) write(rest[i], rest[i].name, 3);
        if (rest.length) put(2, "</rdf:Description>");
      } else {
        used = {}; list = [];
        for (s = 0; s < this._all.length; s++) {
          used[uris[this._all[s].uri]] = true;
          for (i = 0; i < this._all[s].kids.length; i++) spaces(this._all[s].kids[i], used);
        }
        put(2, "<rdf:Description rdf:about=\"\"");
        for (p in used) list.push("xmlns:" + p + "=\"" + prefixes[p] + "\"");
        for (i = 0; i < list.length; i++) put(4, list[i] + (i === list.length - 1 ? ">" : ""));
        for (s = 0; s < this._all.length; s++)
          for (i = 0; i < this._all[s].kids.length; i++) write(this._all[s].kids[i], this._all[s].kids[i].name, 3);
        put(2, "</rdf:Description>");
      }
      put(1, "</rdf:RDF>");
      put(0, "</x:xmpmeta>");
      if (!wrapped) return out.join(NL) + NL;
      // Room for whoever changes the packet in place in a file.
      var room = options & Const.SERIALIZE_READ_ONLY_PACKET ? 0 : padding === undefined || !(Number(padding) > 0) ? 2048 : Number(padding);
      var blank = new Array(101).join(" "), pad = "";
      while (room > 100) { pad += blank + NL; room -= 101; }
      return out.join(NL) + NL + pad + (room > 0 ? new Array(room).join(" ") + NL : "") + "<?xpacket end=\"" + (options & Const.SERIALIZE_READ_ONLY_PACKET ? "r" : "w") + "\"?>";
    },
    serializeToArray: function (options, padding, indent, newline, base) {
      var bytes = unescape(encodeURIComponent(this.serialize(options, padding, indent, newline, base))), out = [];
      for (var i = 0; i < bytes.length; i++) out.push(bytes.charCodeAt(i));
      return out;
    }
  };

  // Everything below a place, in order.
  function XMPIterator(meta, options, uri, path) {
    options = Number(options) || 0;
    var list = [], below = options & Const.ITERATOR_JUST_CHILDREN, leaves = options & Const.ITERATOR_JUST_LEAFNODES;
    function visit(node, of, at, deep) {
      var children = node.kids.length || !(options & Const.ITERATOR_OMIT_QUALIFIERS) && node.about.length;
      if (deep > 0 && (!leaves || !children)) {
        var p = new XMPProperty(node, of, options & Const.ITERATOR_JUST_LEAFNAMES ? at.replace(/^.*\//, "") : at);
        p._deep = deep;
        list.push(p);
      }
      if (below && deep > 0) return;
      if (!(options & Const.ITERATOR_OMIT_QUALIFIERS))
        for (var i = 0; i < node.about.length; i++) visit(node.about[i], of, at + "/?" + node.about[i].name, deep + 1);
      for (i = 0; i < node.kids.length; i++) visit(node.kids[i], of, node.options & ARRAY ? at + "[" + (i + 1) + "]" : at + (at ? "/" : "") + node.kids[i].name, deep + 1);
    }
    if (uri && path) {
      var node = walk(meta, uri, path);
      if (node) visit(node, String(uri), shown(uri, path), 0);
    } else for (var s = 0; s < meta._all.length; s++) if (!uri || meta._all[s].uri === uri) {
      var schema = new Node("", "", 0);
      schema.kids = meta._all[s].kids;
      if (!uri && !leaves) {
        var p = new XMPProperty(new Node("", ""), meta._all[s].uri, "");
        p.options = SCHEMA; p._deep = 0;
        list.push(p);
      }
      if (uri || !below) visit(schema, meta._all[s].uri, "", 0);
    }
    var next = 0, last = null;
    this.next = function () { last = next < list.length ? list[next++] : null; return last; };
    this.skipSubtree = function () { while (last && next < list.length && list[next]._deep > last._deep) next++; };
    this.skipSiblings = function () { while (last && next < list.length && list[next]._deep >= last._deep) next++; };
  }

  // A date as the packet has it (ISO 8601), with the place it is of.
  function XMPDateTime(from) {
    if (!(this instanceof XMPDateTime)) return new XMPDateTime(from);
    var d = from instanceof Date ? from : null, zone, m;
    this.nanosecond = 0;
    if (typeof from === "string" && (m = /^(-?\d{4})(?:-(\d\d)(?:-(\d\d))?)?(?:T(\d\d):(\d\d)(?::(\d\d)(?:\.(\d+))?)?)?(Z|[+-]\d\d:?\d\d)?$/.exec(from)) !== null) {
      this.year = Number(m[1]); this.month = Number(m[2] || 1); this.day = Number(m[3] || 1);
      this.hour = Number(m[4] || 0); this.minute = Number(m[5] || 0); this.second = Number(m[6] || 0);
      this.nanosecond = m[7] ? Number((m[7] + "000000000").slice(0, 9)) : 0;
      zone = !m[8] ? null : m[8] === "Z" ? 0 : (m[8].charAt(0) === "-" ? -1 : 1) * (Number(m[8].slice(1, 3)) * 60 + Number(m[8].slice(-2)));
    } else {
      if (typeof from === "string") throw XMPError("Invalid date string");
      d = d || new Date();
      this.year = d.getFullYear(); this.month = d.getMonth() + 1; this.day = d.getDate();
      this.hour = d.getHours(); this.minute = d.getMinutes(); this.second = d.getSeconds();
      this.nanosecond = d.getMilliseconds() * 1000000;
      zone = -d.getTimezoneOffset();
    }
    this._none = zone === null;
    zone = zone || 0;
    this.tzSign = zone > 0 ? 1 : zone < 0 ? -1 : 0;
    this.tzHour = Math.floor(Math.abs(zone) / 60);
    this.tzMinute = Math.abs(zone) % 60;
  }
  function two(n) { return (n < 10 ? "0" : "") + n; }
  XMPDateTime.prototype = {
    constructor: XMPDateTime,
    _zone: function () { return this.tzSign * (this.tzHour * 60 + this.tzMinute); },
    _utc: function () { return Date.UTC(this.year, this.month - 1, this.day, this.hour, this.minute, this.second, Math.floor(this.nanosecond / 1000000)) - this._zone() * 60000; },
    getDate: function () { return new Date(this._utc()); },
    compareTo: function (other) { var a = this._utc(), b = other._utc(); return a < b ? -1 : a > b ? 1 : 0; },
    setLocalTimeZone: function () { this._none = false; this._from(-new Date().getTimezoneOffset()); },
    _from: function (zone) { this.tzSign = zone > 0 ? 1 : zone < 0 ? -1 : 0; this.tzHour = Math.floor(Math.abs(zone) / 60); this.tzMinute = Math.abs(zone) % 60; },
    _shift: function (zone) {
      var d = new Date(this._utc() + zone * 60000);
      this.year = d.getUTCFullYear(); this.month = d.getUTCMonth() + 1; this.day = d.getUTCDate();
      this.hour = d.getUTCHours(); this.minute = d.getUTCMinutes(); this.second = d.getUTCSeconds();
      this._from(zone);
    },
    convertToUTCTime: function () { this._shift(0); },
    convertToLocalTime: function () { this._shift(-this.getDate().getTimezoneOffset()); },
    toString: function () {
      var part = this.nanosecond ? "." + ("000000000" + this.nanosecond).slice(-9).replace(/0+$/, "") : "";
      var zone = this._none ? "" : this.tzSign === 0 ? "Z" : (this.tzSign > 0 ? "+" : "-") + two(this.tzHour) + ":" + two(this.tzMinute);
      return ("000" + this.year).slice(-4) + "-" + two(this.month) + "-" + two(this.day) + "T" + two(this.hour) + ":" + two(this.minute) + ":" + two(this.second) + part + zone;
    }
  };

  var XMPUtils = {
    composeArrayItemPath: function (uri, path, index) { return item(shown(uri, path), index); },
    composeStructFieldPath: function (uri, path, of, name) { return shown(uri, path) + field(of, name); },
    composeQualifierPath: function (uri, path, of, name) { return shown(uri, path) + qualifier(of, name); },
    composeLangSelector: function (uri, path, lang) { return shown(uri, path) + "[?xml:lang=\"" + lang + "\"]"; },
    composeFieldSelector: function (uri, path, of, name, value) { return shown(uri, path) + "[" + field(of, name).slice(1) + "=\"" + value + "\"]"; },
    catenateArrayItems: function (meta, uri, path, separator, quotes) {
      separator = separator || "; ";
      quotes = quotes || "\"";
      for (var i = 1, out = []; i <= meta.countArrayItems(uri, path); i++) {
        var s = String(meta.getArrayItem(uri, path, i));
        out.push(/[;,]|^\s|\s$/.test(s) ? quotes + s + quotes : s);
      }
      return out.join(separator);
    },
    separateArrayItems: function (meta, uri, path, options, joined) {
      if (!meta.doesPropertyExist(uri, path)) meta.setProperty(uri, path, null, (Number(options) & ~1) || ARRAY);
      var parts = String(joined).match(/"[^"]*"|[^;,]+/g) || [];
      for (var i = 0; i < parts.length; i++) {
        var s = parts[i].replace(/^\s+|\s+$/g, "").replace(/^"([\s\S]*)"$/, "$1");
        if (s) meta.appendArrayItem(uri, path, s);
      }
    },
    duplicateSubtree: function (from, to, uri, path, toUri, toPath) {
      var node = walk(from, uri, path), made = walk(to, toUri || uri, toPath || path, true);
      if (!node) return;
      function copy(a, b) {
        b.value = a.value; b.options = a.options; b.kids = []; b.about = [];
        for (var i = 0; i < a.kids.length; i++) b.kids.push(copy(a.kids[i], new Node(a.kids[i].name)));
        for (i = 0; i < a.about.length; i++) b.about.push(copy(a.about[i], new Node(a.about[i].name)));
        return b;
      }
      copy(node, made);
    },
    appendProperties: function (from, to, options) {
      for (var s = 0; s < from._all.length; s++) for (var i = 0; i < from._all[s].kids.length; i++) {
        var node = from._all[s].kids[i], uri = from._all[s].uri, there = to.doesPropertyExist(uri, node.name);
        if (node.value === "" && !node.kids.length && options & Const.APPEND_DELETE_EMPTY_VALUES) to.deleteProperty(uri, node.name);
        else if (!there || options & Const.APPEND_REPLACE_OLD_VALUES) XMPUtils.duplicateSubtree(from, to, uri, node.name);
      }
    },
    removeProperties: function (meta, uri, path) {
      if (uri && path) removed(meta, uri, path);
      else for (var s = meta._all.length - 1; s >= 0; s--) if (!uri || meta._all[s].uri === uri) meta._all.splice(s, 1);
    }
  };

  // What media files have of it: BAE does not read that yet.
  function XMPFile(path) { throw XMPError(new File(path).exists ? "BAE does not read the XMP of other files yet" : "OpenFile returned false"); }
  XMPFile.getFormatInfo = function () { return 0; };

  g.XMPConst = Const;
  g.XMPMeta = XMPMeta;
  g.XMPProperty = XMPProperty;
  g.XMPIterator = XMPIterator;
  g.XMPDateTime = XMPDateTime;
  g.XMPUtils = XMPUtils;
  g.XMPFile = XMPFile;
})(typeof globalThis !== "undefined" ? globalThis : this);
