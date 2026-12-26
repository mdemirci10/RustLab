//! Classes written with `classdef`: definitions, objects and what can be done with them.
use crate::ast::*;
use crate::index;
use crate::interp::{assign_into, descend, FileCtx, Frame, Interp, Step, UserFunc};
use crate::ops;
use crate::value::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// Hidden property holding the value of classes derived from `double`, `int32`, ...
const DATA: &str = "#data";
/// Hidden property holding the member numbers of an enumeration.
const ENUM: &str = "#enum";

#[derive(Clone, PartialEq, Debug)]
pub enum Access {
    Public,
    Protected,
    Private,
    Only(Vec<String>),
}
pub struct Prop {
    pub name: Rc<str>,
    pub owner: Rc<str>,
    get: Access,
    set: Access,
    pub constant: bool,
    pub dependent: bool,
    pub hidden: bool,
    observable: bool,
    abstract_: bool,
    decl: Option<Decl>,
    ctx: Rc<FileCtx>,
    default: RefCell<Option<Value>>,
    getter: RefCell<Option<Rc<UserFunc>>>,
    setter: RefCell<Option<Rc<UserFunc>>>,
}
pub struct Method {
    pub func: Rc<UserFunc>,
    pub owner: Rc<str>,
    pub is_static: bool,
    pub hidden: bool,
    abstract_: bool,
    access: Access,
}
pub struct ClassDef {
    pub name: Rc<str>,
    pub supers: Vec<Rc<ClassDef>>,
    /// Names of every class this one derives from, itself included.
    pub ancestors: Vec<Rc<str>>,
    pub handle: bool,
    dynamic: bool,
    is_abstract: bool,
    pub props: Vec<Rc<Prop>>,
    pub methods: HashMap<Rc<str>, Rc<Method>>,
    ctor: Option<Rc<UserFunc>>,
    /// Superclasses whose constructors the constructor calls itself.
    explicit: Vec<Rc<str>>,
    pub events: Vec<Rc<str>>,
    pub enums: Vec<(Rc<str>, Vec<Expr>)>,
    members: RefCell<Vec<Value>>,
    /// Properties whose elements are the elements of the object itself.
    pub parallel: Vec<usize>,
    /// Property holding the variables of a table.
    pub columns: Option<usize>,
    base: Option<Class>,
    enum_slot: Option<usize>,
    pub overloads: bool,
    ctx: Rc<FileCtx>,
}
impl ClassDef {
    pub fn is_a(&self, n: &str) -> bool {
        // One class stands for all kinds of graphics objects.
        if n.starts_with("matlab.ui.") || n.starts_with("matlab.graphics.") {
            return &*self.name == "matlab.graphics.Graphics";
        }
        self.ancestors.iter().any(|a| &**a == n)
    }
    pub fn slot(&self, n: &str) -> Option<usize> {
        self.props.iter().position(|p| &*p.name == n)
    }
    fn ancestor(self: &Rc<Self>, n: &str) -> Option<Rc<ClassDef>> {
        if &*self.name == n {
            return Some(self.clone());
        }
        self.supers.iter().find_map(|s| s.ancestor(n))
    }
}

pub struct Handle {
    pub id: u64,
    cls: Rc<ClassDef>,
    props: RefCell<Vec<Value>>,
    extra: RefCell<Vec<(Rc<str>, Value)>>,
    valid: Cell<bool>,
    /// Event name and listener object.
    listeners: RefCell<Vec<(String, Value)>>,
}
thread_local! {
    static NEXT_ID: Cell<u64> = const { Cell::new(1) };
    static WAITING: Cell<bool> = const { Cell::new(false) };
    /// Objects nobody refers to any more, whose `delete` method is still to run.
    static DROPPED: RefCell<Vec<Value>> = const { RefCell::new(vec![]) };
}
impl Handle {
    fn new(cls: Rc<ClassDef>, props: Vec<Value>) -> Self {
        let id = NEXT_ID.with(|n| n.replace(n.get() + 1));
        Handle { id, cls, props: RefCell::new(props), extra: Default::default(), valid: Cell::new(true), listeners: Default::default() }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.valid.get() || !self.cls.methods.contains_key("delete") {
            return;
        }
        // The thread is ending: nothing can run any more.
        if DROPPED.try_with(|_| ()).is_err() {
            return;
        }
        let h = Handle {
            id: self.id,
            cls: self.cls.clone(),
            props: RefCell::new(self.props.take()),
            extra: RefCell::new(self.extra.take()),
            valid: Cell::new(true),
            listeners: RefCell::new(self.listeners.take()),
        };
        let v = ObjArr { cls: self.cls.clone(), elems: Arr::new(vec![1, 1], vec![Inst::Ref(Rc::new(h))]) }.into();
        // Gone already when the thread itself is ending.
        let left = DROPPED.try_with(move |d| match d.try_borrow_mut() {
            Ok(mut d) => {
                d.push(v);
                None
            }
            Err(_) => Some(v),
        });
        if let Ok(Some(Value::Obj(o))) = &left {
            if let Some(Inst::Ref(h)) = o.elems.data.first() {
                h.valid.set(false);
            }
        }
        let _ = WAITING.try_with(|w| w.set(true));
    }
}
pub fn destructors_waiting() -> bool {
    WAITING.with(|w| w.get())
}

#[derive(Clone)]
pub enum Inst {
    Val(Vec<Value>),
    Ref(Rc<Handle>),
    /// An element created by growing an array, before it is filled in.
    Hole,
}
#[derive(Clone)]
pub struct ObjArr {
    pub cls: Rc<ClassDef>,
    pub elems: Arr<Inst>,
}
impl ObjArr {
    fn one(cls: &Rc<ClassDef>, i: Inst) -> ObjArr {
        let cls = if let Inst::Ref(h) = &i { h.cls.clone() } else { cls.clone() };
        ObjArr { cls, elems: Arr::new(vec![1, 1], vec![i]) }
    }
    /// The value in slot `s` of the first element.
    pub fn slot(&self, s: usize) -> Value {
        match self.elems.data.first() {
            Some(Inst::Val(p)) => p[s].clone(),
            Some(Inst::Ref(h)) => h.props.borrow()[s].clone(),
            _ => Value::empty(),
        }
    }
    pub fn put(&mut self, s: usize, v: Value) {
        match self.elems.data.first_mut() {
            Some(Inst::Val(p)) => p[s] = v,
            Some(Inst::Ref(h)) => h.props.borrow_mut()[s] = v,
            _ => {}
        }
    }
    pub fn dims(&self) -> Vec<usize> {
        if let Some(c) = self.cls.columns {
            let Value::Cell(c) = self.slot(c) else { return vec![0, 0] };
            let rows = match self.cls.slot("rows") {
                Some(r) => self.slot(r).scalar().unwrap_or(0.0) as usize,
                None => c.data.first().map_or(0, |v| v.dims()[0]),
            };
            return vec![rows, c.data.len()];
        }
        match self.cls.parallel.first() {
            Some(p) => self.slot(*p).dims(),
            None => self.elems.dims.clone(),
        }
    }
    /// The numbers behind an object of a class derived from a numeric one.
    pub fn number(&self) -> Option<&Rc<Tensor>> {
        self.cls.base?;
        match self.elems.data.first()? {
            Inst::Val(p) => match &p[self.cls.parallel[0]] {
                Value::Num(t) => Some(t),
                _ => None,
            },
            _ => None,
        }
    }
    /// Apply `f` to the parallel properties, or `g` to the array of elements.
    pub fn each(&self, f: impl Fn(&Value) -> Value, g: impl Fn(&Arr<Inst>) -> Arr<Inst>) -> ObjArr {
        if self.cls.parallel.is_empty() {
            let elems = g(&self.elems);
            let cls = match &elems.data[..] {
                [Inst::Ref(h)] => h.cls.clone(),
                _ => self.cls.clone(),
            };
            return ObjArr { cls, elems };
        }
        let mut r = self.clone();
        for &s in &self.cls.parallel {
            r.put(s, f(&self.slot(s)));
        }
        r
    }
    pub fn zip_mut(&mut self, o: &ObjArr, f: impl Fn(&mut Value, &Value) -> R<()>) -> R<()> {
        let mut new = vec![];
        for &s in &self.cls.parallel {
            let mut v = self.slot(s);
            f(&mut v, &o.slot(s))?;
            new.push((s, v));
        }
        for (s, v) in new {
            self.put(s, v);
        }
        Ok(())
    }
    /// An empty array of the same class.
    pub fn none(&self) -> ObjArr {
        self.each(|v| index::take(v, &[], vec![0, 0]), |_| Arr::new(vec![0, 0], vec![]))
    }
    pub fn at(&self, i: usize) -> Value {
        if !self.cls.parallel.is_empty() || self.cls.columns.is_some() {
            return self.clone().into();
        }
        ObjArr::one(&self.cls, self.elems.data[i].clone()).into()
    }
    fn count(&self) -> usize {
        if self.cls.parallel.is_empty() && self.cls.columns.is_none() { self.elems.data.len() } else { 1 }
    }
    pub fn enum_names(&self) -> Option<Vec<Rc<str>>> {
        let Value::Num(t) = self.slot(self.cls.enum_slot?) else { return None };
        Some(t.re.iter().map(|i| self.cls.enums[*i as usize].0.clone()).collect())
    }
    pub fn same(&self, o: &ObjArr, nan: bool) -> bool {
        if self.dims() != o.dims() || !Rc::ptr_eq(&self.cls, &o.cls) && self.cls.name != o.cls.name {
            return false;
        }
        if self.cls.is_a("mstime_") {
            // Formats do not matter.
            let s = self.cls.parallel[0];
            return crate::builtins::same(&self.slot(s), &o.slot(o.cls.parallel[0]), nan);
        }
        let same = |a: &[Value], b: &[Value]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| crate::builtins::same(x, y, nan));
        self.elems.data.iter().zip(&o.elems.data).all(|(a, b)| match (a, b) {
            (Inst::Val(a), Inst::Val(b)) => same(a, b),
            (Inst::Ref(a), Inst::Ref(b)) => Rc::ptr_eq(a, b) || a.cls.name == b.cls.name && same(&a.props.borrow(), &b.props.borrow()),
            _ => false,
        })
    }
    /// Names and values of the properties of the first element that a file keeps.
    pub fn stored(&self) -> Vec<(String, Value)> {
        self.cls.props.iter().enumerate().filter(|p| !p.1.constant && !p.1.dependent).map(|(i, p)| (p.name.to_string(), self.slot(i))).collect()
    }
    /// Sizes of everything stored in the object.
    pub fn values(&self) -> Vec<Value> {
        self.elems.data.iter().flat_map(|e| if let Inst::Val(p) = e { p.clone() } else { vec![] }).collect()
    }
}

/// What to do at the end of an assignment target.
pub enum Edit {
    Put(Value),
    Delete,
}

