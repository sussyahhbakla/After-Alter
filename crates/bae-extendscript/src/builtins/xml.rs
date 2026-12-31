//! ExtendScript's XML objects (ECMA-357, E4X): `new XML(text)`, literals, `x.name`,
//! `x.@name`, `x..name`, `x.(condition)` and their methods. One kind of object stands for a
//! node and for a list of them, as in ExtendScript.
//!
//! An XML object has no prototype and no properties of its own, so every access to it ends
//! where the engine has found nothing ([`crate::vm::Vm::extra_property`] and the like), and
//! nothing else is slower for it.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::R;
use crate::heap::*;
use crate::vm::{ErrorKind, NativeCall, Vm};

/// Names scripts cannot write: what the parser makes of the operators.
pub const BELOW: &str = "\u{1}xml.below";
pub const OF_NAMESPACE: &str = "\u{1}xml.namespace";
pub const FILTER: &str = "\u{1}xml.filter";
pub const MADE: &str = "\u{1}xml.made";
pub const TEXT: &str = "\u{1}xml.text";
pub const ATTRIBUTE: &str = "\u{1}xml.attribute";
/// What a filter's condition is asked of (`@id` in it is this one's).
pub const ITEM: &str = "\u{1}xml.item";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sort {
    Element,
    Attribute,
    Text,
    Comment,
    Instruction,
}

#[derive(Debug)]
pub struct Data {
    sort: Sort,
    prefix: String,
    name: String,
    uri: String,
    /// The text of what is no element.
    value: String,
    attributes: Vec<Node>,
    children: Vec<Node>,
    /// The namespaces it declares.
    spaces: Vec<(String, String)>,
    parent: Weak<RefCell<Data>>,
}

pub type Node = Rc<RefCell<Data>>;

/// What an XML object stands for.
#[derive(Debug, Default)]
pub struct Xml {
    pub nodes: Vec<Node>,
    /// What it was asked for by, and of whom: a value given to an empty list goes there, and
    /// a call of it is the method of that name.
    asked: Option<(Option<Node>, String)>,
    /// `new XMLList()`, or what an access gave.
    list: bool,
}

fn data(sort: Sort) -> Data {
    Data {
        sort,
        prefix: String::new(),
        name: String::new(),
        uri: String::new(),
        value: String::new(),
        attributes: Vec::new(),
        children: Vec::new(),
        spaces: Vec::new(),
        parent: Weak::new(),
    }
}

fn text_node(value: &str) -> Node {
    let mut d = data(Sort::Text);
    d.value = value.into();
    Rc::new(RefCell::new(d))
}

fn attribute(name: &str, value: &str) -> Node {
    let mut d = data(Sort::Attribute);
    let (prefix, local) = name.split_once(':').unwrap_or(("", name));
    (d.prefix, d.name, d.value) = (prefix.into(), local.into(), value.into());
    Rc::new(RefCell::new(d))
}

fn element(name: &str) -> Node {
    let mut d = data(Sort::Element);
    let (prefix, local) = name.split_once(':').unwrap_or(("", name));
    (d.prefix, d.name) = (prefix.into(), local.into());
    Rc::new(RefCell::new(d))
}

fn adopt(parent: &Node, child: &Node) {
    child.borrow_mut().parent = Rc::downgrade(parent);
}

fn is_element(n: &Node) -> bool {
    n.borrow().sort == Sort::Element
}

/// A copy without a parent.
fn copy(n: &Node) -> Node {
    let d = n.borrow();
    let made = Rc::new(RefCell::new(Data {
        sort: d.sort,
        prefix: d.prefix.clone(),
        name: d.name.clone(),
        uri: d.uri.clone(),
        value: d.value.clone(),
        attributes: d.attributes.iter().map(copy).collect(),
        children: d.children.iter().map(copy).collect(),
        spaces: d.spaces.clone(),
        parent: Weak::new(),
    }));
    let m = made.borrow();
    m.attributes
        .iter()
        .chain(&m.children)
        .for_each(|c| adopt(&made, c));
    drop(m);
    made
}

/// The namespace `prefix` stands for at `n`.
fn space_of(n: &Node, prefix: &str) -> Option<String> {
    let mut at = Some(n.clone());
    while let Some(n) = at {
        let d = n.borrow();
        if let Some((_, uri)) = d.spaces.iter().find(|(p, _)| p == prefix) {
            return Some(uri.clone());
        }
        let up = d.parent.upgrade();
        drop(d);
        at = up;
    }
    (prefix == "xml").then(|| "http://www.w3.org/XML/1998/namespace".into())
}

