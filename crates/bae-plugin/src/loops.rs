//! Whether the loops of a shader end, and after how many rounds at most.
//!
//! A shader that never ends takes the graphics card with it: Windows resets it after two seconds,
//! and other programs lose their pictures, too. So what others wrote is installed only if every
//! loop has a limit that can be worked out from its text. This is done on what naga made of it
//! (no words are looked for): a loop is taken if
//!
//! - it counts: a variable that every round changes by at least so much, always the same way;
//! - every round compares it with a limit, on the way to nowhere else, and leaves past that;
//! - the limit is known: a number, a parameter that has a range in the manifest, or whatever
//!   `min` and `clamp` leave of something unknown.
//!
//! What is known of a value is the range it is in ([`Range`]), wherever in the shader that is, so
//! the order of things does not matter. Everything that is not understood has no limit.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use bae_model::ColdSort as _;
use naga::valid::{FunctionInfo, ModuleInfo};
use naga::{
    BinaryOperator as Op, Block, Expression, Function, Handle, Literal, MathFunction, Module,
    Scalar, ScalarKind, Span, Statement, TypeInner, UnaryOperator,
};

/// Rounds of all loops together that one pixel (one invocation) may take in one pass. A
/// denoiser that compares patches of 7 × 7 in a window of 21 × 21 takes 22 thousand.
pub const MOST_ROUNDS: f64 = 65536.0;

/// How deep one question leads to others (a variable, what a function returns or is called with,
/// each inside the last). Past that nobody knows: the threads that draw have small stacks.
const DEEPEST: usize = 48;
/// How many expressions are looked at for one question about a loop, and for all of them. A
/// shader that is made to be looked at for ever is not: past that nobody knows, either.
const MOST_LOOKED: u32 = 60_000;
const MOST_LOOKED_OF_ALL: u32 = 400_000;

/// What is wrong with a loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// Nobody can say when it ends.
    Endless,
    /// It ends, after this many rounds with those of the loops in it.
    TooMany(f64),
}

/// Looks at everything `entry` can come to. How many rounds that are at most, or each loop that
/// is at fault and where it is. `parameter`: the range of a field of `params`.
pub fn check(
    module: &Module,
    info: &ModuleInfo,
    entry: &str,
    parameter: &dyn Fn(&str) -> Option<[f64; 2]>,
) -> Result<f64, Vec<(Span, Fault)>> {
    let Some(at) = module.entry_points.iter().position(|e| e.name == entry) else {
        return Ok(0.0);
    };
    let mut look = Look::new(module, info, parameter);
    let start = Place::Entry(at);
    let mut rounds = HashMap::new();
    // Whoever calls comes before what is called: then it is known with what. (naga has them the
    // other way round.)
    look.reach(start);
    for h in module
        .functions
        .iter()
        .map(|(h, _)| h)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let place = Place::Function(h);
        if look.reached.contains(&place) {
            look.reach(place);
        }
    }
    let mut places: Vec<Place> = look.reached.clone();
    places.cold_sort_by_key(|p| match p {
        Place::Entry(_) => (0, 0),
        Place::Function(h) => (1, usize::MAX - h.index()),
    });
    for place in &places {
        look.limits(*place, &look.function(*place).body, &mut Vec::new());
    }
    // And what is called comes before whoever calls it: then it is known how long that takes.
    for place in places.iter().rev() {
        let all = look.rounds(&look.function(*place).body, &rounds);
        rounds.insert(place.number(), all);
    }
    let all = rounds.get(&start.number()).copied().unwrap_or(0.0);
    if let (true, true, Some((_, span))) = (look.faults.is_empty(), all > MOST_ROUNDS, look.most) {
        look.faults.push((span, Fault::TooMany(all)));
    }
    match look.faults.is_empty() {
        true => Ok(all),
        false => Err(look.faults),
    }
}

/// A function of the module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Entry(usize),
    Function(Handle<Function>),
}

/// An expression or a variable of a function: [`Place::number`] and which it is there. (Maps by
/// numbers are the same ones, whatever the numbers are of.)
type Key = (usize, usize);

impl Place {
    /// (Of the entries only one is looked at.)
    fn number(self) -> usize {
        match self {
            Self::Entry(_) => 0,
            Self::Function(h) => 1 + h.index(),
        }
    }

    fn key<T>(self, h: Handle<T>) -> Key {
        (self.number(), h.index())
    }
}

/// Where a value is, ends included. Of a vector: where all of its components are.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Range {
    lo: f64,
    hi: f64,
    /// It could be no number at all.
    nan: bool,
}

impl Range {
    const ANY: Self = Self {
        lo: f64::NEG_INFINITY,
        hi: f64::INFINITY,
        nan: true,
    };

    fn new(lo: f64, hi: f64) -> Self {
        match lo <= hi {
            true => Self { lo, hi, nan: false },
            false => Self::ANY,
        }
    }

    fn exactly(x: f64) -> Self {
        Self::new(x, x)
    }

    fn with(self, other: Self) -> Self {
        Self {
            lo: self.lo.min(other.lo),
            hi: self.hi.max(other.hi),
            nan: self.nan || other.nan,
        }
    }

    fn or_nan(self, nan: bool) -> Self {
        Self {
            nan: self.nan || nan,
            ..self
        }
    }

    fn is_finite(self) -> bool {
        self.lo.is_finite() && self.hi.is_finite() && !self.nan
    }
}

/// All values of a whole number, or of none.
fn all_of(scalar: Option<Scalar>) -> Range {
    match scalar {
        Some(Scalar { kind, width: 4 }) => match kind {
            ScalarKind::Sint => Range::new(f64::from(i32::MIN), f64::from(i32::MAX)),
            ScalarKind::Uint => Range::new(0.0, f64::from(u32::MAX)),
            _ => Range::ANY,
        },
        _ => Range::ANY,
    }
}

fn is_whole(scalar: Option<Scalar>) -> bool {
    scalar.is_some_and(|s| matches!(s.kind, ScalarKind::Sint | ScalarKind::Uint))
}

/// `range` if its type can have it, all of the type if not: whole numbers begin again at the
/// other end.
fn within(range: Range, scalar: Option<Scalar>) -> Range {
    if !is_whole(scalar) {
        return range;
    }
    let all = all_of(scalar);
    match !range.nan && range.lo >= all.lo && range.hi <= all.hi {
        true => range,
        false => all,
    }
}

/// Something that is worked out from other things. All but an expression may come back to itself:
/// a function is called with what it returned before, a variable is stored into itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Asked {
    /// What a loop is compared with.
    Limit,
    Expression(Key),
    Variable(Key),
    /// What a function returns.
    Result(usize),
    /// What it is called with.
    Argument(usize, u32),
}

/// What came out before the last word is said: it holds as long as the questions that came back
/// to themselves are still being asked (`cut`: which of [`Look::asking`]; `last`: the latest).
#[derive(Clone, Copy)]
struct Meanwhile {
    range: Range,
    cut: u64,
    last: (usize, u32),
}

/// From where a function is called, and with what.
type Call = (Place, Vec<Handle<Expression>>);

/// How a round changes the variable a loop counts with.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// By a number in this range, which is on one side of 0.
    Add(Range),
    /// Times this, at least 2.
    Times(f64),
    /// Divided by this, at least 2.
    By(f64),
}

/// `variable <op> limit` holds as long as a loop goes on.
struct Stays {
    variable: Handle<naga::LocalVariable>,
    op: Op,
    limit: Range,
    /// In a round nothing changes the variable before it is compared.
    first: bool,
}

/// What a round does to the variable of a loop: `times` steps at most, one at least.
struct Steps {
    step: Step,
    times: f64,
}

/// What is stored into a variable, and where. `None`: something else could write there.
type Stored = Option<Rc<[(Handle<Expression>, At)]>>;

/// A statement is known by where it is: two of them can have the same text.
type At = usize;

fn at(statement: &Statement) -> At {
    std::ptr::from_ref(statement).addr()
}

/// What the rounds of one loop come by.
struct Round<'a> {
    function: &'a Function,
    /// Every statement in the loop, and those that are not in another loop inside it.
    inside: HashSet<At>,
    direct: HashSet<At>,
    /// What is worked out anew in every round.
    fresh: HashSet<usize>,
}