fn flag(a: &Attrs, n: &str) -> bool {
    a.iter().any(|(k, v)| &**k == n && !matches!(v, Some(Expr::Num(v, _)) if v.is_logical()) && !matches!(v, Some(Expr::Ident(f)) if &**f == "false"))
}
/// The class in `?Class`.
fn meta_name(e: &Expr) -> Option<String> {
    match e {
        Expr::Index(_, a) => match &a[..] {
            [Expr::Str(_, s, _)] => Some(s.clone()),
            _ => None,
        },
        _ => None,
    }
}
fn access(e: &Expr) -> R<Access> {
    let name = |s: &str| match s.to_lowercase().as_str() {
        "public" => Access::Public,
        "protected" => Access::Protected,
        "private" | "immutable" | "none" => Access::Private,
        _ => Access::Only(vec![s.into()]),
    };
    Ok(match e {
        Expr::Ident(s) => name(s),
        Expr::Str(_, s, _) => name(s),
        Expr::Cell(r) => Access::Only(r.iter().flatten().filter_map(meta_name).collect()),
        e if meta_name(e).is_some() => Access::Only(meta_name(e).into_iter().collect()),
        _ => return err("Invalid access level. Use public, protected, or private."),
    })
}
fn attr_access(a: &Attrs, names: &[&str]) -> R<Access> {
    for n in names {
        if let Some((_, Some(e))) = a.iter().find(|x| &*x.0 == *n) {
            return access(e);
        }
    }
    Ok(Access::Public)
}
/// Superclass constructors called in a constructor body.
fn super_calls(b: &Block, out: &str, v: &mut Vec<Rc<str>>) {
    let mut look = |e: &Expr| {
        let e = if let Expr::Index(b, _) = e { b } else { e };
        if let Expr::Super(m, c) = e {
            if &**m == out {
                v.push(c.clone());
            }
        }
    };
    let mut inner: Vec<&Block> = vec![];
    for s in b {
        match &s.kind {
            StmtKind::Expr(e, _) | StmtKind::Assign(_, e, _) => look(e),
            StmtKind::If(a, o) => {
                inner.extend(a.iter().map(|x| &x.1));
                inner.extend(o);
            }
            StmtKind::Switch(_, a, o) => {
                inner.extend(a.iter().map(|x| &x.1));
                inner.extend(o);
            }
            StmtKind::Try(a, _, b) => inner.extend([a, b]),
            _ => {}
        }
    }
    for b in inner {
        super_calls(b, out, v);
    }
}

/// The classes of things in a chart differ in their names only.
macro_rules! sf {
    ($n:literal) => {
        (concat!("Stateflow.", $n), concat!("classdef ", $n, " < Stateflow.Object\nmethods\nfunction o = ", $n, "(varargin)\no@Stateflow.Object('", $n, "', varargin{:});\nend\nend\nend\n"))
    };
}
/// Classes provided by the program itself: name and definition.
const LIB: &[(&str, &str)] = &[
    ("Stateflow.Object", include_str!("builtins/classes/SfObject.m")),
    ("Simulink.Root", include_str!("builtins/classes/SfRoot.m")),
    ("Simulink.BlockDiagram", include_str!("builtins/classes/SfModel.m")),
    sf!("Chart"),
    sf!("StateTransitionTableChart"),
    sf!("TruthTableChart"),
    sf!("State"),
    sf!("AtomicSubchart"),
    sf!("Box"),
    sf!("AtomicBox"),
    sf!("Junction"),
    sf!("Function"),
    sf!("EMFunction"),
    sf!("TruthTable"),
    sf!("SimulinkFunction"),
    sf!("Transition"),
    sf!("Data"),
    sf!("Event"),
    ("onCleanup", include_str!("builtins/classes/onCleanup.m")),
    ("matlab.System", include_str!("builtins/classes/System.m")),
    ("Simulink.NumericType", include_str!("builtins/classes/NumericType.m")),
    ("Simulink.IntEnumType", include_str!("builtins/classes/IntEnumType.m")),
    ("Simulink.Bus", include_str!("builtins/classes/Bus.m")),
    ("Simulink.BusElement", include_str!("builtins/classes/BusElement.m")),
    ("event.EventData", include_str!("builtins/classes/EventData.m")),
    ("event.listener", include_str!("builtins/classes/listener.m")),
    ("mstime_", include_str!("builtins/classes/mstime_.m")),
    ("datetime", include_str!("builtins/classes/datetime.m")),
    ("duration", include_str!("builtins/classes/duration.m")),
    ("calendarDuration", include_str!("builtins/classes/calendarDuration.m")),
    ("categorical", include_str!("builtins/classes/categorical.m")),
    ("tabular_", include_str!("builtins/classes/tabular_.m")),
    ("table", include_str!("builtins/classes/table.m")),
    ("timetable", include_str!("builtins/classes/timetable.m")),
    ("matlab.graphics.Graphics", include_str!("builtins/classes/Graphics.m")),
    ("matlab.apps.AppBase", include_str!("builtins/classes/AppBase.m")),
    ("timer", include_str!("builtins/classes/timer.m")),
    ("lti", include_str!("builtins/classes/lti.m")),
    ("tf", include_str!("builtins/classes/tf.m")),
    ("zpk", include_str!("builtins/classes/zpk.m")),
    ("ss", include_str!("builtins/classes/ss.m")),
    ("pid", include_str!("builtins/classes/pid.m")),
    ("frd", include_str!("builtins/classes/frd.m")),
    ("iddata", include_str!("builtins/classes/iddata.m")),
    ("idmodel", include_str!("builtins/classes/idmodel.m")),
    ("idpoly", include_str!("builtins/classes/idpoly.m")),
    ("idtf", include_str!("builtins/classes/idtf.m")),
    ("idss", include_str!("builtins/classes/idss.m")),
    ("digitalFilter", include_str!("builtins/classes/digitalFilter.m")),
    ("GeneralizedLinearModel", include_str!("builtins/classes/GeneralizedLinearModel.m")),
    ("NonLinearModel", include_str!("builtins/classes/NonLinearModel.m")),
    ("optimvarinfo_", include_str!("builtins/classes/optimvarinfo_.m")),
    ("OptimizationExpression", include_str!("builtins/classes/OptimizationExpression.m")),
    ("OptimizationConstraint", include_str!("builtins/classes/OptimizationConstraint.m")),
    ("OptimizationProblem", include_str!("builtins/classes/OptimizationProblem.m")),
    ("MultiStart", include_str!("builtins/classes/MultiStart.m")),
    ("GlobalSearch", include_str!("builtins/classes/GlobalSearch.m")),
    ("gf", include_str!("builtins/classes/gf.m")),
    ("comm.SymbolSynchronizer", include_str!("builtins/classes/SymbolSynchronizer.m")),
    ("comm.CarrierSynchronizer", include_str!("builtins/classes/CarrierSynchronizer.m")),
    ("comm.RayleighChannel", include_str!("builtins/classes/RayleighChannel.m")),
    ("comm.ErrorRate", include_str!("builtins/classes/CommErrorRate.m")),
    ("comm.PulseFilter_", include_str!("builtins/classes/CommPulseFilter.m")),
    ("comm.RaisedCosineTransmitFilter", include_str!("builtins/classes/CommTransmitFilter.m")),
    ("comm.RaisedCosineReceiveFilter", include_str!("builtins/classes/CommReceiveFilter.m")),
    ("comm.AWGNChannel", include_str!("builtins/classes/CommAWGNChannel.m")),
    ("comm.RicianChannel", "classdef RicianChannel < comm.RayleighChannel\nproperties, KFactor = 3; end\nmethods\nfunction o = RicianChannel(varargin), setProperties(o, nargin, varargin{:}); end\nend\nmethods (Access = protected)\nfunction k = kfactor_(o), k = o.KFactor(:).'; if any(k < 0), error('comm:channel:kfactor', 'KFactor must not be negative.'); end, end\nend\nend\n"),
    ("dltape_", include_str!("builtins/classes/dltape_.m")),
    ("dlarray", include_str!("builtins/classes/dlarray.m")),
    ("dlnetwork", include_str!("builtins/classes/dlnetwork.m")),
    ("nnet.cnn.layer.Layer", include_str!("builtins/classes/Layer.m")),
    ("SeriesNetwork", include_str!("builtins/classes/SeriesNetwork.m")),
    ("network", include_str!("builtins/classes/network.m")),
    ("cvpartition", include_str!("builtins/classes/cvpartition.m")),
    ("learned_", include_str!("builtins/classes/learned_.m")),
    ("TreeBagger", include_str!("builtins/classes/TreeBagger.m")),
    ("gmdistribution", include_str!("builtins/classes/gmdistribution.m")),
    ("ClassificationTree", "classdef ClassificationTree < learned_\nend\n"),
    ("ClassificationKNN", "classdef ClassificationKNN < learned_\nend\n"),
    ("ClassificationSVM", "classdef ClassificationSVM < learned_\nend\n"),
    ("ClassificationECOC", "classdef ClassificationECOC < learned_\nend\n"),
    ("ClassificationNaiveBayes", "classdef ClassificationNaiveBayes < learned_\nend\n"),
    ("ClassificationDiscriminant", "classdef ClassificationDiscriminant < learned_\nend\n"),
    ("ClassificationLinear", "classdef ClassificationLinear < learned_\nend\n"),
    ("ClassificationEnsemble", "classdef ClassificationEnsemble < learned_\nend\n"),
    ("RegressionTree", "classdef RegressionTree < learned_\nend\n"),
    ("RegressionLinear", "classdef RegressionLinear < learned_\nend\n"),
    ("RegressionSVM", "classdef RegressionSVM < learned_\nend\n"),
    ("RegressionGP", "classdef RegressionGP < learned_\nend\n"),
    ("RegressionEnsemble", "classdef RegressionEnsemble < learned_\nend\n"),
    ("ProbDist", include_str!("builtins/classes/ProbDist.m")),
    ("fittype", include_str!("builtins/classes/fittype.m")),
    ("cfit", include_str!("builtins/classes/cfit.m")),
    ("strel", include_str!("builtins/classes/strel.m")),
    ("geotform_", include_str!("builtins/classes/geotform_.m")),
    ("affine2d", include_str!("builtins/classes/affine2d.m")),
    ("projective2d", include_str!("builtins/classes/projective2d.m")),
    ("affinetform2d", include_str!("builtins/classes/affinetform2d.m")),
    ("projtform2d", include_str!("builtins/classes/projtform2d.m")),
    ("rigidtform2d", include_str!("builtins/classes/rigidtform2d.m")),
    ("simtform2d", include_str!("builtins/classes/simtform2d.m")),
    ("imref2d", include_str!("builtins/classes/imref2d.m")),
    ("cornerPoints", include_str!("builtins/classes/cornerPoints.m")),
    ("opticalFlow", include_str!("builtins/classes/opticalFlow.m")),
    ("opticalFlowHS", include_str!("builtins/classes/opticalFlowHS.m")),
    ("opticalFlowLK", include_str!("builtins/classes/opticalFlowLK.m")),
    ("cameraIntrinsics", include_str!("builtins/classes/cameraIntrinsics.m")),
    ("vision.KalmanFilter", include_str!("builtins/classes/KalmanFilter.m")),
    ("vision.ForegroundDetector", include_str!("builtins/classes/ForegroundDetector.m")),
    ("vision.BlobAnalysis", include_str!("builtins/classes/BlobAnalysis.m")),
    ("vision.VideoPlayer", include_str!("builtins/classes/VideoPlayer.m")),
    ("Simulink.ModelWorkspace", include_str!("builtins/classes/ModelWorkspace.m")),
    ("LinearModel", include_str!("builtins/classes/LinearModel.m")),
];

/// Files with several classes, and the package these belong to. Each begins with `classdef`.
const PACKS: &[(&str, &str)] = &[("phased.", include_str!("builtins/classes/phased.m")), ("", include_str!("builtins/classes/tracking.m"))];

