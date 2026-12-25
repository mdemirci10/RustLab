//! Runtime values: numeric/char/logical tensors, strings, cells, structs, handles.
use crate::ast::Expr;
use crate::classes::ObjArr;
use crate::interp::{Env, FileCtx, UserFunc};
use crate::sparse::Csc;
use crate::sym::S;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Debug, Default)]
pub struct MError {
    pub id: String,
    pub msg: String,
    /// (function name, line), innermost first.
    pub stack: Vec<(String, u32)>,
}
pub type R<T> = Result<T, MError>;

impl MError {
    pub fn new(id: &str, msg: impl Into<String>) -> Self {
        MError { id: id.into(), msg: msg.into(), stack: vec![] }
    }
    /// Text shown in the command window, with the call stack.
    pub fn report(&self) -> String {
        let mut s = self.msg.clone();
        // Endless recursion repeats the same line hundreds of times.
        for (k, (f, l)) in self.stack.iter().enumerate() {
            if k < 2 || self.stack[k - 1] != self.stack[k] || k + 1 == self.stack.len() {
                s.push_str(&format!("\n\nError in {f} (line {l})"));
            }
        }
        s
    }
}
pub fn err<T>(msg: impl Into<String>) -> R<T> {
    Err(MError::new("", msg))
}
pub fn err_id<T>(id: &str, msg: impl Into<String>) -> R<T> {
    Err(MError::new(id, msg))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Double,
    Single,
    Int8,
    Int16,
    Int32,
    Int64,
    UInt8,
    UInt16,
    UInt32,
    UInt64,
    Logical,
    Char,
}
use Class::*;

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Double => "double",
            Single => "single",
            Int8 => "int8",
            Int16 => "int16",
            Int32 => "int32",
            Int64 => "int64",
            UInt8 => "uint8",
            UInt16 => "uint16",
            UInt32 => "uint32",
            UInt64 => "uint64",
            Logical => "logical",
            Char => "char",
        }
    }
    pub fn from_name(s: &str) -> Option<Class> {
        [Double, Single, Int8, Int16, Int32, Int64, UInt8, UInt16, UInt32, UInt64, Logical, Char]
            .into_iter()
            .find(|c| c.name() == s)
    }
    pub fn is_int(self) -> bool {
        self.int_range().is_some()
    }
    pub fn is_float(self) -> bool {
        matches!(self, Double | Single)
    }
    pub fn int_range(self) -> Option<(f64, f64)> {
        Some(match self {
            Int8 => (i8::MIN as f64, i8::MAX as f64),
            Int16 => (i16::MIN as f64, i16::MAX as f64),
            Int32 => (i32::MIN as f64, i32::MAX as f64),
            Int64 => (i64::MIN as f64, i64::MAX as f64),
            UInt8 => (0.0, u8::MAX as f64),
            UInt16 => (0.0, u16::MAX as f64),
            UInt32 => (0.0, u32::MAX as f64),
            UInt64 => (0.0, u64::MAX as f64),
            _ => return None,
        })
    }
    /// Convert a raw f64 to the nearest value representable in this class.
    pub fn fit(self, x: f64) -> f64 {
        match self {
            Double | Logical | Char => x,
            Single => x as f32 as f64,
            _ => {
                let (lo, hi) = self.int_range().unwrap();
                if x.is_nan() {
                    0.0
                } else {
                    x.round().clamp(lo, hi)
                }
            }
        }
    }
    pub fn bytes(self) -> usize {
        match self {
            Double | Int64 | UInt64 => 8,
            Single | Int32 | UInt32 => 4,
            Int16 | UInt16 | Char => 2,
            Int8 | UInt8 | Logical => 1,
        }
    }
}

/// Column-major numeric array. Every class stores its elements as f64, so
/// int64/uint64 are exact only up to 2^53.
#[derive(Clone, Debug)]
pub struct Tensor {
    pub dims: Vec<usize>,
    pub re: Vec<f64>,
    pub im: Option<Vec<f64>>,
    pub class: Class,
}