struct Look<'a> {
    module: &'a Module,
    info: &'a ModuleInfo,
    parameter: &'a dyn Fn(&str) -> Option<[f64; 2]>,
    reached: Vec<Place>,
    /// With what a function is called, and from where.
    calls: Vec<Vec<Call>>,
    /// Where the variables are that loops count with.
    counters: HashMap<Key, Range>,
    limits: HashMap<At, f64>,
    /// The loop that takes the most rounds.
    most: Option<(f64, Span)>,
    ranges: HashMap<Asked, Range>,
    meanwhile: HashMap<Asked, Meanwhile>,
    /// What is being asked, the first question first, each with a number of its own.
    asking: Vec<(Asked, u32)>,
    serial: u32,
    /// Those of `asking` that were asked again since: the answer was that nobody knows.
    cut: u64,
    /// How many expressions were looked at: for this question, and for all.
    looked: u32,
    looked_of_all: u32,
    /// This question led too far: what came out is not the last word.
    too_far: bool,
    returned: HashMap<usize, Rc<[Handle<Expression>]>>,
    stored: HashMap<Key, Stored>,
    faults: Vec<(Span, Fault)>,
}

impl<'a> Look<'a> {
    fn new(
        module: &'a Module,
        info: &'a ModuleInfo,
        parameter: &'a dyn Fn(&str) -> Option<[f64; 2]>,
    ) -> Self {
        Self {
            module,
            info,
            parameter,
            reached: Vec::new(),
            calls: vec![Vec::new(); module.functions.len()],
            counters: HashMap::new(),
            limits: HashMap::new(),
            most: None,
            ranges: HashMap::new(),
            meanwhile: HashMap::new(),
            asking: Vec::new(),
            serial: 0,
            cut: 0,
            looked: 0,
            looked_of_all: 0,
            too_far: false,
            returned: HashMap::new(),
            stored: HashMap::new(),
            faults: Vec::new(),
        }
    }