/// Name and definition of every class provided by the program.
fn lib() -> &'static [(String, &'static str)] {
    static ALL: std::sync::OnceLock<Vec<(String, &str)>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut v: Vec<_> = LIB.iter().map(|x| (x.0.to_string(), x.1)).collect();
        for (pack, src) in PACKS {
            let at: Vec<usize> = src.match_indices("\nclassdef ").map(|m| m.0 + 1).chain([src.len()]).collect();
            v.extend(at.windows(2).map(|w| (format!("{pack}{}", src[w[0]..].split_whitespace().nth(1).unwrap()), &src[w[0]..w[1]])));
        }
        v
    })
}
/// Names of the classes provided by the program.
pub fn lib_names() -> impl Iterator<Item = &'static str> {
    lib().iter().map(|x| x.0.as_str())
}

impl Interp {
    /// The class of the given name, loading its file when needed.
    pub fn class(&mut self, n: &str) -> R<Option<Rc<ClassDef>>> {
        let n = if n.starts_with("matlab.ui.") { "matlab.graphics.Graphics" } else { n };
        if let Some(p) = self.dir_cache.get(n).cloned() {
            return self.load_class(&p);
        }
        if let Some(c) = self.classes.get(n) {
            return Ok(Some(c.clone()));
        }
        if let Some((name, src)) = lib().iter().find(|x| x.0 == n) {
            let ctx = Rc::new(FileCtx { lib: true, ..Default::default() });
            let c = self.define(crate::parser::parse(src)?, &ctx, name, vec![])?;
            return Ok(Some(c));
        }
        Ok(None)
    }
    pub fn is_lib_class(n: &str) -> bool {
        lib().iter().any(|x| x.0 == n)
    }
    pub(crate) fn define(&mut self, mut p: Program, ctx: &Rc<FileCtx>, name: &str, files: Vec<FuncDef>) -> R<Rc<ClassDef>> {
        let ast = p.class.take().ok_or_else(|| MError::new("", "The file must contain a class definition."))?;
        let new = |def: FuncDef| Rc::new(UserFunc { def: Rc::new(def), ctx: ctx.clone(), persistent: Default::default(), env: None });
        for f in p.funcs {
            ctx.funcs.borrow_mut().insert(f.name.clone(), new(f));
        }
        let name: Rc<str> = name.into();
        let short: Rc<str> = name.rsplit('.').next().unwrap().into();
        if *ast.name != *short {
            return err_id("MATLAB:class:invalidClassName", format!("The name of the class '{}' must match the name of its file '{short}'.", ast.name));
        }
        let mut c = ClassDef {
            name: name.clone(),
            supers: vec![],
            ancestors: vec![name.clone()],
            handle: false,
            dynamic: false,
            is_abstract: flag(&ast.attrs, "Abstract"),
            props: vec![],
            methods: HashMap::new(),
            ctor: None,
            explicit: vec![],
            events: ast.events,
            enums: ast.enums,
            members: Default::default(),
            parallel: vec![],
            columns: None,
            base: None,
            enum_slot: None,
            overloads: false,
            ctx: ctx.clone(),
        };
        for s in &ast.supers {
            c.ancestors.push(s.clone());
            if let Some(b) = Class::from_name(s) {
                c.base = Some(b);
                continue;
            }
            match &**s {
                "handle" | "matlab.mixin.Copyable" | "matlab.mixin.SetGet" | "matlab.mixin.SetGetExactNames" | "hgsetget" => c.handle = true,
                "dynamicprops" => {
                    c.handle = true;
                    c.dynamic = true;
                }
                "matlab.mixin.Heterogeneous" | "matlab.mixin.CustomDisplay" | "matlab.mixin.Scalar" => {}
                _ => {
                    let Some(b) = self.class(s)? else {
                        return err_id("MATLAB:class:InvalidSuperClass", format!("The specified superclass '{s}' contains a parse error, cannot be found on MATLAB's search path, or is shadowed by another file with the same name.").replace("MATLAB's", "the"));
                    };
                    c.handle |= b.handle;
                    c.dynamic |= b.dynamic;
                    c.base = c.base.or(b.base);
                    c.overloads |= b.overloads;
                    for a in &b.ancestors {
                        if !c.ancestors.contains(a) {
                            c.ancestors.push(a.clone());
                        }
                    }
                    c.events.extend(b.events.iter().cloned());
                    c.supers.push(b);
                }
            }
        }
        if c.handle && !c.is_a("handle") {
            c.ancestors.push("handle".into());
        }
        // --- properties: the class's own first, then the inherited ones ---
        let hidden = |n: &str| {
            Rc::new(Prop {
                name: n.into(),
                owner: name.clone(),
                get: Access::Private,
                set: Access::Private,
                constant: false,
                dependent: false,
                hidden: true,
                observable: false,
                abstract_: false,
                decl: None,
                ctx: ctx.clone(),
                default: Default::default(),
                getter: Default::default(),
                setter: Default::default(),
            })
        };
        if c.base.is_some() {
            c.props.push(hidden(DATA));
        }
        if !c.enums.is_empty() {
            c.props.push(hidden(ENUM));
        }
        for (a, d) in ast.props {
            if c.props.iter().any(|p| p.name == d.name) {
                return err(format!("The property '{}' is defined twice in class '{name}'.", d.name));
            }
            let constant = flag(&a, "Constant");
            c.props.push(Rc::new(Prop {
                name: d.name.clone(),
                owner: name.clone(),
                get: attr_access(&a, &["GetAccess", "Access"])?,
                set: attr_access(&a, &["SetAccess", "Access"])?,
                constant,
                dependent: flag(&a, "Dependent"),
                hidden: flag(&a, "Hidden"),
                observable: flag(&a, "SetObservable"),
                abstract_: flag(&a, "Abstract"),
                decl: Some(d),
                ctx: ctx.clone(),
                default: Default::default(),
                getter: Default::default(),
                setter: Default::default(),
            }));
        }
        for s in &c.supers {
            for p in &s.props {
                if c.slot(&p.name).is_none() {
                    c.props.push(p.clone());
                }
            }
        }
        if c.base.is_some() {
            c.parallel.push(c.slot(DATA).unwrap());
        }
        c.enum_slot = c.slot(ENUM);
        c.parallel.extend(c.enum_slot);
        for (k, v) in &ast.attrs {
            let slots = |c: &ClassDef| -> Vec<usize> { if let Some(Expr::Str(_, s, _)) = v { s.split(' ').filter_map(|n| c.slot(n)).collect() } else { vec![] } };
            match &**k {
                // Not part of the language: used by the classes in builtins/classes.
                "ArrayLike" => c.parallel = slots(&c),
                "TableLike" => c.columns = slots(&c).first().copied(),
                _ => {}
            }
        }
        if c.parallel.is_empty() {
            c.parallel = c.supers.iter().find(|s| !s.parallel.is_empty()).map_or(vec![], |s| s.parallel.iter().filter_map(|i| c.slot(&s.props[*i].name)).collect());
        }
        if c.columns.is_none() {
            c.columns = c.supers.iter().find_map(|s| s.columns.and_then(|i| c.slot(&s.props[i].name)));
        }
        // --- methods ---
        for s in &c.supers {
            for (k, m) in &s.methods {
                let keep = c.methods.get(k).is_some_and(|o| !o.abstract_);
                if !keep {
                    c.methods.insert(k.clone(), m.clone());
                }
            }
        }
        let plain: Rc<Attrs> = Default::default();
        let all = ast.methods.into_iter().chain(files.into_iter().map(|f| (plain.clone(), f)));
        for (a, f) in all {
            let n = f.name.clone();
            if n == short {
                if let Some(o) = f.outs.first() {
                    super_calls(&f.body, o, &mut c.explicit);
                }
                c.ctor = Some(new(f));
                continue;
            }
            if let Some((k, p)) = n.split_once('.') {
                let Some(i) = c.slot(p).filter(|i| c.props[*i].owner == name) else {
                    return err(format!("Cannot specify a '{k}' function for property '{p}' in class '{name}', because that property is not defined by that class."));
                };
                *(if k == "get" { &c.props[i].getter } else { &c.props[i].setter }).borrow_mut() = Some(new(f));
                continue;
            }
            let m = Method {
                owner: name.clone(),
                is_static: flag(&a, "Static"),
                hidden: flag(&a, "Hidden"),
                abstract_: flag(&a, "Abstract"),
                access: attr_access(&a, &["Access"])?,
                func: new(f),
            };
            c.overloads |= matches!(&*n, "subsref" | "subsasgn");
            c.methods.insert(n, Rc::new(m));
        }
        c.is_abstract |= c.methods.values().any(|m| m.abstract_) || c.props.iter().any(|p| p.abstract_);
        self.overloads |= c.overloads;
        let c = Rc::new(c);
        *ctx.class.borrow_mut() = Rc::downgrade(&c);
        self.classes.insert(name, c.clone());
        Ok(c)
    }

    // ---- who may do what ----

    /// Class whose code is running.
    fn inside(&self) -> Option<Rc<ClassDef>> {
        self.frames.last()?.ctx.as_ref()?.class.borrow().upgrade()
    }
    /// Is the running code part of `c` or of one of its superclasses?
    fn within(&self, c: &ClassDef) -> bool {
        self.inside().is_some_and(|i| c.is_a(&i.name))
    }
    /// A method that only the class whose code is running may call.
    pub(crate) fn restricted(&self, n: &str) -> bool {
        self.inside().is_some_and(|c| c.methods.get(n).is_some_and(|m| m.access != Access::Public))
    }
    fn allowed(&self, a: &Access, owner: &str) -> bool {
        if *a == Access::Public {
            return true;
        }
        let Some(i) = self.inside() else { return false };
        *i.name == *owner
            || match a {
                Access::Protected => i.is_a(owner) || self.classes.get(owner).is_some_and(|o| o.is_a(&i.name)),
                Access::Only(l) => l.iter().any(|n| i.is_a(n)),
                _ => false,
            }
    }

    // ---- creating objects ----