impl Tensor {
    pub fn new(dims: Vec<usize>, re: Vec<f64>) -> Self {
        debug_assert_eq!(dims.iter().product::<usize>(), re.len());
        Tensor { dims, re, im: None, class: Double }
    }
    pub fn with_class(dims: Vec<usize>, re: Vec<f64>, class: Class) -> Self {
        Tensor { dims, re, im: None, class }
    }
    pub fn complex(dims: Vec<usize>, re: Vec<f64>, im: Vec<f64>) -> Self {
        let mut t = Tensor { dims, re, im: Some(im), class: Double };
        t.simplify();
        t
    }
    pub fn scalar(x: f64) -> Self {
        Tensor { dims: vec![1, 1], re: vec![x], im: None, class: Double }
    }
    pub fn zeros(dims: &[usize]) -> Self {
        Tensor::new(dims.to_vec(), vec![0.0; dims.iter().product()])
    }
    pub fn row(v: Vec<f64>) -> Self {
        Tensor::new(vec![1, v.len()], v)
    }
    pub fn col(v: Vec<f64>) -> Self {
        Tensor::new(vec![v.len(), 1], v)
    }
    pub fn empty() -> Self {
        Tensor::new(vec![0, 0], vec![])
    }
    pub fn numel(&self) -> usize {
        self.re.len()
    }
    pub fn rows(&self) -> usize {
        self.dims[0]
    }
    /// Columns once all trailing dimensions are folded together.
    pub fn cols(&self) -> usize {
        self.dims[1..].iter().product()
    }
    pub fn is_scalar(&self) -> bool {
        self.re.len() == 1
    }
    pub fn is_vector(&self) -> bool {
        is_vector(&self.dims)
    }
    pub fn at(&self, r: usize, c: usize) -> f64 {
        self.re[r + c * self.dims[0]]
    }
    pub fn imag(&self, i: usize) -> f64 {
        self.im.as_ref().map_or(0.0, |v| v[i])
    }
    /// Drop an all-zero imaginary part.
    pub fn simplify(&mut self) {
        if let Some(im) = &self.im {
            if im.iter().all(|x| *x == 0.0) {
                self.im = None;
            }
        }
    }
    pub fn map(&self, f: impl Fn(f64) -> f64) -> Tensor {
        Tensor { dims: self.dims.clone(), re: self.re.iter().map(|x| f(*x)).collect(), im: None, class: self.class }
    }
    pub fn fit_class(mut self, class: Class) -> Tensor {
        self.class = class;
        if !matches!(class, Double | Logical | Char) {
            self.re.iter_mut().for_each(|x| *x = class.fit(*x));
            if let Some(im) = &mut self.im {
                im.iter_mut().for_each(|x| *x = class.fit(*x));
            }
        }
        self
    }
    pub fn reshape(mut self, dims: Vec<usize>) -> Tensor {
        self.dims = norm_dims(dims);
        self
    }
    pub fn text(&self) -> String {
        self.re.iter().map(|c| code_char(*c)).collect()
    }
    /// Text of one row of a char matrix.
    pub fn row_text(&self, r: usize) -> String {
        (0..self.cols()).map(|c| code_char(self.at(r, c))).collect()
    }
}

pub fn code_char(c: f64) -> char {
    char::from_u32(c as u32).unwrap_or('\u{fffd}')
}
pub fn is_vector(d: &[usize]) -> bool {
    d.len() == 2 && (d[0] == 1 || d[1] == 1)
}
/// Remove trailing singleton dimensions beyond the second.
pub fn norm_dims(mut d: Vec<usize>) -> Vec<usize> {
    while d.len() > 2 && *d.last().unwrap() == 1 {
        d.pop();
    }
    while d.len() < 2 {
        d.push(1);
    }
    d
}
/// First non-singleton dimension (0-based).
pub fn first_dim(d: &[usize]) -> usize {
    d.iter().position(|x| *x != 1).unwrap_or(0)
}
/// Refuse sizes that could only exhaust memory.
pub fn check_size(d: &[usize]) -> R<()> {
    match d.iter().try_fold(1usize, |p, x| p.checked_mul(*x)) {
        Some(n) if n <= 1 << 30 => Ok(()),
        _ => err_id("MATLAB:array:SizeLimitExceeded", "Requested array exceeds the maximum array size."),
    }
}
pub fn dims_str(d: &[usize], sep: &str) -> String {
    d.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(sep)
}

#[derive(Clone, Debug)]
pub struct Arr<T> {
    pub dims: Vec<usize>,
    pub data: Vec<T>,
}
impl<T> Arr<T> {
    pub fn new(dims: Vec<usize>, data: Vec<T>) -> Self {
        debug_assert_eq!(dims.iter().product::<usize>(), data.len());
        Arr { dims, data }
    }
    pub fn row(data: Vec<T>) -> Self {
        Arr { dims: vec![1, data.len()], data }
    }
    pub fn col(data: Vec<T>) -> Self {
        Arr { dims: vec![data.len(), 1], data }
    }
}