// ---------------------------------------------------------------- reading

/// The nodes in `text`: elements next to each other, or text. An XML declaration and the like
/// before them are none.
fn read(text: &str) -> Result<Vec<Node>, String> {
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    loop {
        // (A document type can have a list in brackets.)
        let list = rest.find('[').is_some_and(|b| Some(b) < rest.find('>'));
        let end = match rest {
            _ if rest.starts_with("<?") => "?>",
            _ if rest.starts_with("<!--") => "-->",
            _ if rest.starts_with("<!D") && list => "]>",
            _ if rest.starts_with("<!D") => ">",
            _ => break,
        };
        let at = rest.find(end).ok_or("XML: unterminated markup")?;
        rest = rest[at + end.len()..].trim_start();
    }
    let whole = format!("<x>{rest}</x>");
    let document = roxmltree::Document::parse(&whole).map_err(|e| format!("XML: {e}"))?;
    children_of(document.root_element(), &whole, 0)
}

/// `source`: the document's text, which has the names with their prefixes.
fn children_of(
    from: roxmltree::Node<'_, '_>,
    source: &str,
    depth: usize,
) -> Result<Vec<Node>, String> {
    if depth > 500 {
        return Err("XML: nested too deeply".into());
    }
    let written = |at: usize| {
        let end = |c: char| c.is_whitespace() || "=/>".contains(c);
        source[at..].split(end).next().unwrap_or_default()
    };
    let mut out = Vec::new();
    for child in from.children() {
        if let Some(text) = child.text().filter(|_| child.is_text()) {
            // White space between elements is no text (`XML.ignoreWhitespace`).
            if !text.trim().is_empty() {
                out.push(text_node(text.trim()));
            }
        } else if child.is_element() {
            let node = element(written(child.range().start + 1));
            let children = children_of(child, source, depth + 1)?;
            let attributes = child.attributes().map(|a| {
                let made = attribute(written(a.range().start), a.value());
                made.borrow_mut().uri = a.namespace().unwrap_or_default().into();
                made
            });
            let mut d = node.borrow_mut();
            d.uri = child.tag_name().namespace().unwrap_or_default().into();
            d.spaces = child
                .namespaces()
                .filter(|n| n.name() != Some("xml") && !from.namespaces().any(|m| m == *n))
                .map(|n| (n.name().unwrap_or_default().into(), n.uri().into()))
                .collect();
            d.attributes = attributes.collect();
            d.children = children;
            let below = d.attributes.iter().chain(&d.children);
            below.for_each(|c| adopt(&node, c));
            drop(d);
            out.push(node);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- writing

fn full(d: &Data) -> String {
    match d.prefix.is_empty() {
        true => d.name.clone(),
        false => format!("{}:{}", d.prefix, d.name),
    }
}

fn escaped(s: &str, in_quotes: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' if !in_quotes => out.push_str("&gt;"),
            '"' if in_quotes => out.push_str("&quot;"),
            '\n' if in_quotes => out.push_str("&#xA;"),
            '\r' if in_quotes => out.push_str("&#xD;"),
            '\t' if in_quotes => out.push_str("&#x9;"),
            c => out.push(c),
        }
    }
    out
}

/// `toXMLString`: two spaces for each level, one element a line.
fn write(n: &Node, level: usize, out: &mut String) {
    let d = n.borrow();
    let indent = "  ".repeat(level);
    match d.sort {
        Sort::Text => {
            out.push_str(&indent);
            out.push_str(&escaped(&d.value, false));
        }
        Sort::Attribute => out.push_str(&escaped(&d.value, true)),
        Sort::Comment => out.push_str(&format!("{indent}<!--{}-->", d.value)),
        Sort::Instruction => out.push_str(&format!("{indent}<?{} {}?>", d.name, d.value)),
        Sort::Element => {
            let name = full(&d);
            out.push_str(&format!("{indent}<{name}"));
            for (prefix, uri) in &d.spaces {
                let colon = if prefix.is_empty() { "" } else { ":" };
                out.push_str(&format!(" xmlns{colon}{prefix}=\"{}\"", escaped(uri, true)));
            }
            for a in &d.attributes {
                let a = a.borrow();
                out.push_str(&format!(" {}=\"{}\"", full(&a), escaped(&a.value, true)));
            }
            if d.children.is_empty() {
                out.push_str("/>");
                return;
            }
            out.push('>');
            if let [only] = &d.children[..]
                && only.borrow().sort == Sort::Text
            {
                out.push_str(&escaped(&only.borrow().value, false));
            } else {
                for c in &d.children {
                    out.push('\n');
                    write(c, level + 1, out);
                }
                out.push('\n');
                out.push_str(&indent);
            }
            out.push_str(&format!("</{name}>"));
        }
    }
}

fn markup(nodes: &[Node]) -> String {
    let mut out = String::new();
    for (i, n) in nodes.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        write(n, 0, &mut out);
    }
    out
}