    fn default_of(&mut self, p: &Prop) -> R<Value> {
        if let Some(v) = &*p.default.borrow() {
            return Ok(v.clone());
        }
        let v = match &p.decl {
            Some(d) => {
                self.frames.push(Frame { name: p.owner.to_string(), ctx: Some(p.ctx.clone()), ..Default::default() });
                let r = match &d.default {
                    Some(e) => self.eval(e).and_then(|v| self.validate(d, v)),
                    None => self.blank_value(d),
                };
                self.frames.pop();
                r?
            }
            None => Value::empty(),
        };
        *p.default.borrow_mut() = Some(v.clone());
        Ok(v)
    }
    /// Value of a property that has a declared type but no default.
    fn blank_value(&mut self, d: &Decl) -> R<Value> {
        let dims: Vec<usize> = match &d.dims {
            Some(v) => v.iter().map(|x| x.unwrap_or(0)).collect(),
            None => vec![0, 0],
        };
        let n = dims.iter().product();
        Ok(match d.class.as_deref() {
            Some("string") => Arr::new(dims, vec![String::new(); n]).into(),
            Some("cell") => Arr::new(dims, vec![Value::empty(); n]).into(),
            Some("struct") => StructArr { keys: vec![], elems: Arr::new(dims, vec![vec![]; n]), cls: None }.into(),
            Some(c) if Class::from_name(c).is_some() => Tensor::with_class(dims, vec![0.0; n], Class::from_name(c).unwrap()).into(),
            Some(c) if n > 0 => match self.class(c)? {
                Some(c) if !c.is_abstract && c.enums.is_empty() => self.construct(&c, vec![])?,
                _ => Value::empty(),
            },
            _ => Tensor::zeros(&dims).into(),
        })
    }
    pub(crate) fn blank(&mut self, c: &Rc<ClassDef>) -> R<ObjArr> {
        let mut v = Vec::with_capacity(c.props.len());
        for p in &c.props {
            v.push(if p.constant || p.dependent { Value::empty() } else { self.default_of(p)? });
        }
        if let Some(b) = c.base {
            v[c.slot(DATA).unwrap()] = Tensor::with_class(vec![1, 1], vec![0.0], b).into();
        }
        Ok(ObjArr::one(c, if c.handle { Inst::Ref(Rc::new(Handle::new(c.clone(), v))) } else { Inst::Val(v) }))
    }
    pub fn construct(&mut self, c: &Rc<ClassDef>, args: Vec<Value>) -> R<Value> {
        if !c.enums.is_empty() {
            return match &args[..] {
                [v] => self.to_enum(c, v),
                _ => err(format!("Use '{}.<member>' to refer to a member of the enumeration.", c.name)),
            };
        }
        if c.is_abstract {
            return err_id("MATLAB:class:abstract", format!("Abstract classes cannot be instantiated. Class '{}' defines abstract methods and/or properties.", c.name));
        }
        // Evaluating the default values must not lose the names of the arguments.
        let names = std::mem::take(&mut self.arg_names);
        let this = self.blank(c)?.into();
        self.arg_names = names;
        self.init(c, this, args)
    }
    fn init(&mut self, c: &Rc<ClassDef>, mut this: Value, args: Vec<Value>) -> R<Value> {
        fn has_ctor(c: &ClassDef) -> bool {
            c.ctor.is_some() || c.supers.iter().any(|s| has_ctor(s))
        }
        let Some(f) = c.ctor.clone() else {
            let up: Vec<_> = c.supers.iter().filter(|s| has_ctor(s)).cloned().collect();
            if let [s] = &up[..] {
                return self.init(s, this, args);
            }
            for s in up {
                this = self.init(&s, this, vec![])?;
            }
            return match (args.len(), c.base, &mut this) {
                (0, ..) => Ok(this),
                (1, Some(b), Value::Obj(o)) => {
                    let v = args[0].tensor()?.as_ref().clone().fit_class(b).into();
                    let s = o.cls.parallel[0];
                    Rc::make_mut(o).put(s, v);
                    Ok(this)
                }
                _ => err_id("MATLAB:TooManyInputs", format!("Error using {}\nToo many input arguments.", c.name)),
            };
        };
        for s in c.supers.iter().filter(|s| has_ctor(s) && !c.explicit.contains(&s.name)) {
            this = self.init(s, this, vec![])?;
        }
        let Some(o) = f.def.outs.first().cloned() else {
            return err(format!("The constructor of class '{}' must return the object it creates.", c.name));
        };
        let mut r = self.call_with(&f, args, 1, vec![(o, this)])?;
        match r.pop() {
            Some(v @ Value::Obj(_)) => Ok(v),
            _ => err(format!("The constructor of class '{}' must return an object of that class.", c.name)),
        }
    }
    /// `method@Class(...)`
    pub(crate) fn call_super(&mut self, m: &Rc<str>, cls: &str, args: Vec<Value>, nargout: usize) -> R<Vec<Value>> {
        let Some(here) = self.inside() else { return err("Calling a superclass method is only possible inside a class.") };
        let ctor = here.name.rsplit('.').next() == Some(&self.frames.last().unwrap().name);
        let base = here.ancestor(cls);
        if let (true, Some(this @ Value::Obj(_))) = (ctor, self.frame().get(m)) {
            let new = match base {
                Some(b) => self.init(&b, this, args)?,
                None => match (this, args.first()) {
                    (Value::Obj(mut o), Some(v)) if o.cls.base.is_some() => {
                        let v = v.tensor()?.as_ref().clone().fit_class(o.cls.base.unwrap()).into();
                        let s = o.cls.parallel[0];
                        Rc::make_mut(&mut o).put(s, v);
                        Value::Obj(o)
                    }
                    (o, _) => o,
                },
            };
            self.frame().set(m, new.clone());
            return Ok(vec![new]);
        }
        if let Some(f) = base.as_ref().and_then(|b| b.methods.get(m)) {
            let f = f.func.clone();
            return self.call_user(&f, args, nargout);
        }
        let args: Vec<Value> = args
            .into_iter()
            .map(|a| match &a {
                Value::Obj(o) if o.number().is_some() => Value::Num(o.number().unwrap().clone()),
                _ => a,
            })
            .collect();
        match self.object_function(m, &args, nargout)? {
            Some(r) => Ok(r),
            None => self.call_builtin(m, args, nargout),
        }
    }

    /// The value of an expression that sees only these variables.
    pub(crate) fn eval_with(&mut self, e: &Expr, vars: Vec<(Rc<str>, Value)>) -> R<Value> {
        self.frames.push(Frame { vars: vars.into_iter().collect(), ..Default::default() });
        let r = self.eval(e);
        self.frames.pop();
        r
    }

    // ---- enumerations ----

    fn members(&mut self, c: &Rc<ClassDef>) -> R<Vec<Value>> {
        if !c.members.borrow().is_empty() {
            return Ok(c.members.borrow().clone());
        }
        let mut all = vec![];
        for (i, (_, args)) in c.enums.iter().enumerate() {
            self.frames.push(Frame { name: c.name.to_string(), ctx: Some(c.ctx.clone()), ..Default::default() });
            let a = args.iter().map(|e| self.eval(e)).collect::<R<Vec<_>>>();
            self.frames.pop();
            let this = self.blank(c)?;
            let mut v = self.init(c, this.into(), a?)?;
            if let Value::Obj(o) = &mut v {
                Rc::make_mut(o).put(c.enum_slot.unwrap(), (i as f64).into());
            }
            all.push(v);
        }
        *c.members.borrow_mut() = all.clone();
        Ok(all)
    }
    fn to_enum(&mut self, c: &Rc<ClassDef>, v: &Value) -> R<Value> {
        let all = self.members(c)?;
        if let Value::Obj(o) = v {
            if o.cls.name == c.name {
                return Ok(v.clone());
            }
        }
        let mut out = vec![];
        if v.is_text() || matches!(v, Value::Cell(_)) {
            for s in v.str_list()? {
                let Some(i) = c.enums.iter().position(|e| *e.0 == *s) else {
                    return err(format!("Unable to convert '{s}' to enumeration class '{}'.", c.name));
                };
                out.push(all[i].clone());
            }
        } else {
            for x in &v.tensor()?.re {
                let Some(m) = all.iter().find(|m| m.scalar().is_ok_and(|y| y == *x)) else {
                    return err(format!("Unable to convert value {x} to enumeration class '{}'.", c.name));
                };
                out.push(m.clone());
            }
        }
        let d = if v.is_char() { vec![1, out.len()] } else { v.dims() };
        Ok(index::concat(1, out)?.reshape(d))
    }

    // ---- reading ----

    /// A constant, an enumeration member or a static method: `Class.name`.
    pub(crate) fn static_member(&mut self, c: &Rc<ClassDef>, n: &str, args: Option<Vec<Value>>, nargout: usize) -> R<Vec<Value>> {
        let given = args.is_some();
        if let Some(i) = c.enums.iter().position(|e| *e.0 == *n) {
            let v = self.members(c)?[i].clone();
            return self.maybe_index(v, args);
        }
        if let Some(m) = c.methods.get(n).filter(|m| m.is_static).cloned() {
            if !self.allowed(&m.access, &m.owner) {
                return err_id("MATLAB:class:MethodRestricted", format!("Cannot access method '{n}' in class '{}'.", c.name));
            }
            return self.call_user(&m.func, args.unwrap_or_default(), nargout);
        }
        if let Some(i) = c.slot(n) {
            let p = c.props[i].clone();
            if p.constant {
                if !self.allowed(&p.get, &p.owner) {
                    return err_id("MATLAB:class:GetProhibited", format!("You cannot get the '{n}' property of {}.", c.name));
                }
                let v = self.default_of(&p)?;
                return self.maybe_index(v, args);
            }
        }
        if n == "empty" {
            let d = if given { crate::builtins::size_args(&args.unwrap())? } else { vec![0, 0] };
            let o = ObjArr { cls: c.clone(), elems: Arr::new(vec![0, 0], vec![]) };
            if !c.parallel.is_empty() || c.columns.is_some() {
                let v = self.construct(c, vec![])?;
                let Value::Obj(o) = &v else { unreachable!() };
                return Ok(vec![Value::from(o.none())]);
            }
            return Ok(vec![Value::from(o).reshape(if d.iter().product::<usize>() == 0 { d } else { vec![0, 0] })]);
        }
        if let Some(m) = c.methods.get(n) {
            return err_id("MATLAB:subscripting:classHasNoPropertyOrMethod", format!("The method '{}' of class '{}' is not static. Call it with an object.", m.func.def.name, c.name));
        }
        err_id("MATLAB:subscripting:classHasNoPropertyOrMethod", format!("The class {} has no Constant property or Static method named '{n}'.", c.name))
    }
    fn maybe_index(&mut self, v: Value, args: Option<Vec<Value>>) -> R<Vec<Value>> {
        match args {
            Some(a) if !a.is_empty() => {
                if let Value::Func(_) = v {
                    return self.call_value(&v, a, 1);
                }
                Ok(vec![self.index_value(&v, &a)?])
            }
            _ => Ok(vec![v]),
        }
    }
    fn no_member<T>(&self, c: &ClassDef, n: &str) -> R<T> {
        err_id("MATLAB:noSuchMethodOrField", format!("Unrecognized method, property, or field '{n}' for class '{}'.", c.name))
    }
    pub(crate) fn get_prop(&mut self, o: &Rc<ObjArr>, n: &str) -> R<Vec<Value>> {
        let c = o.cls.clone();
        let Some(s) = c.slot(n) else {
            if c.dynamic {
                if let Some(Inst::Ref(h)) = o.elems.data.first() {
                    if let Some(v) = h.extra.borrow().iter().find(|x| &*x.0 == n) {
                        return Ok(vec![v.1.clone()]);
                    }
                }
            }
            return self.no_member(&c, n);
        };
        let p = c.props[s].clone();
        if !self.allowed(&p.get, &p.owner) {
            return err_id("MATLAB:class:GetProhibited", format!("You cannot get the '{n}' property of {}.", c.name));
        }
        if p.constant {
            return Ok(vec![self.default_of(&p)?]);
        }
        let getter = p.getter.borrow().clone();
        let getter = getter.filter(|g| !self.running(g));
        let mut out = vec![];
        for i in 0..o.count() {
            if let Some(Inst::Ref(h)) = o.elems.data.get(i) {
                if !h.valid.get() {
                    return err_id("MATLAB:class:InvalidHandle", "Invalid or deleted object.");
                }
            }
            if let Some(g) = &getter {
                out.push(self.call_user(g, vec![o.at(i)], 1)?.into_iter().next().unwrap_or_else(Value::empty));
                continue;
            }
            if let (Some(es), true) = (c.enum_slot, Some(s) != c.enum_slot && !c.parallel.contains(&s)) {
                let all = self.members(&c)?;
                for k in &o.slot(es).tensor()?.re {
                    if let Value::Obj(m) = &all[*k as usize] {
                        out.push(m.slot(s));
                    }
                }
                continue;
            }
            out.push(match o.elems.data.get(i) {
                Some(Inst::Val(v)) => v[s].clone(),
                Some(Inst::Ref(h)) => h.props.borrow()[s].clone(),
                _ => Value::empty(),
            });
        }
        Ok(out)
    }
    fn running(&self, f: &Rc<UserFunc>) -> bool {
        self.frames.last().is_some_and(|x| x.ctx.as_ref().is_some_and(|c| Rc::ptr_eq(c, &f.ctx)) && *x.name == *f.def.name)
    }
    pub(crate) fn overloaded(&self, o: &ObjArr, m: &str) -> Option<Rc<UserFunc>> {
        if !o.cls.overloads {
            return None;
        }
        let m = o.cls.methods.get(m)?;
        (!self.within(&o.cls)).then(|| m.func.clone())
    }
    /// One access step applied to any value.
    pub(crate) fn step(&mut self, v: &Value, s: &Step, nargout: usize) -> R<Vec<Value>> {
        if let Value::Obj(o) = v {
            if let Some(f) = self.overloaded(o, "subsref") {
                return self.call_user(&f, vec![v.clone(), subs_struct(std::slice::from_ref(s))], nargout);
            }
        }
        match (s, v) {
            (Step::Paren(a), Value::Func(_)) => self.call_value(v, a.clone(), nargout),
            _ => self.plain_step(v, s),
        }
    }
    pub(crate) fn plain_step(&mut self, v: &Value, s: &Step) -> R<Vec<Value>> {
        match (s, v) {
            (Step::Field(n), Value::Obj(o)) => self.get_prop(o, n),
            (Step::Field(n), _) => crate::interp::get_field(v, n),
            (Step::Brace(a), Value::Obj(_)) if a.is_empty() => Ok(vec![v.clone()]),
            (Step::Brace(a), _) => crate::interp::brace_index(v, a),
            (Step::Paren(a), _) => Ok(vec![self.index_value(v, a)?]),
        }
    }
    /// Is `v.m(...)` a method call?
    pub(crate) fn has_method(&self, o: &ObjArr, m: &str) -> bool {
        o.cls.methods.contains_key(m)
            || o.cls.handle && matches!(m, "delete" | "isvalid" | "addlistener" | "notify" | "addprop" | "copy" | "eq" | "ne") && o.cls.slot(m).is_none()
            || matches!(m, "isequal" | "disp" | "size" | "numel" | "length" | "isempty") && o.cls.slot(m).is_none()
            || o.cls.enum_slot.is_some() && matches!(m, "char" | "string")
    }