    fn function(&self, place: Place) -> &'a Function {
        match place {
            Place::Entry(i) => &self.module.entry_points[i].function,
            Place::Function(h) => &self.module.functions[h],
        }
    }

    fn function_info(&self, place: Place) -> &'a FunctionInfo {
        match place {
            Place::Entry(i) => self.info.get_entry_point(i),
            Place::Function(h) => &self.info[h],
        }
    }

    /// Notes what `place` calls.
    fn reach(&mut self, place: Place) {
        self.reaches(place);
        let mut calls = Vec::new();
        each(&self.function(place).body, &mut |s, _| {
            if let Statement::Call {
                function,
                arguments,
                ..
            } = s
            {
                calls.push((*function, arguments.clone()));
            }
        });
        for (function, arguments) in calls {
            self.reaches(Place::Function(function));
            self.calls[function.index()].push((place, arguments));
        }
    }

    fn reaches(&mut self, place: Place) {
        if !self.reached.contains(&place) {
            self.reached.push(place);
        }
    }

    // ---- Ranges ---------------------------------------------------------------------------

    fn scalar(&self, place: Place, e: Handle<Expression>) -> Option<Scalar> {
        let inner = self.function_info(place)[e]
            .ty
            .inner_with(&self.module.types);
        self.scalar_of(inner)
    }

    fn scalar_of(&self, inner: &TypeInner) -> Option<Scalar> {
        match *inner {
            TypeInner::Scalar(s) | TypeInner::Vector { scalar: s, .. } => Some(s),
            TypeInner::Array { base, .. } => self.scalar_of(&self.module.types[base].inner),
            TypeInner::Pointer { base, .. } => self.scalar_of(&self.module.types[base].inner),
            TypeInner::ValuePointer { scalar, .. } => Some(scalar),
            _ => None,
        }
    }

    /// Where `e` is. What it is made of is looked at first, one after the other: only a variable
    /// and a function lead deeper ([`Self::ask`]).
    fn range(&mut self, place: Place, e: Handle<Expression>) -> Range {
        if self.asking.is_empty() {
            return self.question(Asked::Limit, |me| Some(me.range(place, e)));
        }
        if let Some(range) = self.look_up(place, e) {
            return range;
        }
        let function = self.function(place);
        let (mut open, mut order) = (vec![e], HashSet::new());
        while let Some(e) = open.pop() {
            if self.look_up(place, e).is_some() || !order.insert(e) {
                continue;
            }
            let expression = &function.expressions[e];
            // (Of a struct nothing is known.)
            if let Expression::AccessIndex { base, .. } | Expression::Access { base, .. } =
                *expression
                && self.scalar(place, base).is_none()
            {
                continue;
            }
            parts_of(expression, &mut |part| open.push(part));
        }
        // (An expression comes after those it is made of.)
        let mut order: Vec<_> = order.into_iter().collect();
        order.cold_sort_by_key(|e| e.index());
        let before = self.cut;
        let mut range = Range::ANY;
        for part in order {
            self.looked += 1;
            self.looked_of_all += 1;
            self.cut = 0;
            let scalar = self.scalar(place, part);
            let found = match self.is_enough() {
                true => None,
                false => self.work_out(place, part, scalar),
            };
            range = found.map_or_else(|| all_of(scalar), |r| within(r, scalar));
            self.keep(Asked::Expression(place.key(part)), range);
        }
        // (The last one is `e`.)
        self.cut |= before;
        range
    }

    fn look_up(&mut self, place: Place, e: Handle<Expression>) -> Option<Range> {
        match self.function(place).expressions[e] {
            Expression::Literal(literal) => Some(number(literal).unwrap_or(Range::ANY)),
            _ => self.known(Asked::Expression(place.key(e))),
        }
    }

    /// What came out before, if that still holds.
    fn known(&mut self, what: Asked) -> Option<Range> {
        if let Some(range) = self.ranges.get(&what) {
            return Some(*range);
        }
        let Meanwhile { range, cut, last } = *self.meanwhile.get(&what)?;
        let (_, serial) = self.asking.get(last.0)?;
        if *serial != last.1 {
            return None;
        }
        self.cut |= cut;
        Some(range)
    }

    /// Keeps what came out: for good if nothing was left open for it, for as long as that is
    /// still being asked if not.
    fn keep(&mut self, what: Asked, range: Range) {
        let cut = self.cut;
        if cut == 0 && !self.too_far {
            self.meanwhile.remove(&what);
            self.ranges.insert(what, range);
            return;
        }
        // (What led too far holds for this question.)
        let at = 63_u32.saturating_sub(cut.leading_zeros()) as usize;
        let last = (at, self.asking[at].1);
        self.meanwhile.insert(what, Meanwhile { range, cut, last });
    }

    fn is_enough(&mut self) -> bool {
        let enough = self.looked > MOST_LOOKED || self.looked_of_all > MOST_LOOKED_OF_ALL;
        self.too_far |= enough;
        enough
    }

    /// Asks `what`, unless it is being asked already or leads too deep: then nobody knows.
    fn ask(&mut self, what: Asked, answer: impl FnOnce(&mut Self) -> Option<Range>) -> Range {
        if let Some(at) = self.asking.iter().position(|(asked, _)| *asked == what) {
            self.cut |= 1 << at;
            return Range::ANY;
        }
        if let Some(range) = self.known(what) {
            return range;
        }
        if self.asking.len() >= DEEPEST || self.is_enough() {
            self.too_far = true;
            return Range::ANY;
        }
        let before = std::mem::take(&mut self.cut);
        let range = self.asked(what, answer);
        self.keep(what, range);
        self.cut |= before;
        range
    }

    fn asked(&mut self, what: Asked, answer: impl FnOnce(&mut Self) -> Option<Range>) -> Range {
        let at = self.asking.len();
        self.serial += 1;
        self.asking.push((what, self.serial));
        let range = answer(self);
        self.asking.truncate(at);
        // (Whoever came back to it has an answer now.)
        self.cut &= !(1 << at);
        range.unwrap_or(Range::ANY)
    }

    /// The first question, about a loop: it may look at so much for itself. (`what` is what
    /// nothing is known of meanwhile: nobody keeps the answer as if it was that.)
    fn question(&mut self, what: Asked, answer: impl FnOnce(&mut Self) -> Option<Range>) -> Range {
        (self.looked, self.cut, self.too_far) = (0, 0, false);
        self.meanwhile.clear();
        self.asking.clear();
        self.asked(what, answer)
    }

    /// `None`: nothing is known.
    fn work_out(
        &mut self,
        place: Place,
        e: Handle<Expression>,
        scalar: Option<Scalar>,
    ) -> Option<Range> {
        let function = self.function(place);
        let range = match function.expressions[e] {
            Expression::Literal(literal) => number(literal)?,
            Expression::Constant(c) => self.constant(self.module.constants[c].init)?,
            Expression::ZeroValue(_) => scalar.map(|_| Range::exactly(0.0))?,
            Expression::Compose { ref components, .. } => {
                scalar?;
                let mut all: Option<Range> = None;
                for c in components {
                    let one = self.range(place, *c);
                    all = Some(all.map_or(one, |all| all.with(one)));
                }
                all?
            }
            Expression::Splat { value, .. } => self.range(place, value),
            Expression::Swizzle { vector, .. } => self.range(place, vector),
            Expression::AccessIndex { base, .. } | Expression::Access { base, .. } => {
                // (Of a struct nothing is known.)
                self.scalar(place, base)?;
                self.range(place, base)
            }
            Expression::Load { pointer } => self.load(place, pointer)?,
            Expression::Unary {
                op: UnaryOperator::Negate,
                expr,
            } => {
                let r = self.range(place, expr);
                Range::new(-r.hi, -r.lo).or_nan(r.nan)
            }
            Expression::Binary { op, left, right } => {
                let whole = is_whole(scalar);
                let (a, b) = (self.range(place, left), self.range(place, right));
                binary(op, a, b, whole)?
            }
            Expression::Select { accept, reject, .. } => {
                self.range(place, accept).with(self.range(place, reject))
            }
            Expression::Math {
                fun,
                arg,
                arg1,
                arg2,
                ..
            } => {
                let a = self.range(place, arg);
                let b = arg1.map(|e| self.range(place, e));
                let c = arg2.map(|e| self.range(place, e));
                math(fun, a, b, c)?
            }
            Expression::As {
                expr,
                kind,
                convert: Some(4),
            } => {
                let from = self.scalar(place, expr)?;
                let r = self.range(place, expr);
                match (from.kind, kind) {
                    (ScalarKind::Bool, _) => Range::new(0.0, 1.0),
                    // (Of what is no number anything can become.)
                    (ScalarKind::Float, ScalarKind::Sint | ScalarKind::Uint) => {
                        let all = all_of(scalar);
                        match r.nan {
                            true => all,
                            false => Range::new(
                                r.lo.trunc().clamp(all.lo, all.hi),
                                r.hi.trunc().clamp(all.lo, all.hi),
                            ),
                        }
                    }
                    (_, ScalarKind::Bool) => return None,
                    _ => r,
                }
            }
            Expression::FunctionArgument(i) => {
                let Place::Function(h) = place else {
                    return None;
                };
                self.ask(Asked::Argument(h.index(), i), |me| {
                    let mut all: Option<Range> = None;
                    for n in 0..me.calls[h.index()].len() {
                        let (from, arguments) = &me.calls[h.index()][n];
                        let (from, argument) = (*from, *arguments.get(i as usize)?);
                        let one = me.range(from, argument);
                        all = Some(all.map_or(one, |all| all.with(one)));
                    }
                    all
                })
            }
            Expression::CallResult(h) => {
                scalar?;
                self.ask(Asked::Result(h.index()), |me| {
                    let mut all: Option<Range> = None;
                    for value in me.returned(h).iter() {
                        let one = me.range(Place::Function(h), *value);
                        all = Some(all.map_or(one, |all| all.with(one)));
                    }
                    all
                })
            }
            _ => return None,
        };
        Some(range)
    }

    /// Everything a function returns.
    fn returned(&mut self, h: Handle<Function>) -> Rc<[Handle<Expression>]> {
        let body = &self.module.functions[h].body;
        let values = self.returned.entry(h.index()).or_insert_with(|| {
            let mut values = Vec::new();
            each(body, &mut |s, _| {
                if let Statement::Return { value: Some(value) } = s {
                    values.push(*value);
                }
            });
            values.into()
        });
        values.clone()
    }

    /// A number the module begins with.
    fn constant(&self, e: Handle<Expression>) -> Option<Range> {
        match self.module.global_expressions[e] {
            Expression::Literal(literal) => number(literal),
            Expression::Constant(c) => self.constant(self.module.constants[c].init),
            Expression::ZeroValue(ty) => {
                let scalar = self.scalar_of(&self.module.types[ty].inner);
                scalar.map(|_| Range::exactly(0.0))
            }
            Expression::Splat { value, .. } => self.constant(value),
            Expression::Compose { ty, ref components } => {
                self.scalar_of(&self.module.types[ty].inner)?;
                let mut all = components.iter().map(|c| self.constant(*c));
                let first = all.next()??;
                all.try_fold(first, |all, one| Some(all.with(one?)))
            }
            _ => None,
        }
    }

    fn load(&mut self, place: Place, pointer: Handle<Expression>) -> Option<Range> {
        let function = self.function(place);
        if let Some(v) = variable(function, pointer) {
            return Some(self.variable(place, v));
        }
        // A number of the host's, in one of its structures (or a part of one).
        let (mut pointer, mut member) = (pointer, None);
        let global = loop {
            match function.expressions[pointer] {
                Expression::AccessIndex { base, index } => (pointer, member) = (base, Some(index)),
                Expression::Access { base, .. } => (pointer, member) = (base, None),
                Expression::GlobalVariable(g) => break &self.module.global_variables[g],
                _ => return None,
            }
        };
        if global.space != naga::AddressSpace::Uniform {
            return None;
        }
        let TypeInner::Struct { members, .. } = &self.module.types[global.ty].inner else {
            return None;
        };
        let member = members.get(member? as usize)?.name.as_deref()?;
        match (global.name.as_deref()?, member) {
            // It keeps a parameter in its range. (That goes there with half as many digits.)
            ("params", name) => {
                let [lo, hi] = (self.parameter)(name)?;
                let wider = |x: f64, by: f64| x + x.abs() * by;
                Some(Range::new(wider(lo, -1e-6), wider(hi, 1e-6)))
            }
            // How large the picture is drawn: half as large, a quarter.
            ("frame", "downsample") => Some(Range::new(0.0, 2.0)),
            _ => None,
        }
    }

    /// Everything a variable of a function ever is.
    fn variable(&mut self, place: Place, v: Handle<naga::LocalVariable>) -> Range {
        if let Some(range) = self.counters.get(&place.key(v)) {
            return *range;
        }
        let function = self.function(place);
        let scalar = self.scalar_of(&self.module.types[function.local_variables[v].ty].inner);
        if scalar.is_none() {
            return all_of(scalar);
        }
        let range = self.ask(Asked::Variable(place.key(v)), |me| {
            me.stored(place, v, false, &|_| true)
        });
        within(range, scalar)
    }

    /// [`stores`], looked for once.
    fn stores(&mut self, place: Place, v: Handle<naga::LocalVariable>) -> Stored {
        let function = self.function(place);
        let all = self.stored.entry(place.key(v));
        all.or_insert_with(|| stores(function, v).map(Into::into))
            .clone()
    }

    /// What `v` begins as (unless something else was `stored` into it for sure) and what is
    /// stored into it by the statements `counts` is true for. `None`: nobody knows.
    fn stored(
        &mut self,
        place: Place,
        v: Handle<naga::LocalVariable>,
        stored: bool,
        counts: &dyn Fn(At) -> bool,
    ) -> Option<Range> {
        let function = self.function(place);
        let mut all = match function.local_variables[v].init {
            _ if stored => None,
            Some(init) => Some(self.range(place, init)),
            None => Some(Range::exactly(0.0)),
        };
        for &(value, at) in self.stores(place, v)?.iter() {
            if counts(at) {
                let one = self.range(place, value);
                all = Some(all.map_or(one, |all| all.with(one)));
            }
        }
        all
    }

    // ---- Loops ----------------------------------------------------------------------------

    /// Finds the limit of every loop in `block`, the outer ones first: what they count with is
    /// often the limit of those in them. `stored`: the variables something was stored into on
    /// the way here.
    fn limits(
        &mut self,
        place: Place,
        block: &'a Block,
        stored: &mut Vec<Handle<naga::LocalVariable>>,
    ) {
        let before = stored.len();
        let function = self.function(place);
        for (statement, span) in block.span_iter() {
            match statement {
                Statement::Store { pointer, .. } => {
                    if let Expression::LocalVariable(v) = function.expressions[*pointer] {
                        stored.push(v);
                    }
                }
                Statement::Loop {
                    body,
                    continuing,
                    break_if,
                } => match self.limit(place, body, continuing, *break_if, stored) {
                    Some(rounds) => {
                        self.limits.insert(at(statement), rounds);
                    }
                    None => self.faults.push((*span, Fault::Endless)),
                },
                _ => {}
            }
            for inner in parts(statement) {
                self.limits(place, inner, stored);
            }
        }
        stored.truncate(before);
    }

    /// How many rounds a loop takes at most.
    fn limit(
        &mut self,
        place: Place,
        body: &'a Block,
        continuing: &'a Block,
        break_if: Option<Handle<Expression>>,
        stored: &[Handle<naga::LocalVariable>],
    ) -> Option<f64> {
        let function = self.function(place);
        let mut round = Round {
            function,
            inside: HashSet::new(),
            direct: HashSet::new(),
            fresh: HashSet::new(),
        };
        for block in [body, continuing] {
            each(block, &mut |s, _| {
                round.inside.insert(at(s));
                if let Statement::Emit(range) = s {
                    round.fresh.extend(range.clone().map(|e| e.index()));
                }
            });
            direct(block, &mut round.direct);
        }
        let mut stays = Vec::new();
        self.guards(place, body, &round, &mut Vec::new(), &mut stays);
        if let Some(condition) = break_if {
            // (That is after everything else in the round.)
            let known = stays.len();
            self.stays(place, condition, false, &round, &mut stays);
            stays[known..].iter_mut().for_each(|s| s.first = false);
        }
        let mut least: Option<f64> = None;
        for stay in stays {
            let v = stay.variable;
            // Every round has to come by one of the steps.
            if !(comes_by(function, continuing, v) || comes_by(function, body, v)) {
                continue;
            }
            let Some(steps) = self.steps(place, v, &round) else {
                continue;
            };
            let outside = |at: At| !round.inside.contains(&at);
            let start = self.question(Asked::Variable(place.key(v)), |me| {
                me.stored(place, v, stored.contains(&v), &outside)
            });
            let ty = self.scalar_of(&self.module.types[function.local_variables[v].ty].inner);
            let Some((rounds, reaches)) = count(start, &steps, &stay, ty) else {
                continue;
            };
            // From here on it is known where that variable is, for the loops inside.
            self.counters.insert(place.key(v), reaches);
            self.ranges.clear();
            least = Some(least.map_or(rounds, |l| l.min(rounds)));
        }
        least
    }

    /// What holds after the comparisons every round of `body` comes by. `changed`: the variables
    /// something was stored into before.
    fn guards(
        &mut self,
        place: Place,
        body: &'a Block,
        round: &Round<'_>,
        changed: &mut Vec<Handle<naga::LocalVariable>>,
        out: &mut Vec<Stays>,
    ) -> bool {
        for statement in body {
            let known = out.len();
            match statement {
                Statement::If {
                    condition,
                    accept,
                    reject,
                } => {
                    if leaves(accept) {
                        self.stays(place, *condition, false, round, out);
                    }
                    if leaves(reject) {
                        self.stays(place, *condition, true, round, out);
                    }
                    for stay in &mut out[known..] {
                        stay.first = !changed.contains(&stay.variable);
                    }
                }
                Statement::Block(inner) if !self.guards(place, inner, round, changed, out) => {
                    return false;
                }
                _ => {}
            }
            let mut change = |s: &Statement| {
                if let Statement::Store { pointer, .. } = s {
                    changed.extend(variable(round.function, *pointer));
                }
            };
            change(statement);
            for inner in parts(statement) {
                each(inner, &mut |s, _| change(s));
            }
            // (Past this some rounds may not come.)
            if goes_on(statement) {
                return false;
            }
        }
        true
    }

    /// The comparisons that hold if `condition` is `is`.
    fn stays(
        &mut self,
        place: Place,
        condition: Handle<Expression>,
        is: bool,
        round: &Round<'_>,
        out: &mut Vec<Stays>,
    ) {
        let function = self.function(place);
        match function.expressions[condition] {
            Expression::Unary {
                op: UnaryOperator::LogicalNot,
                expr,
            } => self.stays(place, expr, !is, round, out),
            Expression::Binary { op, left, right } => {
                if (op == Op::And && is) || (op == Op::InclusiveOr && !is) {
                    self.stays(place, left, is, round, out);
                    self.stays(place, right, is, round, out);
                    return;
                }
                for (v, limit, op) in [(left, right, Some(op)), (right, left, turned(op))] {
                    let op = op.and_then(|op| if is { Some(op) } else { opposite(op) });
                    // (It has to be read in every round, not once before.)
                    let Expression::Load { pointer } = function.expressions[v] else {
                        continue;
                    };
                    let Expression::LocalVariable(variable) = function.expressions[pointer] else {
                        continue;
                    };
                    if let Some(op) = op.filter(|_| round.fresh.contains(&v.index())) {
                        let limit = self.range(place, limit);
                        out.push(Stays {
                            variable,
                            op,
                            limit,
                            first: true,
                        });
                    }
                }
            }
            // `a && b` and `a || b` are a variable of their own for naga: `b` is stored into it if
            // `a` is (or is not), and else what `a` was.
            Expression::Load { pointer } => {
                let Expression::LocalVariable(v) = function.expressions[pointer] else {
                    return;
                };
                if function.local_variables[v].name.is_some() {
                    return;
                }
                if let Some((first, second)) = both(function, &function.body, v, is) {
                    self.stays(place, first, true, round, out);
                    self.stays(place, second, is, round, out);
                }
            }
            _ => {}
        }
    }

    /// How a loop changes `v`: every time the same way.
    fn steps(
        &mut self,
        place: Place,
        v: Handle<naga::LocalVariable>,
        round: &Round<'_>,
    ) -> Option<Steps> {
        let function = round.function;
        let is_v = |e: Handle<Expression>| match function.expressions[e] {
            Expression::Load { pointer } => {
                let same = function.expressions[pointer] == Expression::LocalVariable(v);
                same && round.fresh.contains(&e.index())
            }
            _ => false,
        };
        let mut all: Option<Step> = None;
        let mut times = 0.0;
        for &(value, at) in self.stores(place, v)?.iter() {
            if !round.inside.contains(&at) {
                continue;
            }
            // (In a loop inside this one: who knows how often.)
            if !round.direct.contains(&at) {
                return None;
            }
            times += 1.0;
            let Expression::Binary { op, left, right } = function.expressions[value] else {
                return None;
            };
            let other = match (is_v(left), is_v(right)) {
                (true, false) => right,
                (false, true) if matches!(op, Op::Add | Op::Multiply) => left,
                _ => return None,
            };
            let by = self.question(Asked::Variable(place.key(v)), |me| {
                Some(me.range(place, other))
            });
            let exact = (by.lo == by.hi && !by.nan).then_some(by.lo);
            let step = match op {
                Op::Add => Step::Add(by),
                Op::Subtract => Step::Add(Range::new(-by.hi, -by.lo).or_nan(by.nan)),
                Op::Multiply => Step::Times(exact?),
                Op::Divide => Step::By(exact?),
                Op::ShiftLeft => Step::Times(f64::exp2(exact?)),
                Op::ShiftRight => Step::By(f64::exp2(exact?)),
                _ => return None,
            };
            all = Some(match (all, step) {
                (None, step) => step,
                (Some(Step::Add(a)), Step::Add(b)) => Step::Add(a.with(b)),
                _ => return None,
            });
        }
        Some(Steps { step: all?, times })
    }

    /// The rounds of all loops in `block`, those of what it calls included.
    fn rounds(&mut self, block: &Block, known: &HashMap<usize, f64>) -> f64 {
        let mut all = 0.0;
        for (statement, span) in block.span_iter() {
            let inner: Vec<f64> = parts(statement)
                .into_iter()
                .map(|b| self.rounds(b, known))
                .collect();
            all += match statement {
                Statement::Loop { .. } => {
                    let one = 1.0 + inner.iter().sum::<f64>();
                    let rounds = self.limits.get(&at(statement)).copied().unwrap_or(1.0) * one;
                    if self.most.is_none_or(|(most, _)| most < rounds) {
                        self.most = Some((rounds, *span));
                    }
                    // (Said once, for the innermost that is too much.)
                    if rounds > MOST_ROUNDS && one <= MOST_ROUNDS {
                        self.faults.push((*span, Fault::TooMany(rounds)));
                    }
                    rounds
                }
                Statement::If { .. } => inner.iter().copied().fold(0.0, f64::max),
                Statement::Call { function, .. } => known
                    .get(&Place::Function(*function).number())
                    .copied()
                    .unwrap_or(0.0),
                _ => inner.iter().sum(),
            };
        }
        all
    }
}

