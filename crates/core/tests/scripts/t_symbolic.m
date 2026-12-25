% symbolic
syms x y z a b c n k t s w
same = @(e, s) assert(strcmp(char(e), s), '%s\nexpected %s', char(e), s);

% ---- numbers ----
same(sym(0.1), '1/10')
same(sym(pi), 'pi')
same(sym(1/3), '1/3')
same(sym(sqrt(2)), '2^(1/2)')
same(sym(pi/3), 'pi/3')
same(sym(2)^100, '1267650600228229401496703205376')
same(sqrt(sym(8)), '2*2^(1/2)')
same(sym(1)/3 + sym(1)/6, '1/2')
same(sym(1 + 2i), '1 + 2i')
same(sin(sym(pi)/4), '2^(1/2)/2')
same(exp(sym(1)), 'exp(1)')
same(factorial(sym(25)), '15511210043330985984000000')
same(vpa(sym(pi)), '3.1415926535897932384626433832795')
same(vpa(sym(pi), 50), '3.1415926535897932384626433832795028841971693993751')
same(vpa(exp(sym(1)), 30), '2.71828182845904523536028747135')
same(vpa(sym(1)/3, 5), '0.33333')
old = digits(10);
same(vpa(sym(2)^(sym(1)/2)), '1.414213562')
digits(old);
assert(double(sym(1)/3) == 1/3)
assert(isa(double(sym([1 2; 3 4])), 'double'))
assert(abs(double(sin(sym(1))) - sin(1)) < 1e-15)

% ---- display ----
same(x^2 + 2*x + 1, 'x^2 + 2*x + 1')
same((x + 1)^2, '(x + 1)^2')
same(1 + x, 'x + 1')
same(1 - x, '1 - x')
same(exp(-x)*cos(y), 'exp(-x)*cos(y)')
same(-x/2, '-x/2')
same(1/x, '1/x')
same(x/y/z, 'x/(y*z)')
same(-1/(x + 1), '-1/(x + 1)')
same(sqrt(x), 'x^(1/2)')
same(1i*x/2, '(x*1i)/2')
same(2*(x + 1), '2*x + 2')
same(x + x, '2*x')
same(x*x, 'x^2')
same(x - x, '0')
same(x > 1, '1 < x')
same(x^2 == 4, 'x^2 == 4')
same([x y; 1/x a*b], '[x, y; 1/x, a*b]')
same(sym('q', [2 2]), '[q1_1, q1_2; q2_1, q2_2]')
same(sym('q', [1 3]), '[q1, q2, q3]')
t1 = evalc('x^2');
assert(contains(t1, 'ans =') && contains(t1, 'x^2'))
A = [x 1; 2 y+1];
assert(contains(evalc('A'), '[x,     1]') && contains(evalc('A'), '[2, y + 1]'))
assert(isa(x, 'sym') && strcmp(class(x), 'sym'))

% ---- creating ----
syms p real
assert(isAlways(p^2 + 1 > 0))
same(abs(p)^2, 'p^2')
syms p positive
same(sqrt(p^2), 'p')
syms p
same(sqrt(p^2), '(p^2)^(1/2)')
same(str2sym('a*x^2 + sin(y)/3'), 'sin(y)/3 + a*x^2')
same(str2sym('x == 2'), 'x == 2')
syms m [2 3]
assert(isequal(size(m), [2 3]))
same(m2_3, 'm2_3')
syms f(x) g(x, y)
f(x) = x^2 + 1;
same(f(3), '10')
same(f(a), 'a^2 + 1')
same(f([1 2]), '[2, 5]')
df = diff(f);
same(df(x), '2*x')
assert(contains(evalc('f'), 'f(x) ='))
g(x, y) = x*y^2;
same(g(2, 3), '18')
same(diff(g, y), '2*x*y')

% ---- relations ----
assert(isequal(x + x, 2*x) && ~isequal(x, y) && isequal(sym(2), 2))
assert(logical(sym(3) > 2))
assert(isAlways((x + 1)^2 == x^2 + 2*x + 1))
assert(isAlways(sin(x)^2 + cos(x)^2 == 1))
if x == y, error('x and y are different'), end
ok = false;
try, logical(x > 1); catch, ok = true; end
assert(ok)
same(lhs(x == y + 1), 'x')
same(rhs(x == y + 1), 'y + 1')