/// Struct array: shared field names, one value row per element.
#[derive(Clone)]
pub struct StructArr {
    pub keys: Vec<Rc<str>>,
    pub elems: Arr<Vec<Value>>,
    /// Set for objects that behave like structs (MException).
    pub cls: Option<&'static str>,
}
impl StructArr {
    pub fn new() -> Self {
        StructArr { keys: vec![], elems: Arr::new(vec![1, 1], vec![vec![]]), cls: None }
    }
    pub fn from_pairs(p: Vec<(&str, Value)>) -> Self {
        let (k, v): (Vec<Rc<str>>, Vec<Value>) = p.into_iter().map(|(k, v)| (Rc::from(k), v)).unzip();
        StructArr { keys: k, elems: Arr::new(vec![1, 1], vec![v]), cls: None }
    }
    pub fn key(&self, k: &str) -> Option<usize> {
        self.keys.iter().position(|x| &**x == k)
    }
    pub fn get(&self, k: &str) -> Option<&Value> {
        let i = self.key(k)?;
        self.elems.data.first().map(|e| &e[i])
    }
    pub fn add_key(&mut self, k: &str) -> usize {
        if let Some(i) = self.key(k) {
            return i;
        }
        self.keys.push(Rc::from(k));
        for e in &mut self.elems.data {
            e.push(Value::empty());
        }
        self.keys.len() - 1
    }
    pub fn set(&mut self, k: &str, v: Value) {
        let i = self.add_key(k);
        if let Some(e) = self.elems.data.first_mut() {
            e[i] = v;
        }
    }
}
impl Default for StructArr {
    fn default() -> Self {
        Self::new()
    }
}

pub enum FuncValue {
    Named(Rc<str>, Option<Rc<UserFunc>>),
    Anon { params: Vec<Rc<str>>, body: Rc<Expr>, captured: Vec<(Rc<str>, Value)>, ctx: Option<Rc<FileCtx>>, env: Option<Rc<Env>> },
}

#[derive(Clone, PartialEq, Debug)]
pub enum MapKey {
    Num(f64),
    Str(String),
}
impl Eq for MapKey {}
impl PartialOrd for MapKey {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for MapKey {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        match (self, o) {
            (MapKey::Num(a), MapKey::Num(b)) => a.total_cmp(b),
            (MapKey::Str(a), MapKey::Str(b)) => a.cmp(b),
            (MapKey::Num(_), _) => std::cmp::Ordering::Less,
            _ => std::cmp::Ordering::Greater,
        }
    }
}
pub struct MapObj {
    pub key_type: String,
    pub value_type: String,
    pub map: BTreeMap<MapKey, Value>,
}
impl MapObj {
    pub fn is_char(&self) -> bool {
        self.key_type == "char"
    }
    pub fn key(&self, v: &Value) -> R<MapKey> {
        if self.is_char() {
            match v.str_opt() {
                Some(s) => Ok(MapKey::Str(s)),
                None => err_id("MATLAB:Containers:Map:TypeMismatch", "Specified key type does not match the type expected for this container."),
            }
        } else {
            match v {
                Value::Num(t) if t.is_scalar() && t.class != Char => Ok(MapKey::Num(t.re[0])),
                _ => err_id("MATLAB:Containers:Map:TypeMismatch", "Specified key type does not match the type expected for this container."),
            }
        }
    }
}

#[derive(Clone)]
pub enum Value {
    Num(Rc<Tensor>),
    Str(Rc<Arr<String>>),
    Cell(Rc<Arr<Value>>),
    Struct(Rc<StructArr>),
    Func(Rc<FuncValue>),
    Map(Rc<RefCell<MapObj>>),
    Obj(Rc<ObjArr>),
    Sparse(Rc<Csc>),
    Sym(Rc<Arr<S>>),
}

