% Classes, nested functions and arguments blocks.
p = Point(3, 4);
assert(isequal([p.X p.Y p.R], [3 4 5]));
assert(isobject(p) && isa(p, 'Point') && strcmp(class(p), 'Point'));
q = p.move(1, 1); q = move(q, 1, 1);
assert(q.X == 5 && q.Moves == 2 && p.X == 3);
p.R = 10; assert(abs(p.X - 6) < 1e-12 && abs(p.Y - 8) < 1e-12);
s = p + 1; assert(abs(s.X - 7) < 1e-12);
s = -Point(1, 2); assert(s.X == -1);
assert(Point(1, 2) == Point(1, 2));
assert(Point.Dims == 2 && Point.Origin.X == 0 && p.Dims == 2);
a = Point.polar(2, 0); assert(a.X == 2);
assert(p.reveal() == 43);
assert(fails(@() p.Secret, 'MATLAB:class:GetProhibited'));
assert(fails(@() p.hiddenOne(), 'MATLAB:class:MethodRestricted'));
assert(fails(@() p.nothing, 'MATLAB:noSuchMethodOrField'));
try, p.Moves = 3; assert(false); catch e, assert(strcmp(e.identifier, 'MATLAB:class:SetProhibited')); end
try, p.X = [1 2]; assert(false); catch e, assert(contains(e.message, 'scalar')); end
p.X = '7'; assert(p.X == 55 && isa(p.X, 'double'));
assert(strcmp(evalc('p = Point(1, 2)'), sprintf('\np =\n\n  (1, 2)\n\n')));

% arrays of objects
v = [Point(1, 1) Point(2, 2) Point(3, 3)];
assert(isequal(size(v), [1 3]) && isequal([v.X], 1:3) && v(2).Y == 2 && v(end).X == 3);
v(5) = Point(9, 9); assert(numel(v) == 5 && v(4).X == 0);
v(2) = []; assert(isequal([v.X], [1 3 0 9]));
v(1).X = 8; assert(v(1).X == 8);
c = {Point(1, 2)}; c{1}.X = 5; assert(c{1}.X == 5);
st.p = Point(1, 2); st.p.Y = 6; assert(st.p.Y == 6);
n = 0; for x = v, n = n + x.X; end, assert(n == 20);
e = Point.empty; assert(isempty(e) && isa(e, 'Point'));

% inheritance and handles
k = Circle(2);
assert(abs(k.area() - 4 * pi) < 1e-12 && strcmp(k.Name, 'circle') && isa(k, 'Shape') && isa(k, 'handle'));
assert(strcmp(k.kind(), 'circle/base') && contains(describe(k), 'area 12.57'));
j = k; j.Radius = 3; assert(k.Radius == 3 && k == j && k ~= Circle(3) && isequal(k, Circle(3)));
assert(fails(@() Shape('x'), 'MATLAB:class:abstract'));
try, k.Radius = -1; assert(false); catch e, assert(strcmp(e.identifier, 'Circle:negative')); end
assert(k.Radius == 3);
ks = [Circle(1) Circle(2)]; ks(2).Radius = 7; assert(ks(2).Radius == 7);
f = @k.area; assert(abs(f() - 9 * pi) < 1e-12);

global gone; gone = [];
h = Counter(5); hits = Counter(0);
l = addlistener(h, 'Changed', @(src, ev) set(hits, 'Value', hits.Value + src.Value));
h.add(1); assert(hits.Value == 6);
l.Enabled = false; h.add(1); assert(hits.Value == 6);
h.Data(3) = 4; assert(isequal(h.Data, [0 0 4]));
h.Next = Counter(1); h.Next.Value = 2; assert(h.Next.Value == 2);
g = Counter(77); delete(g); assert(~isvalid(g) && isequal(gone, 77));
assert(fails(@() g.Value, 'MATLAB:class:InvalidHandle'));
g = Counter(78); clear g; assert(isequal(gone, [77 78]));
scoped(); assert(isequal(sort(gone(3:end)), [1 79]));