    // ---- writing ----

    /// Assign to (or delete) what `steps` select below `base`, running the
    /// class code met on the way. `base` has been taken out of its variable.
    pub(crate) fn edit(&mut self, base: &mut Value, steps: &[Step], e: Edit) -> R<()> {
        if steps.is_empty() {
            if let Edit::Put(v) = e {
                *base = v;
            }
            return Ok(());
        }
        // Find the first object on the way.
        let mut cur = Some(base.clone());
        let mut at = None;
        for (k, s) in steps.iter().enumerate() {
            match &cur {
                Some(Value::Obj(_)) => {
                    at = Some(k);
                    break;
                }
                Some(Value::Num(_) | Value::Str(_) | Value::Func(_)) | None => break,
                _ => {}
            }
            cur = match (cur, s) {
                (Some(Value::Obj(_)), _) | (None, _) => None,
                (Some(c), s) => self.step(&c, s, 1).ok().filter(|v| v.len() == 1).and_then(|mut v| v.pop()),
            };
        }
        drop(cur);
        match at {
            Some(k) => {
                let mut e = Some(e);
                descend(base, &steps[..k], &mut |slot| self.edit_object(slot, &steps[k..], e.take().unwrap()))
            }
            None => match e {
                Edit::Put(v) => {
                    // An object stored into an empty array decides its class.
                    if let (Value::Obj(_), Some(Step::Paren(a))) = (&v, steps.last()) {
                        return descend(base, &steps[..steps.len() - 1], &mut |t| {
                            index::assign(t, a, &v)?;
                            self.fill_holes(t)
                        });
                    }
                    assign_into(base, steps, v)
                }
                Edit::Delete => {
                    let Some(Step::Paren(a)) = steps.last() else { return err("Invalid deletion.") };
                    descend(base, &steps[..steps.len() - 1], &mut |t| index::delete(t, a))
                }
            },
        }
    }
    fn fill_holes(&mut self, v: &mut Value) -> R<()> {
        let Value::Obj(o) = v else { return Ok(()) };
        if !o.elems.data.iter().any(|e| matches!(e, Inst::Hole)) {
            return Ok(());
        }
        let c = o.cls.clone();
        let Value::Obj(d) = self.construct(&c, vec![])? else { return Ok(()) };
        let Some(d) = d.elems.data.first() else { return Ok(()) };
        for e in &mut Rc::make_mut(o).elems.data {
            if matches!(e, Inst::Hole) {
                *e = match d {
                    Inst::Ref(h) => Inst::Ref(Rc::new(Handle::new(c.clone(), h.props.borrow().clone()))),
                    d => d.clone(),
                };
            }
        }
        Ok(())
    }
    fn edit_object(&mut self, slot: &mut Value, steps: &[Step], e: Edit) -> R<()> {
        let Value::Obj(o) = &*slot else { return self.edit(slot, steps, e) };
        if let Some(f) = self.overloaded(o, "subsasgn") {
            let v = if let Edit::Put(v) = e { v } else { Value::empty() };
            let r = self.call_user(&f, vec![slot.clone(), subs_struct(steps), v], 1)?;
            *slot = r.into_iter().next().unwrap_or_else(Value::empty);
            return Ok(());
        }
        self.plain_edit(slot, steps, e)
    }
    /// `edit_object` without the class's own `subsasgn`.
    pub(crate) fn plain_edit(&mut self, slot: &mut Value, steps: &[Step], e: Edit) -> R<()> {
        let Value::Obj(o) = &*slot else { return self.edit(slot, steps, e) };
        let c = o.cls.clone();
        match &steps[0] {
            Step::Field(n) => {
                if o.count() != 1 {
                    return err("Scalar object required for this assignment.");
                }
                self.set_prop(slot, n, &steps[1..], e)
            }
            Step::Paren(a) if steps.len() == 1 => match e {
                Edit::Delete => index::delete(slot, a),
                Edit::Put(v) => {
                    let v = match &v {
                        Value::Obj(r) if r.cls.is_a(&c.name) => v,
                        _ => self.construct(&c, vec![v])?,
                    };
                    index::assign(slot, a, &v)?;
                    self.fill_holes(slot)
                }
            },
            Step::Paren(a) => {
                let mut x = match index::index(slot, a) {
                    Ok(x) => x,
                    Err(_) => self.construct(&c, vec![])?,
                };
                self.edit_object(&mut x, &steps[1..], e)?;
                index::assign(slot, a, &x)?;
                self.fill_holes(slot)
            }
            Step::Brace(_) => err_id("MATLAB:cellAssToNonCell", format!("Unable to perform assignment because brace indexing is not supported for variables of class '{}'.", c.name)),
        }
    }
    fn set_prop(&mut self, slot: &mut Value, n: &Rc<str>, rest: &[Step], e: Edit) -> R<()> {
        let Value::Obj(o) = &*slot else { unreachable!() };
        let c = o.cls.clone();
        let handle = if let Some(Inst::Ref(h)) = o.elems.data.first() { Some(h.clone()) } else { None };
        if handle.as_ref().is_some_and(|h| !h.valid.get()) {
            return err_id("MATLAB:class:InvalidHandle", "Invalid or deleted object.");
        }
        let Some(s) = c.slot(n) else {
            if let Some(h) = &handle {
                let i = h.extra.borrow().iter().position(|x| x.0 == *n);
                if let Some(i) = i {
                    let mut v = h.extra.borrow()[i].1.clone();
                    self.edit(&mut v, rest, e)?;
                    h.extra.borrow_mut()[i].1 = v;
                    return Ok(());
                }
            }
            return err_id("MATLAB:noPublicFieldForClass", format!("Unrecognized property '{n}' for class '{}'.", c.name));
        };
        let p = c.props[s].clone();
        // Changing an object a property refers to is not a change of the property.
        if !rest.is_empty() {
            let mut cur = self.get_prop(o, n)?.pop().unwrap_or_else(Value::empty);
            if matches!(&cur, Value::Obj(x) if x.cls.handle) || matches!(cur, Value::Map(_)) {
                return self.edit(&mut cur, rest, e);
            }
        }
        if p.constant || !self.allowed(&p.set, &p.owner) {
            return err_id("MATLAB:class:SetProhibited", format!("You cannot set the read-only property '{n}' of {}.", c.name));
        }
        let setter = p.setter.borrow().clone().filter(|f| !self.running(f));
        if p.dependent && setter.is_none() {
            return err_id("MATLAB:class:SetProhibited", format!("In class '{}', no set method is defined for Dependent property '{n}'. A Dependent property needs a set method to assign its value.", c.name));
        }
        let checked = p.decl.as_ref().filter(|d| d.dims.is_some() || d.class.is_some() || !d.checks.is_empty());
        if setter.is_some() || checked.is_some() {
            let v = match e {
                Edit::Put(v) if rest.is_empty() => v,
                e => {
                    let mut v = self.get_prop(o, n)?.pop().unwrap_or_else(Value::empty);
                    self.edit(&mut v, rest, e)?;
                    v
                }
            };
            let v = match checked {
                Some(d) => self.validate(d, v).map_err(|mut e| {
                    e.msg = format!("Error setting property '{n}' of class '{}'. {}", c.name, e.msg);
                    e
                })?,
                None => v,
            };
            if let Some(f) = setter {
                let outs = f.def.outs.len().min(1);
                if let Some(v) = self.call_user(&f, vec![slot.clone(), v], outs)?.pop() {
                    if !c.handle {
                        *slot = v;
                    }
                }
            } else {
                self.put_slot(slot, &handle, s, v);
            }
        } else {
            // Taken out while it changes, so that arrays need not be copied.
            let mut v = match &handle {
                Some(h) => std::mem::replace(&mut h.props.borrow_mut()[s], Value::empty()),
                None => {
                    let Value::Obj(o) = &mut *slot else { unreachable!() };
                    let Some(Inst::Val(p)) = Rc::make_mut(o).elems.data.first_mut() else { unreachable!() };
                    std::mem::replace(&mut p[s], Value::empty())
                }
            };
            let r = self.edit(&mut v, rest, e);
            self.put_slot(slot, &handle, s, v);
            r?;
        }
        if let (true, Some(h)) = (p.observable, handle) {
            self.fire(&h, &format!("{n}:PostSet"), slot.clone(), None)?;
        }
        Ok(())
    }
    fn put_slot(&mut self, slot: &mut Value, h: &Option<Rc<Handle>>, s: usize, v: Value) {
        match h {
            Some(h) => {
                let old = std::mem::replace(&mut h.props.borrow_mut()[s], v);
                drop(old);
            }
            None => {
                if let Value::Obj(o) = slot {
                    Rc::make_mut(o).put(s, v);
                }
            }
        }
    }

    // ---- events ----