/// How many rounds there are from `start` while `stay` holds, and where the variable is all that
/// time.
fn count(start: Range, steps: &Steps, stay: &Stays, ty: Option<Scalar>) -> Option<(f64, Range)> {
    let limit = stay.limit;
    if start.nan || limit.nan {
        return None;
    }
    let (all, whole) = (all_of(ty), is_whole(ty));
    let up = match stay.op {
        Op::Less | Op::LessEqual => true,
        Op::Greater | Op::GreaterEqual => false,
        // `i != 8` ends only where it comes by 8 for sure.
        Op::NotEqual => {
            let Step::Add(by) = steps.step else {
                return None;
            };
            let exact = start.lo == start.hi && limit.lo == limit.hi && by.lo == by.hi;
            let rounds = (limit.lo - start.lo) / by.lo;
            // (Compared after the step, the first number is not looked at.)
            let first = if stay.first { 0.0 } else { 1.0 };
            let comes_by = exact && whole && steps.times == 1.0;
            let comes_by = comes_by && rounds >= first && rounds.fract() == 0.0;
            let reaches = start.with(limit);
            let reaches = Range::new(reaches.lo - by.lo.abs(), reaches.hi + by.lo.abs());
            return comes_by.then_some((rounds + 2.0, reaches));
        }
        _ => return None,
    };
    let (rounds, reaches) = match steps.step {
        Step::Add(by) => {
            // As if it went up.
            let (least, most) = if up { (by.lo, by.hi) } else { (-by.hi, -by.lo) };
            let (begin, first, last) = match up {
                true => (start.lo, start.hi, limit.hi),
                false => (-start.hi, -start.lo, -limit.lo),
            };
            if least <= 0.0 || !by.is_finite() {
                return None;
            }
            // The largest number a step is made from: one that was let through, or, if it is
            // compared only later, the first one.
            let strict = whole && matches!(stay.op, Op::Less | Op::Greater);
            let passed = if strict { last - 1.0 } else { last };
            let from = if stay.first {
                passed
            } else {
                passed.max(first)
            };
            let end = from + most * steps.times;
            let reaches = match up {
                true => Range::new(start.lo, end.max(start.hi)),
                false => Range::new(-end.max(-start.lo), start.hi),
            };
            // Past the largest number there is they begin again with the smallest.
            if whole && (reaches.lo < all.lo || reaches.hi > all.hi) {
                return None;
            }
            // And a large one stays the same with a small one added.
            let largest = begin.abs().max(end.abs());
            if !whole && least < largest * f64::exp2(-20.0) {
                return None;
            }
            // (What is lost in rounding is less than a tenth of a step then.)
            let slack = if whole { 1.0 } else { 1.1 };
            (((last - begin) / least).max(0.0) * slack, reaches)
        }
        Step::Times(by) => {
            let fits = up && whole && by >= 2.0 && start.lo >= 1.0 && steps.times == 1.0;
            let end = limit.hi.max(start.hi) * by;
            if !fits || end > all.hi {
                return None;
            }
            let rounds = (limit.hi / start.lo).max(1.0).log(by);
            (rounds, Range::new(start.lo, end))
        }
        Step::By(by) => {
            // It comes to 0 and stays there: that has to be past the limit.
            let past = match stay.op {
                Op::Greater => limit.lo >= 0.0,
                _ => limit.lo > 0.0,
            };
            let fits = !up && whole && by >= 2.0 && start.lo >= 0.0 && steps.times == 1.0;
            if !fits || !past {
                return None;
            }
            (start.hi.max(1.0).log(by), Range::new(0.0, start.hi))
        }
    };
    // (One for the round it is past the limit in, one for a value read before the step.)
    // (A whole number nobody has a limit for has the one of its type. That is none.)
    let known = rounds < f64::exp2(30.0) && reaches.is_finite();
    known.then_some((rounds.floor() + 2.0, reaches))
}