% enumerations
c = Color.Red; assert(c.warm() && isequal(c.RGB, [1 0 0]) && strcmp(char(c), 'Red') && c ~= Color.Blue);
switch c, case Color.Blue, ok = 0; case Color.Red, ok = 1; end, assert(ok == 1);
assert(c == 'Red' && strcmp(string(Color.Green), "Green"));
[m, names] = enumeration('Color'); assert(numel(m) == 3 && strcmp(names{3}, 'Blue'));
cs = [Color.Red Color.Blue Color.Red]; assert(isequal(cs == Color.Red, [true false true]));
assert(Level.High > Level.Low && double(Level.High) == 10 && Level(1) == Level.Low);
assert(Level.High + 1 == 11);
m = Metres([1 2 3]); assert(isequal(size(m), [1 3]) && abs(sum(m) - 6) < eps && abs(feet(m(1)) - 3.2808) < 1e-3);

% overloaded indexing, packages, class folders
b = Bag(); b('one') = 1; b('two') = [4 5 6];
assert(b('one') == 1 && isequal(b('two')(2), 5) && b.Log == 2);
b.Log = 9; assert(b.Log == 9);
assert(geo.area(2, 3) == 6 && square(geo.Box) == 4);
import geo.*
x = Box(); assert(x.W == 2);
assert(strcmp(Money(3).show(), '3.00 TL'));
mc = ?Circle; assert(strcmp(mc.Name, 'Circle') && strcmp(mc.SuperclassList(1).Name, 'Shape'));
assert(ismethod(k, 'area') && isprop(k, 'Radius') && any(strcmp(methods('Circle'), 'area')));
assert(isequal(properties(Counter), {'Value'; 'Data'; 'Next'}));

% nested functions
[total, get] = counter(3); assert(total == 6 && get() == 1 && get() == 2);
assert(fact(5) == 120);
assert(shared() == 5);
assert(quad8(2) == 14);

% arguments blocks
assert(isequal(area2(2), 2) && isequal(area2(2, 3), 6) && isequal(area2(2, 3, Scale = 2), 12));
assert(isequal(area2(2, 3, 'Scale', 3, 'Unit', 'cm'), 18));
assert(isequal(area2(2, 'Scale', 5), 10));
assert(fails(@() area2(-1), 'MATLAB:validators:mustBePositive'));
assert(fails(@() area2(), 'MATLAB:minrhs'));
assert(fails(@() area2(1, 1, 'Unit', 'km'), 'MATLAB:validators:mustBeMember'));
assert(fails(@() area2(1, 1, 'Nope', 1), 'MATLAB:TooManyInputs'));
assert(isequal(col([1 2 3]'), [1 2 3]));
assert(isequal(pairs('a', 1, 'b', 2), {'a', 'b'; 1, 2}));

function t = fails(f, id)
    t = false;
    try, f(); catch e, t = strcmp(e.identifier, id); if ~t, disp(e.identifier), disp(e.message), end, end
end
function scoped()
    global gone
    a = Counter(79);
    t = onCleanup(@() note());
    function note(), gone(end+1) = 1; end
end
function [total, get] = counter(n)
    total = 0; calls = 0;
    for i = 1:n, bump(i); end
    get = @next;
    function bump(k), total = total + k; end
    function c = next(), calls = calls + 1; c = calls; end
end
function r = fact(n)
    r = go(n);
    function y = go(k), if k <= 1, y = 1; else, y = k * go(k - 1); end, end
end
function r = shared()
    put();
    r = v;
    function put(), v = 5; end
end
function r = quad8(x)
    a = 3;
    f = @(t) inner(t) + 1;
    r = f(x);
    function y = inner(t)
        y = deep(t) + a;
        function z = deep(u), z = u * 5; end
    end
end
function a = area2(w, h, opts)
    arguments
        w (1,1) double {mustBePositive}
        h (1,1) double = 1
        opts.Scale (1,1) double = 1
        opts.Unit char {mustBeMember(opts.Unit, {'m', 'cm'})} = 'm'
    end
    a = w * h * opts.Scale;
end
function y = col(x)
    arguments (Input)
        x (1,:) {mustBeNumeric}
    end
    arguments (Output)
        y (1,:) double
    end
    y = x;
end
function c = pairs(name, value)
    arguments (Repeating)
        name char
        value double
    end
    c = [name; value];
end