% ---- manipulation ----
same(expand((x + 1)^2), 'x^2 + 2*x + 1')
same(expand(sin(a + b)), 'cos(a)*sin(b) + cos(b)*sin(a)')
same(factor(x^3 - 1), '[x - 1, x^2 + x + 1]')
same(factor(x^2 - y^2), '[x - y, x + y]')
same(factor(sym(360)), '[2, 2, 2, 3, 3, 5]')
same(simplify(sin(x)^2 + cos(x)^2), '1')
same(simplify((x^2 - 1)/(x - 1)), 'x + 1')
same(simplify(2*sin(x)*cos(x)), 'sin(2*x)')
same(simplify(cosh(x)^2 - sinh(x)^2), '1')
same(simplifyFraction((x^2 - 1)/(x^2 + 2*x + 1)), '(x - 1)/(x + 1)')
same(partfrac(1/(x^2 - 1)), '1/(2*(x - 1)) - 1/(2*(x + 1))')
[p1, q1] = numden(x/y + 1/x);
same(p1, 'x^2 + y')
same(q1, 'x*y')
[c1, t2] = coeffs(3*x^2 + 2*x + 5);
same(c1, '[3, 2, 5]')
same(t2, '[x^2, x, 1]')
assert(isequal(sym2poly(x^3 - 2*x + 5), [1 0 -2 5]))
same(poly2sym([1 2 3]), 'x^2 + 2*x + 3')
assert(polynomialDegree(x^3 + x*y^4) == 5)
same(symvar(a*x + b), '[a, b, x]')
same(rewrite(tan(x), 'sincos'), 'sin(x)/cos(x)')
same(subs(x^2 + y, x, 3), 'y + 9')
same(subs(x^2 + y, {x, y}, {2, z}), 'z + 4')
same(subs(x^2 + y, [x y], [1 2]), '3')
same(subs(x^2, x, [1 2 3]), '[1, 4, 9]')
same(subs(x*y, struct('x', 2, 'y', 5)), '10')
same(subs([x y], [x y], [y x]), '[y, x]')
q2 = x^2; x = 3; same(subs(q2), '9'); syms x
kids = children(x^2 + y);
assert(iscell(kids) && numel(kids) == 2)
same(piecewise(x > 0, x, x <= 0, -x), 'piecewise(0 < x, x, x <= 0, -x)')
same(subs(piecewise(x > 0, x, x <= 0, -x), x, -3), '3')

% ---- derivatives ----
same(diff(x^3), '3*x^2')
same(diff(sin(x*y), y), 'x*cos(x*y)')
same(diff(x^5, 3), '60*x^2')
same(diff(x^2*y, x, y), '2*x')
same(diff(atan(x)), '1/(x^2 + 1)')
same(diff(x^x), 'x^x + x^x*log(x)')
same(diff(sqrt(x^2 + 1)), 'x/(x^2 + 1)^(1/2)')
same(gradient(x^2 + y^2, [x y]), '[2*x; 2*y]')
same(jacobian([x*y; x^2], [x y]), '[y, x; 2*x, 0]')
same(hessian(x^2*y, [x y]), '[2*y, 2*x; 2*x, 0]')
same(divergence([x^2 y^2 z^2], [x y z]), '2*x + 2*y + 2*z')
same(curl([y*z x*y 0*x], [x y z]), '[0; y; y - z]')

% ---- integrals ----
same(int(x^2), 'x^3/3')
same(int(1/x), 'log(x)')
same(int(x*exp(x)), 'exp(x)*(x - 1)')
same(int(1/(1 + x^2)), 'atan(x)')
same(int(exp(-x^2)), '(pi^(1/2)*erf(x))/2')
same(int(x*y, y), '(x*y^2)/2')
same(int(sin(sin(x))), 'int(sin(sin(x)), x)')
same(int(x^2, 0, 1), '1/3')
same(int(exp(-x^2), -inf, inf), 'pi^(1/2)')
same(int(1/(1 + x^2), -inf, inf), 'pi')
same(int(sin(x), 0, pi), '2')
same(int(sin(x)/x, 0, inf), 'pi/2')
same(int(abs(x), -1, 2), '5/2')
same(int(1/x, 0, 1), 'Inf')
same(int(1/(2 + cos(x)), 0, 2*pi), '(2*3^(1/2)*pi)/3')
same(int([x x^2]), '[x^2/2, x^3/3]')
% Every antiderivative is checked by its derivative at several points.
e = {x^3 - 2*x, x^2*sin(x), x*cos(3*x), exp(x)*sin(2*x), log(x), log(x)^2, x*log(x), sin(x)^2, cos(x)^3, sin(x)*cos(2*x), tan(x), tan(x)^2, ...
    1/(x^2 + 2*x + 5), 1/(x^3 + 1), 1/(x^4 + 1), (2*x + 3)/(x^2 + 3*x + 2), x^2/(x^2 + 1)^2, 1/(x*(x + 1)^2), sqrt(x), x*sqrt(x + 1), 1/(1 + sqrt(x)), ...
    x*exp(-x^2), x^2*exp(-x^2), asin(x/3), atan(x), x*atan(x), sinh(x), tanh(x), 1/sqrt(x^2 + 1), sqrt(x^2 + 1), 1/sqrt(9 - x^2), sqrt(9 - x^2), ...
    1/(2 + cos(x)), 1/sin(x), 1/cos(x), 1/cos(x)^3, exp(sqrt(x)), cos(log(x)), exp(x)/(1 + exp(x)), exp(x)/x, 1/log(x + 1), 2^x, x*2^x, x*abs(x - 1), ...
    sin(x)/x, sin(x^2), exp(x^2), x^3/(x^2 + 1), log(x^2 + 1), sqrt(tan(x)), x*sin(x)^2, exp(2*x)/(exp(x) + 2)};
