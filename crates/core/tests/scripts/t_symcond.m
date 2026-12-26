% inequalities, all solutions of equations, assumed ranges, Airy and Bessel functions
syms x a b y(t) t k
c = @(e) char(getfield(solve(e, x, 'ReturnConditions', true), 'conditions'));
S = solve(x^2 > 4, x, 'ReturnConditions', true); assert(isequal(fieldnames(S), {'x'; 'parameters'; 'conditions'}) && isequal(S.conditions, [x < -2; 2 < x]) && isequal(S.x, [x; x]) && isequal(S.parameters, x))
assert(strcmp(c([x^2 < 9, x > 1]), '1 < x & x < 3') && strcmp(c(abs(x - 1) < 3), '-2 < x & x < 4') && strcmp(c(exp(x) > 2), 'log(2) < x') && strcmp(c(sqrt(x) < 3), '0 <= x & x < 9'))
assert(isequal(solve((x - 1)/(x + 2) >= 0, x, 'ReturnConditions', true).conditions, [x < -2; 1 <= x]) && numel(solve(x^2 ~= 1, x, 'ReturnConditions', true).x) == 3)
S = solve(x^2 <= 0, x, 'ReturnConditions', true); assert(isequal(S.x, sym(0)) && isequal(S.conditions, symtrue)); assert(isempty(solve(x^2 < 0, x)))
lastwarn(''); q = solve(x^2 - 3*x + 2 <= 0, x); assert(q == sym(3)/2 && contains(lastwarn, 'ReturnConditions'))
lastwarn(''); assert(isempty(solve(sin(x) + x > a, x)) && contains(lastwarn, 'explicit solution'))
[s, p, q] = solve(sin(x) == 0, x, 'ReturnConditions', true); assert(isequal(s, sym(pi)*k) && isequal(p, k) && isequal(q, in(k, 'integer')))
s = solve(sin(x) == 1/2, x, 'ReturnConditions', true).x; assert(isequal(double(subs(s, k, 1)), [13; 17]*pi/6))
s = solve(cos(2*x) == cos(x), x, 'ReturnConditions', true).x; for m = -2:2, v = double(subs(s, k, m)); assert(numel(v) == 3 && all(abs(cos(2*v) - cos(v)) < 1e-12)), end
s = solve(tan(3*x) == 1, x, 'ReturnConditions', true).x; assert(abs(double(subs(s, k, 2)) - (2*pi/3 + pi/12)) < 1e-14)
[s, p, q] = solve(a*x == b, x, 'ReturnConditions', true); assert(isequal(s, b/a) && isempty(p) && isequal(q, a ~= 0)); assert(isequal(solve(x^2 == 1, x), [-1; 1]) && isequal(solve(sin(x) == 0, x), sym(0)))

assume(x > 5); assert(isequal(assumptions(x), 5 < x) && isAlways(x > 3) && isAlways(2*x - 10 > 0) && isequal(simplify(abs(x - 4)), x - 4) && isequal(solve(x^2 - 10*x + 21 == 0, x), sym(7)))
assert(isequal(solve(x^2 < 100, x, 'ReturnConditions', true).conditions, 5 < x & x < 10)); assumeAlso(x <= 8); assert(isequal(assumptions(x), [5 < x, x <= 8]) && isAlways(x < 9) && ~isAlways(x < 7, 'Unknown', 'false')); assumeAlso(x > 3); assert(isequal(assumptions(x), [5 < x, x <= 8]))
assume(x < 0); assert(isequal(assumptions(x), x < 0)); assume(x > -1); assert(isequal(assumptions(x), -1 < x) && ~isAlways(x > 0, 'Unknown', 'false')); assume(x, 'clear'); assert(isempty(assumptions(x)))

assert(isequal(dsolve(diff(y, 2) == t*y), sym('C1')*airy(0, t) + sym('C2')*airy(2, t)))
for e = {diff(y, 2) - (4 - 3*t)*y, t^2*diff(y, 2) + t*diff(y) + (t^2 - 4)*y, t^2*diff(y, 2) + t*diff(y) - (t^2 + 1)*y, diff(y, 2) + t^2*y, t*diff(y, 2) + 3*diff(y) + t*y, diff(y, 2) - t^3*y}
    f = dsolve(e{1} == 0); d = @(g, n) diff(g, t, n);
    r = subs(formula(e{1}), {diff(y, 2), diff(y), y(t)}, {d(f, 2), d(f, 1), f}); assert(abs(double(subs(r, {t, sym('C1'), sym('C2')}, {sym(13)/10, 2, 3}))) < 1e-12)
end
for n = [0 1 2 -3 0.25], for z = [0.5 3 12]
    for f = {@besselj, @bessely, @besseli, @besselk}, v = f{1}(n, z); assert(abs(double(f{1}(sym(n), sym(z))) - v) < 1e-9*max(1, abs(v))), end
end, end
for n = 0:3, for z = [-4 -0.3 0 1.5 5], v = airy(n, z); assert(abs(double(airy(n, sym(z))) - v) < 1e-7*max(1, abs(v))), end, end
assert(strcmp(char(vpa(bessely(2, sym(3)), 20)), '-0.16040039348492372968') && strcmp(char(vpa(airy(sym(1)), 20)), '0.13529241631288141552') && isequal(besselj([0 1], sym(0)), sym([1 0])))
assert(isequal(diff(besselj(a, x), x), a*besselj(a, x)/x - besselj(a + 1, x)) && isequal(diff(airy(0, x^2), x), 2*x*airy(1, x^2)) && isequal(diff(airy(1, x), x), x*airy(0, x)))