/// Whether nothing but text is in it.
fn is_simple(nodes: &[Node]) -> bool {
    nodes.iter().all(|n| {
        let d = n.borrow();
        d.sort != Sort::Element || !d.children.iter().any(is_element)
    })
}

fn plain(n: &Node, out: &mut String) {
    let d = n.borrow();
    match d.sort {
        Sort::Text | Sort::Attribute => out.push_str(&d.value),
        Sort::Element => d.children.iter().for_each(|c| plain(c, out)),
        _ => {}
    }
}

/// `toString`: the text of what has only text, else as written.
pub fn text(x: &Xml) -> String {
    if x.nodes.len() > 1 && x.nodes.iter().any(is_element) || !is_simple(&x.nodes) {
        return markup(&x.nodes);
    }
    let mut out = String::new();
    x.nodes.iter().for_each(|n| plain(n, &mut out));
    out
}

// ---------------------------------------------------------------- asking

/// What a name in `x.name` or `x.@name` means.
struct Wanted<'a> {
    attribute: bool,
    /// `None`: any.
    name: Option<&'a str>,
    /// `None`: any.
    uri: Option<String>,
}

impl<'a> Wanted<'a> {
    fn new(name: &'a str) -> Self {
        let (attribute, name) = match name.strip_prefix('@') {
            Some(name) => (true, name),
            None => (false, name),
        };
        Self {
            attribute,
            name: (name != "*").then_some(name),
            uri: None,
        }
    }

    fn is(&self, d: &Data) -> bool {
        let named = self
            .name
            .is_none_or(|n| n == d.name || n.contains(':') && n == full(d));
        named && self.uri.as_ref().is_none_or(|u| *u == d.uri)
    }

    fn of(&self, n: &Node, out: &mut Vec<Node>) {
        let d = n.borrow();
        let from = if self.attribute {
            &d.attributes
        } else {
            &d.children
        };
        let any = !self.attribute && self.name.is_none() && self.uri.is_none();
        let fits = |c: &&Node| any || (self.attribute || is_element(c)) && self.is(&c.borrow());
        out.extend(from.iter().filter(fits).cloned());
    }

    fn below(&self, n: &Node, out: &mut Vec<Node>) {
        if self.attribute {
            self.of(n, out);
        }
        for c in &n.borrow().children {
            if !self.attribute && (self.name.is_none() || is_element(c) && self.is(&c.borrow())) {
                out.push(c.clone());
            }
            self.below(c, out);
        }
    }
}

pub fn object(vm: &mut Vm, x: Xml) -> Value {
    let kind = Kind::Xml(Rc::new(x));
    Value::Object(vm.heap.alloc(Object::new(None, Class::Object, kind)))
}

fn list(vm: &mut Vm, nodes: Vec<Node>, asked: Option<(Option<Node>, String)>) -> Value {
    object(
        vm,
        Xml {
            nodes,
            asked,
            list: true,
        },
    )
}

pub fn of(vm: &Vm, v: &Value) -> Option<Rc<Xml>> {
    let Value::Object(o) = v else { return None };
    match &vm.heap.get(*o).kind {
        Kind::Xml(x) => Some(x.clone()),
        _ => None,
    }
}

/// `x[key]`: the node of that number, or its elements or attributes of that name.
pub fn get(vm: &mut Vm, x: &Rc<Xml>, key: Key) -> Value {
    if let Key::Index(i) = key {
        return match x.nodes.get(i as usize) {
            Some(n) => list(vm, vec![n.clone()], None),
            None => Value::Undefined,
        };
    }
    let name = key_text(vm, key);
    let mut nodes = Vec::new();
    let wanted = Wanted::new(&name);
    x.nodes.iter().for_each(|n| wanted.of(n, &mut nodes));
    // (Of a list of several nothing new can be added to.)
    let one = match &x.nodes[..] {
        [one] => Some(one.clone()),
        _ => None,
    };
    list(vm, nodes, Some((one, name)))
}