impl From<Tensor> for Value {
    fn from(t: Tensor) -> Self {
        Value::Num(Rc::new(t))
    }
}
impl From<Arr<Value>> for Value {
    fn from(t: Arr<Value>) -> Self {
        Value::Cell(Rc::new(t))
    }
}
impl From<Arr<String>> for Value {
    fn from(t: Arr<String>) -> Self {
        Value::Str(Rc::new(t))
    }
}
impl From<ObjArr> for Value {
    fn from(t: ObjArr) -> Self {
        Value::Obj(Rc::new(t))
    }
}
impl From<Csc> for Value {
    fn from(t: Csc) -> Self {
        Value::Sparse(Rc::new(t))
    }
}
impl From<Arr<S>> for Value {
    fn from(t: Arr<S>) -> Self {
        Value::Sym(Rc::new(t))
    }
}
impl From<StructArr> for Value {
    fn from(t: StructArr) -> Self {
        Value::Struct(Rc::new(t))
    }
}
impl From<f64> for Value {
    fn from(x: f64) -> Self {
        Tensor::scalar(x).into()
    }
}
impl From<bool> for Value {
    fn from(x: bool) -> Self {
        Tensor::with_class(vec![1, 1], vec![x as u8 as f64], Logical).into()
    }
}
/// `&str` becomes a char row vector, as with single quotes.
impl From<&str> for Value {
    fn from(s: &str) -> Self {
        let v: Vec<f64> = s.chars().map(|c| c as u32 as f64).collect();
        let r = if v.is_empty() { 0 } else { 1 };
        Tensor::with_class(vec![r, v.len()], v, Char).into()
    }
}

