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
