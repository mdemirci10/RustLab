//! Small C functions that generated code may need; only those it uses are written out.
//! `$E` stands for the variable that holds the error message.
use crate::value::Class;

/// Name, others it needs, and the code.
const PARTS: &[(&str, &[&str], &str)] = &[
    ("rt_fail", &[], "/* Remember the first error; the main program stops on it. */
static void rt_fail(const char_T *msg)
{
if ($E == NULL) {
$E = msg;
}
}"),
    ("rt_even", &[], "/* Round to the nearest whole number, halves to the even one. */
static real_T rt_even(real_T x)
{
return fabs(x - trunc(x)) == 0.5 ? 2.0 * round(x / 2.0) : round(x);
}"),
    ("rt_wrap", &[], "/* A whole number brought into a range by wrapping around. */
static real_T rt_wrap(real_T x, real_T lo, real_T hi)
{
real_T span = hi - lo + 1.0;
if (isnan(x)) {
return 0.0;
}
if (isinf(x)) {
return x > 0.0 ? hi : lo;
}
if (x < lo || x > hi) {
x = fmod(x - lo, span);
if (x < 0.0) {
x += span;
}
x += lo;
}
return x;
}"),
    ("rt_limit", &[], "/* A number kept in a range; NaN counts as zero. */
static real_T rt_limit(real_T x, real_T lo, real_T hi)
{
return isnan(x) ? 0.0 : x < lo ? lo : x > hi ? hi : x;
}"),
    ("rt_look", &["rt_lookup", "rt_clamp", "rt_below"], "/* The value at u: 0 on lines through the points (x, y), 1 the same without going beyond
* them, 2 the point below, 3 the point above, 4 the nearest point. */
static real_T rt_look(const real_T *x, const real_T *y, int_T n, real_T u, int_T how)
{
int_T i;
if (how < 2) {
return rt_lookup(x, y, n, how == 1 ? rt_clamp(u, x[0], x[n - 1]) : u);
}
i = rt_below(x, n, u);
if (how == 2) {
return y[i > 0 ? i - 1 : 0];
}
if (how == 3) {
return y[i > 0 && x[i - 1] == u ? i - 1 : i < n ? i : n - 1];
}
return y[i == 0 ? 0 : i >= n || u - x[i - 1] < x[i] - u ? i - 1 : i];
}"),
    ("rt_floormod", &[], "static real_T rt_floormod(real_T a, real_T b)
{
return b == 0.0 ? a : a - floor(a / b) * b;
}"),
    ("rt_mod", &[], "/* Remainder with the sign of the divisor. */
static real_T rt_mod(real_T x, real_T y)
{
real_T q, r;
if (y == 0.0) {
return x;
}
if (isinf(y) && isfinite(x)) {
return x == 0.0 || (x > 0.0) == (y > 0.0) ? x : y;
}
q = x / y;
if (q != trunc(q) && fabs(q - round(q)) < DBL_EPSILON * fmax(fabs(q), 1.0)) {
return 0.0;
}
r = fmod(x, y);
return r != 0.0 && (r < 0.0) != (y < 0.0) ? r + y : r + 0.0;
}"),
    ("rt_rem", &[], "static real_T rt_rem(real_T x, real_T y)
{
return y == 0.0 ? (real_T)NAN : isinf(y) ? x : fmod(x, y);
}"),
    ("rt_powi", &[], "static real_T rt_powi(real_T a, int_T n)
{
boolean_T below = n < 0;
real_T r = 1.0;
for (;;) {
if (n % 2 != 0) {
r *= a;
}
n /= 2;
if (n == 0) {
break;
}
a *= a;
}
return below ? 1.0 / r : r;
}"),
    ("rt_pow", &["rt_powi", "rt_fail"], "static real_T rt_pow(real_T a, real_T b)
{
if (b == 2.0) {
return a * a;
}
if (b == floor(b) && fabs(b) < 64.0) {
return rt_powi(a, (int_T)b);
}
if (a < 0.0 && isfinite(b) && b != floor(b)) {
rt_fail(\"A power of a negative number is complex.\");
return 0.0;
}
return pow(a, b);
}"),
    ("rt_real", &["rt_fail"], "/* The argument of a function whose result is complex outside of [lo, hi]. */
static real_T rt_real(real_T x, real_T lo, real_T hi)
{
if (x < lo || x > hi) {
rt_fail(\"The result of a function such as sqrt or log is complex.\");
return hi < 2.0 ? 0.0 : 1.0;
}
return x;
}"),
    ("rt_bool", &["rt_fail"], "static boolean_T rt_bool(real_T x)
{
if (isnan(x)) {
rt_fail(\"NaN values cannot be converted to logicals.\");
return 0;
}
return x != 0.0;
}"),
    ("rt_sign", &[], "static real_T rt_sign(real_T x)
{
return x > 0.0 ? 1.0 : x < 0.0 ? -1.0 : x;
}"),
    ("rt_sind", &[], "static real_T rt_sind(real_T x)
{
real_T r = fmod(x, 360.0), a = fabs(r), s = r * (3.14159265358979323846 / 180.0);
if (fmod(r, 180.0) == 0.0) {
return 0.0;
}
if (a == 90.0 || a == 270.0) {
return round(sin(s));
}
if (fmod(a, 180.0) == 30.0 || fmod(a, 180.0) == 150.0) {
return sin(s) < 0.0 ? -0.5 : 0.5;
}
return sin(s);
}"),
    ("rt_cosd", &[], "static real_T rt_cosd(real_T x)
{
real_T r = fabs(fmod(x, 360.0));
if (r == 90.0 || r == 270.0) {
return 0.0;
}
if (r == 60.0 || r == 300.0) {
return 0.5;
}
if (r == 120.0 || r == 240.0) {
return -0.5;
}
return cos(r * (3.14159265358979323846 / 180.0));
}"),
    ("rt_due", &[], "/* Whether t is a sample time of the period ts with the offset off. */
static int_T rt_due(real_T t, real_T ts, real_T off)
{
const real_T n = floor((t - off) / ts + 0.5);
return n >= 0.0 && fabs(off + n * ts - t) <= 1e-9 * ts + 1e-13 * fabs(t);
}"),
    ("rt_check", &["rt_fail"], "/* Keep the message of an S-function. */
static void rt_check(const char *e)
{
if (e != NULL) {
rt_fail(e);
}
}"),
    ("rt_index", &["rt_fail"], "/* Position of an element counted from 0; x counts from 1. */
static int_T rt_index(real_T x, int_T n)
{
if (x >= 1.0 && x <= n && x == floor(x)) {
return (int_T)x - 1;
}
rt_fail(\"An index is out of range or not a whole number.\");
return 0;
}"),
    ("rt_count", &[], "/* How many steps of size s lead from a to b. */
static int_T rt_count(real_T a, real_T s, real_T b)
{
if (s == 0.0 || isnan(a) || isnan(b) || isnan(s) || (s > 0.0 && a > b) || (s < 0.0 && a < b)) {
return 0;
}
return (int_T)fmin(floor((b - a) / s * (1.0 + 1e-15) + 1e-10), 2147483646.0) + 1;
}"),
    ("rt_place", &[], "/* The interval of the increasing numbers x that u lies in. */
static int_T rt_place(const real_T *x, int_T n, real_T u)
{
int_T a = 0, b = n;
while (a < b) {
int_T m = (a + b) / 2;
if (x[m] <= u) {
a = m + 1;
} else {
b = m;
}
}
return a < 1 ? 0 : a > n - 1 ? n - 2 : a - 1;
}"),
    ("rt_below", &[], "/* How many of the increasing numbers x are not above u. */
static int_T rt_below(const real_T *x, int_T n, real_T u)
{
int_T k = 0;
while (k < n && x[k] <= u) {
k++;
}
return k;
}"),
    ("rt_clamp", &[], "static real_T rt_clamp(real_T u, real_T lo, real_T hi)
{
return u < lo ? lo : u > hi ? hi : u;
}"),
    ("rt_lookup", &["rt_place"], "/* Straight lines between the points (x, y), and beyond them. */
static real_T rt_lookup(const real_T *x, const real_T *y, int_T n, real_T u)
{
int_T i = rt_place(x, n, u);
if (x[i] == x[i + 1]) {
return y[i + 1];
}
return y[i] + (y[i + 1] - y[i]) * (u - x[i]) / (x[i + 1] - x[i]);
}"),
    ("rt_spline", &["rt_place"], "/* A cubic spline with second derivatives m. */
static real_T rt_spline(const real_T *x, const real_T *y, const real_T *m, int_T n, real_T u)
{
int_T i = rt_place(x, n, u);
real_T h = x[i + 1] - x[i], a = (x[i + 1] - u) / h, b = (u - x[i]) / h;
return a * y[i] + b * y[i + 1] + ((a * a * a - a) * m[i] + (b * b * b - b) * m[i + 1]) * h * h / 6.0;
}"),
    ("rt_corners", &[], "/* Weighted corners of a cell in a table with nd dimensions, stored by columns. */
static real_T rt_corners(const real_T *z, const int_T *dims, int_T nd, const int_T *at, const real_T *part)
{
real_T s = 0.0;
int_T c, d;
for (c = 0; c < (1 << nd); c++) {
real_T w = 1.0;
int_T k = 0, step = 1;
for (d = 0; d < nd; d++) {
int_T up = (c >> d) & 1, i = at[d] + up;
w *= up ? part[d] : 1.0 - part[d];
k += (i > dims[d] - 1 ? dims[d] - 1 : i) * step;
step *= dims[d];
}
if (w != 0.0) {
s += w * z[k];
}
}
return s;
}"),
    ("rt_signal", &["rt_place"], "/* A signal given at times t; after its end: 0 goes on, 1 holds, 2 is zero. */
static real_T rt_signal(const real_T *t, const real_T *y, int_T n, int_T width, int_T k, int_T after, real_T now)
{
int_T i;
if (now < t[0]) {
return 0.0;
}
if (n == 1 || (now > t[n - 1] && after == 1)) {
return y[(n - 1) * width + k];
}
if (now > t[n - 1] && after == 2) {
return 0.0;
}
i = rt_place(t, n, now);
if (t[i + 1] == t[i]) {
return y[(i + 1) * width + k];
}
return y[i * width + k] + (y[(i + 1) * width + k] - y[i * width + k]) * (now - t[i]) / (t[i + 1] - t[i]);
}"),
    ("rt_rising", &[], "static boolean_T rt_rising(real_T a, real_T b)
{
return (a <= 0.0 && b > 0.0) || (a < 0.0 && b == 0.0);
}"),
    ("rt_falling", &[], "static boolean_T rt_falling(real_T a, real_T b)
{
return (a >= 0.0 && b < 0.0) || (a > 0.0 && b == 0.0);
}"),
    ("rt_random", &[], "/* Uniform random numbers between 0 and 1. */
static real_T rt_random(real_T *seed)
{
real_T s = *seed < 1.0 ? 1144108930.0 : fmod(*seed, 2147483647.0);
*seed = fmod(s * 16807.0, 2147483647.0);
return *seed / 2147483647.0;
}"),
    ("rt_normal", &["rt_random"], "/* Normally distributed random numbers. */
static real_T rt_normal(real_T *seed)
{
real_T a = rt_random(seed), b = rt_random(seed);
return sqrt(-2.0 * log(a)) * cos(6.283185307179586 * b);
}"),
    ("rt_push", &[], "/* Append a time and a value to a ring of the last size ones. */
static void rt_push(real_T *t, real_T *u, int_T size, int_T *first, int_T *count, real_T now, real_T v)
{
int_T k;
if (*count == size) {
*first = (*first + 1) % size;
(*count)--;
}
k = (*first + *count) % size;
t[k] = now;
u[k] = v;
(*count)++;
}"),
    ("rt_delayed", &[], "/* The value at an earlier time; y0 before the first one. */
static real_T rt_delayed(const real_T *t, const real_T *u, int_T size, int_T first, int_T count, real_T at, real_T y0)
{
int_T a = 0, p, q;
if (count == 0 || at < t[first]) {
return y0;
}
while (a < count && t[(first + a) % size] <= at) {
a++;
}
if (count == 1) {
return u[first];
}
p = (first + (a >= count ? count - 2 : a - 1)) % size;
q = (p + 1) % size;
if (t[q] == t[p]) {
return u[q];
}
return u[p] + (u[q] - u[p]) * (at - t[p]) / (t[q] - t[p]);
}"),
    ("rt_step", &[], "/* Number k of a:s:b; the last one meets b exactly. */
static real_T rt_step(real_T a, real_T s, real_T b, int_T k)
{
real_T v = a + (real_T)k * s;
return fabs(v - b) <= 1e-10 * fabs(s) ? b : v;
}"),
    ("rt_whole", &["rt_fail"], "/* A number as a set of bits. */
static uint64_T rt_whole(real_T x)
{
if (x >= 0.0 && x < 18446744073709551616.0 && x == floor(x)) {
return (uint64_T)x;
}
rt_fail(\"Operations on bits need whole numbers that are not negative.\");
return 0;
}"),
    ("rt_pick", &["rt_fail"], "/* Position of an element counted from 0; the numbers x begin at base. */
static int_T rt_pick(real_T x, int_T base, int_T n)
{
if (x < (real_T)base + n && !isnan(x)) {
int_T k = (x > 0.0 ? (int_T)x : 0) - base;
if (k >= 0) {
return k;
}
}
rt_fail(\"An index is out of range.\");
return 0;
}"),
    ("rt_bits", &[], "/* A number in two's complement. */
static uint64_T rt_bits(real_T x)
{
return isnan(x) ? 0 : x >= 9223372036854775807.0 ? (uint64_T)INT64_MAX : x <= -9223372036854775808.0 ? (uint64_T)INT64_MIN : (uint64_T)(int64_T)x;
}"),
    ("rt_polyval", &[], "static real_T rt_polyval(const real_T *p, int_T n, real_T x)
{
real_T s = 0.0;
int_T i;
for (i = 0; i < n; i++) {
s = s * x + p[i];
}
return s;
}"),
    ("rt_sort", &[], "/* Sort x and note in at where the numbers were; NaN counts as the largest. */
static void rt_sort(real_T *x, real_T *at, int_T n, boolean_T down)
{
int_T i, k;
for (i = 0; i < n; i++) {
at[i] = i + 1.0;
}
for (i = 1; i < n; i++) {
real_T v = x[i], w = at[i];
for (k = i; k > 0; k--) {
real_T a = down ? x[k - 1] : v, b = down ? v : x[k - 1];
if (!(a < b || (isnan(b) && !isnan(a)))) {
break;
}
x[k] = x[k - 1];
at[k] = at[k - 1];
}
x[k] = v;
at[k] = w;
}
}"),
    ("rt_solve", &["rt_fail"], "/* Solve a * x = b for m right sides by elimination; a is overwritten, b becomes x. */
static void rt_solve(real_T *a, real_T *b, int_T n, int_T m)
{
int_T i, j, k;
for (k = 0; k < n; k++) {
int_T p = k;
for (i = k + 1; i < n; i++) {
if (fabs(a[i + k * n]) > fabs(a[p + k * n])) {
p = i;
}
}
if (a[p + k * n] == 0.0) {
rt_fail(\"A matrix is singular.\");
return;
}
if (p != k) {
for (j = 0; j < n; j++) {
real_T v = a[k + j * n];
a[k + j * n] = a[p + j * n];
a[p + j * n] = v;
}
for (j = 0; j < m; j++) {
real_T v = b[k + j * n];
b[k + j * n] = b[p + j * n];
b[p + j * n] = v;
}
}
for (i = k + 1; i < n; i++) {
real_T f = a[i + k * n] / a[k + k * n];
for (j = k + 1; j < n; j++) {
a[i + j * n] -= f * a[k + j * n];
}
for (j = 0; j < m; j++) {
b[i + j * n] -= f * b[k + j * n];
}
}
}
for (j = 0; j < m; j++) {
for (i = n - 1; i >= 0; i--) {
for (k = i + 1; k < n; k++) {
b[i + j * n] -= a[i + k * n] * b[k + j * n];
}
b[i + j * n] /= a[i + i * n];
}
}
}"),
    ("rt_det", &[], "/* Determinant by elimination; a is overwritten. */
static real_T rt_det(real_T *a, int_T n)
{
real_T d = 1.0;
int_T i, j, k;
for (k = 0; k < n; k++) {
int_T p = k;
for (i = k + 1; i < n; i++) {
if (fabs(a[i + k * n]) > fabs(a[p + k * n])) {
p = i;
}
}
if (a[p + k * n] == 0.0) {
return 0.0;
}
if (p != k) {
d = -d;
for (j = 0; j < n; j++) {
real_T v = a[k + j * n];
a[k + j * n] = a[p + j * n];
a[p + j * n] = v;
}
}
d *= a[k + k * n];
for (i = k + 1; i < n; i++) {
real_T f = a[i + k * n] / a[k + k * n];
for (j = k + 1; j < n; j++) {
a[i + j * n] -= f * a[k + j * n];
}
}
}
return d;
}"),
    ("rt_svd", &[], "/* Singular values of a (m >= n) by rotations of its columns: a becomes u * s; gives the largest. */
static real_T rt_svd(real_T *a, int_T m, int_T n, real_T *v, real_T *s)
{
real_T most = 0.0;
for (int_T i = 0; i < n * n; i++) {
v[i] = i % (n + 1) == 0 ? 1.0 : 0.0;
}
for (int_T turn = 0; turn < 60; turn++) {
int_T moved = 0;
for (int_T p = 0; p < n - 1; p++) {
for (int_T q = p + 1; q < n; q++) {
real_T x = 0.0, y = 0.0, z = 0.0;
for (int_T i = 0; i < m; i++) {
x += a[i + m * p] * a[i + m * p];
y += a[i + m * q] * a[i + m * q];
z += a[i + m * p] * a[i + m * q];
}
if (fabs(z) > 1e-16 * sqrt(x * y)) {
const real_T b = (y - x) / (2.0 * z), t = (b >= 0.0 ? 1.0 : -1.0) / (fabs(b) + sqrt(1.0 + b * b));
const real_T c = 1.0 / sqrt(1.0 + t * t), d = c * t;
moved = 1;
for (int_T i = 0; i < m; i++) {
const real_T e = a[i + m * p], f = a[i + m * q];
a[i + m * p] = c * e - d * f;
a[i + m * q] = d * e + c * f;
}
for (int_T i = 0; i < n; i++) {
const real_T e = v[i + n * p], f = v[i + n * q];
v[i + n * p] = c * e - d * f;
v[i + n * q] = d * e + c * f;
}
}
}
}
if (moved == 0) {
break;
}
}
for (int_T k = 0; k < n; k++) {
real_T sum = 0.0;
for (int_T i = 0; i < m; i++) {
sum += a[i + m * k] * a[i + m * k];
}
s[k] = sqrt(sum);
most = fmax(most, s[k]);
}
return most;
}"),
    ("rt_pinv", &[], "/* The pseudoinverse from what rt_svd gives; turned if the matrix was. */
static void rt_pinv(const real_T *a, int_T m, int_T n, const real_T *v, const real_T *s, real_T most, int_T turned, real_T *y)
{
const real_T least = most > 0.0 ? (real_T)m * pow(2.0, floor(log2(most)) - 52.0) : 0.0;
for (int_T j = 0; j < m; j++) {
for (int_T i = 0; i < n; i++) {
real_T sum = 0.0;
for (int_T k = 0; k < n; k++) {
if (s[k] > least) {
sum += v[i + n * k] * a[j + m * k] / (s[k] * s[k]);
}
}
if (turned != 0) {
y[j + m * i] = sum;
} else {
y[i + n * j] = sum;
}
}
}
}"),
    ("rt_fourier", &[], "/* The discrete Fourier transform of n complex numbers, or the way back. */
static void rt_fourier(const real_T *xr, const real_T *xi, int_T n, int_T back, real_T *yr, real_T *yi)
{
const real_T w = (back != 0 ? 2.0 : -2.0) * 3.141592653589793 / (real_T)n;
if ((n & (n - 1)) == 0) {
int_T j = 0;
for (int_T i = 0; i < n; i++) {
int_T b = n / 2;
yr[j] = xr[i];
yi[j] = xi[i];
while (b > 0 && (j & b) != 0) {
j -= b;
b /= 2;
}
j += b;
}
for (int_T m = 1; m < n; m *= 2) {
for (int_T k = 0; k < m; k++) {
const real_T a = w * (real_T)(k * (n / (2 * m))), c = cos(a), s = sin(a);
for (int_T i = k; i < n; i += 2 * m) {
const real_T re = c * yr[i + m] - s * yi[i + m], im = c * yi[i + m] + s * yr[i + m];
yr[i + m] = yr[i] - re;
yi[i + m] = yi[i] - im;
yr[i] += re;
yi[i] += im;
}
}
}
} else {
for (int_T k = 0; k < n; k++) {
real_T re = 0.0, im = 0.0;
for (int_T i = 0; i < n; i++) {
const real_T a = w * (real_T)((int64_T)i * k % n), c = cos(a), s = sin(a);
re += c * xr[i] - s * xi[i];
im += c * xi[i] + s * xr[i];
}
yr[k] = re;
yi[k] = im;
}
}
if (back != 0) {
for (int_T i = 0; i < n; i++) {
yr[i] /= n;
yi[i] /= n;
}
}
}"),
    ("rt_quotient", &[], "/* (a + bi) / (c + di) */
static void rt_quotient(real_T a, real_T b, real_T c, real_T d, real_T *re, real_T *im)
{
if (d == 0.0) {
*re = a / c;
*im = b / c;
} else if (fabs(c) >= fabs(d)) {
real_T r = d / c, q = c + d * r;
*re = (a + b * r) / q;
*im = (b - a * r) / q;
} else {
real_T r = c / d, q = c * r + d;
*re = (a * r + b) / q;
*im = (b * r - a) / q;
}
}"),
];

const INTS: [Class; 8] = [Class::Int8, Class::Int16, Class::Int32, Class::Int64, Class::UInt8, Class::UInt16, Class::UInt32, Class::UInt64];

pub fn ctype(c: Class) -> &'static str {
    match c {
        Class::Single => "real32_T",
        Class::Int8 => "int8_T",
        Class::Int16 => "int16_T",
        Class::Int32 => "int32_T",
        Class::Int64 => "int64_T",
        Class::UInt8 => "uint8_T",
        Class::UInt16 => "uint16_T",
        Class::UInt32 => "uint32_T",
        Class::UInt64 => "uint64_T",
        Class::Logical => "boolean_T",
        _ => "real_T",
    }
}
/// The parts that a text uses, with all they need, in an order the compiler accepts.
pub fn parts(text: &str, error: &str) -> String {
    let used = |n: &str| text.contains(&format!("{n}("));
    let mut all: Vec<String> = PARTS.iter().map(|p| p.0.to_string()).chain(INTS.iter().map(|c| format!("rt_{}", c.name()))).filter(|n| used(n)).collect();
    let mut k = 0;
    while k < all.len() {
        if let Some(p) = PARTS.iter().find(|p| p.0 == all[k]) {
            for d in p.1 {
                if !all.iter().any(|a| a == d) {
                    all.push(d.to_string());
                }
            }
        }
        k += 1;
    }
    let mut o = String::new();
    let mut done: Vec<&str> = vec![];
    while done.len() < PARTS.iter().filter(|p| all.iter().any(|a| a == p.0)).count() {
        for p in PARTS {
            if all.iter().any(|a| a == p.0) && !done.contains(&p.0) && p.1.iter().all(|d| done.contains(d)) {
                o += &p.2.replace("$E", error);
                o += "\n\n";
                done.push(p.0);
            }
        }
    }
    // Conversions that keep to the range of a type.
    for c in INTS {
        if all.iter().any(|a| *a == format!("rt_{}", c.name())) {
            let (n, t) = (c.name(), ctype(c));
            let (lo, hi) = c.int_range().unwrap();
            let up = n.to_uppercase();
            let least = if lo == 0.0 { "0".to_string() } else { format!("{up}_MIN") };
            o += &format!("/* A whole number as {n}, limited to its range. */\nstatic {t} rt_{n}(real_T x)\n{{\nif (isnan(x)) {{\nreturn 0;\n}}\nreturn x >= {hi:?} ? {up}_MAX : x <= {lo:?} ? {least} : ({t})x;\n}}\n\n");
        }
    }
    o
}
/// The header with the names of the number types.
pub const TYPES: &str = "/* Names of the number types in generated code. */
#ifndef RTWTYPES_H
#define RTWTYPES_H
#include <stdint.h>

typedef double real_T;
typedef float real32_T;
typedef int8_t int8_T;
typedef int16_t int16_T;
typedef int32_t int32_T;
typedef int64_t int64_T;
typedef uint8_t uint8_T;
typedef uint16_t uint16_T;
typedef uint32_t uint32_T;
typedef uint64_t uint64_T;
typedef unsigned char boolean_T;
typedef char char_T;
typedef int int_T;

#endif
";