    fn fire(&mut self, h: &Rc<Handle>, event: &str, src: Value, data: Option<Value>) -> R<()> {
        let ls: Vec<Value> = h.listeners.borrow().iter().filter(|l| l.0 == event).map(|l| l.1.clone()).collect();
        for l in ls {
            let Value::Obj(o) = &l else { continue };
            let Some(Inst::Ref(lh)) = o.elems.data.first() else { continue };
            if !lh.valid.get() || !self.get_prop(o, "Enabled")?.pop().is_some_and(|v| v.is_true().unwrap_or(false)) {
                continue;
            }
            let f = self.get_prop(o, "Callback")?.pop().unwrap();
            let mut ev = match &data {
                Some(d) => d.clone(),
                None => {
                    let c = self.class("event.EventData")?.unwrap();
                    self.construct(&c, vec![])?
                }
            };
            let short = event.trim_end_matches(":PostSet");
            for (n, v) in [("Source", src.clone()), ("AffectedObject", src.clone()), ("EventName", Value::from(if short == event { event } else { "PostSet" }))] {
                if matches!(&ev, Value::Obj(o) if o.cls.slot(n).is_some()) {
                    let Value::Obj(o) = &mut ev else { unreachable!() };
                    let s = o.cls.slot(n).unwrap();
                    Rc::make_mut(o).put(s, v);
                }
            }
            // A failing listener does not stop the program.
            if let Err(e) = self.call_value(&f, vec![src.clone(), ev], 0) {
                if e.id == "RustLab:interrupt" {
                    return Err(e);
                }
                self.warn("MATLAB:callback:error", &format!("Error occurred while executing the listener callback for event {event} defined for class {}:\n{}", h.cls.name, e.msg));
            }
        }
        Ok(())
    }
    pub(crate) fn run_destructors(&mut self) {
        while let Some(v) = {
            let mut l = DROPPED.with(|d| std::mem::take(&mut *d.borrow_mut()));
            let v = if l.is_empty() { None } else { Some(l.remove(0)) };
            DROPPED.with(|d| {
                let mut d = d.borrow_mut();
                l.append(&mut d);
                *d = l;
            });
            v
        } {
            if let Err(e) = self.delete_object(&v) {
                self.warn("MATLAB:class:DestructorError", &format!("The following error was caught while executing the '{}' class destructor:\n{}", v.class_name(), e.msg));
            }
        }
        WAITING.with(|w| w.set(false));
    }
    fn delete_object(&mut self, v: &Value) -> R<()> {
        let Value::Obj(o) = v else { return Ok(()) };
        fn chain(c: &Rc<ClassDef>, out: &mut Vec<Rc<UserFunc>>) {
            if let Some(m) = c.methods.get("delete") {
                if !out.iter().any(|f| Rc::ptr_eq(f, &m.func)) {
                    out.push(m.func.clone());
                }
            }
            c.supers.iter().for_each(|s| chain(s, out));
        }
        for i in 0..o.elems.data.len() {
            let Inst::Ref(h) = &o.elems.data[i] else { continue };
            if !h.valid.get() {
                continue;
            }
            let mut fs = vec![];
            chain(&h.cls, &mut fs);
            let mut r = Ok(());
            for f in fs {
                r = r.and(self.call_user(&f, vec![o.at(i)], 0).map(|_| ()));
            }
            h.valid.set(false);
            h.listeners.borrow_mut().clear();
            r?;
        }
        Ok(())
    }

    // ---- functions of objects ----

    /// Try the methods of the objects among `args`, then what every object can do.
    pub(crate) fn dispatch(&mut self, n: &str, args: &[Value], nargout: usize) -> R<Option<Vec<Value>>> {
        for a in args {
            let Value::Obj(o) = a else { continue };
            if n == "delete" && o.cls.handle {
                break;
            }
            let Some(m) = o.cls.methods.get(n).filter(|m| !m.is_static || args.len() > 1).cloned() else { continue };
            if m.abstract_ {
                return err(format!("The method '{n}' of class '{}' is abstract.", o.cls.name));
            }
            if !self.allowed(&m.access, &m.owner) {
                return err_id("MATLAB:class:MethodRestricted", format!("Cannot access method '{n}' in class '{}'.", o.cls.name));
            }
            return self.call_user(&m.func, args.to_vec(), nargout).map(Some);
        }
        self.object_function(n, args, nargout)
    }
    fn object_function(&mut self, n: &str, args: &[Value], nargout: usize) -> R<Option<Vec<Value>>> {
        let Some(Value::Obj(o)) = args.first() else {
            if matches!(n, "horzcat" | "vertcat" | "cat" | "eq" | "ne") {
                return self.pair_function(n, args);
            }
            return self.numeric_function(n, args, nargout);
        };
        let c = o.cls.clone();
        let handles = |o: &ObjArr| -> Vec<Rc<Handle>> { o.elems.data.iter().filter_map(|e| if let Inst::Ref(h) = e { Some(h.clone()) } else { None }).collect() };
        let text = |i: usize| args.get(i).ok_or_else(|| MError::new("MATLAB:minrhs", "Not enough input arguments.")).and_then(|v| v.str());
        Ok(Some(match n {
            "isvalid" if c.handle => vec![Value::logical(o.dims(), handles(o).iter().map(|h| h.valid.get()).collect())],
            // Things in a chart go when they are deleted, not when a variable that names them does.
            "delete" if c.methods.contains_key("erase_") => {
                self.call("erase_", vec![args[0].clone()], 0)?;
                vec![]
            }
            "delete" if c.handle => {
                self.delete_object(&args[0])?;
                vec![]
            }
            "notify" if c.handle => {
                let e = text(1)?;
                if !c.events.iter().any(|x| **x == *e) && e != "ObjectBeingDestroyed" {
                    return err(format!("Event '{e}' is not defined for class '{}'.", c.name));
                }
                for h in handles(o) {
                    let src = ObjArr::one(&c, Inst::Ref(h.clone())).into();
                    self.fire(&h, &e, src, args.get(2).cloned())?;
                }
                vec![]
            }
            "addlistener" | "listener" if c.handle => {
                let (mut e, mut k) = (text(1)?, 2);
                if args.len() > 3 {
                    e = format!("{e}:{}", text(2)?);
                    k = 3;
                } else if !c.events.iter().any(|x| **x == *e) && e != "ObjectBeingDestroyed" {
                    return err(format!("Event '{e}' is not defined for class '{}'.", c.name));
                }
                let lc = self.class("event.listener")?.unwrap();
                let l = self.construct(&lc, vec![args[0].clone(), Value::from(e.as_str()), args.get(k).cloned().unwrap_or_else(Value::empty)])?;
                for h in handles(o) {
                    h.listeners.borrow_mut().push((e.clone(), l.clone()));
                }
                vec![l]
            }
            "addprop" if c.dynamic => {
                let p = text(1)?;
                for h in handles(o) {
                    if h.extra.borrow().iter().any(|x| *x.0 == *p) || c.slot(&p).is_some() {
                        return err(format!("The property '{p}' already exists."));
                    }
                    h.extra.borrow_mut().push((p.as_str().into(), Value::empty()));
                }
                vec![Value::from(StructArr::from_pairs(vec![("Name", Value::from(p.as_str()))]))]
            }
            "copy" if c.is_a("matlab.mixin.Copyable") => {
                let e = handles(o).iter().map(|h| Inst::Ref(Rc::new(Handle::new(h.cls.clone(), h.props.borrow().clone())))).collect();
                vec![ObjArr { cls: c, elems: Arr::new(o.elems.dims.clone(), e) }.into()]
            }
            "eq" | "ne" | "horzcat" | "vertcat" | "cat" => return self.pair_function(n, args),
            "isequal" | "isequaln" => return Ok(None),
            "char" | "cellstr" | "string" if c.enum_slot.is_some() => {
                let names: Vec<String> = o.enum_names().unwrap().iter().map(|x| x.to_string()).collect();
                vec![match n {
                    "string" => Arr::new(o.dims(), names).into(),
                    "char" => Value::char_matrix(&names),
                    _ => Arr::new(o.dims(), names.iter().map(|s| Value::from(s.as_str())).collect()).into(),
                }]
            }
            "disp" => {
                let s = self.object_text(o)?;
                self.out(&s);
                vec![]
            }
            "display" => {
                self.display("ans", &args[0]);
                vec![]
            }
            "properties" | "fieldnames" => {
                let mut v: Vec<Rc<str>> = c.props.iter().filter(|p| p.get == Access::Public && !p.hidden).map(|p| p.name.clone()).collect();
                if let Some(Inst::Ref(h)) = o.elems.data.first() {
                    v.extend(h.extra.borrow().iter().map(|x| x.0.clone()));
                }
                return self.listing(n, "Properties", &c, v, nargout).map(Some);
            }
            "methods" => return self.method_list(&c, nargout).map(Some),
            "isprop" => {
                let k = text(1)?;
                let extra = handles(o).first().is_some_and(|h| h.extra.borrow().iter().any(|x| *x.0 == *k));
                vec![(extra || c.slot(&k).is_some_and(|i| c.props[i].get == Access::Public)).into()]
            }
            "ismethod" => vec![(self.has_method(o, &text(1)?) || c.name.rsplit('.').next() == args[1].str_opt().as_deref()).into()],
            "isfield" => vec![false.into()],
            "struct" => {
                let mut s = StructArr::new();
                for p in c.props.iter().filter(|p| !p.name.starts_with('#')) {
                    let v = match self.get_prop(o, &p.name) {
                        Ok(mut v) => v.pop().unwrap_or_else(Value::empty),
                        Err(_) => c.slot(&p.name).map_or_else(Value::empty, |i| o.slot(i)),
                    };
                    s.set(&p.name, v);
                }
                vec![s.into()]
            }
            "get" if c.handle => match args.get(1) {
                Some(k) => self.get_prop(o, &k.str()?)?,
                None => {
                    let mut s = StructArr::new();
                    for p in c.props.iter().filter(|p| p.get == Access::Public && !p.hidden) {
                        let v = self.get_prop(o, &p.name)?.pop().unwrap_or_else(Value::empty);
                        s.set(&p.name, v);
                    }
                    vec![s.into()]
                }
            },
            "set" if c.handle => {
                for p in args[1..].chunks(2) {
                    let [k, v] = p else { return err("Specify pairs of property names and values.") };
                    for i in 0..o.count() {
                        let mut x = o.at(i);
                        self.set_prop(&mut x, &k.str()?.as_str().into(), &[], Edit::Put(v.clone()))?;
                    }
                }
                vec![]
            }
            "metaclass" => vec![self.describe(&c)?],
            _ => return self.numeric_function(n, args, nargout),
        }))
    }
    /// Built-ins see the numbers behind objects of classes derived from numeric ones.
    fn numeric_function(&mut self, n: &str, args: &[Value], nargout: usize) -> R<Option<Vec<Value>>> {
        let keep = matches!(n, "class" | "isa" | "isobject" | "size" | "numel" | "length" | "isempty" | "ndims" | "feval" | "cellfun" | "arrayfun" | "struct" | "deal" | "isenum" | "containers.Map" | "reshape" | "repmat" | "transpose" | "ctranspose");
        let number = |v: &Value| if let Value::Obj(o) = v { o.number().cloned().map(Value::Num) } else { None };
        if keep || !self.is_builtin(n) || !args.iter().any(|v| number(v).is_some()) {
            return Ok(None);
        }
        let a = args.iter().map(|v| number(v).unwrap_or_else(|| v.clone())).collect();
        self.call(n, a, nargout).map(Some)
    }
    /// Comparison and concatenation where any argument may be the object.
    fn pair_function(&mut self, n: &str, args: &[Value]) -> R<Option<Vec<Value>>> {
        let Some(o) = args.iter().find_map(|a| if let Value::Obj(o) = a { Some(o.clone()) } else { None }) else { return Ok(None) };
        match n {
            "horzcat" => return Ok(Some(vec![self.concat(1, args.to_vec())?])),
            "vertcat" => return Ok(Some(vec![self.concat(0, args.to_vec())?])),
            "cat" => return Ok(Some(vec![self.concat(args[0].scalar()? as usize - 1, args[1..].to_vec())?])),
            _ => {}
        }
        let [a, b] = args else { return err_id("MATLAB:minrhs", "Not enough input arguments.") };
        let key = |v: &Value| -> Option<Tensor> {
            match v {
                Value::Obj(o) if o.cls.handle => Some(Tensor::new(o.elems.dims.clone(), o.elems.data.iter().map(|e| if let Inst::Ref(h) = e { h.id as f64 } else { -1.0 }).collect())),
                Value::Obj(x) if x.cls.enum_slot.is_some() && x.cls.name == o.cls.name => x.slot(x.cls.enum_slot.unwrap()).tensor().ok().map(|t| (**t).clone()),
                v if o.cls.enum_slot.is_some() && (v.is_text() || matches!(v, Value::Cell(_))) => {
                    let l = v.str_list().ok()?;
                    let d = if v.is_char() { vec![1, 1] } else { v.dims() };
                    Some(Tensor::new(d, l.iter().map(|s| o.cls.enums.iter().position(|e| *e.0 == **s).map_or(-1.0, |i| i as f64)).collect()))
                }
                _ => None,
            }
        };
        let op = if n == "eq" { BinOp::Eq } else { BinOp::Ne };
        if o.number().is_some() && !(a.is_text() || b.is_text()) {
            return ops::binary(op, a, b).map(|v| Some(vec![v]));
        }
        match (key(a), key(b)) {
            (Some(x), Some(y)) => Ok(Some(vec![ops::binary(op, &x.into(), &y.into())?])),
            // A handle never equals something else.
            _ if o.cls.handle => Ok(Some(vec![Value::logical(vec![1, 1], vec![n == "ne"])])),
            _ => err_id("MATLAB:UndefinedFunction", format!("Operator '{}' is not supported for operands of type '{}'.", op.symbol(), o.cls.name)),
        }
    }
    fn listing(&mut self, f: &str, title: &str, c: &ClassDef, v: Vec<Rc<str>>, nargout: usize) -> R<Vec<Value>> {
        if nargout > 0 || f == "fieldnames" {
            return Ok(vec![Value::cellstr(&v, true)]);
        }
        let s = format!("\n{title} for class {}:\n\n{}\n", c.name, v.iter().map(|x| format!("    {x}\n")).collect::<String>());
        self.out(&s);
        Ok(vec![])
    }
    fn method_list(&mut self, c: &Rc<ClassDef>, nargout: usize) -> R<Vec<Value>> {
        let mut v: Vec<Rc<str>> = c.methods.iter().filter(|(_, m)| m.access == Access::Public && !m.hidden).map(|x| x.0.clone()).collect();
        v.push(c.name.rsplit('.').next().unwrap().into());
        if c.handle {
            v.extend(["addlistener", "delete", "isvalid", "notify"].map(Rc::from));
        }
        v.sort();
        v.dedup();
        self.listing("methods", "Methods", c, v, nargout)
    }
    /// `methods`, `properties`, `enumeration` and friends given a class name.
    pub(crate) fn class_function(&mut self, n: &str, name: &str, nargout: usize) -> R<Vec<Value>> {
        let Some(c) = self.class(name)? else { return err_id("MATLAB:class:nonexistent", format!("No class '{name}' was found.")) };
        match n {
            "methods" => self.method_list(&c, nargout),
            "events" => self.listing(n, "Events", &c, c.events.clone(), nargout),
            "enumeration" => {
                let all = self.members(&c)?;
                if nargout == 0 {
                    return self.listing(n, "Enumeration members", &c, c.enums.iter().map(|e| e.0.clone()).collect(), 0);
                }
                let names: Vec<&str> = c.enums.iter().map(|e| &*e.0).collect();
                Ok(vec![index::concat(0, all)?, Value::cellstr(&names, true)])
            }
            "metaclass" => Ok(vec![self.describe(&c)?]),
            _ => {
                let v = c.props.iter().filter(|p| p.get == Access::Public && !p.hidden).map(|p| p.name.clone()).collect();
                self.listing(n, "Properties", &c, v, nargout)
            }
        }
    }
    /// What `?Class` tells about a class.
    fn describe(&mut self, c: &Rc<ClassDef>) -> R<Value> {
        let acc = |a: &Access| match a {
            Access::Public => "public",
            Access::Protected => "protected",
            _ => "private",
        };
        let mut props = StructArr { keys: ["Name", "GetAccess", "SetAccess", "Constant", "Dependent", "Hidden"].map(Rc::from).to_vec(), elems: Arr::col(vec![]), cls: None };
        for p in c.props.iter().filter(|p| !p.name.starts_with('#')) {
            props.elems.data.push(vec![Value::from(&*p.name), acc(&p.get).into(), acc(&p.set).into(), p.constant.into(), p.dependent.into(), p.hidden.into()]);
        }
        props.elems.dims = vec![props.elems.data.len(), 1];
        let mut ms: Vec<_> = c.methods.iter().collect();
        ms.sort_by(|a, b| a.0.cmp(b.0));
        let ms: Vec<Vec<Value>> = ms.iter().map(|(n, m)| vec![Value::from(&***n), acc(&m.access).into(), m.is_static.into(), m.abstract_.into()]).collect();
        let methods = StructArr { keys: ["Name", "Access", "Static", "Abstract"].map(Rc::from).to_vec(), elems: Arr::col(ms), cls: None };
        let sup: Vec<Vec<Value>> = c.supers.iter().map(|s| vec![Value::from(&*s.name)]).collect();
        let sup = StructArr { keys: vec!["Name".into()], elems: Arr::col(sup), cls: None };
        let mut s = StructArr::from_pairs(vec![
            ("Name", Value::from(&*c.name)),
            ("Abstract", c.is_abstract.into()),
            ("Enumeration", (!c.enums.is_empty()).into()),
            ("PropertyList", props.into()),
            ("MethodList", methods.into()),
            ("SuperclassList", sup.into()),
        ]);
        s.cls = Some("meta.class");
        Ok(s.into())
    }