fn key_text(vm: &Vm, key: Key) -> String {
    vm.primitive_text(&vm.key_value(key))
}

pub fn has(vm: &Vm, x: &Xml, key: Key) -> bool {
    if let Key::Index(i) = key {
        return (i as usize) < x.nodes.len();
    }
    let name = key_text(vm, key);
    let mut nodes = Vec::new();
    x.nodes
        .iter()
        .for_each(|n| Wanted::new(&name).of(n, &mut nodes));
    !nodes.is_empty()
}

/// The nodes a value is as content: XML itself (copied when it is somewhere already), else
/// a text.
fn content(vm: &mut Vm, v: &Value) -> Result<Vec<Node>, Value> {
    if let Some(x) = of(vm, v) {
        let free = |n: &Node| match n.borrow().parent.upgrade() {
            Some(_) => copy(n),
            None => n.clone(),
        };
        return Ok(x.nodes.iter().map(free).collect());
    }
    let text = vm.to_str(v)?.to_rust();
    Ok(match text.is_empty() {
        true => Vec::new(),
        false => vec![text_node(&text)],
    })
}

/// Text and attributes given as content are their text.
fn as_children(nodes: Vec<Node>) -> Vec<Node> {
    let plain = |n: Node| match n.borrow().sort {
        Sort::Attribute => text_node(&n.borrow().value),
        _ => n.clone(),
    };
    nodes.into_iter().map(plain).collect()
}

fn set_children(n: &Node, children: Vec<Node>) {
    let children = as_children(children);
    children.iter().for_each(|c| adopt(n, c));
    n.borrow_mut().children = children;
}

fn place(n: &Node) -> Option<(Node, usize)> {
    let parent = n.borrow().parent.upgrade()?;
    let at = parent
        .borrow()
        .children
        .iter()
        .position(|c| Rc::ptr_eq(c, n))?;
    Some((parent, at))
}

/// Puts `new` where `n` is.
fn replace(n: &Node, new: Vec<Node>) {
    if let Some((parent, at)) = place(n) {
        let new = as_children(new);
        new.iter().for_each(|c| adopt(&parent, c));
        parent.borrow_mut().children.splice(at..=at, new);
        n.borrow_mut().parent = Weak::new();
    }
}

/// `x[key] = v`.
pub fn put(vm: &mut Vm, x: &Rc<Xml>, key: Key, v: &Value) -> Result<(), Value> {
    if let Key::Index(i) = key {
        let Some(n) = x.nodes.get(i as usize).cloned() else {
            // One more behind the last of a list.
            let last = x.nodes.last().and_then(place);
            let new = made(vm, x.asked.as_ref().map(|(_, name)| name.as_str()), v)?;
            match (last, &x.asked) {
                (Some((parent, at)), _) => {
                    new.iter().for_each(|c| adopt(&parent, c));
                    parent.borrow_mut().children.splice(at + 1..at + 1, new);
                }
                (None, Some((Some(parent), _))) => {
                    new.iter().for_each(|c| adopt(parent, c));
                    parent.borrow_mut().children.extend(new);
                }
                _ => {}
            }
            return Ok(());
        };
        return assign(vm, &n, v);
    }
    let name = key_text(vm, key);
    let [one] = &x.nodes[..] else {
        return vm.throw(ErrorKind::Type, "XML: a value cannot be given to a list");
    };
    if let Some(attribute_name) = name.strip_prefix('@') {
        let value = vm.to_str(v)?.to_rust();
        let mut there = Vec::new();
        Wanted::new(&name).of(one, &mut there);
        match there.first() {
            Some(a) => a.borrow_mut().value = value,
            None => {
                let a = attribute(attribute_name, &value);
                adopt(one, &a);
                one.borrow_mut().attributes.push(a);
            }
        }
        return Ok(());
    }
    let mut there = Vec::new();
    Wanted::new(&name).of(one, &mut there);
    if let Some((first, others)) = there.split_first() {
        for other in others {
            remove(other);
        }
        return assign(vm, first, v);
    }
    let new = made(vm, Some(&name), v)?;
    new.iter().for_each(|c| adopt(one, c));
    one.borrow_mut().children.extend(new);
    Ok(())
}