fn number(literal: Literal) -> Option<Range> {
    let x = match literal {
        Literal::F64(x) | Literal::AbstractFloat(x) => x,
        Literal::F32(x) => f64::from(x),
        Literal::F16(x) => f64::from(x),
        Literal::U32(x) => f64::from(x),
        Literal::I32(x) => f64::from(x),
        Literal::AbstractInt(x) => x as f64,
        _ => return None,
    };
    Some(Range::exactly(x))
}

fn binary(op: Op, a: Range, b: Range, whole: bool) -> Option<Range> {
    let nan = a.nan || b.nan;
    let of = |all: [f64; 4]| {
        // (Without an end times 0 is no number.)
        if all.iter().any(|x| x.is_nan()) {
            return Range::ANY;
        }
        let lo = all.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Range::new(lo, hi)
    };
    let corners = |f: &dyn Fn(f64, f64) -> f64| {
        of([f(a.lo, b.lo), f(a.lo, b.hi), f(a.hi, b.lo), f(a.hi, b.hi)])
    };
    let exact = (b.lo == b.hi).then_some(b.lo);
    let range = match op {
        Op::Add => of([a.lo + b.lo, a.lo + b.lo, a.hi + b.hi, a.hi + b.hi]),
        Op::Subtract => of([a.lo - b.hi, a.lo - b.hi, a.hi - b.lo, a.hi - b.lo]),
        Op::Multiply => corners(&|x, y| x * y),
        Op::Divide if b.lo > 0.0 || b.hi < 0.0 => corners(&|x, y| match whole {
            true => (x / y).trunc(),
            false => x / y,
        }),
        Op::Modulo if whole && b.lo > 0.0 => {
            let most = b.hi - 1.0;
            Range::new(if a.lo < 0.0 { -most } else { 0.0 }, most)
        }
        // With a mask nothing is larger than the mask.
        Op::And if whole && (a.lo >= 0.0 || b.lo >= 0.0) => {
            let of = |r: Range| if r.lo >= 0.0 { r.hi } else { f64::INFINITY };
            Range::new(0.0, of(a).min(of(b)))
        }
        Op::ShiftRight if whole && a.lo >= 0.0 => {
            let by = f64::exp2(exact?);
            Range::new((a.lo / by).floor(), (a.hi / by).floor())
        }
        Op::ShiftLeft if whole => {
            let by = f64::exp2(exact?);
            Range::new(a.lo * by, a.hi * by)
        }
        _ => return None,
    };
    Some(range.or_nan(nan))
}