    // ---- operators ----

    pub(crate) fn unary(&mut self, name: &str, v: &Value) -> R<Value> {
        if let Value::Obj(o) = v {
            if let Some(r) = self.dispatch(name, std::slice::from_ref(v), 1)? {
                return r.into_iter().next().ok_or_else(|| MError::new("MATLAB:maxlhs", "Too many output arguments."));
            }
            if o.number().is_none() && !name.contains("transpose") {
                return err_id("MATLAB:UndefinedFunction", format!("Undefined function '{name}' for input arguments of type '{}'.", o.cls.name));
            }
        }
        match name {
            "uminus" => ops::negate(v),
            "not" => ops::not(v),
            "ctranspose" => ops::transpose(v, true),
            _ => ops::transpose(v, false),
        }
    }
    pub(crate) fn binary(&mut self, op: BinOp, a: &Value, b: &Value) -> R<Value> {
        if matches!(a, Value::Obj(_)) || matches!(b, Value::Obj(_)) {
            if let Some(r) = self.dispatch(op.method(), &[a.clone(), b.clone()], 1)? {
                return r.into_iter().next().ok_or_else(|| MError::new("MATLAB:maxlhs", "Too many output arguments."));
            }
        }
        ops::binary(op, a, b)
    }
    /// `[a b]` and `[a; b]`, letting classes decide.
    pub(crate) fn concat(&mut self, dim: usize, items: Vec<Value>) -> R<Value> {
        let Some(o) = items.iter().find_map(|v| if let Value::Obj(o) = v { Some(o.clone()) } else { None }) else {
            return index::concat(dim, items);
        };
        let n = if dim == 0 { "vertcat" } else { "horzcat" };
        if items.len() > 1 && dim < 2 {
            if let Some(m) = o.cls.methods.get(n).cloned() {
                if !self.running(&m.func) {
                    let mut r = self.call_user(&m.func, items, 1)?;
                    return Ok(r.pop().unwrap_or_else(Value::empty));
                }
            }
        }
        if items.iter().any(|v| matches!(v, Value::Cell(_))) {
            return index::concat(dim, items);
        }
        let mut list = vec![];
        for v in items {
            list.push(match &v {
                Value::Obj(_) => v,
                v if v.is_empty() && !v.is_char() => v.clone(),
                v if o.cls.handle && o.cls.base.is_none() => return err(format!("Unable to concatenate a {} array and a {} array.", o.cls.name, v.class_name())),
                _ => {
                    let c = o.cls.clone();
                    self.construct(&c, vec![v])?
                }
            });
        }
        // Different things of a chart stand together as what they have in common; each still knows its class.
        if o.cls.is_a("Stateflow.Object") && list.iter().any(|v| matches!(v, Value::Obj(x) if x.cls.name != o.cls.name)) {
            for v in &mut list {
                if let Value::Obj(x) = v {
                    if let Some(c) = x.cls.ancestor("Stateflow.Object") {
                        Rc::make_mut(x).cls = c;
                    }
                }
            }
        }
        index::concat(dim, list)
    }

    // ---- showing ----

    pub(crate) fn display_object(&mut self, name: &str, v: &Value) -> R<()> {
        let Value::Obj(o) = v else { return Ok(()) };
        if let Some(m) = o.cls.methods.get("display").cloned() {
            return self.call_user(&m.func, vec![v.clone()], 0).map(|_| ());
        }
        let nl = if self.fmt.compact { "" } else { "\n" };
        self.out(&format!("{nl}{name} =\n{nl}"));
        if let Some(m) = o.cls.methods.get("head_").cloned() {
            self.call_user(&m.func, vec![v.clone()], 0)?;
        }
        if let Some(m) = o.cls.methods.get("disp").cloned() {
            self.call_user(&m.func, vec![v.clone()], 0)?;
        } else {
            let s = self.object_text(o)?;
            self.out(&s);
        }
        self.out(nl);
        Ok(())
    }
    pub(crate) fn object_text(&mut self, o: &Rc<ObjArr>) -> R<String> {
        let c = o.cls.clone();
        let nl = if self.fmt.compact { "" } else { "\n" };
        let d = o.dims();
        let short = &c.name;
        if let Some(names) = o.enum_names() {
            let head = if names.len() == 1 { format!("  {short} enumeration\n{nl}") } else { format!("  {} {short} enumeration array\n{nl}", dims_str(&d, "×")) };
            let mut s = head;
            for r in 0..d[0] {
                s += &format!("    {}\n", (0..names.len() / d[0].max(1)).map(|c| names[r + c * d[0]].to_string()).collect::<Vec<_>>().join("    "));
            }
            return Ok(s);
        }
        if let Some(t) = o.number() {
            let t = Value::Num(t.clone());
            return Ok(format!("  {} {short}:\n{nl}{}", dims_str(&d, "×"), crate::format::disp(&t, &self.fmt)));
        }
        if let Some(Inst::Ref(h)) = o.elems.data.first() {
            if o.elems.data.len() == 1 && !h.valid.get() {
                return Ok(format!("  handle to deleted {short}\n"));
            }
        }
        let shown: Vec<Rc<Prop>> = c.props.iter().filter(|p| p.get == Access::Public && !p.hidden).cloned().collect();
        if o.count() != 1 {
            let mut s = format!("  {} {short} array with properties:\n{nl}", dims_str(&d, "×"));
            shown.iter().for_each(|p| s += &format!("    {}\n", p.name));
            return Ok(s);
        }
        let mut st = StructArr::new();
        for p in &shown {
            if let Ok(mut v) = self.get_prop(o, &p.name) {
                st.set(&p.name, v.pop().unwrap_or_else(Value::empty));
            }
        }
        if let Some(Inst::Ref(h)) = o.elems.data.first() {
            for (k, v) in h.extra.borrow().iter() {
                st.set(k, v.clone());
            }
        }
        if st.keys.is_empty() {
            return Ok(format!("  {short} with no properties.\n"));
        }
        Ok(format!("  {short} with properties:\n{nl}{}", crate::format::struct_fields(&st)))
    }