/// The elements `v` is as `name`: itself when it is elements, else one of that name around it.
fn made(vm: &mut Vm, name: Option<&str>, v: &Value) -> Result<Vec<Node>, Value> {
    let nodes = content(vm, v)?;
    let name = name.filter(|n| *n != "*" && !n.starts_with('@'));
    match name {
        Some(name) if nodes.iter().all(|n| !is_element(n)) => {
            let e = element(name);
            set_children(&e, nodes);
            Ok(vec![e])
        }
        _ => Ok(as_children(nodes)),
    }
}

/// `v` in the place of `n`: elements instead of it, a text in it.
fn assign(vm: &mut Vm, n: &Node, v: &Value) -> Result<(), Value> {
    let nodes = content(vm, v)?;
    let sort = n.borrow().sort;
    if sort != Sort::Element {
        let mut value = String::new();
        nodes.iter().for_each(|c| plain(c, &mut value));
        n.borrow_mut().value = value;
    } else if nodes.iter().any(is_element) {
        replace(n, nodes);
    } else {
        set_children(n, nodes);
    }
    Ok(())
}

fn remove(n: &Node) {
    let parent = n.borrow().parent.upgrade();
    if let Some(p) = parent {
        let mut d = p.borrow_mut();
        d.children.retain(|c| !Rc::ptr_eq(c, n));
        d.attributes.retain(|c| !Rc::ptr_eq(c, n));
    }
    n.borrow_mut().parent = Weak::new();
}

/// `delete x[key]`.
pub fn delete(vm: &Vm, x: &Xml, key: Key) -> bool {
    let mut gone = Vec::new();
    match key {
        Key::Index(i) => gone.extend(x.nodes.get(i as usize).cloned()),
        _ => {
            let name = key_text(vm, key);
            x.nodes
                .iter()
                .for_each(|n| Wanted::new(&name).of(n, &mut gone));
        }
    }
    gone.iter().for_each(remove);
    true
}

pub fn add(vm: &mut Vm, a: &Xml, b: &Xml) -> Value {
    let nodes = a.nodes.iter().chain(&b.nodes).cloned().collect();
    list(vm, nodes, None)
}

fn same(a: &Node, b: &Node) -> bool {
    if Rc::ptr_eq(a, b) {
        return true;
    }
    let (a, b) = (a.borrow(), b.borrow());
    let all =
        |a: &[Node], b: &[Node]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b));
    let has = |n: &Node| b.attributes.iter().any(|m| same(n, m));
    a.sort == b.sort
        && a.name == b.name
        && a.uri == b.uri
        && a.value == b.value
        && a.attributes.len() == b.attributes.len()
        && a.attributes.iter().all(has)
        && all(&a.children, &b.children)
}

pub fn equal(a: &Xml, b: &Xml) -> bool {
    a.nodes.len() == b.nodes.len() && a.nodes.iter().zip(&b.nodes).all(|(a, b)| same(a, b))
        || is_simple(&a.nodes) && is_simple(&b.nodes) && text(a) == text(b)
}

// ---------------------------------------------------------------- making

fn parsed(vm: &mut Vm, source: &str) -> Result<Vec<Node>, Value> {
    match read(source) {
        Ok(nodes) => Ok(nodes),
        Err(e) => vm.throw(ErrorKind::Syntax, &e),
    }
}

/// `XML(v)`: of a text without an element, that text.
fn xml(vm: &mut Vm, v: &Value, fresh: bool) -> R {
    if let Some(x) = of(vm, v) {
        if !fresh {
            return Ok(v.clone());
        }
        let nodes = x.nodes.iter().map(copy).collect();
        return Ok(object(
            vm,
            Xml {
                nodes,
                ..Xml::default()
            },
        ));
    }
    let source = match v {
        Value::Undefined | Value::Hole | Value::Null => String::new(),
        v => vm.to_str(v)?.to_rust(),
    };
    let nodes = parsed(vm, &source)?;
    let elements: Vec<Node> = nodes.iter().filter(|n| is_element(n)).cloned().collect();
    let nodes = match elements.len() {
        0 if nodes.is_empty() => vec![text_node("")],
        0 => nodes,
        1 => elements,
        _ => return vm.throw(ErrorKind::Type, "XML: more than one element at the top"),
    };
    Ok(object(
        vm,
        Xml {
            nodes,
            ..Xml::default()
        },
    ))
}