impl Value {
    pub fn empty() -> Value {
        Tensor::empty().into()
    }
    pub fn string(s: impl Into<String>) -> Value {
        Arr::new(vec![1, 1], vec![s.into()]).into()
    }
    pub fn cell_row(v: Vec<Value>) -> Value {
        Arr::row(v).into()
    }
    pub fn cellstr<S: AsRef<str>>(v: &[S], column: bool) -> Value {
        let d: Vec<Value> = v.iter().map(|s| Value::from(s.as_ref())).collect();
        if column { Arr::col(d) } else { Arr::row(d) }.into()
    }
    pub fn logical(dims: Vec<usize>, v: Vec<bool>) -> Value {
        Tensor::with_class(dims, v.into_iter().map(|b| b as u8 as f64).collect(), Logical).into()
    }
    /// Char matrix from lines, padded with blanks.
    pub fn char_matrix(lines: &[String]) -> Value {
        let l: Vec<Vec<char>> = lines.iter().map(|s| s.chars().collect()).collect();
        let w = l.iter().map(|x| x.len()).max().unwrap_or(0);
        let mut d = Vec::with_capacity(w * l.len());
        for c in 0..w {
            for r in &l {
                d.push(r.get(c).copied().unwrap_or(' ') as u32 as f64);
            }
        }
        Tensor::with_class(vec![l.len(), w], d, Char).into()
    }
    pub fn dims(&self) -> Vec<usize> {
        match self {
            Value::Num(t) => t.dims.clone(),
            Value::Str(t) => t.dims.clone(),
            Value::Cell(t) => t.dims.clone(),
            Value::Struct(t) => t.elems.dims.clone(),
            Value::Func(_) => vec![1, 1],
            Value::Map(m) => vec![m.borrow().map.len(), 1],
            Value::Obj(o) => o.dims(),
            Value::Sparse(s) => vec![s.m, s.n],
            Value::Sym(s) => s.dims.clone(),
        }
    }
    pub fn numel(&self) -> usize {
        match self {
            Value::Num(t) => t.re.len(),
            Value::Str(t) => t.data.len(),
            Value::Cell(t) => t.data.len(),
            Value::Struct(t) => t.elems.data.len(),
            Value::Func(_) => 1,
            Value::Map(m) => m.borrow().map.len(),
            v => v.dims().iter().product(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.numel() == 0
    }
    pub fn class_name(&self) -> &str {
        match self {
            Value::Num(t) => t.class.name(),
            Value::Str(_) => "string",
            Value::Cell(_) => "cell",
            Value::Struct(s) => s.cls.unwrap_or("struct"),
            Value::Func(_) => "function_handle",
            Value::Map(_) => "containers.Map",
            Value::Obj(o) => &o.cls.name,
            Value::Sparse(s) => if s.logical { "logical" } else { "double" },
            Value::Sym(_) => "sym",
        }
    }
    pub fn is_char(&self) -> bool {
        matches!(self, Value::Num(t) if t.class == Char)
    }
    pub fn is_text(&self) -> bool {
        self.is_char() || matches!(self, Value::Str(_))
    }
    pub fn is_logical(&self) -> bool {
        matches!(self, Value::Num(t) if t.class == Logical)
    }
    pub fn is_numeric(&self) -> bool {
        matches!(self, Value::Num(t) if !matches!(t.class, Logical | Char))
    }
    /// Text of a char row vector or string scalar.
    pub fn str_opt(&self) -> Option<String> {
        match self {
            Value::Num(t) if t.class == Char && (t.dims[0] == 1 || t.re.is_empty()) => Some(t.text()),
            Value::Str(s) if s.data.len() == 1 => Some(s.data[0].clone()),
            _ => None,
        }
    }
    pub fn str(&self) -> R<String> {
        self.str_opt().ok_or_else(|| MError::new("", "Argument must be a character vector or string scalar."))
    }
    /// All text elements held by a char array, string array or cellstr.
    pub fn str_list(&self) -> R<Vec<String>> {
        match self {
            Value::Num(t) if t.class == Char => {
                if t.dims[0] <= 1 {
                    Ok(vec![t.text()])
                } else {
                    Ok((0..t.dims[0]).map(|r| t.row_text(r)).collect())
                }
            }
            Value::Str(s) => Ok(s.data.clone()),
            Value::Cell(c) => c.data.iter().map(|v| v.str_opt().ok_or_else(|| MError::new("", "Cell array must contain only character vectors."))).collect(),
            _ => err("Argument must be text (a character vector, string array, or cell array of character vectors)."),
        }
    }
    pub fn tensor(&self) -> R<&Rc<Tensor>> {
        match self {
            Value::Num(t) => Ok(t),
            Value::Str(_) => err("Argument must be numeric, but a string was given."),
            Value::Obj(o) if o.number().is_some() => Ok(o.number().unwrap()),
            v => err(format!("Undefined function for input arguments of type '{}'.", v.class_name())),
        }
    }
    pub fn scalar(&self) -> R<f64> {
        match self {
            Value::Num(t) if !t.re.is_empty() => Ok(t.re[0]),
            Value::Num(_) => err("Expected a scalar value, but the input is empty."),
            Value::Obj(o) if o.number().is_some() => Value::Num(o.number().unwrap().clone()).scalar(),
            Value::Sparse(s) if s.m * s.n == 1 => Ok(s.re.first().copied().unwrap_or(0.0)),
            v => err(format!("Expected a numeric scalar, but the input is of type '{}'.", v.class_name())),
        }
    }
    pub fn index_size(&self) -> R<usize> {
        let x = self.scalar()?;
        if x.is_nan() || x.is_infinite() {
            return err("Size inputs must be finite integers.");
        }
        if x.fract() != 0.0 {
            return err("Size inputs must be integers.");
        }
        check_size(&[x.max(0.0) as usize])?;
        Ok(x.max(0.0) as usize)
    }
    /// Truth value used by `if` and `while`.
    pub fn is_true(&self) -> R<bool> {
        match self {
            Value::Num(t) => Ok(!t.re.is_empty() && t.re.iter().enumerate().all(|(i, x)| *x != 0.0 || t.imag(i) != 0.0)),
            Value::Str(_) => err("Conversion to logical from string is not possible."),
            Value::Obj(o) if o.number().is_some() => Value::Num(o.number().unwrap().clone()).is_true(),
            Value::Sparse(s) => Ok(s.m * s.n > 0 && s.re.len() == s.m * s.n),
            Value::Sym(s) => crate::sym::truth(s),
            v => err(format!("Conversion to logical from {} is not possible.", v.class_name())),
        }
    }
    pub fn reshape(&self, dims: Vec<usize>) -> Value {
        let dims = norm_dims(dims);
        match self {
            Value::Num(t) => {
                let mut t = (**t).clone();
                t.dims = dims;
                t.into()
            }
            Value::Str(t) => Arr::new(dims, t.data.clone()).into(),
            Value::Cell(t) => Arr::new(dims, t.data.clone()).into(),
            Value::Struct(t) => {
                let mut t = (**t).clone();
                t.elems.dims = dims;
                t.into()
            }
            Value::Obj(o) => o.each(|v| v.reshape(dims.clone()), |e| Arr::new(dims.clone(), e.data.clone())).into(),
            Value::Sym(t) => Arr::new(dims, t.data.clone()).into(),
            v => v.clone(),
        }
    }
}