    // ---- declared arguments and properties ----

    /// Convert `v` to the declared class and size and run the validation functions.
    pub(crate) fn validate(&mut self, d: &Decl, mut v: Value) -> R<Value> {
        if let Some(c) = &d.class {
            v = self.convert(c, v)?;
        }
        if let Some(want) = &d.dims {
            v = fit_dims(want, v)?;
        }
        if d.checks.is_empty() {
            return Ok(v);
        }
        self.frame().set(&d.name, v.clone());
        self.run_checks(d, v)
    }
    pub(crate) fn run_checks(&mut self, d: &Decl, v: Value) -> R<Value> {
        for e in &d.checks {
            match e {
                Expr::Ident(f) => {
                    self.call(f, vec![v.clone()], 0)?;
                }
                e => {
                    self.eval_multi(e, 0)?;
                }
            }
        }
        Ok(v)
    }
    fn convert(&mut self, c: &str, v: Value) -> R<Value> {
        if v.class_name() == c {
            return Ok(v);
        }
        let bad = || err_id("MATLAB:validation:UnableToConvert", format!("Value must be of type {c} or be convertible to {c}."));
        if let Some(k) = Class::from_name(c) {
            return match (&v, k) {
                (Value::Str(_), Class::Char) => Ok(Value::from(v.str().or_else(|_| bad().map(|_: Value| String::new()))?.as_str())),
                (Value::Num(t), Class::Char) if t.class != Class::Char => bad(),
                (Value::Num(t), Class::Logical) => {
                    if t.re.iter().any(|x| x.is_nan()) || t.class == Class::Char { bad() } else { Ok(Value::logical(t.dims.clone(), t.re.iter().map(|x| *x != 0.0).collect())) }
                }
                (Value::Num(t), _) => Ok((**t).clone().fit_class(k).into()),
                (Value::Str(_), _) if k.is_float() => self.call("double", vec![v], 1).map(|mut r| r.remove(0)),
                (Value::Sparse(_), Class::Double) => Ok(v),
                (Value::Obj(o), _) if o.number().is_some() => Ok((**o.number().unwrap()).clone().fit_class(k).into()),
                (Value::Sym(_), _) if k.is_float() => self.call("double", vec![v], 1).map(|mut r| r.remove(0)),
                _ => bad(),
            };
        }
        match c {
            "string" => index::to_strings(&v).or_else(|_| bad()),
            "cell" | "struct" | "function_handle" => bad(),
            "handle" => if matches!(&v, Value::Obj(o) if o.cls.handle) { Ok(v) } else { bad() },
            _ => {
                if matches!(&v, Value::Obj(o) if o.cls.is_a(c)) {
                    return Ok(v);
                }
                if v.is_empty() && v.is_numeric() && !matches!(c, "datetime" | "duration" | "categorical" | "table") {
                    // [] stands for "no object".
                    if let Some(k) = self.class(c)? {
                        return Ok(ObjArr { cls: k, elems: Arr::new(vec![0, 0], vec![]) }.into());
                    }
                }
                match self.class(c)? {
                    Some(k) => self.construct(&k, vec![v]).or_else(|_| bad()),
                    None if self.callable(c) => self.call(c, vec![v], 1).map(|mut r| r.remove(0)),
                    None => err(format!("The class '{c}' used in a declaration does not exist.")),
                }
            }
        }
    }
    /// Turn trailing name-value arguments into the structures the function declares.
    pub(crate) fn name_values(&mut self, def: &FuncDef, mut args: Vec<Value>) -> R<(Vec<Value>, usize)> {
        let named: Vec<&Decl> = def.checks.iter().filter(|b| b.kind == ArgKind::Input).flat_map(|b| &b.decls).filter(|d| d.field.is_some()).collect();
        if named.is_empty() {
            let n = args.len();
            return Ok((args, n));
        }
        let first = def.params.iter().position(|p| named.iter().any(|d| d.name == *p)).unwrap_or(def.params.len());
        let repeats = def.params[..first].last().is_some_and(|p| &**p == "varargin");
        let known = |v: &Value| v.str_opt().and_then(|s| named.iter().find(|d| d.field.as_deref().is_some_and(|f| f.eq_ignore_ascii_case(&s))).copied());
        // Optional positional arguments may be left out before the names begin.
        let required = def.checks.iter().filter(|b| b.kind == ArgKind::Input).flat_map(|b| &b.decls).filter(|d| d.field.is_none() && d.default.is_none()).count().min(first);
        let mut at = if repeats { args.len() } else { first.min(args.len()) };
        for k in required..at {
            if (args.len() - k) % 2 == 0 && args[k..].iter().step_by(2).all(|v| known(v).is_some()) {
                at = k;
                break;
            }
        }
        let rest = args.split_off(at);
        if rest.len() % 2 != 0 {
            return err_id("MATLAB:TooManyInputs", if rest.first().is_some_and(|v| known(v).is_some()) { "Invalid argument list. Name-value arguments must appear in pairs." } else { "Too many input arguments." });
        }
        let count = args.len();
        let mut st: Vec<(Rc<str>, StructArr)> = def.params[first..].iter().map(|p| (p.clone(), StructArr::new())).collect();
        for p in rest.chunks(2) {
            let Some(d) = known(&p[0]) else {
                return match p[0].str_opt() {
                    Some(s) => err_id("MATLAB:TooManyInputs", format!("Invalid argument name '{s}'. Name must be one of: {}.", named.iter().map(|d| format!("'{}'", d.field.as_ref().unwrap())).collect::<Vec<_>>().join(", "))),
                    None => err_id("MATLAB:TooManyInputs", "Too many input arguments."),
                };
            };
            if let Some(s) = st.iter_mut().find(|s| s.0 == d.name) {
                s.1.set(d.field.as_ref().unwrap(), p[1].clone());
            }
        }
        // Parameters left out in between must stay unset.
        self.gap = first - if repeats { first } else { count };
        args.resize(first.max(count), Value::empty());
        args.extend(st.into_iter().map(|s| s.1.into()));
        Ok((args, count))
    }
    /// Run the `arguments` blocks of the function whose frame has just been set up.
    pub(crate) fn check_arguments(&mut self, def: &FuncDef) -> R<()> {
        let mut pos = 0;
        for b in def.checks.iter().filter(|b| b.kind != ArgKind::Output) {
            for d in &b.decls {
                if let Some(f) = &d.field {
                    let Some(Value::Struct(s)) = self.frame().get(&d.name) else { continue };
                    let v = match (s.get(f), &d.default) {
                        (Some(v), _) => v.clone(),
                        (None, Some(e)) => self.eval(e)?,
                        (None, None) => continue,
                    };
                    // The validators see `opts.Name` through the structure.
                    let mut s = (*s).clone();
                    let put = |s: &mut StructArr, v: &Value| s.set(f, v.clone());
                    let r = (|| {
                        let mut v = v;
                        if let Some(c) = &d.class {
                            v = self.convert(c, v)?;
                        }
                        if let Some(w) = &d.dims {
                            v = fit_dims(w, v)?;
                        }
                        put(&mut s, &v);
                        self.frame().set(&d.name, s.into());
                        self.run_checks(d, v)
                    })();
                    r.map_err(|e| invalid(e, &format!("Invalid value for '{f}' argument.")))?;
                    continue;
                }
                pos += 1;
                if self.frame().missing.contains(&d.name) {
                    let Some(e) = &d.default else {
                        return err_id("MATLAB:minrhs", "Not enough input arguments.");
                    };
                    let v = self.eval(e)?;
                    let f = self.frame();
                    f.missing.retain(|n| *n != d.name);
                    f.set(&d.name, v);
                }
                let Some(v) = self.frame().get(&d.name) else { continue };
                let v = if b.kind == ArgKind::Repeating {
                    let Value::Cell(c) = &v else { continue };
                    let items = c.data.iter().map(|x| self.validate(d, x.clone())).collect::<R<Vec<_>>>().map_err(|e| invalid(e, &format!("Invalid argument at position {pos}.")))?;
                    Arr::new(c.dims.clone(), items).into()
                } else {
                    self.validate(d, v).map_err(|e| invalid(e, &format!("Invalid argument at position {pos}.")))?
                };
                self.frame().set(&d.name, v);
            }
        }
        Ok(())
    }
}
fn invalid(mut e: MError, head: &str) -> MError {
    if e.id != "RustLab:interrupt" {
        e.msg = format!("{head} {}", e.msg);
        e.stack.clear();
    }
    e
}
fn fit_dims(want: &[Option<usize>], v: Value) -> R<Value> {
    let d = v.dims();
    let ok = |d: &[usize]| d.len() <= want.len() && want.iter().enumerate().all(|(i, w)| w.map_or(true, |w| d.get(i).copied().unwrap_or(1) == w));
    if ok(&d) {
        return Ok(v);
    }
    if want.len() == 2 && is_vector(&d) && ok(&[d[1], d[0]]) {
        return Ok(v.reshape(vec![d[1], d[0]]));
    }
    // A scalar fills a declared size.
    if v.numel() == 1 && want.iter().all(|w| w.is_some()) {
        let w: Vec<usize> = want.iter().map(|w| w.unwrap()).collect();
        let n = w.iter().product();
        return Ok(index::take(&v, &vec![0; n], w));
    }
    let m = match want {
        [Some(1), Some(1)] => "Value must be a scalar.".to_string(),
        [Some(1), None] | [None, Some(1)] => "Value must be a vector.".into(),
        [None, None] => "Value must be a matrix.".into(),
        w => format!("Size of value must be {}.", w.iter().map(|x| x.map_or("M".to_string(), |x| x.to_string())).collect::<Vec<_>>().join("-by-")),
    };
    err_id("MATLAB:validation:IncompatibleSize", m)
}
/// The structure `subsref` and `subsasgn` receive.
pub(crate) fn subs_struct(s: &[Step]) -> Value {
    let e = s
        .iter()
        .map(|s| match s {
            Step::Paren(a) => vec![Value::from("()"), Value::cell_row(a.clone())],
            Step::Brace(a) => vec![Value::from("{}"), Value::cell_row(a.clone())],
            Step::Field(n) => vec![Value::from("."), Value::from(&**n)],
        })
        .collect();
    StructArr { keys: vec!["type".into(), "subs".into()], elems: Arr::row(e), cls: None }.into()
}
pub(crate) fn steps_from(v: &Value) -> R<Vec<Step>> {
    let bad = || MError::new("MATLAB:subs:badType", "The index structure must have the fields 'type' and 'subs'.");
    let Value::Struct(s) = v else { return Err(bad()) };
    let (Some(t), Some(u)) = (s.key("type"), s.key("subs")) else { return Err(bad()) };
    s.elems
        .data
        .iter()
        .map(|e| {
            let list = || match &e[u] {
                Value::Cell(c) => c.data.clone(),
                v => vec![v.clone()],
            };
            Ok(match e[t].str()?.as_str() {
                "()" => Step::Paren(list()),
                "{}" => Step::Brace(list()),
                "." => Step::Field(e[u].str()?.as_str().into()),
                _ => return Err(bad()),
            })
        })
        .collect()
}
pub(crate) type ClassRef = RefCell<Weak<ClassDef>>;