for i = 1:numel(e)
    F = int(e{i}, x);
    d = diff(F, x) - e{i};
    for v = [0.37 1.21 1.49]
        assert(abs(double(subs(d, x, sym(v)))) < 1e-9, 'integral of %s', char(e{i}))
    end
end
% Definite integrals against numerical integration
e = {x^2*exp(-x), sin(x)^2, 1/(1 + x^3), sqrt(1 + x^2), x*atan(x), log(1 + x), exp(-x)*cos(x)};
for i = 1:numel(e)
    h = matlabFunction(e{i});
    assert(abs(double(int(e{i}, x, 0, 2)) - integral(h, 0, 2)) < 1e-8, 'definite integral of %s', char(e{i}))
end

% ---- limits and series ----
same(limit(sin(x)/x), '1')
same(limit((1 + 1/n)^n, n, inf), 'exp(1)')
same(limit(1/x, x, 0, 'right'), 'Inf')
same(limit(1/x, x, 0, 'left'), '-Inf')
same(limit(1/x, x, 0), 'NaN')
same(limit((x^2 - 1)/(x - 1), x, 1), '2')
same(limit(sqrt(x^2 + x) - x, x, inf), '1/2')
same(limit((sin(x) - x)/x^3), '-1/6')
same(taylor(exp(x)), 'x^5/120 + x^4/24 + x^3/6 + x^2/2 + x + 1')
same(taylor(sin(x), x, 'Order', 4), 'x - x^3/6')
same(taylor(1/x, x, 1, 'Order', 2), '2 - x')
same(symsum(k, k, 1, n), '(n*(n + 1))/2')
same(symsum(k^2, 1, 10), '385')
same(symsum(1/k^2, k, 1, inf), 'pi^2/6')
same(symsum(x^k/factorial(k), k, 0, inf), 'exp(x)')
same(symprod(k, k, 1, 5), '120')

% ---- equations ----
same(solve(x^2 - 4 == 0), '[-2; 2]')
same(solve(a*x^2 + b*x + c == 0, x), '[-(b + (b^2 - 4*a*c)^(1/2))/(2*a); -(b - (b^2 - 4*a*c)^(1/2))/(2*a)]')
same(solve(sin(x) == 1/2), '[pi/6; (5*pi)/6]')
same(solve(exp(2*x) == 5), 'log(5)/2')
same(solve(sqrt(x + 1) + sqrt(x) == 2), '9/16')
same(solve(a*x + b == 0, a), '-b/x')
assert(isempty(solve(x^2 + 1, 'Real', true)))
S = solve([x + y == 3, x - y == 1], [x y]);
same(S.x, '2')
same(S.y, '1')
[u1, v1] = solve([x^2 + y^2 == 25, y == x + 1], [x y]);
same(u1, '[-4; 3]')
same(v1, '[-3; 4]')
e = {x^2 + x + 1, x^3 - 2, x^3 + x + 1, x^3 - 3*x + 1, x^4 - 10*x^2 + 1, x^4 + x + 1, x^5 - x - 1, x^6 - 7*x^3 + 6, sin(x) - cos(x), x*exp(x) - 1, log(x) + log(x + 1), ...
    3^x - 9^x + 6, sqrt(2*x + 3) - x, exp(x) - x - 2, sin(2*x) - sin(x), abs(x - 1) - 3, 1/x + 1/(x + 1) - 1, tanh(x) - 1/2};
for i = 1:numel(e)
    r = solve(e{i}, x);
    assert(~isempty(r))
    for j = 1:numel(r)
        assert(abs(double(subs(e{i}, x, r(j)))) < 1e-9, 'root %d of %s', j, char(e{i}))
    end
end
assert(numel(solve(x^5 - x - 1)) == 5)
r = vpasolve(cos(x) == x);
same(vpa(r, 20), '0.73908513321516064166')
assert(numel(vpasolve(x^5 - x - 1)) == 5)