fn xml_list(vm: &mut Vm, v: &Value) -> R {
    if let Some(x) = of(vm, v) {
        return Ok(list(vm, x.nodes.clone(), None));
    }
    let source = match v {
        Value::Undefined | Value::Hole | Value::Null => String::new(),
        v => vm.to_str(v)?.to_rust(),
    };
    let nodes = parsed(vm, &source)?;
    Ok(list(vm, nodes, None))
}

fn string(text: &str) -> Value {
    Value::String(JsString::of(text))
}

/// Calls the method an XML object was asked for by (`x.children` is what is called that in
/// it; `x.children()` this). `None`: there is none.
pub fn call(vm: &mut Vm, callee: &Xml, this: &Value, args: &[Value]) -> Option<R> {
    let (_, name) = callee.asked.as_ref()?;
    let x = of(vm, this)?;
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
    let named = |vm: &mut Vm, i: usize| match args.get(i) {
        None | Some(Value::Undefined) => Ok("*".to_owned()),
        Some(v) => vm.to_str(v).map(|s| s.to_rust()),
    };
    let one = x.nodes.first().cloned();
    let gather = |vm: &mut Vm, wanted: &Wanted<'_>| {
        let mut nodes = Vec::new();
        x.nodes.iter().for_each(|n| wanted.of(n, &mut nodes));
        list(vm, nodes, None)
    };
    let sorted = |vm: &mut Vm, sort: Sort| {
        let children = x.nodes.iter().flat_map(|n| n.borrow().children.clone());
        let nodes = children.filter(|c| c.borrow().sort == sort).collect();
        list(vm, nodes, None)
    };
    let inserted = |vm: &mut Vm, at: usize, v: &Value| -> R {
        let Some(n) = one.clone().filter(is_element) else {
            return Ok(this.clone());
        };
        let new = as_children(content(vm, v)?);
        new.iter().for_each(|c| adopt(&n, c));
        let mut d = n.borrow_mut();
        let at = at.min(d.children.len());
        d.children.splice(at..at, new);
        drop(d);
        Ok(this.clone())
    };
    let beside = |vm: &mut Vm, after: bool| -> Option<usize> {
        let children = one.as_ref().map(|n| n.borrow().children.clone());
        let at = match of(vm, &arg(0)).and_then(|x| x.nodes.first().cloned()) {
            Some(r) => children?.iter().position(|c| Rc::ptr_eq(c, &r))? + usize::from(after),
            None if after => 0,
            None => children?.len(),
        };
        Some(at)
    };
    Some((|| -> R {
        Ok(match name.as_str() {
            "length" => Value::Number(x.nodes.len() as f64),
            "toString" => string(&text(&x)),
            "valueOf" => this.clone(),
            "toXMLString" | "toSource" => string(&markup(&x.nodes)),
            "name" => match &one {
                Some(n) if n.borrow().sort != Sort::Text => string(&full(&n.borrow())),
                _ => Value::Null,
            },
            "localName" => match &one {
                Some(n) if n.borrow().sort != Sort::Text => string(&n.borrow().name),
                _ => Value::Null,
            },
            "namespace" => {
                let uri = one.as_ref().map(|n| match args.first() {
                    None => n.borrow().uri.clone(),
                    Some(v) => space_of(n, &vm.primitive_text(v)).unwrap_or_default(),
                });
                string(&uri.unwrap_or_default())
            }
            "nodeKind" => string(match one.as_ref().map(|n| n.borrow().sort) {
                Some(Sort::Element) => "element",
                Some(Sort::Attribute) => "attribute",
                Some(Sort::Comment) => "comment",
                Some(Sort::Instruction) => "processing-instruction",
                _ => "text",
            }),
            "children" => gather(vm, &Wanted::new("*")),
            "child" => match args.first() {
                Some(Value::Number(i)) => {
                    let at = *i as usize;
                    let of = x.nodes.iter();
                    let nodes = of.filter_map(|n| n.borrow().children.get(at).cloned());
                    let nodes = nodes.collect();
                    list(vm, nodes, None)
                }
                _ => {
                    let name = named(vm, 0)?;
                    gather(vm, &Wanted::new(&name))
                }
            },
            "elements" => {
                let name = named(vm, 0)?;
                let mut nodes = Vec::new();
                x.nodes
                    .iter()
                    .for_each(|n| Wanted::new(&name).of(n, &mut nodes));
                nodes.retain(is_element);
                list(vm, nodes, None)
            }
            "attribute" | "attributes" => {
                let name = format!("@{}", named(vm, 0)?.trim_start_matches('@'));
                gather(vm, &Wanted::new(&name))
            }
            "descendants" => {
                let name = named(vm, 0)?;
                let mut nodes = Vec::new();
                x.nodes
                    .iter()
                    .for_each(|n| Wanted::new(&name).below(n, &mut nodes));
                list(vm, nodes, None)
            }
            "text" => sorted(vm, Sort::Text),
            "comments" => sorted(vm, Sort::Comment),
            "processingInstructions" => sorted(vm, Sort::Instruction),
            "parent" => match one.as_ref().and_then(|n| n.borrow().parent.upgrade()) {
                Some(p) => list(vm, vec![p], None),
                None => Value::Undefined,
            },
            "childIndex" => Value::Number(match one.as_ref().and_then(place) {
                Some((_, at)) => at as f64,
                None => -1.0,
            }),
            "copy" => {
                let nodes = x.nodes.iter().map(copy).collect();
                object(
                    vm,
                    Xml {
                        nodes,
                        asked: None,
                        list: x.list,
                    },
                )
            }
            "appendChild" => inserted(vm, usize::MAX, &arg(0))?,
            "prependChild" => inserted(vm, 0, &arg(0))?,
            "insertChildBefore" | "insertChildAfter" => match beside(vm, name.ends_with("After")) {
                Some(at) => inserted(vm, at, &arg(1))?,
                None => Value::Undefined,
            },
            "setChildren" => {
                if let Some(n) = &one {
                    let new = content(vm, &arg(0))?;
                    set_children(n, new);
                }
                this.clone()
            }
            "replace" => {
                let new = content(vm, &arg(1))?;
                let mut there = Vec::new();
                if let (Some(n), Value::Number(i)) = (&one, arg(0)) {
                    there.extend(n.borrow().children.get(i as usize).cloned());
                } else if let Some(n) = &one {
                    let name = named(vm, 0)?;
                    Wanted::new(&name).of(n, &mut there);
                }
                if let Some((first, others)) = there.split_first() {
                    others.iter().for_each(remove);
                    replace(first, new);
                }
                this.clone()
            }
            "setName" | "setLocalName" => {
                let to = vm.to_str(&arg(0))?.to_rust();
                if let Some(n) = &one {
                    let (prefix, local) = to.split_once(':').unwrap_or(("", &to));
                    let mut d = n.borrow_mut();
                    if name == "setName" {
                        d.prefix = prefix.into();
                    }
                    d.name = local.into();
                }
                Value::Undefined
            }
            "addNamespace" | "setNamespace" | "removeNamespace" => {
                let uri = vm.to_str(&arg(args.len().saturating_sub(1)))?.to_rust();
                let prefix = match args.len() {
                    0 | 1 => String::new(),
                    _ => vm.to_str(&arg(0))?.to_rust(),
                };
                if let Some(n) = &one {
                    let mut d = n.borrow_mut();
                    d.spaces.retain(|(p, u)| *p != prefix && *u != uri);
                    if name != "removeNamespace" {
                        d.spaces.push((prefix.clone(), uri.clone()));
                    }
                    if name == "setNamespace" {
                        (d.prefix, d.uri) = (prefix, uri);
                    }
                }
                this.clone()
            }
            "hasSimpleContent" => Value::Bool(is_simple(&x.nodes)),
            "hasComplexContent" => Value::Bool(!is_simple(&x.nodes)),
            "contains" => {
                let v = arg(0);
                let is = match of(vm, &v) {
                    Some(y) => x.nodes.iter().any(|n| y.nodes.iter().any(|m| same(n, m))),
                    None => text(&x) == vm.to_str(&v)?.to_rust(),
                };
                Value::Bool(is)
            }
            "hasOwnProperty" | "propertyIsEnumerable" => {
                let key = vm.to_key(&arg(0))?;
                Value::Bool(has(vm, &x, key))
            }
            "normalize" => this.clone(),
            _ => {
                let what = format!("Function {name} is undefined");
                return vm.throw_numbered(ErrorKind::Reference, 24, &what);
            }
        })
    })())
}

