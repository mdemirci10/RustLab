% Control flow, functions, handles and scoping.
n = 0;
for k = [1 2; 3 4], n = n + k(1) * k(2); end
assert(n == 11)
for k = {1, 'a'}, assert(iscell(k)); end
for k = [], error('no iterations'); end
k = 0; while true, k = k + 1; if k == 3, continue, end, if k > 5, break, end, end
assert(k == 6)
if [], error('empty is false'), elseif [1 1 0], error('needs all'), else, ok = 1; end
assert(ok == 1)
switch 3, case {1, 2}, r = 'a'; case 3, r = 'b'; otherwise, r = 'c'; end
assert(r == 'b')
switch 'foo', case 'bar', r = 1; case {'x', 'foo'}, r = 2; end
assert(r == 2)

% Operators and precedence
assert(-2 ^ 2 == -4)
assert(2 ^ -1 == 0.5)
assert(isequal(2 ^ 3 ^ 2, 64))
assert(isequal([1 -2], [1, -2]))
assert(isequal([1 - 2], -1))
assert(isequal([1 , 2
                3 , 4], [1 2; 3 4]))
assert(~0 == 1)
assert(isequal(1:3 + 1, 1:4))
assert((1 | 0 & 0) == 1)
a = 5; a(3) = 2;
assert(isequal(a, [5 0 2]))
x = [1, 2, ... a comment
     3];
assert(numel(x) == 3)
%{
error('inside a block comment')
%}
assert(isequal([x' x'], [1 1; 2 2; 3 3]))
assert(isequal({x', 'a b'}, {[1; 2; 3], 'a b'}))
assert(5 == 5, 'message')
assert(1e3 == 1000 && 0x1F == 31)

% Short circuit
assert(~(false && error('not evaluated')))
assert(true || error('not evaluated'))

% Handles capture values
c = 10; f = @(x) x + c; c = 20;
assert(f(1) == 11)
g = @(varargin) numel(varargin);
assert(g(1, 2, 3) == 3)
h = @() deal(1, 2); [p, q] = h();
assert(p == 1 && q == 2)
compose = @(f, g) @(x) f(g(x));
sq = compose(@sqrt, @abs);
assert(sq(-9) == 3)
assert(strcmp(func2str(f), '@(x)x+c'))

% Functions
[s, d] = sumdiff(5, 3);
assert(s == 8 && d == 2)
[~, d] = sumdiff(5, 3);
assert(d == 2)
assert(fact(10) == 3628800)
assert(isequal(opts(), [0 1]) && isequal(opts(1), [1 1]) && isequal(opts(1, 2), [2 1]))
counter(); counter(); assert(counter() == 3)
assert(isequal(vout(3), 1))
[a, b, c] = vout(3); assert(c == 3)
assert(early(1) == 1 && early(-1) == 0)
setg(7); global G; assert(G == 7)
assert(depth(300) == 300)

% end in nested indexing
v = 1:10; w = [2 3];
assert(v(w(end)) == 3 && v(end - 1) == 9 && v(min(end, 20)) == 10)
m = magic(4); assert(m(end, 1) == 4 && m(end) == 1)

% eval, evalc, try
eval('z = 3;'); assert(z == 3)
eval('error(''x'')', 'z = 4;'); assert(z == 4)
assert(strcmp(strtrim(evalc('disp(42)')), '42'))
try, error('a:b', 'n=%d', 5); catch e, end
assert(strcmp(e.message, 'n=5') && strcmp(e.identifier, 'a:b'))
try
    try, error('in:ner', 'x'); catch q, rethrow(q); end
catch q2
    assert(strcmp(q2.identifier, 'in:ner'))
end

function [s, d] = sumdiff(a, b)
    s = a + b;
    if nargout > 1, d = a - b; end
end
function r = fact(n), if n <= 1, r = 1; else, r = n * fact(n - 1); end, end
function r = opts(varargin), r = [nargin, nargout]; end
function n = counter()
    persistent k
    if isempty(k), k = 0; end
    k = k + 1; n = k;
end
function varargout = vout(n), for k = 1:n, varargout{k} = k; end, end
function r = early(x)
    r = 0;
    if x < 0, return, end
    r = 1;
end
function setg(v), global G; G = v; end
function r = depth(n), if n == 0, r = 0; else, r = 1 + depth(n - 1); end, end