% ---- differential equations ----
syms u(t) v(t)
Du = diff(u, t);
same(dsolve(diff(u, t) == u), 'C1*exp(t)')
same(dsolve(diff(u, t) == -2*u, u(0) == 3), '3*exp(-2*t)')
same(dsolve(diff(u, t, 2) + 4*u == 0, [u(0) == 1, Du(0) == 0]), 'cos(2*t)')
same(dsolve(diff(u, t, 2) + u == 0), 'C1*cos(t) + C2*sin(t)')
r = dsolve(diff(u, t, 2) + 3*diff(u, t) + 2*u == exp(t), [u(0) == 1, Du(0) == 0]);
assert(isAlways(diff(r, t, 2) + 3*diff(r, t) + 2*r == exp(t)))
same(subs(r, t, 0), '1')
S = dsolve([diff(u, t) == v, diff(v, t) == -u], [u(0) == 0, v(0) == 1]);
same(S.u, 'sin(t)')
same(S.v, 'cos(t)')

% ---- transforms ----
same(laplace(exp(-a*t)), '1/(a + s)')
same(laplace(sin(3*t)), '3/(s^2 + 9)')
same(laplace(t^2), '2/s^3')
same(ilaplace(1/(s^2 + 4)), 'sin(2*t)/2')
same(ilaplace(exp(-2*s)/s), 'heaviside(t - 2)')
same(ilaplace((s + 3)/((s + 1)*(s + 2))), '2*exp(-t) - exp(-2*t)')
same(fourier(exp(-x^2)), 'pi^(1/2)*exp(-w^2/4)')
same(ztrans(2^n), 'z/(z - 2)')
same(iztrans(z/(z - 2)), '2^n')

% ---- matrices ----
A = [a b; c k];
same(det(A), 'a*k - b*c')
same(simplify(inv(A)*A), '[1, 0; 0, 1]')
same(A*[x; y], '[a*x + b*y; c*x + k*y]')
same(trace(A), 'a + k')
same(A.', '[a, c; b, k]')
same(eig(sym([2 1; 1 2])), '[1; 3]')
same(inv(sym(hilb(3))), '[9, -36, 30; -36, 192, -180; 30, -180, 180]')
same(sym([2 1; 1 3])\[a; b], '[(3*a)/5 - b/5; (2*b)/5 - a/5]')
same(charpoly(sym([1 2; 3 4]), x), 'x^2 - 5*x - 2')
same(null(sym([1 2; 2 4])), '[-2; 1]')
same(rref(sym([1 2 3; 4 5 6])), '[1, 0, -1; 0, 1, 2]')
assert(rank(sym([1 2; 2 4])) == 1)
B = sym([4 1; 2 3]);
[V, D] = eig(B);
assert(isequal(simplify(B*V - V*D), sym(zeros(2))))
same(sum([a b; c k]), '[a + c, b + k]')
same(prod([a b c]), 'a*b*c')
same(kron([1 2], [a b]), '[a, b, 2*a, 2*b]')
same(cross([a b c], [x y z]), '[b*z - c*y, c*x - a*z, a*y - b*x]')
same(diag([a b]), '[a, 0; 0, b]')
same(expm(t*sym([0 1; -1 0])), '[cos(t), sin(t); -sin(t), cos(t)]')
assert(isequal(size([x y; y x]), [2 2]) && ~isempty(x) && numel([x y z]) == 3)

% ---- code ----
h = matlabFunction(x^2 + y);
assert(h(2, 3) == 7)
assert(strcmp(func2str(matlabFunction(sin(x)/x)), '@(x)sin(x)./x'))
h = matlabFunction(piecewise(x > 0, x, -x));
assert(isequal(h([-2 3]), [2 3]))
h = matlabFunction(x*y, 'Vars', [y x]);
assert(h(2, 5) == 10)
assert(strcmp(latex(x^2/2), '\frac{{x}^{2}}{2}'))
assert(strcmp(latex(sqrt(x)), '\sqrt{x}'))
assert(isequal(heaviside([-1 0 2]), [0 0.5 1]))
fplot(sin(x), [0 1]);
close all
ok = false;
try, double(x); catch, ok = true; end
assert(ok)
ok = false;
try, sym(1)/0; catch, ok = true; end
assert(ok)
syms j1 integer
same(cos(j1*sym(pi)), '(-1)^j1')
same(sin(j1*sym(pi)), '0')
switch sym(7), case 7, ok = true; otherwise, ok = false; end
assert(ok)
total = sym(0);
for i = 1:sym(3), total = total + x^i; end
same(total, 'x^3 + x^2 + x')
% bounds that cannot be kept are not dropped silently
syms q_
assert(contains(evalc('assume(q_ < 5)'), 'Warning') && isempty(evalc('assume(q_ > 0)')))