fn below(vm: &mut Vm, c: &NativeCall) -> R {
    let name = vm.to_str(&c.arg(1))?.to_rust();
    let Some(x) = of(vm, &c.arg(0)) else {
        return vm.throw(ErrorKind::Type, "\"..\" needs an XML object");
    };
    let mut nodes = Vec::new();
    x.nodes
        .iter()
        .for_each(|n| Wanted::new(&name).below(n, &mut nodes));
    Ok(list(vm, nodes, None))
}

/// `x.space::name`; the space `*`: any.
fn of_namespace(vm: &mut Vm, c: &NativeCall) -> R {
    let (space, name) = (c.arg(1), vm.to_str(&c.arg(2))?.to_rust());
    let Some(x) = of(vm, &c.arg(0)) else {
        return vm.throw(ErrorKind::Type, "\"::\" needs an XML object");
    };
    let mut wanted = Wanted::new(&name);
    wanted.uri = match vm.to_str(&space)?.to_rust() {
        any if any == "*" => None,
        uri => Some(uri),
    };
    let mut nodes = Vec::new();
    x.nodes.iter().for_each(|n| wanted.of(n, &mut nodes));
    Ok(list(vm, nodes, None))
}

fn filter(vm: &mut Vm, c: &NativeCall) -> R {
    let Some(x) = of(vm, &c.arg(0)) else {
        return vm.throw(ErrorKind::Type, "\".(\" needs an XML object");
    };
    let mut nodes = Vec::new();
    for n in &x.nodes {
        let item = list(vm, vec![n.clone()], None);
        let is = vm.call(&c.arg(1), Value::Undefined, vec![item])?;
        if vm.to_boolean(&is) {
            nodes.push(n.clone());
        }
    }
    Ok(list(vm, nodes, None))
}

