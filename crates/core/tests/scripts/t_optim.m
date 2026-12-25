% Optimization, differential equations and fitting against documented and closed-form results.
o = optimset('Display', 'off');

% linear programs: solution, multipliers, no solution, no bound
A = [1 1; 1 1/4; 1 -1; -1/4 -1; -1 -1; -1 1]; b = [2 1 2 1 -1 2]; f = [-1; -1/3];
[x, v, flag, out, lam] = linprog(f, A, b, [], [], [], [], o); near(x, [2/3 4/3]); near(v, -10/9); assert(flag == 1); near(f + A' * lam.ineqlin, [0 0]);
[x, v, flag, out, lam] = linprog([-5 -4 -6], [1 -1 1; 3 2 4; 3 2 0], [20 42 30], [], [], zeros(3, 1), [], o); near(x, [0 15 3]); near(v, -78); near(lam.ineqlin, [0 1.5 0.5]); near(lam.lower, [1 0 0]);
[x, v, flag] = linprog([1 1], [1 0; -1 0], [1 -2], o); assert(isempty(x) && flag == -2);
[x, v, flag] = linprog([-1 0], [0 1], 1, o); assert(isempty(x) && flag == -3);
[x, v, flag] = intlinprog([8; 1], 2, [-1 -2; -4 -1; 2 1], [14; -33; 20], [], [], [], [], o); near(x, [6.5 7]); near(v, 59); assert(flag == 1);
x = intlinprog(-[60 100 120], 1:3, [10 20 30], 50, [], [], zeros(3, 1), ones(3, 1), o); assert(isequal(x, [0; 1; 1]));

% quadratic programs and linear least squares
[x, v, flag, out, lam] = quadprog([1 -1; -1 2], [-2; -6], [1 1; -1 2; 2 1], [2; 2; 3], [], [], [0; 0], [], [], o); near(x, [2/3 4/3]); near(v, -74/9); near(lam.ineqlin, [28/9 4/9 0]);
near(quadprog(eye(2), [0 0], [], [], [1 1], 1, o), [.5 .5]); near(quadprog([1 0; 0 0], [0; 1], [], [], [], [], [-1 -3], [1 4], [], o), [0 -3]);
[~, ~, flag] = quadprog([1 0; 0 0], [0; 1], o); assert(flag == -3); [~, ~, flag] = quadprog([1 0; 0 -1], [0; 1], o); assert(flag == -6);
[x, rn] = lsqnonneg([1 0; 0 1], [1; -2]); near(x, [1 0]); near(rn, 4);
C = magic(4); C = C(:, 1:3); d = [1; 2; 3; 4]; near(lsqlin(C, d, [], [], [], [], [], [], [], o), C \ d); near(sum(lsqlin(C, d, [], [], [1 1 1], 1, [], [], [], o)), 1);

% nonlinear problems of the documentation
ros = @(x) 100 * (x(2) - x(1) ^ 2) ^ 2 + (1 - x(1)) ^ 2;
near(fmincon(ros, [-1 2], [1 2], 1, o), [0.50217 0.24891], 1e-4);
near(fmincon(ros, [.5 0], [1 2], 1, [2 1], 1, o), [0.41494 0.17011], 1e-4);
[x, v, flag, out, lam] = fmincon(ros, [0 0], [], [], [], [], [0 .2], [.5 .8], @disc, o); near(x, [.5 .25], 1e-6); assert(flag == 1 && lam.upper(1) > 0 && isfield(out, 'iterations'));
[x, v] = fmincon(@(x) -prod(x), [10 10 10], [-1 -2 -2; 1 2 2], [0; 72], o); near(x, [24 12 12], 1e-5); near(v, -3456, 1e-6);
[x, v] = fmincon(@(x) x(1) * x(4) * sum(x(1:3)) + x(3), [1 5 5 1], [], [], [], [], ones(1, 4), 5 * ones(1, 4), @(x) deal(25 - prod(x), sum(x .^ 2) - 40), o); near(v, 17.0140173, 1e-7);
[~, ~, flag] = fmincon(@(x) sum(x), [0 0], [], [], [], [], [], [], @(x) deal(sum(x .^ 2) + 1, []), o); assert(flag == -2);
[x, v, flag, out, g, H] = fminunc(@(x) 3 * x(1) ^ 2 + 2 * x(1) * x(2) + x(2) ^ 2 - 4 * x(1) + 5 * x(2), [1 1], o); near(x, [2.25 -4.75], 1e-6); near(v, -16.375); near(H, [6 2 2 2], 1e-4);
near(fminunc(@withgrad, [-1.2; 1], optimoptions('fminunc', 'Display', 'off', 'SpecifyObjectiveGradient', true)), [1 1], 1e-5);
[x, v, flag, out] = fminsearch(ros, [-1.2 1]); assert(flag == 1 && out.iterations == 85 && out.funcCount == 159); near(x, [1 1], 1e-4);
[x, v, flag, out] = fzero(@cos, [1 2]); near(x, pi / 2); assert(flag == 1 && out.funcCount > 2); near(fzero(struct('objective', @sin, 'x0', 3, 'solver', 'fzero', 'options', [])), pi);
[x, v, flag, out, J] = fsolve(@(x) [2 * x(1) - x(2) - exp(-x(1)); -x(1) + 2 * x(2) - exp(-x(2))], [-5; -5], o); near(x, 0.567143290409784 * [1 1]); assert(flag == 1 && out.iterations > 0); near(J(1, 2), -1, 1e-6);
[~, ~, flag] = fsolve(@(x) x ^ 2 + 1, 1, o); assert(flag == -2); x = fsolve(@(x) x * x * x - [1 2; 3 4], ones(2), o); near(x ^ 3, [1 2; 3 4]);
xd = [.9 1.5 13.8 19.8 24.1 28.2 35.2 60.3 74.6 81.3]; yd = [455.2 428.6 124.1 67.3 43.2 28.1 13.1 -.4 -1.3 -1.5];
[x, rn] = lsqcurvefit(@(x, t) x(1) * exp(x(2) * t), [100; -1], xd, yd, [], [], o); near(x, [498.8309 -0.1013], 1e-4); near(rn, 9.5049, 1e-5);
[x, rn] = lsqnonlin(@(x) 2 + 2 * (1:10) - exp((1:10) * x(1)) - exp((1:10) * x(2)), [.3 .4], [], [], o); near(x, [0.2578 0.2578], 2e-4); near(rn, 124.3622, 1e-6);
near(lsqnonlin(@(x) [x(1) - 3; x(2) - 1], [0 0], [-1 -1], [2 2], o), [2 1]);
assert(contains(evalc('fsolve(@(x) x - 1, 0);'), 'Equation solved.') && contains(evalc('linprog(1, [], [], [], [], 0);'), 'Optimal solution found.'));

% global search
rng(1); ras = @(x) sum(x .^ 2 - 10 * cos(2 * pi * x) + 10);
[x, v] = ga(ras, 2, [], [], [], [], [-5 -5], [5 5], o); assert(v < 0.1); x = ga(@(x) -x(1) - 2 * x(2), 2, [1 1], 4.5, [], [], [0 0], [3 3], [], [1 2], o); assert(isequal(x, [1 3]));
[x, v] = particleswarm(ros, 2, [-5 -5], [5 5], o); assert(v < 1e-3); [x, v] = simulannealbnd(@(x) sum((x - 1) .^ 2), [3 3], [-5 -5], [5 5], o); assert(v < 1e-3); near(patternsearch(@(x) sum((x - 1) .^ 2), [3 3], o), [1 1], 1e-5);

% differential equations: accuracy, stiffness, mass matrices, events
q = odeset('RelTol', 1e-6, 'AbsTol', 1e-8);
for s = {@ode45, @ode23, @ode113, @ode15s, @ode23s, @ode23t, @ode23tb}
    f = s{1}; [t, y] = f(@(t, y) [y(2); -y(1)], [0 2 5], [0; 1], q); assert(isequal(t, [0; 2; 5])); near(y(:, 1), sin(t), 2e-4);
    [t, y] = f(@(t, y) -50 * (y - cos(t)), [0 2], 0, q); near(y(end), (2500 * cos(2) + 50 * sin(2)) / 2501, 2e-5);
    [t, y, te, ye, ie] = f(@(t, y) [y(2); -9.8], [0 30], [0; 20], odeset('Events', @ground)); near(te(end), 40 / 9.8, 1e-6); assert(t(end) == te(end) && ie(end) == 1);
    r = f(@(t, y) -y, [0 3], 1, q); [y, d] = deval(r, [.5 1.7]); near(y, exp(-[.5 1.7]), 1e-4); near(d, -exp(-[.5 1.7]), 1e-3);
end
[t, y] = ode15s(@(t, y) [y(2); 1000 * (1 - y(1) ^ 2) * y(2) - y(1)], [0 3000], [2; 0], odeset('RelTol', 1e-5, 'AbsTol', 1e-7)); near(y(end, 1), -1.51060694, 2e-3); assert(numel(t) < 3000);
p = @(t, y) [-.04 * y(1) + 1e4 * y(2) * y(3); .04 * y(1) - 1e4 * y(2) * y(3) - 3e7 * y(2) ^ 2; sum(y) - 1];
[t, y] = ode15s(p, [0 1e4], [1; 0; 0], odeset('Mass', diag([1 1 0]), 'RelTol', 1e-7, 'AbsTol', 1e-11)); near(y(end, :), [1.07300429e-01, 4.80016697e-07, 8.92699091e-01], 1e-6);
[~, y] = ode45(@(t, y, a) -a * y, [0 1], 1, [], 2); near(y(end), exp(-2), 1e-4); [~, y] = ode45(@(t, y) -y, [0 1], 1, odeset('Mass', 2)); near(y(end), exp(-.5), 1e-4);
[~, y] = ode15s(@(t, y) [y(2); -y(1)], [5 0], [sin(5); cos(5)], q); near(y(end, :), [0 1], 1e-3);

% boundary values, checked with scipy
s = bvp4c(@(x, y) [y(2); -abs(y(1))], @(a, b) [a(1); b(1) + 2], bvpinit(linspace(0, 4, 5), [1 0])); near(deval(s, 1:3, 1), [1.73896856 1.87913745 0.29163603], 1e-3);
s = bvp4c(@(x, y) [y(2); -abs(y(1))], @(a, b) [a(1); b(1) + 2], bvpinit(linspace(0, 4, 5), [-1 0])); near(deval(s, 1:3, 1), [-0.08612714 -0.26580223 -0.73418141], 1e-3);
s = bvp4c(@(x, y, l) [y(2); -(l - 10 * cos(2 * x)) * y(1)], @(a, b, l) [a(2); b(2); a(1) - 1], bvpinit(linspace(0, pi, 10), @(x) [cos(4 * x); -4 * sin(4 * x)], 15), bvpset('RelTol', 1e-6)); near(s.parameters, 17.096581684366, 1e-6);
near(quad2d(@(x, y) x .* y, 0, 1, 0, @(x) x), 1 / 8);
assert(fails(@() fmincon(@(x) [1 2], 0)) && fails(@() linprog([1 1], [1 2 3], 1)) && fails(@() ode45(@(t, y) [1; 2], [0 1], 1)) && fails(@() ode15s(@(t, y) y, [0 0], 1)));

% curve fitting and piecewise polynomials, checked with scipy
x = (.5:.25:10)'; nz = .03 * sin(37 * x) + .02 * cos(61 * x);
[f, g] = fit(x, 3 * exp(-.4 * x) + nz, 'exp1'); near(coeffvalues(f), [3.002062038 -0.4002379319]); near([confint(f), [g.sse; 0]], [2.956155539 3.047968536 -0.4077393723 -0.3927364914 0.02560334526 0]);
[f, g] = fit(x, 5 * exp(-1.2 * x) + 2 * exp(-.1 * x) + nz, 'exp2'); near(coeffvalues(f), [5.009207922 -1.202382961 2.001606377 -0.1001134724]); near([confint(f), [g.sse; 0]], [4.854787193 5.16362865 -1.264550612 -1.140215309 1.925252716 2.077960037 -0.1059450382 -0.09428190651 0.02559558165 0]);
[f, g] = fit(x, 2 * x.^.6 + nz, 'power1'); near(coeffvalues(f), [2.000265 0.5999277529]); near([confint(f), [g.sse; 0]], [1.986958301 2.013571699 0.5964543967 0.6034011091 0.02560797382 0]);
[f, g] = fit(x, 2 * x.^-.8 + 1 + nz, 'power2'); near(coeffvalues(f), [1.999666299 -0.8010988686 1.000946808]); near([confint(f), [g.sse; 0]], [1.94520247 2.054130127 -0.8318735836 -0.7703241536 0.9594300373 1.042463579 0.02559747011 0]);
[f, g] = fit(x, 3 * exp(-((x-4) / 1.5).^2) + nz, 'gauss1'); near(coeffvalues(f), [2.999981539 3.999995604 1.500020282]); near([confint(f), [g.sse; 0]], [2.9758223 3.024140777 3.990132622 4.009858585 1.486070741 1.513969823 0.02560920132 0]);
[f, g] = fit(x, 3 * exp(-((x-3) / 1).^2) + 2 * exp(-((x-7) / 1.2).^2) + nz, 'gauss2'); near(coeffvalues(f), [2.999988014 2.999998424 1.000008661 2.000003043 6.999999721 1.19999592]); near([confint(f), [g.sse; 0]], [2.968961557 3.031014471 2.991551816 3.008445031 0.9880252903 1.011992031 1.971673241 2.028332844 6.986123835 7.013875607 1.180299734 1.219692107 0.02560920623 0]);
[f, g] = fit(x, 2 * sin(1.3 * x + .5) + nz, 'sin1'); near(coeffvalues(f), [2.000160351 1.299958821 0.5002656779]); near([confint(f), [g.sse; 0]], [1.987908671 2.012412031 1.297726594 1.302191048 0.4863672476 0.5141641081 0.0256076986 0]);
[f, g] = fit(x, 1 + 2 * cos(.7 * x)-sin(.7 * x) + .5 * cos(1.4 * x) + .3 * sin(1.4 * x) + nz, 'fourier2'); near(coeffvalues(f), [0.9999692383 2.000301486 -0.9995878745 0.5001779055 0.3002689343 0.7000444492]); near([confint(f), [g.sse; 0]], [0.9901311305 1.009807346 1.985959978 2.014642994 -1.020060179 -0.9791155699 0.4870308335 0.5133249776 0.2847948724 0.3157429963 0.6983097011 0.7017791973 0.02560588474 0]);
[f, g] = fit(x, (2 * x + 1) ./ (x + 3) + nz, 'rat11'); near(coeffvalues(f), [2.001658703 1.016811662 3.019472566]); near([confint(f), [g.sse; 0]], [1.93258583 2.070731576 0.6284448433 1.405178481 2.474315532 3.564629599 0.02560165269 0], 1e-6);
[f, g] = fit(x, .1 * x .* exp(-.05 * x.^2) + nz, 'weibull'); near(coeffvalues(f), [0.05026314665 1.996983918]); near([confint(f), [g.sse; 0]], [0.03695365877 0.06357263452 1.830884455 2.163083381 0.0256080977 0]);
[f, g] = fit(x, .01 * x.^3-.2 * x.^2 + x + 2 + nz, 'poly3'); near(coeffvalues(f), [0.009982364731 -0.1996988207 0.9984694093 2.002179952]); near([confint(f), [g.sse; 0]], [0.009478096895 0.01048663257 -0.2077377024 -0.1916599391 0.961435512 1.035503307 1.955413516 2.048946388 0.02560235103 0]);
[f, g] = fit(x, 3 * exp(-.2 * x) .* sin(1.7 * x) + nz, 'a*exp(-b*x)*sin(c*x)', 'StartPoint', [2 .1 1.6]); near(coeffvalues(f), [3.001182939 0.2000780998 1.700011599]); near([confint(f), [g.sse; 0]], [2.96217762 3.040188257 0.1960101291 0.2041460706 1.697413449 1.702609749 0.02560634958 0]);
y = sin(x) + 3 * nz; f = fit(x, y, 'smoothingspline', 'SmoothingParam', 0.9, 'Weights', 1 + x / 10); near(f([1.1 3.3 7.77]), [0.86730577 -0.1539785073 0.980065073]); [d, d2] = differentiate(f, [1.1 3.3]); near([d; d2], [0.372212851 -0.9671124692 -0.5779416419 0.1417897784]); near(integrate(f, 3, 1), 1.481856567);
y = sin(x) + 3 * nz; f = fit(x, y, 'smoothingspline', 'SmoothingParam', 0.2, 'Weights', 1 + x / 10); near(f([1.1 3.3 7.77]), [0.8626016931 -0.1842870095 0.6757976572]); [d, d2] = differentiate(f, [1.1 3.3]); near([d; d2], [-0.2889708985 -0.5617760023 -0.1111280407 0.1567110262]); near(integrate(f, 3, 1), 1.001088692);
f = fit(x, y, 'cubicinterp'); near(f([1.1 3.3 7.77]), [0.9086227192 -0.1391537233 0.9257471374]); pp = spline(x, y); near(ppval(fnder(pp), [1.1 9.9]), [1.555641668 -1.0067628]); near(diff(ppval(fnint(pp), [1 4])), 1.198036319);
f = fit(x, y, 'pchipinterp'); near(f([1.1 3.3 7.77]), [0.8828774907 -0.1435407275 0.9312625099]);
near(spline(x, [.5; y; -2], [1.1 9.9]), [0.9026549989 -0.4062473665]);
near(spline(x, [y, y .* x]', [1.1 9.9]), [0.9086227192 1.023687493 -0.4297349252 -4.266461036]);
y = 2 * x + 1 + 9 * nz; f = fit(x, y, 'poly1'); near(predint(f, [1 5]), [2.50416513 10.51499105 3.503189099 11.48678269]); near(predint(f, [1 5], .95, 'functional', 'on'), [2.82852466 10.90381746 3.178829569 11.09795628]);
Y = cos(3 * x); Z = 1 + 2 * x - 3 * Y + .5 * x .^ 2 + x .* Y + .2 * Y .^ 2 + nz; f = fit([x Y], Z, 'poly22'); near(coeffvalues(f), [1.001254592 1.99968097 -2.999549211 0.5000217418 0.9999245863 0.1994469467]); near(f.p11, 0.9999245863); near(f(1, .5), 2.551006729); [a, b] = differentiate(f, 1, .5); near([a b], [3.499686747 -1.800177678]);
x = (1:20)'; y = 2 * x + 1; y(5) = 100; near(coeffvalues(fit(x, y, 'poly1', 'Robust', 'Bisquare')), [2 1]); near(coeffvalues(fit(x, y, 'poly1', 'Exclude', y > 50)), [2 1]); f = fit(x, y, 'poly1', 'Normalize', 'on'); near(f(3), polyval(polyfit(x, y, 1), 3));
f = fit(x, 3 * exp(-.2 * x), 'exp1', 'Lower', [0 -.1], 'Upper', [10 0]); near(f.b, -.1); assert(contains(evalc('f'), 'fixed at bound') && all(isnan(confint(f)(:, 2)))); f = fit(x, 3 * (x - 7) .^ 2 + 4, fittype('a*(x-m)^2+c', 'problem', 'm'), 'problem', 7, 'StartPoint', [1 1]); near([f.a f.c f.m], [3 4 7]);
ft = fittype('a*sin(w*t)', 'independent', 't'); f = fit(x, 2 * sin(.45 * x), ft, fitoptions('Method', 'NonlinearLeastSquares', 'StartPoint', [1 .5])); near(coeffvalues(f), [2 .45]); assert(isequal(coeffnames(f), {'a'; 'w'}) && strcmp(formula(f), 'a*sin(w*t)')); ft = fittype({'x', 'sin(x)', '1'}); near(coeffvalues(fit(x, 2 * x - sin(x) + 4, ft)), [2 -1 4]);
f = fit(x, x .^ 2, @(p, q, x) p * x .^ q, 'StartPoint', [2 1.5]); near(f(3), 9); g = cfit(fittype('poly1'), 2, 3); near(g(4), 11); g.p2 = 0; near(g(4), 8); ft = fittype('a*x+b'); near(ft(1, 2, 3), 5); t = evalc('g'); assert(contains(t, 'Linear model Poly1:') && contains(t, 'f(x) = p1*x + p2'));
near(ppval(mkpp([0 1 3], [1 0 0; 2 1 1]), [.5 2 4]), [.25 4 22]); [b, c, l, k, d] = unmkpp(mkpp([0 1], [1 2])); assert(isequal({b, c, l, k, d}, {[0 1], [1 2], 1, 2, 1})); f = fit(x, x .^ 2, 'linearinterp'); near(f(1.5), 2.5); assert(isnan(f(30)));
plot(f, x, y); plot(fit(x, y, 'poly2'), 'predobs'); plot(fit([x x .^ 2], y, 'poly11'), [x x .^ 2], y); close all
assert(fails(@() fit(x, y, 'foo')) && fails(@() fit((1:2)', (1:2)', 'poly3')) && fails(@() fit(-x, y, 'power1')) && fails(@() f.zz) && fails(@() fit(x, y, 'poly1', 'Foo', 1)));
assert(nargin(@(a, b) a) == 2 && nargin('kmeans') < 0 && nargout('kmeans') == 4); s = warning('off', 'a:b'); warning('a:b', 'hidden'); assert(strcmp(s(1).state, 'on')); warning(s); assert(contains(evalc('warning(''a:b'', ''shown'')'), 'shown')); c = num2cell([1 2; 3 4], 1); assert(isequal(c, {[1; 3], [2; 4]}));

% partial differential equations with known solutions: a documented example, a cylinder, a system, given fluxes and a step at the wall
x = linspace(0, 1, 21); s = pdepe(0, @(x, t, u, d) deal(pi ^ 2, d, 0), @(x) sin(pi * x), @(xl, ul, xr, ur, t) deal(ul, 0, pi * exp(-t), 1), x, [0 .5 1 2]); assert(isequal(size(s), [4 21])); near(s, exp(-[0 .5 1 2]') * sin(pi * x), 3e-3);
z = 2.404825557695773; s = pdepe(1, @(x, t, u, d) deal(1, d, 0), @(r) besselj(0, z * r), @(xl, ul, xr, ur, t) deal(0, 1, ur, 0), x, [0 .05 .1], odeset('RelTol', 1e-6, 'AbsTol', 1e-8)); near(s, exp(-z ^ 2 * [0 .05 .1]') * besselj(0, z * x), 6e-4);
s = pdepe(0, @(x, t, u, d) deal([1; 0], d, [0; -pi ^ 2 * u(1)]), @(x) [1; -1] * sin(pi * x), @(xl, ul, xr, ur, t) deal(ul, [0; 0], ur, [0; 0]), x, [0 .05 .1]); assert(isequal(size(s), [3 21 2])); near(s(:, :, 2), -exp(-pi ^ 2 * [0 .05 .1]') * sin(pi * x), 6e-3);
s = pdepe(0, @(x, t, u, d) deal(1, d, 0), @(x) x ^ 2, @(xl, ul, xr, ur, t) deal(0, 1, -2, 1), x, [0 .5 1]); near(s, x .^ 2 + 2 * [0 .5 1]'); s = pdepe(0, @(x, t, u, d) deal(1, d, 0), @(x) 0, @(xl, ul, xr, ur, t) deal(ul - 1, 0, ur, 0), x, [0 .5 5]); near(s(end, :), 1 - x, 1e-6);

function [c, ceq] = disc(x), c = (x(1) - 1/3) ^ 2 + (x(2) - 1/3) ^ 2 - 1/9; ceq = []; end
function [f, g] = withgrad(x)
    f = 100 * (x(2) - x(1) ^ 2) ^ 2 + (1 - x(1)) ^ 2; g = [-400 * (x(2) - x(1) ^ 2) * x(1) - 2 * (1 - x(1)); 200 * (x(2) - x(1) ^ 2)];
end
function [v, s, d] = ground(t, y), v = y(1); s = 1; d = -1; end
function near(a, b, tol)
    if nargin < 3, tol = 1e-7; end
    a = a(:); b = b(:);
    if numel(a) ~= numel(b) || ~all(abs(a - b) <= tol * max(1, abs(b))), disp(a.'), disp(b.'), error('Values differ.'); end
end
function t = fails(f)
    t = false;
    try, f(); catch, t = true; end
end