fn math(fun: MathFunction, a: Range, b: Option<Range>, c: Option<Range>) -> Option<Range> {
    // Of a number and what is none these two are the number: WGSL says so.
    let of_two = |a: Range, b: Range, both: Range| {
        let both = if a.nan { both.with(b) } else { both };
        let both = if b.nan { both.with(a) } else { both };
        Range {
            nan: a.nan && b.nan,
            ..both
        }
    };
    let least = |a: Range, b: Range| {
        let both = Range::new(a.lo.min(b.lo), a.hi.min(b.hi));
        of_two(a, b, both)
    };
    let most = |a: Range, b: Range| {
        let both = Range::new(a.lo.max(b.lo), a.hi.max(b.hi));
        of_two(a, b, both)
    };
    let nan = |r: Range| r.or_nan(a.nan);
    Some(match fun {
        MathFunction::Min => least(a, b?),
        MathFunction::Max => most(a, b?),
        MathFunction::Clamp => least(most(a, b?), c?),
        MathFunction::Saturate => least(most(a, Range::exactly(0.0)), Range::exactly(1.0)),
        MathFunction::Abs => {
            let far = a.lo.abs().max(a.hi.abs());
            let near = if a.lo <= 0.0 && a.hi >= 0.0 {
                0.0
            } else {
                a.lo.abs().min(a.hi.abs())
            };
            nan(Range::new(near, far))
        }
        MathFunction::Floor => nan(Range::new(a.lo.floor(), a.hi.floor())),
        MathFunction::Ceil => nan(Range::new(a.lo.ceil(), a.hi.ceil())),
        MathFunction::Round | MathFunction::Trunc => nan(Range::new(a.lo.floor(), a.hi.ceil())),
        MathFunction::Sign | MathFunction::Fract => nan(Range::new(-1.0, 1.0)),
        // (Of something without an end these are no number.)
        MathFunction::Sin | MathFunction::Cos => Range::new(-1.0, 1.0).or_nan(!a.is_finite()),
        MathFunction::Radians => nan(Range::new(a.lo.to_radians(), a.hi.to_radians())),
        MathFunction::Degrees => nan(Range::new(a.lo.to_degrees(), a.hi.to_degrees())),
        MathFunction::Sqrt if a.lo >= 0.0 => nan(Range::new(a.lo.sqrt(), a.hi.sqrt())),
        _ => return None,
    })
}

/// `a op b` as `b op a`.
fn turned(op: Op) -> Option<Op> {
    Some(match op {
        Op::Less => Op::Greater,
        Op::LessEqual => Op::GreaterEqual,
        Op::Greater => Op::Less,
        Op::GreaterEqual => Op::LessEqual,
        Op::NotEqual | Op::Equal => op,
        _ => return None,
    })
}

/// What holds where `op` does not. (Both sides are numbers: [`count`] sees to that.)
fn opposite(op: Op) -> Option<Op> {
    Some(match op {
        Op::Less => Op::GreaterEqual,
        Op::LessEqual => Op::Greater,
        Op::Greater => Op::LessEqual,
        Op::GreaterEqual => Op::Less,
        Op::Equal => Op::NotEqual,
        _ => return None,
    })
}

/// What an expression is made of, as far as [`Look::work_out`] looks at it. (What a variable or a
/// function leads to is not among them.)
fn parts_of(expression: &Expression, f: &mut dyn FnMut(Handle<Expression>)) {
    match *expression {
        Expression::Compose { ref components, .. } => components.iter().for_each(|c| f(*c)),
        Expression::Splat { value, .. } => f(value),
        Expression::Swizzle { vector, .. } => f(vector),
        Expression::AccessIndex { base, .. } | Expression::Access { base, .. } => f(base),
        Expression::Unary { expr, .. } | Expression::As { expr, .. } => f(expr),
        Expression::Binary { left, right, .. } => {
            f(left);
            f(right);
        }
        Expression::Select { accept, reject, .. } => {
            f(accept);
            f(reject);
        }
        Expression::Math {
            arg, arg1, arg2, ..
        } => [Some(arg), arg1, arg2].into_iter().flatten().for_each(f),
        _ => {}
    }
}

/// The blocks in a statement.
fn parts(statement: &Statement) -> Vec<&Block> {
    match statement {
        Statement::Block(block) => vec![block],
        Statement::If { accept, reject, .. } => vec![accept, reject],
        Statement::Switch { cases, .. } => cases.iter().map(|c| &c.body).collect(),
        Statement::Loop {
            body, continuing, ..
        } => vec![body, continuing],
        _ => Vec::new(),
    }
}

/// Every statement in `block`, however deep.
fn each<'a>(block: &'a Block, f: &mut dyn FnMut(&'a Statement, Span)) {
    for (statement, span) in block.span_iter() {
        f(statement, *span);
        for inner in parts(statement) {
            each(inner, f);
        }
    }
}

/// The statements in `block` that are not in another loop.
fn direct(block: &Block, out: &mut HashSet<At>) {
    for statement in block {
        out.insert(at(statement));
        if !matches!(statement, Statement::Loop { .. }) {
            for inner in parts(statement) {
                direct(inner, out);
            }
        }
    }
}

/// The variable of the function a pointer leads into.
fn variable(
    function: &Function,
    mut pointer: Handle<Expression>,
) -> Option<Handle<naga::LocalVariable>> {
    loop {
        match function.expressions[pointer] {
            Expression::LocalVariable(v) => return Some(v),
            Expression::AccessIndex { base, .. } | Expression::Access { base, .. } => {
                pointer = base;
            }
            _ => return None,
        }
    }
}

/// Everything that is stored into `v`. `None`: something else could write there.
fn stores(
    function: &Function,
    v: Handle<naga::LocalVariable>,
) -> Option<Vec<(Handle<Expression>, At)>> {
    let mut found = Vec::new();
    let mut lent = false;
    each(&function.body, &mut |s, _| match s {
        Statement::Store { pointer, value } if variable(function, *pointer) == Some(v) => {
            found.push((*value, at(s)));
        }
        Statement::Call { arguments, .. } => {
            let is_v = |e: &Handle<Expression>| variable(function, *e) == Some(v);
            // (A loaded value is no pointer: it is an expression of its own.)
            lent |= arguments.iter().any(is_v);
        }
        Statement::Atomic { pointer, .. } => lent |= variable(function, *pointer) == Some(v),
        _ => {}
    });
    (!lent).then_some(found)
}

/// Whether every way through `block` stores into `v`.
fn comes_by(function: &Function, block: &Block, v: Handle<naga::LocalVariable>) -> bool {
    for statement in block {
        match statement {
            Statement::Store { pointer, .. }
                if function.expressions[*pointer] == Expression::LocalVariable(v) =>
            {
                return true;
            }
            Statement::Block(inner) if comes_by(function, inner, v) => return true,
            _ => {}
        }
        if goes_on(statement) {
            return false;
        }
    }
    false
}

/// Whether the loop around `statement` can go on with its next round from there.
fn goes_on(statement: &Statement) -> bool {
    match statement {
        Statement::Continue => true,
        // (That is the next round of the inner one.)
        Statement::Loop { .. } => false,
        _ => parts(statement).into_iter().any(|b| b.iter().any(goes_on)),
    }
}

/// Whether the loop is left at the end of `block` whatever happens in it.
fn leaves(block: &Block) -> bool {
    for statement in block {
        match statement {
            Statement::Break | Statement::Return { .. } | Statement::Kill => return true,
            Statement::Block(inner) if leaves(inner) => return true,
            _ if goes_on(statement) => return false,
            _ => {}
        }
    }
    false
}