/// A literal: its pieces joined and read.
fn literal(vm: &mut Vm, c: &NativeCall) -> R {
    let mut source = String::new();
    for piece in &c.args {
        source.push_str(&vm.to_str(piece)?.to_rust());
    }
    let nodes = parsed(vm, &source)?;
    Ok(match nodes.len() {
        1 => object(
            vm,
            Xml {
                nodes,
                ..Xml::default()
            },
        ),
        _ => list(vm, nodes, None),
    })
}

/// `{value}` between tags: XML as it is, a text escaped.
fn as_text(vm: &mut Vm, c: &NativeCall) -> R {
    let v = c.arg(0);
    Ok(string(&match of(vm, &v) {
        Some(x) => markup(&x.nodes),
        None => escaped(&vm.to_str(&v)?.to_rust(), false),
    }))
}

/// `name={value}`: with the quotation marks.
fn as_attribute(vm: &mut Vm, c: &NativeCall) -> R {
    let v = c.arg(0);
    let value = match of(vm, &v) {
        Some(x) => text(&x),
        None => vm.to_str(&v)?.to_rust(),
    };
    Ok(string(&format!("\"{}\"", escaped(&value, true))))
}

pub fn install(vm: &mut Vm) {
    let g = vm.realm.global;
    let xml_ctor = vm.new_native("XML", 1, |vm, c| xml(vm, &c.arg(0), c.construct), true);
    let list_ctor = vm.new_native("XMLList", 1, |vm, c| xml_list(vm, &c.arg(0)), true);
    for (name, ctor) in [("XML", xml_ctor), ("XMLList", list_ctor)] {
        // (`x instanceof XML`: the engine knows these two.)
        let proto = vm.new_object();
        vm.define(
            ctor,
            "prototype",
            Value::Object(proto),
            DONT_ENUM | DONT_DELETE,
        );
        vm.define(g, name, Value::Object(ctor), DONT_ENUM);
    }
    vm.define(xml_ctor, "ignoreComments", Value::Bool(true), 0);
    vm.define(
        xml_ctor,
        "ignoreProcessingInstructions",
        Value::Bool(true),
        0,
    );
    vm.define(xml_ctor, "ignoreWhitespace", Value::Bool(true), 0);
    vm.define(xml_ctor, "prettyPrinting", Value::Bool(true), 0);
    vm.define(xml_ctor, "prettyIndent", Value::Number(2.0), 0);
    vm.realm.xml = [xml_ctor, list_ctor];
    let hidden: [(&str, crate::vm::NativeFn); 6] = [
        (BELOW, below),
        (OF_NAMESPACE, of_namespace),
        (FILTER, filter),
        (MADE, literal),
        (TEXT, as_text),
        (ATTRIBUTE, as_attribute),
    ];
    for (name, f) in hidden {
        let f = vm.new_native(name, 1, f, false);
        vm.define(
            g,
            name,
            Value::Object(f),
            DONT_ENUM | DONT_DELETE | READ_ONLY,
        );
    }
}