/// The two sides of the `&&` (`is`) or `||` (not `is`) naga made the variable `v` for: if `v` is
/// `is`, the first condition was true and the second one is `is`.
fn both(
    function: &Function,
    block: &Block,
    v: Handle<naga::LocalVariable>,
    is: bool,
) -> Option<(Handle<Expression>, Handle<Expression>)> {
    let stored = |block: &Block| {
        block.iter().find_map(|s| match s {
            Statement::Store { pointer, value }
                if function.expressions[*pointer] == Expression::LocalVariable(v) =>
            {
                Some(*value)
            }
            _ => None,
        })
    };
    for statement in block {
        if let Statement::If {
            condition,
            accept,
            reject,
        } = statement
            && let (Some(second), Some(other)) = (stored(accept), stored(reject))
        {
            let is_other = Expression::Literal(Literal::Bool(!is));
            return (function.expressions[other] == is_other).then_some((*condition, second));
        }
        for inner in parts(statement) {
            if let Some(found) = both(function, inner, v, is) {
                return Some(found);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use naga::valid::{Capabilities, ValidationFlags, Validator};

    use super::*;

    /// The rounds of a function with `body`, in which `n` is a parameter from 1 to 100, `free`
    /// one without a range and `x` something the shader reads.
    fn rounds(body: &str) -> Result<f64, Vec<Fault>> {
        rounds_with("", body)
    }

    fn rounds_with(before: &str, body: &str) -> Result<f64, Vec<Fault>> {
        let text = format!(
            "struct P {{ n: i32, free: i32, r: f32 }}
            struct F {{ time: f32, downsample: vec2<f32> }}
            @group(0) @binding(0) var<uniform> params: P;
            @group(0) @binding(3) var<uniform> frame: F;
            @group(0) @binding(1) var picture: texture_2d<f32>;
            @group(0) @binding(2) var<storage, read_write> out: array<f32>;
            const SIDE: i32 = 8;
            {before}
            @compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id: vec3<u32>) {{
                let x = textureLoad(picture, vec2<i32>(id.xy), 0).r;
                var sum = 0.0;
                {body}
                out[0] = sum;
            }}"
        );
        let module = naga::front::wgsl::parse_str(&text)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&text)));
        let info = Validator::new(ValidationFlags::all(), Capabilities::default())
            .validate(&module)
            .unwrap();
        let parameter = |name: &str| match name {
            "n" => Some([1.0, 100.0]),
            "r" => Some([0.0, 50.0]),
            _ => None,
        };
        check(&module, &info, "main", &parameter)
            .map_err(|all| all.into_iter().map(|(_, fault)| fault).collect())
    }

    #[test]
    fn what_counts_to_a_limit_ends() {
        for (body, exactly) in [
            (
                "let t = params.r * sin(radians(params.r));
                for (var i = i32(floor(-t)); i <= i32(ceil(t)); i++) { sum += x; }",
                100.0,
            ),
            // What is no number is none any more after these.
            (
                "for (var i = 0; i < i32(min(x, 40.0)); i++) { sum += x; }",
                40.0,
            ),
            (
                "let n = u32(clamp(x / sum, 0.0, 18.0)); for (var i = 0u; i < n; i++) { sum += x; }",
                18.0,
            ),
            (
                "for (var i = 0; i < i32(params.r * frame.downsample.x); i++) { sum += x; }",
                100.0,
            ),
            ("for (var i = 0; i < 64; i = i + 1) { sum += x; }", 64.0),
            ("for (var i = 0; i <= SIDE; i++) { sum += x; }", 9.0),
            ("for (var i = -SIDE; i <= SIDE; i += 1) { sum += x; }", 17.0),
            ("for (var i = 8u; i > 0u; i -= 1u) { sum += x; }", 8.0),
            ("for (var i = 10; i >= 0; i = i - 2) { sum += x; }", 6.0),
            ("for (var i = 0; 64 > i; i++) { sum += x; }", 64.0),
            ("for (var i = 0; i != 8; i++) { sum += x; }", 8.0),
            ("for (var i = 0; i < params.n; i++) { sum += x; }", 100.0),
            (
                "for (var i = 0; i < i32(params.r * 2.0); i++) { sum += x; }",
                100.0,
            ),
            (
                "for (var i = 0; i < min(params.free, 40); i++) { sum += x; }",
                40.0,
            ),
            (
                "let n = clamp(i32(x), 0, 32); for (var i = -n; i <= n; i++) { sum += x; }",
                65.0,
            ),
            (
                "var n = 4; if (x > 0.5) { n = 12; } for (var i = 0; i < n; i++) { sum += x; }",
                12.0,
            ),
            ("for (var i = 1; i < 1024; i *= 2) { sum += x; }", 10.0),
            ("var i = 1024; while (i > 0) { sum += x; i = i / 2; }", 11.0),
            (
                "var i = 0; while (i < 20) { i++; if (x > 0.5) { continue; } sum += x; }",
                20.0,
            ),
            (
                "var i = 0; loop { if (i >= 20) { break; } sum += x; i++; }",
                20.0,
            ),
            (
                "var i = 0; loop { sum += x; continuing { i++; break if i >= 20; } }",
                20.0,
            ),
            (
                "var i = 0; loop { i++; if (i == 20 || x > sum) { break; } sum += x; }",
                20.0,
            ),
            (
                "for (var i = 0; i < 30 && sum < 1.0; i++) { sum += x; }",
                30.0,
            ),
            (
                "for (var i = 0; sum < 1.0 && i < 30; i++) { sum += x; }",
                30.0,
            ),
            ("for (var t = 0.0; t < 1.0; t += 0.1) { sum += x; }", 10.0),
            (
                "var i = 0; while (i < 50) { i++; if (x > 0.5) { i += 3; } sum += x; }",
                50.0,
            ),
            (
                "let r = vec2<i32>(3, 5); for (var i = 0; i < r.y; i++) { sum += x; }",
                5.0,
            ),
            (
                "for (var i = 0; i < 9; i++) { for (var j = 0; j < i; j++) { sum += x; } }",
                90.0,
            ),
            (
                "for (var i = 0; i < 9; i++) { var j = 1; while (j < 64) { j <<= 1u; } }",
                63.0,
            ),
            (
                "for (var i = 0u; i < (id.x & 15u); i++) { sum += x; }",
                15.0,
            ),
            (
                "for (var i = 0; i < 4; i++) { switch i { case 1: { continue; } default: {} } }",
                4.0,
            ),
        ] {
            let most = rounds(body).unwrap_or_else(|why| panic!("{body}: {why:?}"));
            // (A round or two more for each loop is no harm.)
            let much = (exactly + 3.0) * 1.4 + 20.0;
            assert!(most >= exactly && most <= much, "{body}: {most}");
        }
    }

    #[test]
    fn a_limit_is_known_across_functions() {
        let taps = "fn taps() -> i32 { return clamp(i32(params.r), 0, SIDE); }
            fn blur(n: i32, x: f32) -> f32 {
                var s = 0.0;
                for (var i = -n; i <= n; i++) { s += x; }
                return s;
            }";
        let most = rounds_with(taps, "sum = blur(taps(), x);").unwrap();
        assert!((17.0..20.0).contains(&most), "{most}");
        // Called in a loop it takes as often as long.
        let body = "for (var k = 0; k < 10; k++) { sum += blur(taps(), x); }";
        let most = rounds_with(taps, body).unwrap();
        assert!((180.0..260.0).contains(&most), "{most}");
        // One caller that says anything is enough.
        let body = "sum = blur(taps(), x) + blur(i32(x), x);";
        assert!(rounds_with(taps, body).is_err());
        // What nobody calls does nobody harm.
        assert_eq!(rounds_with("fn dead() { loop {} }", ""), Ok(0.0));
    }

    /// Functions of the kind every ray marcher has.
    const FIELD: &str = "fn half(x: f32) -> f32 { return x * 0.5; }
        fn hash(p: f32) -> f32 { return fract(sin(p * 127.1) * 43758.5); }
        fn smin(a: f32, b: f32, k: f32) -> f32 {
            let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
            return mix(b, a, h) - k * h * (1.0 - h);
        }
        fn ping(x: f32) -> f32 { return half(x) + 1.0; }
        fn pong(x: f32) -> f32 { return hash(x) * ping(x); }";

    #[test]
    fn a_function_may_be_given_what_it_returned() {
        for given in [
            "half(half(4.0))",
            "smin(smin(x, 0.5, 0.1), smin(sum, x, 0.2), 0.3)",
            "hash(hash(hash(x)))",
            // One gives it to the other, and back.
            "ping(pong(ping(pong(x))))",
            "pong(ping(x) + pong(sum))",
        ] {
            // What is around it says how often: nobody knows more, and nobody has to.
            let body = format!(
                "for (var i = 0; i < clamp(i32({given}), 1, 8); i++) {{ sum += x; }}
                for (var i = 0; i < 30; i++) {{ sum = smin(sum, {given}, 0.1); }}"
            );
            let most = rounds_with(FIELD, &body).unwrap_or_else(|why| panic!("{given}: {why:?}"));
            assert!((38.0..50.0).contains(&most), "{given}: {most}");
            // Without that it is not known, as for everything else that is not.
            let body = format!("for (var i = 0; i < i32({given} * x); i++) {{ sum += x; }}");
            assert_eq!(
                rounds_with(FIELD, &body),
                Err(vec![Fault::Endless]),
                "{given}"
            );
        }
        // By way of names, and of a variable that is stored into itself.
        for before in [
            "let a = half(x); let b = hash(a); let t = half(b);",
            "var t = x; for (var k = 0; k < 4; k++) { t = half(t) + smin(t, x, 0.1); }",
            "var t = x; var u = 0.0; t = half(u); u = hash(t); t = ping(u);",
        ] {
            let body = format!(
                "{before} for (var i = 0; i < min(i32(max(t, 1.0)), 8); i++) {{ sum += x; }}"
            );
            let most = rounds_with(FIELD, &body).unwrap_or_else(|why| panic!("{before}: {why:?}"));
            assert!((8.0..20.0).contains(&most), "{before}: {most}");
        }
        // What does not depend on it is known as well as ever.
        let body = "let t = hash(hash(x)); let n = i32(clamp(x, 0.0, 1.0) * 4.0);
            for (var i = 0; i < n; i++) { sum += t; }";
        let most = rounds_with(FIELD, body).unwrap();
        assert!((4.0..8.0).contains(&most), "{most}");
    }

    /// As on a thread that draws: they have less room than the first one.
    fn on_a_small_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|scope| {
            let thread = std::thread::Builder::new().stack_size(2 << 20);
            thread.spawn_scoped(scope, f).unwrap().join().unwrap()
        })
    }

    #[test]
    fn nothing_is_too_deep_for_a_small_stack() {
        use std::fmt::Write as _;

        let ends = "for (var i = 0; i < clamp(i32(t), 1, 8); i++) { sum += x; }";
        // One made of the other, three thousand times: that is known to the end.
        let mut names = "let a0 = clamp(x, 0.0, 1.0);\n".to_owned();
        for n in 1..3000 {
            let _ = writeln!(names, "let a{n} = a{} * 0.5 + 1.0;", n - 1);
        }
        let body = format!("{names} for (var i = 0; i < i32(a2999); i++) {{ sum += x; }}");
        let most = on_a_small_stack(|| rounds(&body)).unwrap();
        assert!((2.0..6.0).contains(&most), "{most}");
        // Variables, and functions: nobody goes on asking for ever.
        let mut variables = "var v0 = x;\n".to_owned();
        let mut functions = "fn step0(x: f32) -> f32 { return x * 0.5; }\n".to_owned();
        for n in 1..400 {
            let _ = writeln!(variables, "var v{n} = 0.0; v{n} = v{} + x;", n - 1);
            let _ = writeln!(
                functions,
                "fn step{n}(x: f32) -> f32 {{ return step{}(x + 1.0) * 0.5; }}",
                n - 1
            );
        }
        let body = format!("{variables} let t = v399; {ends}");
        let most = on_a_small_stack(|| rounds(&body)).unwrap();
        assert!((8.0..12.0).contains(&most), "{most}");
        let body = format!("let t = step399(x); {ends}");
        let most = on_a_small_stack(|| rounds_with(&functions, &body)).unwrap();
        assert!((8.0..12.0).contains(&most), "{most}");
    }

    #[test]
    fn many_ways_do_not_take_for_ever() {
        use std::fmt::Write as _;

        // Each asks for the one before in four ways, and every caller is one of the others.
        let mut functions = "fn step0(x: f32, y: f32) -> f32 { return x * 0.5 + y; }\n".to_owned();
        for n in 1..60 {
            let b = n - 1;
            let _ = writeln!(
                functions,
                "fn step{n}(x: f32, y: f32) -> f32 {{
                    var t = step{b}(step{b}(x, y), step{b}(y, x));
                    t = step{b}(t, step{b}(t, x)) + t;
                    return t;
                }}"
            );
        }
        let mut body = "let t = step59(x, sum);\n".to_owned();
        for _ in 0..40 {
            body += "for (var i = 0; i < clamp(i32(t), 1, 8); i++) { sum += x; }
                for (var i = 0; i < 64; i++) { sum += x; }\n";
        }
        let started = std::time::Instant::now();
        let most = on_a_small_stack(|| rounds_with(&functions, &body)).unwrap();
        let took = started.elapsed();
        assert!((40.0 * 72.0..40.0 * 80.0).contains(&most), "{most}");
        assert!(took.as_secs_f32() < 1.0, "{took:?}");
    }

    #[test]
    fn what_may_not_end_is_found() {
        for body in [
            "loop { sum += x; if (sum > 1.0) { break; } }",
            "while (sum < 1.0) { sum += x; }",
            "for (var i = 0; i < 64; ) { sum += x; }",
            "for (var i = 0; ; i++) { sum += x; if (x > 2.0) { break; } }",
            // Nobody knows the limit.
            "for (var i = 0; i < params.free; i++) { sum += x; }",
            "for (var i = 0; i < i32(x); i++) { sum += x; }",
            // What is no number can become any whole number.
            "for (var i = 0; i < i32(params.r / (params.r - 1.0)); i++) { sum += x; }",
            "for (var i = 0; i < i32(min(x, sum)); i++) { sum += x; }",
            // The wrong way, or not in every round.
            "for (var i = 0; i < 64; i--) { sum += x; }",
            "for (var i = 0; i < 64; i += 0) { sum += x; }",
            "for (var i = 0; i < 64; i += i32(x)) { sum += x; }",
            "var i = 0; while (i < 64) { sum += x; if (x > 0.5) { i++; } }",
            "var i = 0; while (i < 64) { if (x > 0.5) { continue; } i++; }",
            "var i = 0; loop { if (x > 0.5) { i++; continue; } if (i > 9) { break; } i++; }",
            // Set back by something.
            "for (var i = 0; i < 64; i++) { if (x > 0.5) { i = 0; } }",
            "for (var i = 0; i < 64; i++) { i -= 1; }",
            // Read once and never again.
            "var i = 0; let j = i; loop { if (j >= 10) { break; } i++; }",
            "var i = 0; let j = i; while (i < 10) { i = j + 1; }",
            // Past the largest number it begins again.
            "for (var i = 0; i <= 2147483647; i++) { sum += x; }",
            "for (var i = 8u; i >= 0u; i--) { sum += x; }",
            "var i = 2147483647; loop { i++; if (i >= 10) { break; } }",
            // Stepped over.
            "for (var i = 0; i != 9; i += 2) { sum += x; }",
            "var i = 0; loop { i++; if (i == 0) { break; } }",
            // Too large to become larger.
            "for (var t = 0.0; t < 1e9; t += 0.5) { sum += x; }",
            // 0 times 2.
            "for (var i = 0; i < 64; i *= 2) { sum += x; }",
            // The `break` is the switch's.
            "var i = 0; loop { switch i { case 9: { break; } default: {} } i++; }",
            // Counted by another loop, who knows how often.
            "for (var i = 0; i < 9; i++) { for (var k = 0; k < 9; k++) { i++; } }",
        ] {
            assert_eq!(rounds(body), Err(vec![Fault::Endless]), "{body}");
        }
        // Lent to a function that may write there.
        let back = "fn back(p: ptr<function, i32>) { *p = 0; }";
        let body = "for (var i = 0; i < 64; i++) { back(&i); }";
        assert_eq!(rounds_with(back, body), Err(vec![Fault::Endless]));
    }

    #[test]
    fn too_much_is_too_much() {
        let body =
            "for (var i = 0; i < 1000; i++) { for (var j = 0; j < 1000; j++) { sum += x; } }";
        let Err(faults) = rounds(body) else {
            panic!("a million rounds")
        };
        assert!(matches!(faults[..], [Fault::TooMany(n)] if n > 9e5));
        // Several that are not too much alone.
        let one = "for (var i = 0; i < 40000; i++) { sum += x; }";
        assert!(rounds(one).is_ok());
        assert!(rounds(&format!("{one} {one}")).is_err());
        // Only one side of an `if` is gone through.
        assert!(rounds(&format!("if (x > 0.5) {{ {one} }} else {{ {one} }}")).is_ok());
    }
}
