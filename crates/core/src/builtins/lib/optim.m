% Optimization, differential equations and curve fitting.

% --- options and messages ---
function v = optget_(o, name, d)
    % An option by any of its names, without regard to case
    v = d;
    if ~isstruct(o) || isempty(o), return, end
    persistent same
    if isempty(same)
        same = {{'TolX', 'StepTolerance', 'XTolerance'}, {'TolFun', 'OptimalityTolerance', 'FunctionTolerance'}, {'TolCon', 'ConstraintTolerance'}, ...
            {'MaxIter', 'MaxIterations'}, {'MaxFunEvals', 'MaxFunctionEvaluations'}, {'GradObj', 'SpecifyObjectiveGradient', 'Jacobian'}, {'GradConstr', 'SpecifyConstraintGradient'}};
    end
    names = {name};
    for k = 1:numel(same), if any(strcmp(name, same{k})), names = same{k}; end, end
    f = fieldnames(o);
    for k = 1:numel(names)
        i = find(strcmpi(f, names{k}), 1);
        if ~isempty(i) && ~isempty(o.(f{i})), v = o.(f{i}); return, end
    end
end
function v = optimget(o, name, d)
    if nargin < 3, d = []; end
    v = optget_(o, name, d);
end
function v = odeget(o, name, d)
    if nargin < 3, d = []; end
    v = optget_(o, name, d);
end
function t = opton_(o, name)
    v = optget_(o, name, false);
    t = (ischar(v) || isstring(v)) && strcmpi(v, 'on') || (islogical(v) || isnumeric(v)) && isscalar(v) && v ~= 0;
end
function optsay_(o, text)
    if ~any(strcmpi(char(optget_(o, 'Display', 'final')), {'off', 'none'})) && ~isempty(text), fprintf('\n%s\n\n', text); end
end
function t = optiter_(o), t = strncmpi(char(optget_(o, 'Display', 'final')), 'iter', 4); end
function [args, o] = optlast_(args)
    % The options structure at the end of an argument list
    o = [];
    if ~isempty(args) && isstruct(args{end}), o = args{end}; args(end) = []; end
end
function a = optpad_(a, n), a(end+1:n) = {[]}; end
function f = optfun_(f)
    if ischar(f) || isstring(f), f = str2func(char(f)); end
    if ~isa(f, 'function_handle'), error('optim:function', 'The function must be a function handle.'); end
end
function a = optproblem_(p, names)
    a = cell(1, numel(names));
    for k = 1:numel(names), if isfield(p, names{k}), a{k} = p.(names{k}); end, end
end
function x = optstart_(x)
    if ~isnumeric(x) || ~isreal(x) || isempty(x) || any(~isfinite(x(:))), error('optim:start', 'The starting point must be a finite real array.'); end
    x = double(x);
end
function [A, b, E, e, lb, ub] = optlin_(n, A, b, E, e, lb, ub)
    [A, b] = optrows_(n, A, b); [E, e] = optrows_(n, E, e);
    if any(~isfinite(e)), error('optim:rows', 'The right hand side of the equalities must be finite.'); end
    k = b == Inf; A(k, :) = []; b(k) = [];
    lb = optbound_(n, lb, -Inf); ub = optbound_(n, ub, Inf);
end
function [A, b] = optrows_(n, A, b)
    if isempty(A) && isempty(b), A = zeros(0, n); b = zeros(0, 1); return, end
    if ~isnumeric(A) || ~isnumeric(b) || ~isreal(A) || ~isreal(b), error('optim:rows', 'The constraints must be real matrices.'); end
    A = double(full(A)); b = double(b(:));
    if size(A, 2) ~= n || size(A, 1) ~= numel(b), error('optim:rows', 'The constraint matrix must have %d columns and one row for each element of its right hand side.', n); end
    if any(~isfinite(A(:))) || any(isnan(b)), error('optim:rows', 'The constraints must be finite.'); end
end
function v = optbound_(n, v, d)
    if ~isnumeric(v) || any(isnan(v(:))), error('optim:bounds', 'The bounds must be numbers.'); end
    v = double(v(:));
    if numel(v) > n, error('optim:bounds', 'There are more bounds than variables.'); end
    v(end+1:n, 1) = d;
end

% --- linear and quadratic programming ---
function [x, f, flag, out, lam] = linprog(c, varargin)
    % linprog(f, A, b, Aeq, beq, lb, ub, options); a starting point before the options is ignored
    if isstruct(c), a = optproblem_(c, {'f', 'Aineq', 'bineq', 'Aeq', 'beq', 'lb', 'ub', 'options'}); c = a{1}; varargin = a(2:end); end
    [args, o] = optlast_(varargin); args = optpad_(args, 6);
    c = lpcost_(c); n = numel(c);
    [A, b, E, e, lb, ub] = optlin_(n, args{1:6});
    x = []; f = []; lam = []; it = 0;
    if any(lb > ub), s = -2; else, [s, y, m, d, it] = simplex_(c, A, b, E, e, lb, ub, optget_(o, 'MaxIter', 1e6)); end
    if s == 1
        x = y; f = c' * x; k = numel(b); free = abs(d) < 1e-12 * max(1, norm(c, inf)); d(free) = 0;
        lam = struct('lower', max(d, 0), 'upper', max(-d, 0), 'eqlin', m(k+1:end, 1), 'ineqlin', max(m(1:k, 1), 0));
        text = 'Optimal solution found.';
    elseif s == 0, x = y; f = c' * x; text = 'linprog stopped because it exceeded its allocated number of iterations.';
    elseif s == -3, text = 'Problem is unbounded.';
    else, text = sprintf('No feasible solution found.\n\nLinprog stopped because no point satisfies the constraints.');
    end
    flag = s;
    v = []; if ~isempty(x), v = max([0; A * x - b; abs(E * x - e); lb - x; x - ub]); end
    out = struct('iterations', it, 'constrviolation', v, 'message', text, 'algorithm', 'dual-simplex', 'firstorderopt', 0);
    optsay_(o, text);
end
function c = lpcost_(c)
    c = double(full(c(:)));
    if isempty(c) || ~isreal(c) || any(~isfinite(c)), error('optim:cost', 'The objective must be a finite real vector.'); end
end
function [x, f, flag, out] = intlinprog(c, varargin)
    if isstruct(c), a = optproblem_(c, {'f', 'intcon', 'Aineq', 'bineq', 'Aeq', 'beq', 'lb', 'ub', 'options'}); c = a{1}; varargin = a(2:end); end
    [args, o] = optlast_(varargin); args = optpad_(args, 7);
    c = lpcost_(c); n = numel(c);
    [A, b, E, e, lb, ub] = optlin_(n, args{2:7});
    [s, x, f, low, nodes] = milp_(c, A, b, E, e, lb, ub, double(args{1}(:)), optget_(o, 'RelativeGapTolerance', 1e-6), optget_(o, 'MaxNodes', 1e7), optget_(o, 'MaxTime', 7200));
    k = double(args{1}(:)); gap = [];
    if ~isempty(x), x(k) = round(x(k)); f = c' * x; gap = max(f - low, 0); else, f = []; end
    switch s
        case 1, text = 'Optimal solution found.';
        case -3, text = 'Problem is unbounded.';
        case -2, text = 'No feasible solution found.';
        otherwise, text = 'intlinprog stopped before the search was complete.'; if isempty(x), s = 0; else, s = 2; end
    end
    flag = s; rel = []; if ~isempty(gap), rel = 100 * gap / (abs(f) + 1); end
    out = struct('relativegap', rel, 'absolutegap', gap, 'numnodes', nodes, 'numfeaspoints', double(~isempty(x)), 'message', text, 'algorithm', 'branch-and-bound');
    if ~isempty(x), out.constrviolation = max([0; A * x - b; abs(E * x - e); lb - x; x - ub]); end
    optsay_(o, text);
end
function [G, h, ne, id] = qprows_(A, b, E, e, lb, ub)
    % One set of rows G x <= h with the equalities last; fixed variables become equalities.
    n = numel(lb); I = eye(n); id.n = n; id.k = numel(b);
    id.fix = find(lb == ub); id.lo = find(isfinite(lb) & lb ~= ub); id.up = find(isfinite(ub) & lb ~= ub);
    G = [A; -I(id.lo, :); I(id.up, :); E; I(id.fix, :)];
    h = [b; -lb(id.lo); ub(id.up); e; lb(id.fix)];
    ne = numel(e) + numel(id.fix); id.e = numel(e);
end
function lam = qplam_(l, id)
    z = zeros(id.n, 1); lam = struct('ineqlin', l(1:id.k, 1), 'eqlin', zeros(id.e, 1), 'lower', z, 'upper', z);
    p = id.k; lam.lower(id.lo) = l(p + (1:numel(id.lo))); p = p + numel(id.lo);
    lam.upper(id.up) = l(p + (1:numel(id.up))); p = p + numel(id.up);
    lam.eqlin = l(p + (1:id.e), 1); p = p + id.e;
    v = l(p + (1:numel(id.fix))); lam.upper(id.fix) = max(v, 0); lam.lower(id.fix) = max(-v, 0);
end
function [x, l, flag, it] = qpsolve_(H, f, G, h, ne)
    % Convex problem; a singular H is handled by proximal steps.
    n = numel(f); it = 1; l = zeros(numel(h), 1);
    s = max(abs(H(:))); if isempty(s) || s == 0, s = 1; end
    v = eig(H); if ~isreal(v), v = real(v); end
    if min(v) < -1e-9 * s, x = []; flag = -6; return, end
    if min(v) > 1e-11 * s
        [x, l, ok] = qp_(H, f, G, h, ne);
        if ok == 1, flag = 1; return, elseif ok == 0, x = []; flag = -2; return, end
    end
    k = numel(h) - ne; z = 1:k; e = k+1:k+ne; w = Inf(n, 1);
    a = simplex_(zeros(n, 1), G(z, :), h(z), G(e, :), h(e), -w, w, 1e6);
    if a == -2, x = []; flag = -2; return, end
    % A direction without curvature along which the objective falls means that it is unbounded.
    [~, d] = simplex_(f, G(z, :), zeros(k, 1), [G(e, :); H / s], zeros(ne + n, 1), -ones(n, 1), ones(n, 1), 1e6);
    if f' * d < -1e-9 * max(1, norm(f, inf)), x = []; flag = -3; return, end
    x = zeros(n, 1); r = 1e-4 * s;
    for it = 1:200
        [y, l, ok] = qp_(H + r * eye(n), f - r * x, G, h, ne);
        if ok ~= 1, x = []; flag = -2; return, end
        done = norm(y - x, inf) <= 1e-13 * max(1, norm(y, inf)); x = y;
        if done, break, end
    end
    flag = 1;
end
function [x, f, flag, out, lam] = quadprog(H, c, varargin)
    if isstruct(H), a = optproblem_(H, {'H', 'f', 'Aineq', 'bineq', 'Aeq', 'beq', 'lb', 'ub', 'x0', 'options'}); H = a{1}; c = a{2}; varargin = a(3:end); end
    if nargin < 2 && ~exist('c', 'var'), c = []; end
    [args, o] = optlast_(varargin); args = optpad_(args, 7);
    H = double(full(H)); n = size(H, 1);
    if isempty(H), [x, f, flag, out, lam] = linprog(c, args{1:6}, struct('Display', 'off')); return, end
    if size(H, 2) ~= n || ~isreal(H) || any(~isfinite(H(:))), error('optim:quadprog', 'H must be a finite real square matrix.'); end
    if isempty(c), c = zeros(n, 1); end
    c = lpcost_(c); if numel(c) ~= n, error('optim:quadprog', 'The number of rows in H must be the same as the number of elements of f.'); end
    H = (H + H') / 2;
    [A, b, E, e, lb, ub] = optlin_(n, args{1:6});
    f = []; lam = [];
    if any(lb > ub), x = []; flag = -2; it = 0; else
        [G, h, ne, id] = qprows_(A, b, E, e, lb, ub);
        [x, l, flag, it] = qpsolve_(H, c, G, h, ne);
    end
    v = []; g = [];
    if flag == 1
        f = x' * H * x / 2 + c' * x; lam = qplam_(l, id);
        v = max([0; A * x - b; abs(E * x - e); lb - x; x - ub]); g = norm(H * x + c + G' * l, inf);
        text = 'Minimum found that satisfies the constraints.';
    elseif flag == -6, text = 'The problem is non-convex.';
    elseif flag == -3, text = 'The problem is unbounded.';
    else, text = 'No feasible solution found.';
    end
    out = struct('message', text, 'algorithm', 'interior-point-convex', 'firstorderopt', g, 'constrviolation', v, 'iterations', it);
    if strcmp(out.algorithm, 'interior-point-convex'), out.algorithm = 'active-set'; end
    optsay_(o, text);
end
function [x, rn, r, flag, out, lam] = lsqlin(C, d, varargin)
    if isstruct(C), a = optproblem_(C, {'C', 'd', 'Aineq', 'bineq', 'Aeq', 'beq', 'lb', 'ub', 'x0', 'options'}); C = a{1}; d = a{2}; varargin = a(3:end); end
    [args, o] = optlast_(varargin); args = optpad_(args, 7);
    C = double(full(C)); d = double(d(:)); n = size(C, 2);
    if size(C, 1) ~= numel(d) || isempty(C) || any(~isfinite([C(:); d])), error('optim:lsqlin', 'C and d must be finite, with the same number of rows.'); end
    [A, b, E, e, lb, ub] = optlin_(n, args{1:6});
    [G, h, ne, id] = qprows_(A, b, E, e, lb, ub);
    if any(lb > ub), flag = -2; x = []; it = 0; else, [x, l, flag, it] = qpsolve_(C' * C, -C' * d, G, h, ne); end
    rn = []; r = []; lam = [];
    if flag == 1
        % The normal equations lose digits: solve again on the active rows by orthogonal factorizations.
        k = [l(1:end-ne) > 1e-10 * max([1; abs(l)]); true(ne, 1)];
        if any(k), Z = null(G(k, :)); p = pinv(G(k, :)) * h(k); else, Z = eye(n); p = zeros(n, 1); end
        if rank(C * Z) == size(Z, 2)
            y = p; if ~isempty(Z), y = p + Z * ((C * Z) \ (d - C * p)); end
            if all(G(1:end-ne, :) * y <= h(1:end-ne) + 1e-10 * max(1, abs(h(1:end-ne)))) && norm(C * y - d) <= norm(C * x - d) * (1 + 1e-9), x = y; end
        end
        x = min(max(x, lb), ub);
        r = C * x - d; rn = r' * r; lam = qplam_(l, id); text = 'Minimum found that satisfies the constraints.';
    else, text = 'No feasible solution found.';
    end
    out = struct('message', text, 'algorithm', 'active-set', 'iterations', it);
    optsay_(o, text);
end
function [x, rn, r, flag, out, lam] = lsqnonneg(C, d, o)
    % Lawson and Hanson's active set method
    if nargin < 3, o = []; end
    C = double(full(C)); d = double(d(:)); n = size(C, 2);
    if size(C, 1) ~= numel(d) || any(~isfinite([C(:); d])), error('MATLAB:lsqnonneg:size', 'C and d must be finite, with the same number of rows.'); end
    tol = optget_(o, 'TolX', 10 * eps * norm(C, 1) * max(size(C)));
    x = zeros(n, 1); P = false(n, 1); w = C' * d; it = 0; flag = 1;
    while any(~P) && any(w(~P) > tol)
        v = w; v(P) = -Inf; [~, j] = max(v); P(j) = true;
        while true
            it = it + 1; s = zeros(n, 1); s(P) = C(:, P) \ d;
            if all(s(P) > 0) || it > 10 * n + 100, break, end
            q = P & s <= 0;
            a = min(x(q) ./ (x(q) - s(q)));
            x = x + a * (s - x); P = P & x > tol; x(~P) = 0;
        end
        x = max(s, 0); w = C' * (d - C * x);
        if it > 10 * n + 100, flag = 0; break, end
    end
    r = d - C * x; rn = r' * r; lam = w;
    out = struct('iterations', it, 'algorithm', 'active-set', 'message', 'Optimization terminated.');
end

% --- nonlinear minimization ---
function [f, g] = optobj_(fun, shape, x, given)
    x = reshape(x, shape);
    if given, [f, g] = fun(x); g = double(g(:)); else, f = fun(x); g = []; end
    if ~isnumeric(f) && ~islogical(f) || numel(f) ~= 1, error('optim:scalar', 'The objective function must return a scalar value.'); end
    f = double(f); if ~isreal(f), f = NaN; end
end
function [c, e, Jc, Je] = optcon_(con, shape, x, given)
    Jc = []; Je = [];
    if isempty(con), c = zeros(0, 1); e = c; return, end
    x = reshape(x, shape);
    if given, [c, e, Jc, Je] = con(x); Jc = Jc'; Je = Je'; else, [c, e] = con(x); end
    c = double(c(:)); e = double(e(:));
end
function J = optdiff_(f, x, f0, lb, ub, central)
    % Finite differences that stay within the bounds
    n = numel(x); J = zeros(numel(f0), n);
    for k = 1:n
        if central
            h = eps ^ (1 / 3) * max(1, abs(x(k))); a = min(x(k) + h, ub(k)); b = max(x(k) - h, lb(k));
            if a == b, continue, end
            y = x; y(k) = a; p = f(y); y(k) = b; q = f(y); J(:, k) = (p - q) / (a - b);
        else
            h = sqrt(eps) * max(1, abs(x(k))); a = x(k) + h;
            if a > ub(k), a = x(k) - h; if a < lb(k), a = ub(k); if a - x(k) < x(k) - lb(k), a = lb(k); end, end, end
            if a == x(k), continue, end
            y = x; y(k) = a; J(:, k) = (f(y) - f0) / (a - x(k));
        end
    end
end
function [x, f, flag, it, cnt, lam, g, B, opt, viol, step] = sqp_(fun, x, shape, A, b, E, e, lb, ub, con, o)
    % Sequential quadratic programming with damped BFGS updates and an L1 merit function
    n = numel(x); tolf = optget_(o, 'TolFun', 1e-6); tolc = optget_(o, 'TolCon', 1e-6); tolx = optget_(o, 'TolX', 1e-10);
    maxit = optget_(o, 'MaxIter', 1000); maxf = optget_(o, 'MaxFunEvals', max(3000, 200 * n));
    gg = opton_(o, 'GradObj'); gc = opton_(o, 'GradConstr'); show = optiter_(o);
    I = eye(n); lo = find(isfinite(lb)); up = find(isfinite(ub)); nb = numel(lo) + numel(up); na = numel(b);
    x = min(max(x, lb), ub);
    central = strcmpi(optget_(o, 'FiniteDifferenceType', 'forward'), 'central');
    [f, g] = optobj_(fun, shape, x, gg); cnt = 1;
    if ~isfinite(f), error('optim:start', 'Objective function is undefined at initial point. The solver cannot continue.'); end
    [c, q, Jc, Jq] = optcon_(con, shape, x, gc);
    fo = @(v) optobj_(fun, shape, v, false);
    fc = @(v) optstack_(con, shape, v);
    fresh = true; B = I; mu = 1; first = true; flag = 0; it = 0; step = 0; resets = 0; opt = Inf; lam = [];
    if show, fprintf('\n Iter  F-count            f(x)  Feasibility  Optimality   Step\n'); end
    while true
        if fresh
            if ~gg, g = optdiff_(fo, x, f, lb, ub, central).'; cnt = cnt + n * (1 + central); end
            if ~gc
                J = optdiff_(fc, x, [c; q], lb, ub, central); Jc = J(1:numel(c), :); Jq = J(numel(c)+1:end, :);
            end
            G = [A; Jc; -I(lo, :); I(up, :)]; Q = [E; Jq];
        end
        if any(~isfinite([g; G(:); Q(:)])), flag = -2; break, end
        h = [b - A * x; -c; x(lo) - lb(lo); ub(up) - x(up)]; r = [e - E * x; -q];
        viol = max([0; -h; abs(r)]);
        if fresh && ~first
            % Update of the Hessian of the Lagrangian, kept positive definite
            y = (g + G' * l1 + Q' * l2) - (g0 + G0' * l1 + Q0' * l2);
            if scaled == false && s' * y > 0, B = I * min(max((y' * y) / (s' * y), 1e-6), 1e8); scaled = true; end
            Bs = B * s; t = s' * Bs; v = s' * y;
            if v < 0.2 * t, y = (0.8 * t / (t - v)) * y + (1 - 0.8 * t / (t - v)) * Bs; v = s' * y; end
            if t > 0 && v > 1e-300, B = B - Bs * Bs' / t + y * y' / v; B = (B + B') / 2; end
        end
        if first, scaled = false; first = false; end
        [d, l1, l2, slack, ok] = sqpstep_(B, g, G, h, Q, r, numel(lo) + numel(up));
        if ~ok
            if resets > 5, flag = -2; break, end
            B = I; resets = resets + 1; fresh = false; continue
        end
        KKT = norm(g + G' * l1 + Q' * l2, inf); comp = max([0; abs(l1 .* min(h, 1))]);
        opt = max(KKT, comp);
        if show, fprintf('%5d %8d %15.6e %12.3e %11.3e %11.3e\n', it, cnt, f, viol, opt, step); end
        if slack <= tolc && viol <= tolc && opt <= tolf * max(1, norm(g, inf))
            if gg || central || opt <= 1e-9, flag = 1; break, end
            central = true; fresh = true; g0 = g; G0 = G; Q0 = Q; s = zeros(n, 1);   % once more with better derivatives
            first = true; continue
        end
        if it >= maxit || cnt >= maxf, flag = 0; break, end
        it = it + 1;
        big = max([0; abs(l1); abs(l2)]); mu = max([1.5 * big, (mu + 1.5 * big) / 2, 1e-6]);
        p0 = sum(max(-h(1:end-nb), 0)) + sum(abs(r));
        D = g' * d - mu * (p0 - slack * max(p0 > 0, 0)); if D > 0, D = -d' * B * d; end
        a = 1; moved = false;
        while a > 1e-12
            y = min(max(x + a * d, lb), ub);
            [fn, gn] = optobj_(fun, shape, y, gg); [cn, qn, Jcn, Jqn] = optcon_(con, shape, y, gc); cnt = cnt + 1;
            pn = sum(max([A * y - b; cn], 0)) + sum(abs([E * y - e; qn]));
            if fn + mu * pn <= f + mu * p0 + 1e-4 * a * D + 1e-14 * max(1, abs(f)), moved = true; break, end
            if a == 1 && numel(c) + numel(q) > 0 && isfinite(fn) && all(isfinite([cn; qn]))
                % Second order correction against the Maratos effect
                h2 = h; h2(na+1:na+numel(c)) = Jc * d - cn; r2 = r; r2(numel(e)+1:end) = Jq * d - qn;
                [d2, ~, ~, sl, ok] = sqpstep_(B, g, G, h2, Q, r2, nb);
                if ok && sl < 1e-9 && norm(d2) < 2 * norm(d)
                    y = min(max(x + d2, lb), ub);
                    [fn, gn] = optobj_(fun, shape, y, gg); [cn, qn, Jcn, Jqn] = optcon_(con, shape, y, gc); cnt = cnt + 1;
                    pn = sum(max([A * y - b; cn], 0)) + sum(abs([E * y - e; qn]));
                    if fn + mu * pn <= f + mu * p0 + 1e-4 * D + 1e-14 * max(1, abs(f)), moved = true; break, end
                end
            end
            if isfinite(fn) && a * D < 0, t = -a * a * D / (2 * (fn + mu * pn - f - mu * p0 - a * D)); else, t = a / 4; end
            a = min(max(t, a / 10), a / 2);
        end
        if ~moved
            if ~central && ~gg, central = true; fresh = true; first = true; continue
            elseif resets < 3 && ~isequal(B, I), B = I; scaled = false; resets = resets + 1; fresh = false; continue
            end
            flag = 2 - 4 * (viol > tolc); break
        end
        g0 = g; G0 = G; Q0 = Q; s = y - x; step = norm(s); x = y; f = fn; g = gn; c = cn; q = qn; Jc = Jcn; Jq = Jqn; fresh = true;
        if f < -1e20 && pn <= tolc, flag = -3; break, end
        if step <= tolx * max(1, norm(x)) && opt > tolf
            stall = stall + 1; if stall > 3, viol = max([0; A * x - b; c; abs([E * x - e; q])]); flag = 2 - 4 * (viol > tolc); if viol <= tolc, if gg == false, g = optdiff_(fo, x, f, lb, ub, true).'; end, end, break, end
        else, stall = 0;
        end
    end
    if isempty(lam) && exist('l1', 'var')
        z = zeros(n, 1); lam = struct('lower', z, 'upper', z, 'eqlin', l2(1:numel(e), 1), 'eqnonlin', l2(numel(e)+1:end, 1), 'ineqlin', l1(1:na, 1), 'ineqnonlin', l1(na+(1:numel(c)), 1));
        k = na + numel(c); lam.lower(lo) = l1(k + (1:numel(lo))); lam.upper(up) = l1(k + numel(lo) + (1:numel(up)));
    end
end
function v = optstack_(con, shape, x), [c, e] = optcon_(con, shape, x, false); v = [c; e]; end
function [d, l1, l2, slack, ok] = sqpstep_(B, g, G, h, Q, r, nb)
    n = numel(g); m = numel(h); k = numel(r); slack = 0;
    [d, l, s] = qp_(B, g, [G; Q], [h; r], k);
    ok = s ~= -1;
    if s == 1, l1 = l(1:m, 1); l2 = l(m+1:end, 1); return, end
    if ~ok, l1 = zeros(m, 1); l2 = zeros(k, 1); return, end
    % Inconsistent constraints: relax all but the bounds by a common slack at a price.
    rho = 1e3 * max([1; abs(g)]); w = [ones(m - nb, 1); zeros(nb, 1)]; o = ones(k, 1);
    H = blkdiag(B, 1e-2 * rho / max(1, max(abs([h; r]))) ^ 2);
    [z, l, s] = qp_(H, [g; rho], [G, -w; Q, -o; -Q, -o; zeros(1, n), -1], [h; r; -r; 0], 0);
    ok = s == 1; d = zeros(n, 1); l1 = zeros(m, 1); l2 = zeros(k, 1);
    if ok, d = z(1:n); slack = max(z(end), 0); l1 = l(1:m, 1); l2 = l(m+(1:k), 1) - l(m+k+(1:k), 1); end
end
function [x, f, flag, out, lam, g, H] = fmincon(fun, x0, varargin)
    o = [];
    if isstruct(fun), a = optproblem_(fun, {'objective', 'x0', 'Aineq', 'bineq', 'Aeq', 'beq', 'lb', 'ub', 'nonlcon', 'options'}); fun = a{1}; x0 = a{2}; o = a{10}; varargin = a(3:9); end
    if numel(varargin) > 7, o = varargin{8}; varargin = varargin(1:7); elseif isempty(o), [varargin, o] = optlast_(varargin); end
    args = optpad_(varargin, 7);
    fun = optfun_(fun); x0 = optstart_(x0); shape = size(x0);
    con = args{7}; if ~isempty(con), con = optfun_(con); end
    [A, b, E, e, lb, ub] = optlin_(numel(x0), args{1:6});
    if any(lb > ub)
        x = x0; f = []; flag = -2; it = 0; cnt = 0; lam = []; g = []; H = []; opt = []; v = max(lb - ub); step = 0;
    else
        [x, f, flag, it, cnt, lam, g, H, opt, v, step] = sqp_(fun, x0(:), shape, A, b, E, e, lb, ub, con, o);
        x = reshape(x, shape);
    end
    switch flag
        case 1, text = sprintf('Local minimum found that satisfies the constraints.\n\nOptimization completed because the objective function is non-decreasing in\nfeasible directions, to within the value of the optimality tolerance,\nand constraints are satisfied to within the value of the constraint tolerance.');
        case 2, text = sprintf('Local minimum possible. Constraints satisfied.\n\nfmincon stopped because the size of the current step is less than\nthe value of the step size tolerance and constraints are\nsatisfied to within the value of the constraint tolerance.');
        case 0, text = sprintf('Solver stopped prematurely.\n\nfmincon stopped because it exceeded the iteration limit or\nthe function evaluation limit.');
        case -3, text = 'Problem appears unbounded.';
        otherwise, text = sprintf('Converged to an infeasible point.\n\nfmincon stopped because the constraints could not be satisfied to within\nthe value of the constraint tolerance.');
    end
    out = struct('iterations', it, 'funcCount', cnt, 'constrviolation', v, 'stepsize', step, 'algorithm', 'sqp', 'firstorderopt', opt, 'message', text);
    optsay_(o, text);
end
function [x, f, flag, out, g, H] = fminunc(fun, x0, o)
    if nargin < 3, o = []; end
    if isstruct(fun), a = optproblem_(fun, {'objective', 'x0', 'options'}); fun = a{1}; x0 = a{2}; o = a{3}; end
    fun = optfun_(fun); x0 = optstart_(x0); shape = size(x0); n = numel(x0); w = Inf(n, 1); z = zeros(0, n); y = zeros(0, 1);
    [x, f, flag, it, cnt, ~, g, ~, opt, ~, step] = sqp_(fun, x0(:), shape, z, y, z, y, -w, w, [], o);
    if nargout > 5
        if opton_(o, 'GradObj'), q = @(v) optgrad_(fun, shape, v); H = optdiff_(q, x, g, -w, w, true);
        else
            H = zeros(n); h = eps ^ 0.25 * max(1, abs(x)); p = @(v) optobj_(fun, shape, v, false); I = eye(n);
            for i = 1:n, for j = 1:i
                a = I(:, i) * h(i); b = I(:, j) * h(j);
                H(i, j) = (p(x + a + b) - p(x + a - b) - p(x - a + b) + p(x - a - b)) / (4 * h(i) * h(j)); H(j, i) = H(i, j);
            end, end
        end
        H = (H + H') / 2;
    end
    x = reshape(x, shape); g = reshape(g, [], 1);
    switch flag
        case 1, text = sprintf('Local minimum found.\n\nOptimization completed because the size of the gradient is less than\nthe value of the optimality tolerance.');
        case 0, text = sprintf('Solver stopped prematurely.\n\nfminunc stopped because it exceeded the iteration limit or\nthe function evaluation limit.');
        case -3, text = 'Problem appears unbounded.';
        otherwise, text = 'Local minimum possible.';
    end
    out = struct('iterations', it, 'funcCount', cnt, 'stepsize', step, 'firstorderopt', opt, 'algorithm', 'quasi-newton', 'message', text);
    optsay_(o, text);
end
function g = optgrad_(fun, shape, x), [~, g] = optobj_(fun, shape, x, true); end
function [x, f, flag, out] = fminsearch(fun, x0, o)
    if nargin < 3, o = []; end
    if isstruct(fun), a = optproblem_(fun, {'objective', 'x0', 'options'}); fun = a{1}; x0 = a{2}; o = a{3}; end
    n = numel(x0);
    p = struct('TolX', optget_(o, 'TolX', 1e-4), 'TolFun', optget_(o, 'TolFun', 1e-4), 'MaxIter', simlimit_(o, 'MaxIter', n), 'MaxFunEvals', simlimit_(o, 'MaxFunEvals', n));
    [x, f, flag, it, cnt] = fminsearch_(fun, double(x0), p);
    if flag, text = 'Optimization terminated: the simplex satisfies the termination criteria.'; else, text = 'Exiting: Maximum number of iterations or function evaluations has been exceeded.'; end
    out = struct('iterations', it, 'funcCount', cnt, 'algorithm', 'Nelder-Mead simplex direct search', 'message', text);
    if ~flag && ~isempty(x), optsay_(o, sprintf('%s\n         - increase MaxIter or MaxFunEvals option.\n         Current function value: %f', text, f)); end
end
function v = simlimit_(o, name, n)
    v = optget_(o, name, 200 * n);
    if ischar(v), v = 200 * n; end
end
function [x, f, flag, out] = fzero(fun, x0, o)
    if nargin < 3, o = []; end
    if isstruct(fun), a = optproblem_(fun, {'objective', 'x0', 'options'}); fun = a{1}; x0 = a{2}; o = a{3}; end
    [x, f, flag, cnt] = fzero_(fun, double(x0), struct('TolX', optget_(o, 'TolX', eps)));
    text = 'Zero found in the interval.'; if flag ~= 1, text = 'Exiting fzero: aborting search for an interval containing a sign change.'; optsay_(o, text); end
    out = struct('intervaliterations', 0, 'iterations', cnt, 'funcCount', cnt, 'algorithm', 'bisection, interpolation', 'message', text);
end
function [x, f, flag, out] = fminbnd(fun, a, b, o)
    if nargin < 4, o = []; end
    if isstruct(fun), p = optproblem_(fun, {'objective', 'x1', 'x2', 'options'}); fun = p{1}; a = p{2}; b = p{3}; o = p{4}; end
    if a > b, x = []; f = []; flag = -2; out = struct('iterations', 0, 'funcCount', 0, 'algorithm', 'golden section search', 'message', 'The lower bound exceeds the upper bound.'); return, end
    [x, f, flag, cnt] = fminbnd_(fun, double(a), double(b), struct('TolX', optget_(o, 'TolX', 1e-4)));
    out = struct('iterations', max(cnt - 3, 0), 'funcCount', cnt, 'algorithm', 'golden section search', 'message', 'Optimization terminated: the current x satisfies the termination criteria.');
end

% --- nonlinear least squares and equations ---
function [r, J] = lmeval_(fun, shape, x, given)
    J = [];
    if given, [r, J] = fun(reshape(x, shape)); J = double(full(J)); else, r = fun(reshape(x, shape)); end
    if ~isnumeric(r) && ~islogical(r) || isempty(r), error('optim:residual', 'The function must return a numeric array.'); end
    r = double(full(r(:)));
    if ~isreal(r), r = [real(r); imag(r)]; if given, J = [real(J); imag(J)]; end, end
end
function [x, r, J, flag, it, cnt, opt, step] = lm_(fun, x, shape, lb, ub, o)
    % Levenberg-Marquardt with column scaling; variables at a bound that hold back the descent are left out.
    n = numel(x); given = opton_(o, 'GradObj'); x = min(max(x, lb), ub);
    maxit = optget_(o, 'MaxIter', 400); maxf = optget_(o, 'MaxFunEvals', max(1000, 200 * n));
    tolf = min(optget_(o, 'TolFun', 1e-12), 1e-6); tolx = min(optget_(o, 'TolX', 1e-12), 1e-6);
    f = @(v) lmeval_(fun, shape, v, false); show = optiter_(o);
    [r, J] = lmeval_(fun, shape, x, given); cnt = 1;
    if any(~isfinite(r)), error('optim:start', 'Objective function is returning undefined values at initial point. The solver cannot continue.'); end
    D = zeros(n, 1); mu = 1e-3; nu = 2; it = 0; flag = 0; fresh = true; step = Inf; small = 0; central = false;
    if show, fprintf('\n Iteration  Func-count     Residual    First-order optimality    Step\n'); end
    while true
        if fresh
            if ~given, J = optdiff_(f, x, r, lb, ub, central); cnt = cnt + n * (1 + central); end
            if any(~isfinite(J(:))), flag = -4; break, end
            g = J' * r; q = sqrt(sum(J .^ 2, 1))'; D = max(D, q); D(D == 0) = 1;
            free = ~((x <= lb & g > 0) | (x >= ub & g < 0) | lb == ub);
            opt = max([0; abs(g(free))]); fresh = false;
            if show, fprintf('%8d %11d %14.6g %18.3g %14.3g\n', it, cnt, r' * r, opt, step); end
            if opt == 0 || norm(r, inf) <= 1e-15 || opt <= 1e-14 * norm(r) * max(q), flag = 1; break, end
        end
        if it >= maxit || cnt >= maxf, break, end
        it = it + 1; d = zeros(n, 1); m = sum(free);
        d(free) = [J(:, free); sqrt(mu) * diag(D(free))] \ [-r; zeros(m, 1)];
        y = min(max(x + d, lb), ub); d = y - x; step = norm(d);
        if step <= tolx * max(norm(x), 1e-3)
            if ~given && ~central, central = true; fresh = true; else, flag = 1 + (opt > 1e-6 * max(1, norm(r))); break, end
            continue
        end
        z = lmeval_(fun, shape, y, false); cnt = cnt + 1;
        gain = r' * r - z' * z; model = -(2 * d' * g + norm(J * d) ^ 2);
        if all(isfinite(z)) && gain > 0
            if gain <= tolf * (r' * r), small = small + 1; else, small = 0; end
            x = y; r = z; fresh = true;
            mu = max(mu * max(1 / 10, 1 - (2 * min(gain / max(model, realmin), 1) - 1) ^ 3), 1e-16); nu = 2;
            if given, [~, J] = lmeval_(fun, shape, x, true); end
            if small > 2, flag = 3; it = it + 1; if ~given, J = optdiff_(f, x, r, lb, ub, true); g = J' * r; opt = max([0; abs(g(free))]); end, if opt <= 1e-6 * max(1, norm(r)), flag = 1; end, break, end
        else
            mu = min(mu * nu, 1e30); nu = 2 * nu;
        end
    end
end
function [x, f, flag, out, J] = fsolve(fun, x0, o)
    if nargin < 3, o = []; end
    if isstruct(fun), a = optproblem_(fun, {'objective', 'x0', 'options'}); fun = a{1}; x0 = a{2}; o = a{3}; end
    fun = optfun_(fun); x0 = optstart_(x0); shape = size(x0); w = Inf(numel(x0), 1);
    [x, r, J, flag, it, cnt, opt, step] = lm_(fun, x0(:), shape, -w, w, o);
    x = reshape(x, shape); f = fun(x); m = r' * r;
    if m < sqrt(optget_(o, 'TolFun', 1e-6)) && norm(r, inf) < 1e-4
        flag = 1; text = sprintf('Equation solved.\n\nfsolve completed because the vector of function values is near zero\nas measured by the value of the function tolerance, and\nthe problem appears regular as measured by the gradient.');
    elseif flag == 0, text = sprintf('Solver stopped prematurely.\n\nfsolve stopped because it exceeded the iteration limit or\nthe function evaluation limit.');
    else, flag = -2; text = sprintf('No solution found.\n\nfsolve stopped because the last step was ineffective. However, the vector of function\nvalues is not near zero.');
    end
    out = struct('iterations', it, 'funcCount', cnt, 'algorithm', 'levenberg-marquardt', 'firstorderopt', opt, 'stepsize', step, 'message', text);
    optsay_(o, text);
end
function [x, rn, r, flag, out, lam, J] = lsqnonlin(fun, x0, varargin)
    o = [];
    if isstruct(fun), a = optproblem_(fun, {'objective', 'x0', 'lb', 'ub', 'options'}); fun = a{1}; x0 = a{2}; o = a{5}; varargin = a(3:4); end
    if isempty(o), [varargin, o] = optlast_(varargin); end
    args = optpad_(varargin, 2);
    if numel(args) > 2 && any(~cellfun(@isempty, args(3:end))), error('optim:lsqnonlin', 'Only bounds are supported as constraints; use fmincon for others.'); end
    fun = optfun_(fun); x0 = optstart_(x0); shape = size(x0); n = numel(x0);
    lb = optbound_(n, args{1}, -Inf); ub = optbound_(n, args{2}, Inf);
    if any(lb > ub), error('optim:bounds', 'The lower bounds exceed the upper bounds.'); end
    [x, r, J, flag, it, cnt, opt, step] = lm_(fun, x0(:), shape, lb, ub, o);
    g = 2 * J' * r; z = zeros(n, 1);
    lam = struct('lower', z, 'upper', z); lam.lower(x <= lb) = max(g(x <= lb), 0); lam.upper(x >= ub) = max(-g(x >= ub), 0);
    x = reshape(x, shape); r = fun(x); rn = sum(abs(double(r(:))) .^ 2);
    switch flag
        case 1, text = 'Local minimum found.'; case 0, text = 'Solver stopped prematurely.'; case -4, text = 'The Jacobian is undefined.'; otherwise, text = 'Local minimum possible.';
    end
    out = struct('firstorderopt', opt, 'iterations', it, 'funcCount', cnt, 'algorithm', 'levenberg-marquardt', 'stepsize', step, 'message', text);
    optsay_(o, text);
end
function [x, rn, r, flag, out, lam, J] = lsqcurvefit(fun, x0, xdata, ydata, varargin)
    o = [];
    if isstruct(fun), a = optproblem_(fun, {'objective', 'x0', 'xdata', 'ydata', 'lb', 'ub', 'options'}); fun = a{1}; x0 = a{2}; xdata = a{3}; ydata = a{4}; o = a{7}; varargin = a(5:6); end
    if isempty(o), [varargin, o] = optlast_(varargin); end
    args = optpad_(varargin, 2); fun = optfun_(fun); ydata = double(ydata);
    if opton_(o, 'GradObj'), f = @(p) curveres_(fun, p, xdata, ydata); else, f = @(p) fun(p, xdata) - ydata; end
    if ~isequal(size(fun(x0, xdata)), size(ydata)), error('optim:lsqcurvefit', 'Function value and YDATA sizes are not equal.'); end
    [x, rn, r, flag, out, lam, J] = lsqnonlin(f, x0, args{1:2}, optmerge_(o));
end
function o = optmerge_(o), if isempty(o), o = struct(); end, end
function [r, J] = curveres_(fun, p, x, y)
    if nargout > 1, [r, J] = fun(p, x); else, r = fun(p, x); end
    r = r - y;
end
function [beta, r, J, cov, mse, info] = nlinfit(x, y, model, beta0, varargin)
    [args, o] = optlast_(varargin); w = [];
    for k = 1:2:numel(args) - 1, if strcmpi(args{k}, 'Weights'), w = double(args{k+1}(:)); end, end
    y = double(y(:)); model = optfun_(model); beta0 = optstart_(beta0); ok = ~isnan(y); s = 1; if ~isempty(w), s = sqrt(w(ok)); end
    pick = @(v) v(ok);
    f = @(b) s .* (pick(reshape(model(b, x), [], 1)) - y(ok));
    [beta, ~, q, J, info] = deal_lm_(f, beta0, o);
    r = nan(size(y)); r(ok) = -q ./ s; n = sum(ok); p = numel(beta0);
    mse = q' * q / max(n - p, 1);
    [~, R] = qr(J, 0); cov = mse * pinv(R' * R); if rcond(R' * R) > 1e-14, Ri = inv(R); cov = mse * (Ri * Ri'); end
end
function [x, rn, r, J, info] = deal_lm_(f, x0, o)
    w = Inf(numel(x0), 1);
    [x, r, J, flag, it, cnt] = lm_(f, x0(:), size(x0), -w, w, o);
    x = reshape(x, size(x0)); rn = r' * r;
    if flag <= 0, warning('stats:nlinfit:IterationLimitExceeded', 'Iteration limit exceeded.  Returning results from final iteration.'); end
    info = struct('Robust', [], 'iterations', it, 'funcCount', cnt);
end
function ci = nlparci(beta, r, varargin)
    a = 0.05; cov = [];
    if ~isempty(varargin) && isnumeric(varargin{1}), J = varargin{1}; varargin(1) = []; else, J = []; end
    for k = 1:2:numel(varargin) - 1
        switch lower(varargin{k}(1)), case 'j', J = varargin{k+1}; case 'c', cov = varargin{k+1}; case 'a', a = varargin{k+1}; end
    end
    r = r(~isnan(r)); v = numel(r) - numel(beta);
    if isempty(cov), [~, R] = qr(J, 0); Ri = inv(R); cov = norm(r) ^ 2 / v * (Ri * Ri'); end
    d = tinv(1 - a / 2, v) * sqrt(diag(cov)); ci = [beta(:) - d, beta(:) + d];
end

% --- global search ---
function [x, f, flag, out, pop, score] = ga(fun, n, varargin)
    % Genetic algorithm with tournaments, blended and exchanged genes; feasible points win over infeasible ones.
    o = [];
    if isstruct(fun), a = optproblem_(fun, {'fitnessfcn', 'nvars', 'Aineq', 'bineq', 'Aeq', 'beq', 'lb', 'ub', 'nonlcon', 'intcon', 'options'}); fun = a{1}; n = a{2}; o = a{11}; varargin = a(3:10); end
    if isempty(o), [varargin, o] = optlast_(varargin); end
    args = optpad_(varargin, 8); fun = optfun_(fun); n = globalsize_(n);
    [A, b, E, e, lb, ub] = optlin_(n, args{1:6}); con = args{7}; ints = double(args{8}(:))';
    if any(lb > ub), error('optim:bounds', 'The lower bounds exceed the upper bounds.'); end
    if any(ints < 1 | ints > n | ints ~= round(ints)), error('optim:intcon', 'INTCON must hold indices of variables.'); end
    lb(ints) = ceil(lb(ints)); ub(ints) = floor(ub(ints));
    N = optget_(o, 'PopulationSize', 50 + 150 * (n > 5)); gens = optget_(o, 'MaxGenerations', optget_(o, 'Generations', 100 * n));
    stall = optget_(o, 'MaxStallGenerations', 50); tol = optget_(o, 'TolFun', 1e-6); limit = optget_(o, 'MaxTime', Inf); goal = optget_(o, 'FitnessLimit', -Inf);
    r = optget_(o, 'InitialPopulationRange', [-10; 10]); if size(r, 2) == 1, r = repmat(r, 1, n); end
    lo = r(1, :); hi = r(2, :); k = isfinite(lb'); lo(k) = lb(k); hi(k & hi < lo) = lo(k & hi < lo) + 20; k = isfinite(ub'); hi(k) = ub(k); k = k & lo > hi; lo(k) = hi(k) - 20;
    pop = lo + rand(N, n) .* (hi - lo);
    p0 = optget_(o, 'InitialPopulationMatrix', optget_(o, 'InitialPopulation', [])); if ~isempty(p0), m = min(size(p0, 1), N); pop(1:m, :) = p0(1:m, :); end
    Z = []; if ~isempty(e), P = pinv(E); Z = null(E); end
    pop = gafix_(pop, lb, ub, ints, E, e, Z);
    vec = opton_(o, 'UseVectorized');
    [score, bad] = gascore_(fun, pop, A, b, E, e, con, vec); cnt = N;
    [score, bad, pop] = gasort_(score, bad, pop); best = score(1); idle = 0; flag = 0; text = 'Optimization terminated: maximum number of generations exceeded.'; t0 = tic; g = 0;
    elite = max(ceil(0.05 * N), 1); width = hi - lo; width(~isfinite(width) | width == 0) = 1;
    if optiter_(o), fprintf('\nGeneration      Func-count        f(x)     Stall\n'); end
    while g < gens
        g = g + 1;
        i = min(randi(N, N, 2), [], 2); j = min(randi(N, N, 2), [], 2);
        w = rand(N, n) * 1.5 - 0.25; take = rand(N, 1) < 0.5;
        w(take, :) = double(rand(sum(take), n) < 0.5);
        kids = pop(i, :) .* w + pop(j, :) .* (1 - w);
        if ~isempty(e), w = rand(N, 1); kids = pop(i, :) .* w + pop(j, :) .* (1 - w); end
        % Mutations follow the spread of the population, with a few long jumps.
        s = std(pop, 0, 1) + 1e-3 * width * 0.98 ^ g;
        m = rand(N, n) < max(0.2, 1 / n); d = randn(N, n) .* s .* m; jump = rand(N, n) < 0.02; q = (rand(N, n) - 0.5) .* width; d(jump) = q(jump);
        if ~isempty(ints), q = round(randn(N, numel(ints)) .* max(s(ints), 0.7)) .* m(:, ints); d(:, ints) = q; end
        kids = kids + d;
        kids = gafix_(kids, lb, ub, ints, E, e, Z);
        [s1, b1] = gascore_(fun, kids, A, b, E, e, con, vec); cnt = cnt + N;
        [s1, b1, p1] = gasort_([score(1:elite); s1], [bad(1:elite); b1], [pop(1:elite, :); kids]);
        score = s1(1:N); bad = b1(1:N); pop = p1(1:N, :);
        if best - score(1) > tol * max(1, abs(best)) || bad(1) > 0, idle = 0; best = score(1); else, idle = idle + 1; end
        if optiter_(o), fprintf('%8d %14d %14.6g %8d\n', g, cnt, score(1), idle); end
        if score(1) <= goal && bad(1) <= 1e-3, flag = 5; text = 'Optimization terminated: minimum fitness limit reached.'; break, end
        if idle >= stall, flag = 1; text = 'Optimization terminated: average change in the fitness value less than options.FunctionTolerance.'; break, end
        if toc(t0) > limit, flag = -5; text = 'Optimization terminated: time limit exceeded.'; break, end
    end
    x = pop(1, :); f = score(1);
    if bad(1) > 1e-3, flag = -2; text = 'Optimization terminated: no feasible point found.'; end
    [x, f, text] = globalhybrid_(fun, x, f, A, b, E, e, lb, ub, con, o, text);
    out = struct('problemtype', 'boundconstraints', 'generations', g, 'funccount', cnt, 'message', text, 'maxconstraint', bad(1));
    optsay_(o, text);
end
function n = globalsize_(n)
    if ~isnumeric(n) || ~isscalar(n) || ~(n >= 1) || n ~= round(n) || n > 1e5, error('optim:nvars', 'The number of variables must be a positive integer.'); end
    n = double(n);
end
function [x, f, text] = globalhybrid_(fun, x, f, A, b, E, e, lb, ub, con, o, text)
    h = optget_(o, 'HybridFcn', []); if iscell(h), h = h{1}; end
    if isempty(h), return, end
    if isa(h, 'function_handle'), h = func2str(h); end
    q = struct('Display', 'off'); h = strrep(h, '@', '');
    if strcmp(h, 'fmincon'), [y, v, s] = fmincon(fun, x, A, b, E, e, lb, ub, con, q); else, h = str2func(h); [y, v, s] = h(fun, x, q); end
    if v <= f && s >= 0, x = y; f = v; end
end
function p = gafix_(p, lb, ub, ints, E, e, Z)
    if ~isempty(e), for k = 1:3, p = min(max(p, lb'), ub'); p = p - (pinv(E) * (E * p' - e))'; end, else, p = min(max(p, lb'), ub'); end
    if ~isempty(ints), p(:, ints) = min(max(round(p(:, ints)), lb(ints)'), ub(ints)'); end
end
function [s, v] = gascore_(fun, p, A, b, E, e, con, vec)
    m = size(p, 1); s = zeros(m, 1); v = s;
    if vec, s = double(reshape(fun(p), [], 1)); else, for k = 1:m, s(k) = fun(p(k, :)); end, end
    s(isnan(s)) = Inf;
    if ~isempty(b), v = v + sum(max(p * A' - b', 0), 2); end
    if ~isempty(e), v = v + sum(max(abs(p * E' - e') - 1e-8, 0), 2); end
    if ~isempty(con), for k = 1:m, [c, q] = con(p(k, :)); v(k) = v(k) + sum(max(c(:), 0)) + sum(max(abs(q(:)) - 1e-3, 0)); end, end
end
function [s, v, p] = gasort_(s, v, p)
    [~, i] = sortrows([max(v, 1e-9), s]); s = s(i); v = v(i); p = p(i, :);
end
function [x, f, flag, out] = particleswarm(fun, n, lb, ub, o)
    if nargin < 3, lb = []; end
    if nargin < 4, ub = []; end
    if nargin < 5, o = []; end
    if isstruct(fun), a = optproblem_(fun, {'objective', 'nvars', 'lb', 'ub', 'options'}); fun = a{1}; n = a{2}; lb = a{3}; ub = a{4}; o = a{5}; end
    fun = optfun_(fun); n = globalsize_(n); lb = optbound_(n, lb, -Inf)'; ub = optbound_(n, ub, Inf)';
    if any(lb > ub), error('optim:bounds', 'The lower bounds exceed the upper bounds.'); end
    N = optget_(o, 'SwarmSize', min(100, 10 * n)); maxit = optget_(o, 'MaxIter', 200 * n); tol = optget_(o, 'TolFun', 1e-6); stall = optget_(o, 'MaxStallIterations', 20);
    limit = optget_(o, 'MaxTime', Inf); goal = optget_(o, 'ObjectiveLimit', -Inf); vec = opton_(o, 'UseVectorized');
    lo = max(lb, -1000); hi = min(ub, 1000); lo = min(lo, hi); hi = max(lo, hi); w = hi - lo;
    X = lo + rand(N, n) .* w; p0 = optget_(o, 'InitialSwarmMatrix', []); if ~isempty(p0), m = min(size(p0, 1), N); X(1:m, :) = p0(1:m, :); end
    X = min(max(X, lb), ub); V = (rand(N, n) * 2 - 1) .* w; e = zeros(0, 1); z = zeros(0, n);
    F = gascore_(fun, X, z, e, z, e, [], vec); P = X; Q = F; cnt = N; [best, g] = min(Q); mark = best; idle = 0; it = 0; hist = best;
    K0 = max(2, floor(N * 0.25)); K = K0; W = 1.1; c = 0; t0 = tic; flag = 0; text = 'Optimization ended: number of iterations exceeded options.MaxIterations.';
    while it < maxit
        it = it + 1;
        % Every particle follows the best of a random neighbourhood.
        R = randi(N, N, K); q = [Q(R), Q]; [~, j] = min(q, [], 2); R = [R, (1:N)']; G = P(R((1:N)' + (j - 1) * N), :);
        V = W * V + 1.49 * rand(N, n) .* (P - X) + 1.49 * rand(N, n) .* (G - X);
        X = X + V; k = X < lb | X > ub; X = min(max(X, lb), ub); V(k) = 0;
        F = gascore_(fun, X, z, e, z, e, [], vec); cnt = cnt + N;
        k = F < Q; P(k, :) = X(k, :); Q(k) = F(k); [b, g] = min(Q);
        if b < best, c = max(0, c - 1); K = K0; else, c = c + 1; K = min(K + K0, N); end
        if c < 2, W = min(2 * W, 1.1); elseif c > 5, W = max(W / 2, 0.1); end
        best = b; hist(end+1) = b;
        if best <= goal, flag = -3; text = 'Optimization ended: objective limit reached.'; break, end
        if numel(hist) > stall && hist(end - stall) - best <= tol * max(1, abs(best)) && max(abs(P(g, :) - mean(P, 1))) < 1e-3 * max(1, max(w)) || numel(hist) > 5 * stall && hist(end - 5 * stall) - best <= tol * max(1, abs(best))
            flag = 1; text = 'Optimization ended: relative change in the objective value over the last OPTIONS.MaxStallIterations iterations is less than OPTIONS.FunctionTolerance.'; break
        end
        if toc(t0) > limit, flag = -5; text = 'Optimization ended: time limit exceeded.'; break, end
    end
    x = P(g, :); f = Q(g);
    [x, f, text] = globalhybrid_(fun, x, f, [], [], [], [], lb, ub, [], o, text);
    out = struct('iterations', it, 'funccount', cnt, 'message', text); optsay_(o, text);
end
function [x, f, flag, out] = simulannealbnd(fun, x0, lb, ub, o)
    if nargin < 3, lb = []; end
    if nargin < 4, ub = []; end
    if nargin < 5, o = []; end
    if isstruct(fun), a = optproblem_(fun, {'objective', 'x0', 'lb', 'ub', 'options'}); fun = a{1}; x0 = a{2}; lb = a{3}; ub = a{4}; o = a{5}; end
    fun = optfun_(fun); x0 = optstart_(x0); shape = size(x0); n = numel(x0);
    lb = optbound_(n, lb, -Inf); ub = optbound_(n, ub, Inf);
    maxf = optget_(o, 'MaxFunEvals', 3000 * n); maxit = min(optget_(o, 'MaxIter', Inf), 1e7); tol = optget_(o, 'TolFun', 1e-6); T0 = optget_(o, 'InitialTemperature', 100); if isscalar(T0), T0 = T0 * ones(n, 1); end
    again = optget_(o, 'ReannealInterval', 100); stall = optget_(o, 'MaxStallIterations', 500 * n); limit = optget_(o, 'MaxTime', Inf);
    y = min(max(x0(:), lb), ub); fy = fun(reshape(y, shape)); x = y; f = fy; cnt = 1; k = 1; T = T0(:); it = 0; mark = f; last = 0; rounds = 0; t0 = tic; flag = 0; text = 'Maximum number of function evaluations exceeded.';
    span = ub - lb; span(~isfinite(span)) = Inf;
    while it < maxit && cnt < maxf
        it = it + 1;
        d = randn(n, 1); z = y + min(T, span) .* d / norm(d); u = rand;
        out_ = z < lb | z > ub; w = min(max(z, lb), ub); z(out_) = u * w(out_) + (1 - u) * y(out_);
        fz = fun(reshape(z, shape)); cnt = cnt + 1; d = fz - fy;
        if d < 0 || rand < 1 / (1 + exp(min(d / max(max(T), realmin), 700))), y = z; fy = fz; k = k + 1; end
        if fy < f, x = y; f = fy; end
        T = T0(:) .* 0.95 .^ k;
        if mod(it, again) == 0 && max(T) < 1e-4 * max(T0), y = x; fy = f; k = max(1, k / 2); rounds = rounds + 1; end
        if mark - f > tol * max(1, abs(f)), mark = f; last = it; end
        if it - last > stall && rounds > 4, flag = 1; text = 'Change in best function value less than options.FunctionTolerance.'; break, end
        if toc(t0) > limit, flag = -5; text = 'Time limit exceeded.'; break, end
    end
    x = reshape(x, shape);
    % The last digits come from a short direct search.
    [y, fy, ~, q] = patternsearch(fun, x, [], [], [], [], lb, ub, struct('Display', 'off', 'InitialMeshSize', 0.01, 'MaxFunEvals', 200 * n)); cnt = cnt + q.funccount;
    if fy < f, x = y; f = fy; end
    [x, f, text] = globalhybrid_(fun, x, f, [], [], [], [], lb, ub, [], o, text);
    out = struct('iterations', it, 'funccount', cnt, 'message', text, 'temperature', T); optsay_(o, text);
end
function [x, f, flag, out] = patternsearch(fun, x0, varargin)
    [args, o] = optlast_(varargin); args = optpad_(args, 7); fun = optfun_(fun); x0 = optstart_(x0); shape = size(x0); n = numel(x0);
    [A, b, E, e, lb, ub] = optlin_(n, args{1:6}); con = args{7};
    if ~isempty(e), error('optim:patternsearch', 'Linear equalities are not supported; use fmincon.'); end
    s = optget_(o, 'InitialMeshSize', 1); tol = optget_(o, 'MeshTolerance', 1e-6); maxf = optget_(o, 'MaxFunEvals', 2000 * n); D = [eye(n), -eye(n)];
    x = min(max(x0(:), lb), ub); [f, v] = pattern_(fun, x, shape, A, b, con); cnt = 1; it = 0; flag = 1;
    while s > tol
        it = it + 1; hit = false;
        for k = 1:2 * n
            y = min(max(x + s * D(:, k), lb), ub); if isequal(x, y), continue, end
            [g, w] = pattern_(fun, y, shape, A, b, con); cnt = cnt + 1;
            if w < v - 1e-12 || w <= max(v, 1e-6) && g < f, x = y; f = g; v = w; hit = true; D = D(:, [k, 1:k-1, k+1:end]); break, end
        end
        if hit, s = min(2 * s, 1e6); else, s = s / 2; end
        if cnt > maxf, flag = 0; break, end
    end
    if v > 1e-6, flag = -2; end
    x = reshape(x, shape); text = 'Optimization terminated: mesh size less than options.MeshTolerance.'; if flag < 1, text = 'Optimization terminated.'; end
    out = struct('iterations', it, 'funccount', cnt, 'meshsize', s, 'message', text, 'maxconstraint', v); optsay_(o, text);
end
function [f, v] = pattern_(fun, x, shape, A, b, con)
    x1 = reshape(x, shape); f = fun(x1); v = sum(max(A * x - b, 0));
    if ~isempty(con), [c, q] = con(x1); v = v + sum(max(c(:), 0)) + sum(abs(q(:))); end
end

% --- initial value problems ---
function varargout = ode45(f, span, y0, o, varargin)
    if nargin < 4, o = []; end
    f = odefun_(f);
    plain = isempty(varargin);
    if isstruct(o) && plain
        for n = {'Events', 'Mass', 'OutputFcn', 'NonNegative', 'Refine'}, plain = plain && isempty(optget_(o, n{1}, [])); end
        plain = plain && isscalar(optget_(o, 'AbsTol', 1));
    end
    if ~plain, [varargout{1:max(nargout, 1)}] = odedrive_('ode45', nargout, f, span, y0, o, varargin); if nargout == 0, varargout = {}; end, return, end
    p = struct('RelTol', optget_(o, 'RelTol', 1e-3), 'AbsTol', optget_(o, 'AbsTol', 1e-6), 'MaxStep', optget_(o, 'MaxStep', []), 'InitialStep', optget_(o, 'InitialStep', []));
    [t, y] = ode45_(f, double(span), double(y0), p);
    if nargout == 1
        d = zeros(size(y')); for k = 1:numel(t), d(:, k) = f(t(k), y(k, :)'); end
        varargout = {odesol_('ode45', f, o, {}, t', y', d)};
    elseif nargout == 0, plot(t, y, '-o');
    else, varargout = {t, y, [], [], []};
    end
end
function varargout = ode23(f, span, y0, o, varargin), if nargin < 4, o = []; end, varargout = odecall_('ode23', nargout, f, span, y0, o, varargin); end
function varargout = ode113(f, span, y0, o, varargin), if nargin < 4, o = []; end, varargout = odecall_('ode113', nargout, f, span, y0, o, varargin); end
function varargout = ode78(f, span, y0, o, varargin), if nargin < 4, o = []; end, varargout = odecall_('ode113', nargout, f, span, y0, o, varargin); end
function varargout = ode89(f, span, y0, o, varargin), if nargin < 4, o = []; end, varargout = odecall_('ode113', nargout, f, span, y0, o, varargin); end
function varargout = ode15s(f, span, y0, o, varargin), if nargin < 4, o = []; end, varargout = odecall_('ode15s', nargout, f, span, y0, o, varargin); end
function varargout = ode23s(f, span, y0, o, varargin), if nargin < 4, o = []; end, varargout = odecall_('ode23s', nargout, f, span, y0, o, varargin); end
function varargout = ode23t(f, span, y0, o, varargin), if nargin < 4, o = []; end, varargout = odecall_('ode23t', nargout, f, span, y0, o, varargin); end
function varargout = ode23tb(f, span, y0, o, varargin), if nargin < 4, o = []; end, varargout = odecall_('ode23tb', nargout, f, span, y0, o, varargin); end
function c = odecall_(name, n, varargin)
    c = cell(1, max(n, 1)); varargin{1} = odefun_(varargin{1});
    [c{:}] = odedrive_(name, n, varargin{:}); if n == 0, c = {}; end
end
function f = odefun_(f)
    if ischar(f) || isstring(f), f = str2func(char(f)); end
    if ~isa(f, 'function_handle'), error('MATLAB:odearguments:FcnNotHandle', 'The differential equations must be given as a function handle.'); end
end
function s = odesol_(name, f, o, args, t, y, d)
    s = struct('solver', name, 'extdata', struct('odefun', f, 'options', [], 'varargin', []), 'x', t, 'y', y, 'idata', struct('yp', d));
    s.extdata.options = o; s.extdata.varargin = args;
end
function v = odecheck_(v, n)
    v = double(v(:));
    if numel(v) ~= n, error('MATLAB:odearguments:SizeIC', 'The function returns a vector of length %d, but the length of initial conditions vector is %d. The vector returned by the function and the initial conditions vector must have the same number of elements.', numel(v), n); end
end
function varargout = odedrive_(name, nout, f, span, y0, opts, args)
    span = double(span(:))'; y = double(y0(:)); n = numel(y);
    if isstruct(span) || numel(span) < 2 || any(~isfinite(span)) || span(1) == span(end), error('MATLAB:odearguments:TspanEndpointsNotDistinct', 'The last entry in tspan must be different from the first entry.'); end
    if any(diff(span) * sign(span(end) - span(1)) <= 0), error('MATLAB:odearguments:TspanNotMonotonic', 'The entries in tspan must strictly increase or decrease.'); end
    if n == 0 || any(~isfinite(y)), error('MATLAB:odearguments:InvalidY0', 'The initial conditions must be finite.'); end
    c.name = name; c.n = n; c.tf = span(end); c.dir = sign(span(end) - span(1)); L = abs(span(end) - span(1));
    c.f = @(t, y) odecheck_(f(t, y, args{:}), n);
    c.rtol = max(optget_(opts, 'RelTol', 1e-3), 100 * eps); c.atol = optget_(opts, 'AbsTol', 1e-6); c.atol = double(c.atol(:));
    if ~any(numel(c.atol) == [1 n]) || ~isscalar(c.rtol) || any(~(c.atol >= 0)), error('MATLAB:odearguments:Tolerances', 'The tolerances must be positive numbers.'); end
    c.thr = c.atol / c.rtol; c.hmax = min(abs(optget_(opts, 'MaxStep', L / 10)), L); c.h0 = optget_(opts, 'InitialStep', []);
    c.jac = optget_(opts, 'Jacobian', []); if ischar(c.jac), c.jac = []; end
    if isa(c.jac, 'function_handle') && ~isempty(args), j = c.jac; c.jac = @(t, y) j(t, y, args{:}); end
    c.group = odegroups_(optget_(opts, 'JPattern', [])); c.maxorder = min(max(round(optget_(opts, 'MaxOrder', 5 + 5 * strcmp(name, 'ode113'))), 1), 5 + 5 * strcmp(name, 'ode113'));
    M = optget_(opts, 'Mass', []); c.mass = []; c.M = eye(n);
    if isa(M, 'function_handle'), k = nargin(M); c.mass = @(t, y) full(odemass_(M, t, y, k)); elseif ~isempty(M), c.M = double(full(M)); end
    if ~isequal(size(c.M), [n n]), error('MATLAB:odemass:size', 'The mass matrix must be %d-by-%d.', n, n); end
    singular = false;
    if ~isempty(M), M0 = c.M; if ~isempty(c.mass), M0 = c.mass(span(1), y); end, singular = rank(M0) < n; end
    if ~isempty(M) && ~strcmp(name, 'ode15s')
        if singular && ~strcmp(name, 'ode23t'), error('MATLAB:ode:singularMass', 'This solver cannot solve problems with a singular mass matrix; use ode15s.'); end
        if singular, c.name = 'ode15s'; else
            g = c.f; if isempty(c.mass), m = c.M; c.f = @(t, y) m \ g(t, y); else, m = c.mass; c.f = @(t, y) m(t, y) \ g(t, y); end
            c.mass = []; c.M = eye(n); c.jac = [];
        end
    end
    pos = double(optget_(opts, 'NonNegative', []));
    ev = optget_(opts, 'Events', []); fcn = optget_(opts, 'OutputFcn', []);
    if ~isempty(ev), ev = odefun_(ev); evf = @(t, y) odeevents_(ev, t, y, args); [v0, term] = evf(span(1), y); end
    if ~isempty(fcn), fcn = odefun_(fcn); fcn(span, y, 'init', args{:}); end
    many = numel(span) > 2; refine = optget_(opts, 'Refine', 1 + 3 * strcmp(name, 'ode45')); if nout == 1, refine = max(refine, 4); many = false; end
    T = span(1); Y = y; te = []; ye = []; ie = []; next = 2; m = 1; T(64) = 0; Y(1, 64) = 0; P = Y;
    s = odeinit_(c, span(1), y); if nout == 1, P(:, 1) = s.f; end
    steps = 0; stop = false;
    while ~stop
        s = odestep_(c, s); steps = steps + 1;
        if s.dead
            warning(sprintf('MATLAB:%s:IntegrationTolNotMet', name), 'Failure at t=%e.  Unable to meet integration tolerances without reducing the step size below the smallest value allowed (%e) at time t.', s.t, 16 * eps(abs(s.t)));
            break
        end
        if ~isempty(pos), k = pos(s.y(pos) < 0); if ~isempty(k), s.y(k) = 0; if isfield(s, 'D'), s.D(k, 1) = 0; end, end, end
        t1 = s.t; y1 = s.y; stop = t1 == c.tf;
        if ~isempty(ev)
            [v1, term, way] = evf(t1, y1); hit = [];
            for k = find(v0 .* v1 < 0 | (v1 == 0 & v0 ~= 0))'
                if way(k) ~= 0 && sign(v1(k) - v0(k)) ~= sign(way(k)), continue, end
                hit(end+1, :) = [odelocate_(evf, k, s, v0(k), v1(k)), k];
            end
            if ~isempty(hit)
                [~, k] = sortrows([hit(:, 1) * c.dir, hit(:, 2)]); hit = hit(k, :);
                for k = 1:size(hit, 1)
                    z = odedense_(s, hit(k, 1)); te(end+1, 1) = hit(k, 1); ye(end+1, :) = z.'; ie(end+1, 1) = hit(k, 2);
                    if term(hit(k, 2)), t1 = hit(k, 1); y1 = z; stop = true; break, end
                end
            end
            v0 = v1;
        end
        % Output points of this step
        if many
            q = next; while q <= numel(span) && (span(q) - t1) * c.dir <= 0, q = q + 1; end
            tt = span(next:q-1); next = q; if stop && (isempty(tt) || tt(end) ~= t1) && t1 ~= c.tf, tt(end+1) = t1; end
        else
            tt = s.told + (t1 - s.told) * (1:refine) / refine; tt(end) = t1;
        end
        k = numel(tt);
        if k > 0
            while m + k > numel(T), T(2 * end) = 0; Y(1, 2 * end) = 0; if nout == 1, P(1, 2 * end) = 0; end, end
            z = odedense_(s, tt); if tt(end) == t1, z(:, end) = y1; end
            if ~isempty(pos), z(pos, :) = max(z(pos, :), 0); end
            T(m+(1:k)) = tt; Y(:, m+(1:k)) = z;
            if nout == 1, d = 1e-4 * (s.t - s.told); P(:, m+(1:k)) = (odedense_(s, tt + d) - odedense_(s, tt - d)) / (2 * d); end
            m = m + k;
            if ~isempty(fcn), q = fcn(tt, z, '', args{:}); if ~isempty(q) && any(q), stop = true; end, end
        end
    end
    if ~isempty(fcn), fcn([], [], 'done', args{:}); end
    T = T(1:m); Y = Y(:, 1:m);
    if nout == 0, plot(T, Y, '-o'); varargout = {[]};
    elseif nout == 1
        r = odesol_(name, f, opts, args, T, Y, P(:, 1:m)); r.stats = struct('nsteps', steps);
        if ~isempty(ev), r.xe = te'; r.ye = ye.'; r.ie = ie'; end
        varargout = {r};
    else, varargout = {T', Y.', te, ye, ie}; varargout = varargout(1:max(nout, 1));
    end
end
function M = odemass_(M, t, y, k), if k == 0, M = M(); elseif k == 1, M = M(t); else, M = M(t, y); end, end
function [v, term, way] = odeevents_(ev, t, y, args)
    [v, term, way] = ev(t, y, args{:}); v = double(v(:)); term = double(term(:)); way = double(way(:));
    if isempty(way), way = zeros(size(v)); end
    term(end+1:numel(v), 1) = 0; way(end+1:numel(v), 1) = 0;
end
function t = odelocate_(evf, k, s, va, vb)
    a = s.told; b = s.t; if vb == 0, t = b; return, end
    side = 0;
    for it = 1:200
        t = (a * vb - b * va) / (vb - va); if ~(t > min(a, b) && t < max(a, b)), t = (a + b) / 2; end
        v = evf(t, odedense_(s, t)); v = v(k);
        if v == 0 || abs(b - a) <= 4 * eps(max(abs([a b]))), return, end
        if v * vb < 0, a = t; va = v; if side == 1, vb = vb / 2; end, side = 1;
        else, b = t; vb = v; if side == -1, va = va / 2; end, side = -1; end
    end
end
function g = odegroups_(S)
    % Columns without common rows share one evaluation of the function.
    g = []; if isempty(S), return, end
    S = full(S) ~= 0; n = size(S, 2); g = zeros(1, n); used = false(size(S, 1), 0);
    for j = 1:n
        k = find(~any(used & S(:, j), 1), 1); if isempty(k), used(:, end+1) = false; k = size(used, 2); end
        g(j) = k; used(:, k) = used(:, k) | S(:, j);
    end
    g = struct('of', g, 'S', S);
end
function J = odejac_(c, t, y, f0)
    if isa(c.jac, 'function_handle'), J = full(c.jac(t, y)); return, elseif ~isempty(c.jac), J = full(c.jac); return, end
    n = c.n; J = zeros(n); w = max(abs(y), max(c.thr, 1e-8 * max(abs(y)))); w(w == 0) = 1; h = sqrt(eps) * w; h = (y + h) - y;
    if isempty(c.group)
        for k = 1:n, z = y; z(k) = z(k) + h(k); J(:, k) = (c.f(t, z) - f0) / h(k); end
    else
        for g = 1:max(c.group.of), k = c.group.of == g; z = y; z(k) = z(k) + h(k); d = c.f(t, z) - f0; J(:, k) = c.group.S(:, k) .* (d ./ h(k)'); end
    end
end
function s = odeinit_(c, t, y)
    s.t = t; s.y = y; s.f = c.f(t, y); s.told = t; s.dead = false;
    p = struct('ode45', 5, 'ode23', 3, 'ode23s', 3, 'ode23t', 2, 'ode23tb', 3, 'ode113', 2, 'ode15s', 2); p = p.(c.name);
    M = c.M; if ~isempty(c.mass), M = c.mass(t, y); end
    d = s.f; r = max(abs(d) ./ max(abs(y), c.thr)) / (0.8 * c.rtol ^ (1 / p));
    if any(strcmp(c.name, {'ode113', 'ode15s'})), r = 5 * r; end
    s.h = c.hmax; if s.h * r > 1, s.h = 1 / r; end
    if ~isempty(c.h0), s.h = min(abs(c.h0), c.hmax); end
    s.h = max(s.h, 16 * eps(abs(t)));
    switch c.name
        case 'ode15s'
            s.q = 1; s.equal = 0; s.J = odejac_(c, t, y, s.f); s.iA = []; s.D = zeros(c.n, 8); s.D(:, 1) = y; s.D(:, 2) = s.f * s.h * c.dir;
            if ~isequal(M, eye(c.n)), if rank(M) < c.n, s.D(:, 2) = 0; else, s.D(:, 2) = M \ s.D(:, 2); end, end
        case 'ode113', s.q = 1; s.T = t; s.F = s.f; s.wait = 0;
        case {'ode23t', 'ode23tb'}, s.J = odejac_(c, t, y, s.f); s.iA = []; s.ha = 0; s.fold = []; s.new = true;
    end
end
function s = odestep_(c, s)
    s.told = s.t; s.yold = s.y; s.f0 = s.f;
    if strcmp(c.name, 'ode15s'), s = bdfstep_(c, s); return, elseif strcmp(c.name, 'ode113'), s = abmstep_(c, s); return, end
    hmin = 16 * eps(abs(s.t)); failed = false; t = s.t; y = s.y;
    while true
        h = min(max(s.h, hmin), c.hmax); last = 1.1 * h >= abs(c.tf - t); if last, h = abs(c.tf - t); end
        hs = h * c.dir; tn = t + hs; if last, tn = c.tf; end
        [s, yn, err, p] = odetry_(c, s, t, y, hs, tn);
        if isfinite(err)
            err = max(abs(err_(c, s.e, y, yn))) / c.rtol; if isnan(err), err = Inf; end
        end
        if err <= 1
            s.t = tn; s.y = yn; s.fold = s.f0; s.tolder = t; s.new = false;
            if ~failed, g = 1.25 * err ^ (1 / p); if g > 0.2, h = h / g; else, h = 5 * h; end, end
            s.h = min(h, c.hmax); return
        end
        if h <= hmin, s.dead = true; return, end
        if failed || ~isfinite(err), h = h / 2 * (1 - 0.6 * ~isfinite(err)); else, h = max(0.8 * err ^ (-1 / p), 0.1) * h; end
        s.h = h; failed = true;
    end
end
function v = err_(c, e, y, yn), v = e ./ max(max(abs(y), abs(yn)), c.thr); v(e == 0) = 0; end
function [s, yn, ok, p] = odetry_(c, s, t, y, h, tn)
    % One attempt with step h: the new value, the error estimate s.e and the order
    f = c.f; ok = 0; k1 = s.f0;
    switch c.name
        case 'ode45'
            k2 = f(t + h / 5, y + h * k1 / 5); k3 = f(t + 0.3 * h, y + h * (3 * k1 + 9 * k2) / 40);
            k4 = f(t + 0.8 * h, y + h * (44 / 45 * k1 - 56 / 15 * k2 + 32 / 9 * k3));
            k5 = f(t + 8 / 9 * h, y + h * (19372 / 6561 * k1 - 25360 / 2187 * k2 + 64448 / 6561 * k3 - 212 / 729 * k4));
            k6 = f(tn, y + h * (9017 / 3168 * k1 - 355 / 33 * k2 + 46732 / 5247 * k3 + 49 / 176 * k4 - 5103 / 18656 * k5));
            yn = y + h * (35 / 384 * k1 + 500 / 1113 * k3 + 125 / 192 * k4 - 2187 / 6784 * k5 + 11 / 84 * k6); k7 = f(tn, yn);
            s.K = [k1 k3 k4 k5 k6 k7]; s.e = h * (s.K * [71 / 57600; -71 / 16695; 71 / 1920; -17253 / 339200; 22 / 525; -1 / 40]); s.f = k7; p = 5;
        case 'ode23'
            k2 = f(t + h / 2, y + h / 2 * k1); k3 = f(t + 0.75 * h, y + 0.75 * h * k2); yn = y + h / 9 * (2 * k1 + 3 * k2 + 4 * k3);
            s.f = f(tn, yn); s.e = h * (-5 / 72 * k1 + k2 / 12 + k3 / 9 - s.f / 8); p = 3;
        case 'ode23s'
            % Modified Rosenbrock formula of order 2 with an error estimate of order 3
            d = 1 / (2 + sqrt(2)); q = 6 + sqrt(2); J = odejac_(c, t, y, k1);
            r = sqrt(eps) * max(abs(t), abs(h)); if r > abs(h) / 2, r = abs(h) / 2; end
            r = r * c.dir; D = (f(t + r, y) - k1) / r; W = inv(eye(c.n) - h * d * J);
            a = W * (k1 + h * d * D); g = f(t + h / 2, y + h / 2 * a); b = W * (g - a) + a; yn = y + h * b; s.f = f(tn, yn);
            z = W * (s.f - q * (b - g) - 2 * (a - k1) + h * d * D); s.e = h / 6 * (a - 2 * b + z); s.K = [a b]; p = 3;
        case 'ode23t'
            [s, yn, z, good] = odenewton_(c, s, tn, y + h / 2 * k1, h / 2, k1); p = 3;
            if ~good, ok = Inf; s.e = 0; return, end
            if s.new, s.e = h / 6 * (z - k1); p = 2;
            else
                % h^3/12 times the third derivative, from divided differences of the slopes
                d1 = (z - k1) / h; d0 = (k1 - s.fold) / (t - s.tolder); s.e = h ^ 3 / 6 * (d1 - d0) / (tn - s.tolder);
            end
            s.fn = z;
        case 'ode23tb'
            g = 2 - sqrt(2); d = g / 2;
            [s, yg, z1, good] = odenewton_(c, s, t + g * h, y + d * h * k1, d * h, k1);
            if good, [s, yn, z2, good] = odenewton_(c, s, tn, (yg - (1 - g) ^ 2 * y) / (g * (2 - g)), d * h, z1 + (1 - g) / g * (z1 - k1)); end
            p = 3; if ~good, ok = Inf; s.e = 0; yn = y; return, end
            k = (-3 * g ^ 2 + 4 * g - 2) / (12 * (2 - g));
            s.e = s.iA * (2 * k * h * (k1 / g - z1 / (g * (1 - g)) + z2 / (1 - g))); s.fn = z2;
    end
    if any(strcmp(c.name, {'ode23t', 'ode23tb'})), s.f = s.fn; end
end
function [s, y, z, ok] = odenewton_(c, s, t, base, a, z)
    % Solve z = f(t, base + a z) with a simplified Newton iteration.
    for pass = 1:2
        if isempty(s.iA) || s.ha ~= a, s.iA = inv(eye(c.n) - a * s.J); s.ha = a; end
        y = base + a * z; w = max(max(abs(base), abs(y)), c.thr); old = Inf; ok = false; z1 = z;
        for it = 1:6
            r = s.iA * (c.f(t, y) - z1); z1 = z1 + r; y = base + a * z1; e = max(abs(a * r) ./ w);
            if ~isfinite(e) || e > 0.9 * old, break, end
            rate = 0; if isfinite(old), rate = e / old; end
            if e == 0 || (it > 1 && e * rate / (1 - rate) <= 0.05 * c.rtol) || e <= 1e-3 * c.rtol, ok = true; break, end
            old = e;
        end
        if ok, z = z1; if it > 3, s.J = odejac_(c, t, y, c.f(t, y)); s.ha = 0; end, return, end
        if pass == 1, s.J = odejac_(c, s.told, s.yold, c.f(s.told, s.yold)); s.ha = 0; end
    end
end
function s = abmstep_(c, s)
    % Variable-order Adams predictor and corrector on the actual, unequal steps
    hmin = 16 * eps(abs(s.t)); t = s.t; y = s.y; q = s.q; fails = 0;
    while true
        h = min(max(s.h, hmin), c.hmax); last = 1.1 * h >= abs(c.tf - t); if last, h = abs(c.tf - t); end
        hs = h * c.dir; tn = t + hs; if last, tn = c.tf; end
        x = (s.T(1:q) - t) / hs; F = s.F(:, 1:q);
        yp = y + hs * (F * adamsw_(x, 1)); fp = c.f(tn, yp);
        yn = y + hs * ([fp, F] * adamsw_([1, x], 1));
        lower = y + hs * ([fp, F(:, 1:q-1)] * adamsw_([1, x(1:q-1)], 1));
        e = max(abs(err_(c, yn - lower, y, yn))) / c.rtol; if isnan(e), e = Inf; end
        if e <= 1, break, end
        if h <= hmin, s.dead = true; return, end
        fails = fails + 1; s.wait = 0;
        if isfinite(e), s.h = h * max(0.9 * e ^ (-1 / (q + 1)), 0.2); else, s.h = h / 5; end
        if fails > 2 && q > 1, q = max(1, q - 2); s.h = s.h / 2; end
    end
    s.xd = [1, x]; s.Fd = [fp, F]; s.hd = hs; s.f = c.f(tn, yn); s.t = tn; s.y = yn;
    % The order that promises the longest step comes next.
    e1 = Inf; e2 = Inf; k = min(numel(s.T), c.maxorder);
    if q > 1, z = y + hs * ([fp, F(:, 1:q-2)] * adamsw_([1, x(1:q-2)], 1)); e1 = max(abs(err_(c, lower - z, y, yn))) / c.rtol; end
    if q < k && s.wait >= q, x2 = (s.T(1:q+1) - t) / hs; z = y + hs * ([fp, s.F(:, 1:q+1)] * adamsw_([1, x2], 1)); e2 = max(abs(err_(c, z - yn, y, yn))) / c.rtol; end
    s.T = [tn, s.T(1:min(end, c.maxorder + 1))]; s.F = [s.f, s.F(:, 1:min(end, c.maxorder + 1))]; s.wait = s.wait + 1;
    r = 0.8 * max([e1, e, e2], 1e-12) .^ (-1 ./ [q, q + 1, q + 2]); r(2) = 1.1 * r(2); r = min(r, 2);
    if numel(s.T) <= q + 1 && q < c.maxorder && fails == 0 && e2 == Inf && s.wait <= q + 1, q = q + 1; g = r(2);
    else, [g, k] = max(r); if k ~= 2, s.wait = 0; end, q = q + k - 2; end
    s.q = min(max(q, 1), min(numel(s.T), c.maxorder));
    if g > 1 && g < 1.2 || fails > 0 && g > 1, g = 1; end
    s.h = max(g, 0.5) * h;
end
function w = adamsw_(x, u)
    % Weights that integrate the interpolating polynomial through the nodes x from 0 to u
    k = numel(x); if k == 0, w = zeros(0, numel(u)); return, end
    c = max(abs(x)); if c == 0, c = 1; end
    w = (x / c) .^ ((0:k-1)') \ (c * (u / c) .^ ((1:k)') ./ (1:k)');
end
function s = bdfstep_(c, s)
    % Backward differentiation formulas of order 1 to 5 in backward differences of quasi-constant step
    persistent gam alpha errc
    if isempty(gam), kap = [0 -0.1850 -1/9 -0.0823 -0.0415 0]; gam = [0 cumsum(1 ./ (1:5))]; alpha = (1 - kap) .* gam; errc = kap .* gam + 1 ./ (1:6); end
    hmin = 16 * eps(abs(s.t)); t = s.t; q = s.q; h = s.h; fresh = false; I = c.M;
    if h > c.hmax, [s.D, s.iA] = bdfscale_(s.D, q, c.hmax / h); h = c.hmax; s.equal = 0; end
    while true
        if h < hmin && abs(c.tf - t) > hmin, s.dead = true; return, end
        tn = t + h * c.dir;
        if (tn - c.tf) * c.dir > 0 || abs(tn - c.tf) < 1e-3 * h
            r = abs(c.tf - t) / h; tn = c.tf; [s.D, s.iA] = bdfscale_(s.D, q, r); h = r * h; s.equal = 0;
        end
        yp = sum(s.D(:, 1:q+1), 2); w = max(max(abs(yp), abs(s.yold)), c.thr); psi = s.D(:, 2:q+1) * gam(2:q+1)' / alpha(q+1);
        a = h * c.dir / alpha(q+1); if ~isempty(c.mass), I = c.mass(tn, yp); s.iA = []; end
        good = false;
        while true
            if isempty(s.iA), s.iA = inv(I - a * s.J); end
            d = zeros(c.n, 1); y = yp; old = Inf;
            for it = 1:4
                r = s.iA * (a * c.f(tn, y) - I * (psi + d)); e = max(abs(r) ./ w);
                if ~isfinite(e), break, end
                rate = e / old; if it > 1 && (rate >= 1 || rate ^ (4 - it) / (1 - rate) * e > 0.3 * c.rtol), break, end
                d = d + r; y = yp + d;
                if e == 0 || it > 1 && rate / (1 - rate) * e < 0.05 * c.rtol || e < 1e-3 * c.rtol, good = true; break, end
                old = e;
            end
            if good || fresh, break, end
            s.J = odejac_(c, tn, yp, c.f(tn, yp)); s.iA = []; fresh = true;
        end
        if ~good, h = h / 2; [s.D, s.iA] = bdfscale_(s.D, q, 0.5); s.equal = 0; fresh = false; continue, end
        safe = 0.9 * 9 / (8 + it); w = max(max(abs(y), abs(s.yold)), c.thr); e = max(abs(errc(q+1) * d) ./ w) / c.rtol;
        if e <= 1, break, end
        r = max(0.2, safe * e ^ (-1 / (q + 1))); h = h * r; [s.D, s.iA] = bdfscale_(s.D, q, r); s.equal = 0;
    end
    s.equal = s.equal + 1; s.t = tn; s.y = y;
    D = s.D; D(:, q+3) = d - D(:, q+2); D(:, q+2) = d; for k = q+1:-1:1, D(:, k) = D(:, k) + D(:, k+1); end
    s.D = D; s.Dd = D(:, 1:q+1); s.qd = q; s.hd = h * c.dir;
    if s.equal > q
        e1 = Inf; e2 = Inf;
        if q > 1, e1 = max(abs(errc(q) * D(:, q+1)) ./ w) / c.rtol; end
        if q < c.maxorder, e2 = max(abs(errc(q+2) * D(:, q+3)) ./ w) / c.rtol; end
        [r, k] = max(max([e1, e, e2], 1e-20) .^ (-1 ./ [q, q + 1, q + 2])); q = q + k - 2;
        r = min(10, safe * r); r = min(r, c.hmax / h);
        if r < 1 || r > 1.2 || k ~= 2, h = h * r; [s.D, s.iA] = bdfscale_(s.D, q, r); s.equal = 0; end
    end
    s.q = q; s.h = h;
end
function [D, iA] = bdfscale_(D, q, r)
    i = (1:q)'; j = 1:q; iA = [];
    R = cumprod([ones(1, q + 1); zeros(q, 1), (i - 1 - r * j) ./ i], 1); U = cumprod([ones(1, q + 1); zeros(q, 1), (i - 1 - j) ./ i], 1);
    D(:, 1:q+1) = D(:, 1:q+1) * (R * U);
end
function y = odedense_(s, tt)
    % The solution at times within the last step
    if isfield(s, 'Dd')
        q = s.qd; x = cumprod((tt - (s.t - s.hd * (0:q-1)')) ./ (s.hd * (1:q)'), 1); y = s.Dd(:, 1) + s.Dd(:, 2:end) * x; return
    elseif isfield(s, 'Fd'), y = s.yold + s.hd * (s.Fd * adamsw_(s.xd, (tt - s.told) / s.hd)); return
    end
    h = s.t - s.told; u = (tt - s.told) / h;
    if isfield(s, 'K') && size(s.K, 2) == 6
        B = [1, -183/64, 37/12, -145/128; 0, 1500/371, -1000/159, 1000/371; 0, -125/32, 125/12, -375/64; 0, 9477/3392, -729/106, 25515/6784; 0, -11/7, 11/3, -55/28; 0, 3/2, -4, 5/2];
        y = s.yold + h * (s.K * B) * (u .^ (1:4)');
    elseif isfield(s, 'K'), d = 1 / (2 + sqrt(2)); y = s.yold + h / (1 - 2 * d) * (s.K(:, 1) * (u .* (1 - u)) + s.K(:, 2) * (u .* (u - 2 * d)));
    else, y = hermite_(s.yold, s.y, s.f0, s.f, h, u);
    end
end
function [y, d] = hermite_(a, b, da, db, h, u)
    m = b - a;
    y = a + m .* (u .^ 2 .* (3 - 2 * u)) + h .* (da .* (u .* (1 - u) .^ 2) - db .* (u .^ 2 .* (1 - u)));
    if nargout > 1, d = m ./ h .* (6 * u .* (1 - u)) + da .* ((1 - u) .* (1 - 3 * u)) + db .* (u .* (3 * u - 2)); end
end
function [y, d] = deval(s, x, idx)
    if isnumeric(s), t = s; s = x; x = t; end
    if ~isstruct(s) || ~isfield(s, 'x') || ~isfield(s, 'y'), error('MATLAB:deval:SolNotFromDiffEqSolver', 'The solution must come from a differential equation solver.'); end
    if isfield(s, 'yp'), p = s.yp; else, p = s.idata.yp; end
    x = double(x(:))'; t = s.x; g = sign(t(end) - t(1)); tol = 1e-12 * max(abs(t));
    if any((x - t(1)) * g < -tol | (x - t(end)) * g > tol), error('MATLAB:deval:SolOutsideInterval', 'Attempting to evaluate the solution outside the interval [%e, %e] where it is defined.', min(t([1 end])), max(t([1 end]))); end
    k = min(max(discretize_(x * g, t * g), 1), numel(t) - 1); h = t(k+1) - t(k);
    [y, d] = hermite_(s.y(:, k), s.y(:, k+1), p(:, k), p(:, k+1), h, (x - t(k)) ./ h);
    if nargin > 2, y = y(idx, :); d = d(idx, :); end
end
function k = discretize_(x, t), k = floor(interp1(t, 1:numel(t), x, 'linear', 'extrap') + 1e-12); k(isnan(k)) = 1; end
function s = odextend(s, f, tf, y0, o)
    if nargin < 2 || isempty(f), f = s.extdata.odefun; end
    if nargin < 4 || isempty(y0), y0 = s.y(:, end); end
    if nargin < 5, o = s.extdata.options; end
    q = str2func(s.solver); a = s.extdata.varargin; if isempty(a), a = {}; end
    r = q(f, [s.x(end), tf], y0, o, a{:});
    s.x = [s.x, r.x(2:end)]; s.y = [s.y, r.y(:, 2:end)]; s.idata.yp = [s.idata.yp, r.idata.yp(:, 2:end)];
    if isfield(r, 'xe'), if ~isfield(s, 'xe'), s.xe = []; s.ye = []; s.ie = []; end, s.xe = [s.xe, r.xe]; s.ye = [s.ye, r.ye]; s.ie = [s.ie, r.ie]; end
end

% --- boundary value problems ---
function s = bvpinit(x, y, p, q)
    if isstruct(x)
        % Extend an existing solution to a new interval.
        s = x; x = s.x; a = y(1); b = y(end); y = s.y; t = x; t(1) = a; t(end) = b; s = struct('solver', 'bvpinit', 'x', t, 'y', y, 'yinit', y);
        if nargin > 2, s.parameters = p; end
        return
    end
    x = double(x(:))';
    if numel(x) < 2 || any(diff(x) == 0) || any(diff(x) * sign(x(end) - x(1)) < 0), error('MATLAB:bvpinit:X', 'The mesh must have at least two distinct, ordered points.'); end
    if isa(y, 'function_handle') || ischar(y)
        f = optfun_(y); v = f(x(1)); Y = zeros(numel(v), numel(x)); for k = 1:numel(x), Y(:, k) = f(x(k)); end
    else, Y = repmat(double(y(:)), 1, numel(x));
    end
    s = struct('solver', 'bvpinit', 'x', x, 'y', Y); s.yinit = y;
    if nargin > 2 && ~isempty(p), s.parameters = double(p(:)); end
end
function o = bvpset(varargin), o = odeset(varargin{:}); end
function v = bvpget(varargin), v = odeget(varargin{:}); end
function sol = bvp5c(varargin), sol = bvp4c(varargin{:}); sol.solver = 'bvp5c'; end
function sol = bvp4c(f, bc, init, o, varargin)
    % Collocation at the Lobatto points with a cubic spline; the residual controls the mesh.
    if nargin < 4, o = []; end
    f = odefun_(f); bc = odefun_(bc);
    if ~isstruct(init) || ~isfield(init, 'x') || ~isfield(init, 'y'), error('MATLAB:bvp4c:guess', 'The initial guess must come from bvpinit.'); end
    x = init.x; y = init.y; p = zeros(0, 1); if isfield(init, 'parameters'), p = init.parameters(:); end
    n = size(y, 1); np = numel(p); a = varargin;
    if np > 0, F = @(x, y, p) odecheck_(f(x, y, p, a{:}), n); B = @(u, v, p) odecheck_(bc(u, v, p, a{:}), n + np);
    else, F = @(x, y, p) odecheck_(f(x, y, a{:}), n); B = @(u, v, p) odecheck_(bc(u, v, a{:}), n); end
    if strcmpi(optget_(o, 'Vectorized', 'off'), 'on') && np == 0, V = @(x, y, p) f(x, y, a{:}); else, V = @(x, y, p) bvpall_(F, x, y, p); end
    rtol = optget_(o, 'RelTol', 1e-3); atol = optget_(o, 'AbsTol', 1e-6); thr = atol(:) / rtol; top = optget_(o, 'NMax', max(floor(5000 / n), 50));
    for round_ = 1:40
        N = numel(x); h = diff(x); bad = true;
        for it = 1:25
            [r, f1, fm, ym] = bvpres_(V, B, x, h, y, p);
            nr = norm(r); if ~isfinite(nr), break, end
            [J, S] = bvpjac_(V, B, x, h, y, p, f1, fm, ym);
            d = -(J \ r); if any(~isfinite(d)), error('MATLAB:bvp4c:SingJac', 'Unable to solve the collocation equations -- a singular Jacobian encountered.'); end
            s = 1; good = false;
            for k = 1:12
                y2 = y + s * reshape(d(1:n*N), n, N); p2 = p + s * d(n*N+1:end);
                r2 = bvpres_(V, B, x, h, y2, p2);
                % The Newton correction measures progress better than the residual.
                if all(isfinite(r2)) && (norm(J \ r2) <= (1 - s / 4) * norm(d) || norm(r2) <= 1e-13 * max(1, norm(y2(:)))), good = true; break, end
                s = s / 2;
            end
            if ~good, break, end
            y = y2; p = p2;
            if s == 1 && max(abs(d) ./ max([abs(y(:)); abs(p)], max(max(thr), 1e-8))) < 0.05 * rtol, bad = false; break, end
        end
        if bad
            if 2 * N > top || round_ > 8, error('MATLAB:bvp4c:SingJac', 'Unable to solve the collocation equations -- the Newton iteration does not converge. Try a better initial guess.'); end
            [x, y] = bvprefine_(x, y, V(x, y, p), ones(1, N - 1)); continue
        end
        [~, f1] = bvpres_(V, B, x, h, y, p);
        % Residual of the spline, by the five point Lobatto rule
        c = sqrt(3 / 7) / 2; e = zeros(1, N - 1); w = [49 49] / 90;
        for k = 1:2
            u = 0.5 + (2 * k - 3) * c; [z, dz] = hermite_(y(:, 1:N-1), y(:, 2:N), f1(:, 1:N-1), f1(:, 2:N), h, u * ones(1, N - 1));
            g = V(x(1:N-1) + u * h, z, p); q = (dz - g) ./ max(abs(g), thr); e = e + w(k) / 2 * sum(q .^ 2, 1);
        end
        [z, dz] = hermite_(y(:, 1:N-1), y(:, 2:N), f1(:, 1:N-1), f1(:, 2:N), h, 0.5 * ones(1, N - 1));
        g = V(x(1:N-1) + h / 2, z, p); q = (dz - g) ./ max(abs(g), thr); e = sqrt(e + 32 / 90 * sum(q .^ 2, 1)) / rtol;
        if all(e <= 1), break, end
        add = (e > 1) + (e > 100);
        if N + sum(add) > top
            warning('MATLAB:bvp4c:RelTolNotMet', 'Unable to meet the tolerance without using more than %d mesh points.', top); break
        end
        [x, y] = bvprefine_(x, y, f1, add);
    end
    sol = struct('solver', 'bvp4c', 'x', x, 'y', y, 'yp', f1, 'stats', struct('nmeshpoints', numel(x), 'maxres', max(e) * rtol));
    if np > 0, sol.parameters = p; end
end
function v = bvpall_(F, x, y, p)
    v = zeros(size(y)); for k = 1:numel(x), v(:, k) = F(x(k), y(:, k), p); end
end
function [r, f1, fm, ym] = bvpres_(V, B, x, h, y, p)
    N = numel(x); f1 = V(x, y, p);
    ym = (y(:, 1:N-1) + y(:, 2:N)) / 2 - h / 8 .* (f1(:, 2:N) - f1(:, 1:N-1)); fm = V(x(1:N-1) + h / 2, ym, p);
    r = y(:, 2:N) - y(:, 1:N-1) - h / 6 .* (f1(:, 1:N-1) + 4 * fm + f1(:, 2:N));
    r = [B(y(:, 1), y(:, N), p); r(:)];
end
function [D, P] = bvpdiff_(V, x, y, p, f0)
    [n, N] = size(y); D = zeros(n, N, n); P = zeros(n, N, numel(p));
    for k = 1:n, z = y; h = sqrt(eps) * max(abs(y(k, :)), 1e-3 * max(1, max(abs(y(k, :))))); z(k, :) = z(k, :) + h; h = z(k, :) - y(k, :); D(:, :, k) = (V(x, z, p) - f0) ./ h; end
    for k = 1:numel(p), q = p; h = sqrt(eps) * max(1, abs(p(k))); q(k) = q(k) + h; P(:, :, k) = (V(x, y, q) - f0) / h; end
end
function [J, S] = bvpjac_(V, B, x, h, y, p, f1, fm, ym)
    [n, N] = size(y); np = numel(p); S = []; I = eye(n);
    [D, P] = bvpdiff_(V, x, y, p, f1); [Dm, Pm] = bvpdiff_(V, x(1:N-1) + h / 2, ym, p, fm);
    D = permute(D, [1 3 2]); Dm = permute(Dm, [1 3 2]); m = n * N + np;
    % Boundary conditions
    b0 = B(y(:, 1), y(:, N), p); A = zeros(n + np, m);
    for k = 1:n
        z = y(:, 1); e = sqrt(eps) * max(1, abs(z(k))); z(k) = z(k) + e; A(:, k) = (B(z, y(:, N), p) - b0) / e;
        z = y(:, N); e = sqrt(eps) * max(1, abs(z(k))); z(k) = z(k) + e; A(:, (N-1)*n+k) = A(:, (N-1)*n+k) + (B(y(:, 1), z, p) - b0) / e;
    end
    for k = 1:np, q = p; e = sqrt(eps) * max(1, abs(q(k))); q(k) = q(k) + e; A(:, n*N+k) = (B(y(:, 1), y(:, N), q) - b0) / e; end
    [ai, aj, av] = find(A); W = zeros(n, 2 * n + np, N - 1);
    for i = 1:N-1
        M = Dm(:, :, i); L = D(:, :, i); R = D(:, :, i+1); g = h(i);
        W(:, 1:n, i) = -I - g / 6 * (L + 4 * M * (I / 2 + g / 8 * L)); W(:, n+1:2*n, i) = I - g / 6 * (R + 4 * M * (I / 2 - g / 8 * R));
        if np > 0, a = reshape(P(:, i, :), n, np); b = reshape(P(:, i+1, :), n, np); W(:, 2*n+1:end, i) = -g / 6 * (a + b + 4 * (reshape(Pm(:, i, :), n, np) + M * (g / 8 * (a - b)))); end
    end
    q = 0:N-2; r = n + np + (1:n)' + reshape(n * q, 1, 1, []); r = repmat(r, 1, 2 * n + np);
    s = [(1:2*n) + reshape(n * q, 1, 1, []), repmat(n * N + (1:np), 1, 1, N - 1)]; s = repmat(s, n, 1);
    J = sparse([ai(:); r(:)], [aj(:); s(:)], [av(:); W(:)], m, m);
end
function [X, Y] = bvprefine_(x, y, f, add)
    h = diff(x); X = x; Y = y;
    for m = 1:2
        k = find(add == m);
        for u = (1:m) / (m + 1), X = [X, x(k) + u * h(k)]; Y = [Y, hermite_(y(:, k), y(:, k+1), f(:, k), f(:, k+1), h(k), u * ones(1, numel(k)))]; end
    end
    [X, i] = sort(X, 'ascend'); if x(end) < x(1), i = fliplr(i); X = fliplr(X); end
    Y = Y(:, i);
end

% --- piecewise polynomials ---
function pp = mkpp(breaks, coefs, d)
    if nargin < 3, d = 1; end
    breaks = double(breaks(:).'); L = numel(breaks) - 1; m = prod(d); k = numel(coefs) / (L * m);
    if L < 1 || k ~= fix(k) || k < 1, error('MATLAB:mkpp:PPNumberMismatchCoeffs', 'The number of coefficients does not fit the number of pieces.'); end
    pp = struct('form', 'pp', 'breaks', breaks, 'coefs', reshape(double(coefs), L * m, k), 'pieces', L, 'order', k, 'dim', d);
end
function [x, c, l, k, d] = unmkpp(pp)
    if ~isstruct(pp) || ~isfield(pp, 'breaks'), error('MATLAB:unmkpp:ArrayNotPP', 'The input is not a piecewise polynomial.'); end
    x = pp.breaks; c = pp.coefs; l = pp.pieces; k = pp.order; d = pp.dim;
end
function v = ppval(pp, x)
    if isstruct(x), t = x; x = pp; pp = t; end
    [b, c, L, k, d] = unmkpp(pp); m = prod(d); s = size(x); x = double(x(:).');
    i = discretize(x, [-Inf, b(2:end-1), Inf]); bad = isnan(x) | isnan(i); i(bad) = 1; t = x - b(i); v = zeros(m, numel(x));
    for r = 1:m, w = c((i - 1) * m + r, 1).'; for j = 2:k, w = w .* t + c((i - 1) * m + r, j).'; end, w(bad) = NaN; v(r, :) = w; end
    if m == 1, v = reshape(v, s); elseif s(1) == 1 && numel(s) == 2, v = reshape(v, [d, s(2)]); else, v = reshape(v, [d, s]); end
end
function v = fnval(f, x), v = ppval(f, x); end
function pp = fnder(pp, n)
    if nargin < 2, n = 1; end
    for j = 1:n, k = pp.order; if k == 1, pp.coefs = 0 * pp.coefs; else, pp.coefs = pp.coefs(:, 1:k-1) .* (k-1:-1:1); pp.order = k - 1; end, end
end
function pp = fnint(pp, value)
    if nargin < 2, value = 0; end
    k = pp.order; c = [pp.coefs ./ (k:-1:1), zeros(size(pp.coefs, 1), 1)]; h = diff(pp.breaks); m = prod(pp.dim); s = value * ones(m, 1);
    for i = 1:pp.pieces, r = (i - 1) * m + (1:m); c(r, end) = s; for j = 1:m, s(j) = polyval(c(r(j), :), h(i)); end, end
    pp.coefs = c; pp.order = k + 1;
end
function v = spline(x, y, xx)
    if nargin == 2, v = cubicpp_(x, y, 'spline'); elseif isvector(y) && numel(y) == numel(x), v = interp1(x, y, xx, 'spline'); else, v = ppval(cubicpp_(x, y, 'spline'), xx); end
end
function v = pchip(x, y, xx)
    if nargin == 2, v = cubicpp_(x, y, 'pchip'); elseif isvector(y) && numel(y) == numel(x), v = interp1(x, y, xx, 'pchip'); else, v = ppval(cubicpp_(x, y, 'pchip'), xx); end
end
function pp = cubicpp_(x, y, kind)
    % Hermite pieces from the slopes at the points; two extra values are the end slopes of a clamped spline
    [x, i] = sort(double(x(:).')); y = double(y); n = numel(x); if isvector(y), y = y(:).'; end
    d = size(y); m = prod(d(1:end-1)); y = reshape(y, m, d(end)); e = [];
    if strcmp(kind, 'spline') && size(y, 2) == n + 2, e = y(:, [1 end]); y = y(:, 2:end-1); end
    if size(y, 2) ~= n || n < 2, error('MATLAB:chckxy:NumSitesMismatchValues', 'The number of sites is not equal to the number of values.'); end
    y = y(:, i); h = diff(x); s = zeros(m, n);
    if any(h <= 0), error('MATLAB:chckxy:RepeatedSites', 'The data sites should be distinct.'); end
    if isempty(e), for r = 1:m, s(r, :) = slopes_(x, y(r, :), kind); end
    else
        s(:, [1 n]) = e; g = diff(y, 1, 2) ./ h;
        if n > 2
            T = spdiags([[h(3:end), 0].', 2 * (h(1:end-1) + h(2:end)).', [0, h(1:end-2)].'], -1:1, n - 2, n - 2); b = 3 * (h(2:end) .* g(:, 1:end-1) + h(1:end-1) .* g(:, 2:end));
            b(:, 1) = b(:, 1) - h(2) * e(:, 1); b(:, end) = b(:, end) - h(end-1) * e(:, 2); s(:, 2:n-1) = (T \ b.').';
        end
    end
    g = diff(y, 1, 2) ./ h; a = s(:, 1:n-1); b = s(:, 2:n); c3 = (a + b - 2 * g) ./ h .^ 2; c2 = (3 * g - 2 * a - b) ./ h; q = @(v) reshape(v, [], 1);
    if m == 1, k = 1; else, k = d(1:end-1); end
    pp = mkpp(x, [q(c3), q(c2), q(a), q(y(:, 1:n-1))], k);
end
function [pp, p] = csaps(x, y, p, xx, w)
    % Cubic smoothing spline: p weighs the errors, 1 - p the integral of the squared second derivative
    if nargin < 5 || isempty(w), w = ones(numel(x), 1); end
    [x, i] = sort(double(x(:))); y = double(y(:)); y = y(i); w = double(w(:)); w = w(i); n = numel(x);
    if numel(y) ~= n || n < 2, error('SPLINES:csaps', 'A value is needed for each of at least two sites.'); end
    [x, ~, j] = unique(x); if numel(x) < n, t = accumarray(j(:), w); y = accumarray(j(:), w .* y) ./ t; w = t; n = numel(x); end
    h = diff(x); if n == 2, pp = mkpp(x, [0, 0, diff(y) / h, y(1)]); p = 1; if nargin > 3 && ~isempty(xx), pp = ppval(pp, xx); end, return, end
    m = n - 2; R = spdiags([[h(2:m); 0], 2 * (h(1:m) + h(2:m+1)), [0; h(2:m)]], -1:1, m, m); r = 1 ./ h;
    Q = spdiags([r(1:m), -(r(1:m) + r(2:m+1)), r(2:m+1)], 0:2, m, n).'; D = spdiags(1 ./ w, 0, n, n); QDQ = Q' * D * Q;
    if nargin < 3 || isempty(p) || p < 0, p = 1 / (1 + full(sum(diag(R))) / (6 * full(sum(diag(QDQ))))); end
    u = (6 * (1 - p) * QDQ + p * R) \ (Q' * y); a = y - 6 * (1 - p) * (D * (Q * u)); c = [0; 3 * p * u; 0];
    pp = mkpp(x, [diff(c) ./ (3 * h), c(1:n-1), diff(a) ./ h - h .* (2 * c(1:n-1) + c(2:n)) / 3, a(1:n-1)]);
    if nargin > 3 && ~isempty(xx), pp = ppval(pp, xx); end
end

% --- curve fitting ---
function [f, gof, out] = fit(x, y, model, varargin)
    x = double(x); y = double(y(:)); if isvector(x) && numel(x) == numel(y), x = x(:); end
    if size(x, 1) ~= numel(y), error('curvefit:fit:sizes', 'X and Y must have the same number of rows.'); end
    if ~isa(model, 'fittype'), if ischar(model) || isstring(model), a = {}; if size(x, 2) == 2, a = {'surface'}; end, model = fittype(model, a{:}); else, model = fittype(model); end, end
    if size(x, 2) ~= numel(model.indep), error('curvefit:fit:columns', 'The model has %d independent variables but X has %d columns.', numel(model.indep), size(x, 2)); end
    o = fitoptions; if ~isempty(model.options), o = fitmerge_(o, model.options); end
    if ~isempty(varargin) && isstruct(varargin{1}), o = fitmerge_(o, varargin{1}); varargin(1) = []; end
    given = {}; for k = 1:2:numel(varargin) - 1, if strcmpi(varargin{k}, 'problem'), given = varargin{k+1}; if ~iscell(given), given = {given}; end, varargin(k:k+1) = []; break, end, end
    o = fitmerge_(o, varargin); if numel(given) ~= numel(model.problem), error('curvefit:fit:problem', 'The model needs values for its problem parameters: %s.', strjoin(model.problem, ', ')); end
    use = all(isfinite(x), 2) & isfinite(y); e = o.Exclude; if isa(e, 'function_handle'), c = num2cell(x, 1); e = e(c{:}); end, if ~isempty(e), use(e) = false; end
    x = x(use, :); y = y(use); w = ones(size(y)); if ~isempty(o.Weights), w = double(o.Weights(:)); if ~isscalar(w), w = w(use); else, w = w * ones(size(y)); end, end
    if any(w < 0), error('curvefit:fit:weights', 'The weights cannot be negative.'); end
    f = fitraw_(cfit(model)); f.given = given; f.data = {x, y}; n = numel(y); p = numel(model.coeffs);
    if strcmpi(o.Normalize, 'on'), f.centre = mean(x, 1); f.scale = std(x, 0, 1); f.scale(f.scale == 0) = 1; f.normalized = true; end
    z = (x - f.centre) ./ f.scale; it = 0; flag = 1; how = 'QR factorization and solve'; J = [];
    if strcmp(model.kind, 'interp')
        [f.pp, p, sp] = fitinterp_(model.name, z, y, w, o.SmoothingParam); how = 'Interpolation'; if n < 2, error('curvefit:fit:notEnoughData', 'At least two points are needed.'); end
    else
        if n < p, error('curvefit:fit:notEnoughData', 'Insufficient data. You need at least %d data points to fit this model.', p); end
        lo = fitbound_(o.Lower, p, -Inf); hi = fitbound_(o.Upper, p, Inf); lo = max(lo, model_low_(model)); if any(lo > hi), error('curvefit:fit:bounds', 'The lower bounds exceed the upper bounds.'); end
        c = num2cell(z, 1); g = @(b) fitcall_(model.fun, b, [given, c], n); rw = ones(n, 1); s = o.StartPoint; if ischar(s) || isstring(s), s = []; end
        for pass = 1:1 + 30 * ~strcmpi(o.Robust, 'off')
            q = sqrt(w .* rw);
            if model.linear && all(isinf(lo)) && all(isinf(hi))
                A = fitjac_(g, zeros(1, p), true); [Q, R, P] = qr(q .* A, 0); d = abs(diag(R)); r = sum(d > max(n, p) * eps(d(1))); b = zeros(p, 1); b(P(1:r)) = R(1:r, 1:r) \ (Q(:, 1:r)' * (q .* (y - g(zeros(1, p)))));
                if r < p && pass == 1, warning('curvefit:fit:equationBadlyConditioned', 'Equation is badly conditioned. Remove repeated data points or try centering and scaling.'); end, J = A;
            else
                if pass == 1 && isempty(s)
                    s = fitstart_(model, z, y, g);
                    if isempty(s), warning('curvefit:fit:noStartPoint', 'Start point not provided, choosing random start point.'); s = fitrandom_(g, q, y, lo, hi, p); end
                end
                if pass == 1, s = double(s(:).'); if numel(s) ~= p, error('curvefit:fit:start', 'The start point needs %d values, one for each of: %s.', p, strjoin(model.coeffs, ', ')); end, else, s = b(:).'; end
                s = min(max(s, lo), hi); if any(~isreal(g(s)) | ~isfinite(g(s))), error('curvefit:fit:startValue', 'The model gives complex, infinite or NaN values at the start point.'); end
                t = struct('Display', 'off', 'TolFun', min(o.TolFun, 1e-10), 'TolX', min(o.TolX, 1e-10), 'MaxIter', o.MaxIter, 'MaxFunEvals', max(o.MaxFunEvals, 200 * p));
                [b, ~, ~, flag, io] = lsqnonlin(@(b) q .* (g(b) - y), s, lo, hi, t); it = it + io.iterations; how = 'Levenberg-Marquardt'; J = [];
            end
            b = b(:).'; if strcmpi(o.Robust, 'off'), break, end
            r = y - g(b); if isempty(J), J = fitjac_(g, b, false); end, old = rw; rw = fitrobust_(o.Robust, r, q .* J, p); if norm(rw - old) < 1e-6 * sqrt(n), break, end
        end
        w = w .* rw; f.values = b; f.fixed = b <= lo | b >= hi; J = fitjac_(g, b, model.linear); sp = [];
        [~, f.R] = qr(sqrt(w) .* J(:, ~f.fixed), 0); p = sum(~f.fixed);
    end
    f.dfe = n - p; f = cfit(f); h = feval(f, x); r = y - h(:); sse = sum(w .* r .^ 2); sst = sum(w .* (y - sum(w .* y) / sum(w)) .^ 2); v = n - p; f = fitraw_(f); f.mse = sse / max(v, 1); f = cfit(f);
    gof = struct('sse', sse, 'rsquare', 1 - sse / sst, 'dfe', v, 'adjrsquare', 1 - sse / sst * (n - 1) / v, 'rmse', sqrt(sse / v));
    out = struct('numobs', n, 'numparam', p, 'residuals', r, 'Jacobian', J, 'exitflag', flag, 'iterations', it, 'algorithm', how); if ~isempty(sp), out.p = sp; end
end
function o = fitoptions(varargin)
    o = struct('Method', '', 'Normalize', 'off', 'Exclude', [], 'Weights', [], 'Robust', 'Off', 'StartPoint', [], 'Lower', [], 'Upper', [], 'SmoothingParam', [], 'Algorithm', 'Levenberg-Marquardt', ...
        'TolFun', 1e-6, 'TolX', 1e-6, 'MaxIter', 400, 'MaxFunEvals', 600, 'Display', 'off', 'DiffMinChange', 1e-8, 'DiffMaxChange', 0.1);
    if ~isempty(varargin) && (isa(varargin{1}, 'fittype') || mod(numel(varargin), 2)), varargin(1) = []; end
    o = fitmerge_(o, varargin);
end
function o = fitmerge_(o, a)
    if isstruct(a), n = fieldnames(a); v = struct2cell(a); keep = ~cellfun(@isempty, v); a = [n(keep).'; v(keep).']; a = a(:).'; end
    n = fieldnames(o); if mod(numel(a), 2), error('curvefit:fitoptions:pairs', 'Options come in pairs of a name and a value.'); end
    for k = 1:2:numel(a)
        i = find(strncmpi(a{k}, n, numel(a{k}))); if numel(i) > 1, i = find(strcmpi(a{k}, n)); end
        if ~isscalar(i), error('curvefit:fitoptions:name', '''%s'' is not an option of fit.', char(string(a{k}))); end
        o.(n{i}) = a{k+1};
    end
    if islogical(o.Robust) || isnumeric(o.Robust), if o.Robust, o.Robust = 'Bisquare'; else, o.Robust = 'Off'; end, end
end
function b = fitbound_(b, p, v)
    b = double(b(:).'); if isempty(b), b = v * ones(1, p); elseif numel(b) < p, b(end+1:p) = v; elseif numel(b) > p, error('curvefit:fit:bounds', 'There are more bounds than coefficients.'); end
end
function lo = model_low_(m)
    lo = -Inf(1, numel(m.coeffs)); if strcmp(m.kind, 'gauss'), lo(3:3:end) = 0; elseif strcmp(m.kind, 'sin'), lo(2:3:end) = 0; elseif strcmp(m.kind, 'weibull'), lo(:) = 0; end
end
function t = fitmodel_(t, model, args)
    surface = numel(args) == 1 && strcmp(args{1}, 'surface'); if surface, args = {}; end
    for k = 1:2:numel(args) - 1
        v = args{k+1}; switch lower(char(args{k}))
            case {'independent', 'indep'}, t.indep = cellstr(v); case {'dependent', 'depend'}, t.dep = char(string(v)); case {'coefficients', 'coeff', 'coef'}, t.coeffs = reshape(cellstr(v), 1, []); case 'problem', t.problem = reshape(cellstr(v), 1, []); case 'options', t.options = v;
            otherwise, error('curvefit:fittype:option', 'Unknown option ''%s''.', char(args{k})); end
    end
    if isa(model, 'function_handle')
        s = func2str(model); a = regexp(s, '^@\(([^)]*)\)', 'tokens', 'once'); if isempty(a), n = nargin(model); a = arrayfun(@(k) sprintf('a%d', k), 1:n, 'UniformOutput', false); a{end} = 'x'; t.text = [s, '(', strjoin(a, ','), ')']; else, t.text = strtrim(regexprep(s, '^@\([^)]*\)', '')); a = strtrim(strsplit(a{1}, ',')); end
        if ~any(cellfun(@(k) any(strcmpi(k, {'independent', 'indep'})), args(1:2:end))), if any(strcmp(a, 'x')) && any(strcmp(a, 'y')) && ~strcmp(a{end}, 'x'), t.indep = {'x', 'y'}; t.dep = 'z'; elseif any(strcmp(a, 'x')), t.indep = {'x'}; else, t.indep = a(end); end, end
        t.coeffs = setdiff(a, [t.indep, t.problem], 'stable'); want = [t.coeffs, t.problem, t.indep]; [~, i] = ismember(a, want);
        if any(i == 0), error('curvefit:fittype:names', 'The names of the variables do not match the inputs of the function.'); end
        t.fun = @(varargin) model(varargin{i}); return
    end
    if iscell(model)
        n = numel(model); if isempty(t.coeffs), t.coeffs = cellstr(char('a' + (0:n-1)).').'; end
        if numel(t.coeffs) ~= n, error('curvefit:fittype:names', 'There must be a coefficient for each term.'); end
        s = cell(1, n); for k = 1:n, if strcmp(strtrim(model{k}), '1'), s{k} = t.coeffs{k}; elseif isempty(regexp(model{k}, '[+-]', 'once')), s{k} = [t.coeffs{k}, '*', model{k}]; else, s{k} = [t.coeffs{k}, '*(', model{k}, ')']; end, end
        t.text = strjoin(s, ' + '); t.linear = true; t.fun = fitfun_(t); return
    end
    if ~ischar(model) && ~isstring(model), error('curvefit:fittype:model', 'A model is a name, a formula, a cell array of terms or a function handle.'); end
    s = strtrim(char(model)); k = regexp(s, '^([a-z]+?)(\d*)$', 'tokens', 'once', 'ignorecase'); base = ''; num = '';
    if ~isempty(k), base = lower(k{1}); num = k{2}; end
    n = str2double(num); t.name = lower(s); t.kind = base; list = @(f, r) arrayfun(@(k) sprintf(f, k), r, 'UniformOutput', false);
    many = @(f, r) arrayfun(@(k) strrep(f, '#', sprintf('%d', k)), r, 'UniformOutput', false);
    switch base
        case 'poly'
            if numel(num) == 1 && n >= 1 && ~surface
                c = list('p%d', 1:n + 1); q = c; for k = 1:n + 1, e = n + 1 - k; if e > 1, q{k} = sprintf('%s*x^%d', c{k}, e); elseif e == 1, q{k} = [c{k}, '*x']; end, end
                t.coeffs = c; t.text = strjoin(q, ' + '); t.linear = true; t.fun = @(varargin) fitpoly_(varargin{:}); return
            elseif numel(num) == 2 && all(num <= '5')
                i = num(1) - '0'; j = num(2) - '0'; c = {}; q = {};
                for d = 0:max(i, j), for a = d:-1:0, b = d - a; if a <= i && b <= j, c{end+1} = sprintf('p%d%d', a, b); z = {c{end}}; if a == 1, z{end+1} = 'x'; elseif a > 1, z{end+1} = sprintf('x^%d', a); end, if b == 1, z{end+1} = 'y'; elseif b > 1, z{end+1} = sprintf('y^%d', b); end, q{end+1} = strjoin(z, '*'); end, end, end
                t.coeffs = c; t.text = strjoin(q, ' + '); t.linear = true; t.indep = {'x', 'y'}; t.dep = 'z';
            end
        case 'exp', if n == 1, t.text = 'a*exp(b*x)'; t.coeffs = {'a', 'b'}; elseif n == 2, t.text = 'a*exp(b*x) + c*exp(d*x)'; t.coeffs = {'a', 'b', 'c', 'd'}; end
        case 'power', if n == 1, t.text = 'a*x^b'; t.coeffs = {'a', 'b'}; elseif n == 2, t.text = 'a*x^b+c'; t.coeffs = {'a', 'b', 'c'}; end
        case 'gauss', if n >= 1 && n <= 8, q = many('a#*exp(-((x-b#)/c#)^2)', 1:n); t.text = strjoin(q, ' + '); c = [list('a%d', 1:n); list('b%d', 1:n); list('c%d', 1:n)]; t.coeffs = c(:).'; end
        case 'sin', if n >= 1 && n <= 8, q = many('a#*sin(b#*x+c#)', 1:n); t.text = strjoin(q, ' + '); c = [list('a%d', 1:n); list('b%d', 1:n); list('c%d', 1:n)]; t.coeffs = c(:).'; end
        case 'fourier'
            if n >= 1 && n <= 8, q = {'a0'}; for k = 1:n, m = ''; if k > 1, m = sprintf('%d*', k); end, q{end+1} = sprintf('a%d*cos(%sx*w) + b%d*sin(%sx*w)', k, m, k, m); end, t.text = strjoin(q, ' + '); c = [list('a%d', 1:n); list('b%d', 1:n)]; t.coeffs = [{'a0'}, c(:).', {'w'}]; end
        case 'rat'
            if numel(num) == 2 && all(num <= '5') && num(2) > '0'
                i = num(1) - '0'; j = num(2) - '0'; t.coeffs = [list('p%d', 1:i + 1), list('q%d', 1:j)]; pw = @(e) fitpower_(e);
                a = t.coeffs(1:i+1); for k = 1:i + 1, a{k} = [a{k}, pw(i + 1 - k)]; end, b = [{'x'}, t.coeffs(i+2:end)]; if j > 1, b{1} = sprintf('x^%d', j); end, for k = 1:j, b{k+1} = [b{k+1}, pw(j - k)]; end
                t.text = ['(', strjoin(a, ' + '), ') / (', strjoin(b, ' + '), ')'];
            end
        case 'weibull', if isempty(num), t.text = 'a*b*x^(b-1)*exp(-a*x^b)'; t.coeffs = {'a', 'b'}; end
        case {'linearinterp', 'nearestinterp', 'cubicinterp', 'cubicspline', 'splineinterp', 'pchipinterp', 'smoothingspline'}
            t.kind = 'interp'; t.text = 'piecewise polynomial'; if strcmp(base, 'smoothingspline'), t.text = 'piecewise polynomial computed from p'; end, return
    end
    if isempty(t.text)
        t.name = 'custom'; t.kind = 'custom'; t.text = regexprep(s, '^\s*[A-Za-z]\w*\s*=(?!=)\s*', '');
        v = unique(regexp(t.text, '(?<![\w.])[A-Za-z]\w*(?!\w*\s*\()', 'match')); v = setdiff(v, {'pi', 'Inf', 'NaN', 'eps', 'i', 'j'});
        if ~any(strcmp(v, t.indep{1})), if surface || isempty(v) || isempty(regexp(t.text, '[*/^+()-]', 'once')), error('curvefit:fittype:unknown', 'Library function %s not found, or the formula does not contain ''%s''.', s, t.indep{1}); end, end
        if surface && numel(t.indep) == 1, t.indep = {'x', 'y'}; t.dep = 'z'; end
        if isempty(t.coeffs), t.coeffs = setdiff(v, [t.indep, t.problem]); t.coeffs = t.coeffs(:).'; end
        if isempty(t.coeffs), error('curvefit:fittype:noCoefficients', 'The formula has no coefficients.'); end
    end
    t.fun = fitfun_(t);
end
function s = fitpower_(e), if e == 0, s = ''; elseif e == 1, s = '*x'; else, s = sprintf('*x^%d', e); end, end
function y = fitpoly_(varargin), x = varargin{end}; y = varargin{1}; for k = 2:nargin - 1, y = y .* x + varargin{k}; end, y = y + 0 * x; end
function f = fitfun_(t)
    f = str2func(['@(', strjoin([t.coeffs, t.problem, t.indep], ','), ') ', regexprep(t.text, '(?<!\.)([*/^])', '.$1')]);
end
function y = fitcall_(f, b, rest, n)
    b = num2cell(b); y = f(b{:}, rest{:}); if isscalar(y), y = y * ones(n, 1); end, y = y(:); if numel(y) ~= n, error('curvefit:fit:modelSize', 'The model must return one value for each point.'); end
end
function J = fitjac_(g, b, linear)
    b = double(b(:).'); p = numel(b); y = g(b); J = zeros(numel(y), p);
    if linear, z = g(0 * b); for k = 1:p, e = zeros(1, p); e(k) = 1; J(:, k) = reshape(g(e) - z, [], 1); end, return, end
    for k = 1:p, h = 6e-6 * max(abs(b(k)), 1e-3 * (1 + norm(b) / p)); e = b; e(k) = b(k) + h; u = g(e); e(k) = b(k) - h; J(:, k) = reshape(u - g(e), [], 1) / (2 * h); end
end
function q = fitinv_(R), if isempty(R), q = zeros(0); elseif rcond(R) < eps, q = pinv(R); else, q = inv(R); end, end
function [d, d2] = fitdiff_(f, x)
    % Differences of fourth order
    h = 1e-3 * max(abs(x), 1e-2); a = f(x + h) - f(x - h); b = f(x + 2 * h) - f(x - 2 * h); d = (8 * a - b) ./ (12 * h);
    if nargout > 1, d2 = (16 * (f(x + h) + f(x - h)) - f(x + 2 * h) - f(x - 2 * h) - 30 * f(x)) ./ (12 * h .^ 2); end
end
function w = fitrobust_(kind, r, J, p)
    [Q, ~] = qr(J, 0); h = min(sum(Q .^ 2, 2), 0.9999); r = r ./ sqrt(1 - h); a = sort(abs(r)); n = numel(r); s = max(median(a(max(p, 1):n)) / 0.6745, 1e-9 * max(1, norm(r, inf)));
    if strcmpi(kind, 'lar'), w = 1 ./ max(abs(r), 1e-6 * s); w = w / max(w); else, u = r / (4.685 * s); w = (abs(u) < 1) .* (1 - u .^ 2) .^ 2; end
end
function s = fitrandom_(g, q, y, lo, hi, p)
    best = Inf; s = rand(1, p); o = struct('Display', 'off', 'MaxIter', 30); old = warning('off', 'all'); back = onCleanup(@() warning(old));
    for k = 1:12
        t = rand(1, p); if k > 6, t = randn(1, p) .* 10 .^ (2 * rand(1, p)); end, t = min(max(t, lo), hi);
        try, v = g(t); if ~isreal(v) || any(~isfinite(v)), continue, end, [t, e] = lsqnonlin(@(b) q .* (g(b) - y), t, lo, hi, o); catch, continue, end
        if e < best, best = e; s = t(:).'; end
    end
end
function s = fitstart_(m, x, y, g)
    % Start points for the models of the library, from linear problems in all but the exponents or frequencies
    s = []; n = numel(x); [x, i] = sort(x); y = y(i); one = ones(n, 1); d = max(x) - min(x); if d == 0, d = 1; end
    switch m.kind
        case 'exp'
            k = numel(m.coeffs) / 2; r = [-30 -10 -5 -3 -2 -1 -.5 -.2 -.05 .05 .2 .5 1 2 3 5 10 30] / d; best = Inf; top = max(abs(x));
            if k == 1, P = r(:); else, [a, b] = meshgrid(r); P = [a(a < b), b(a < b)]; end
            for j = 1:size(P, 1), A = exp(x * P(j, :) - max(x * P(j, :), [], 1)); [c, e] = fitls_(A, y); if e < best, best = e; c = c.' .* exp(-max(x * P(j, :), [], 1)); s = reshape([c; P(j, :)], 1, []); end, end
        case 'power'
            if any(x <= 0), error('curvefit:fit:powerFcnsRequirePositiveData', 'Cannot fit Power functions to data where X has nonpositive values.'); end
            best = Inf; for b = [-5:.5:-.5, -.1 .1 .5:.5:6], A = x .^ b; t = max(abs(A)); A = A / t; if numel(m.coeffs) == 3, A = [A, one]; end, [c, e] = fitls_(A, y); if e < best, best = e; s = [c(1) / t, b, c(2:end).']; end, end
        case 'gauss'
            r = y; h = median(diff(x)); if ~(h > 0), h = d / n; end
            for k = 1:numel(m.coeffs) / 3
                [a, i] = max(r); if a <= 0, a = max(abs(y)) / 10; end, l = i; while l > 1 && r(l) > a / 2, l = l - 1; end, u = i; while u < n && r(u) > a / 2, u = u + 1; end
                c = max((x(u) - x(l)) / (2 * sqrt(log(2))), h); s = [s, a, x(i), c]; r = r - a * exp(-((x - x(i)) / c) .^ 2);
            end
        case {'sin', 'fourier'}
            W = pi / d * (.25:.125:max(4, min(n, 200))); r = y; k = numel(m.coeffs);
            if strcmp(m.kind, 'fourier')
                N = (k - 2) / 2; best = Inf; for w = W(W <= pi / d * max(4, n / N)), A = one; for j = 1:N, A = [A, cos(j * w * x), sin(j * w * x)]; end, [c, e] = fitls_(A, y); if e < best * (1 - 1e-6), best = e; s = [c.', w]; end, end
            else
                for j = 1:k / 3, best = Inf; for w = W, [c, e] = fitls_([sin(w * x), cos(w * x)], r); if e < best, best = e; b = [hypot(c(1), c(2)), w, atan2(c(2), c(1))]; end, end, s = [s, b]; r = r - b(1) * sin(b(2) * x + b(3)); end
            end
        case 'rat'
            p = sum(strncmp(m.coeffs, 'p', 1)); q = numel(m.coeffs) - p; w = one;
            for j = 1:8, A = [x .^ (p-1:-1:0), -y .* x .^ (q-1:-1:0)]; c = (w .* A) \ (w .* y .* x .^ q); w = 1 ./ max(abs(polyval([1; c(p+1:end)], x)), 1e-6); end
            s = c.'; if any(~isfinite(g(s))), s = []; end
        case 'weibull'
            if any(x <= 0), error('curvefit:fit:weibull', 'Cannot fit Weibull functions to data where X has nonpositive values.'); end
            best = Inf; for b = [.5 1 1.5 2 3 5 8], for t = median(x) * [.3 .5 .7 1 1.5 2], a = t ^ -b; e = norm(m.fun(a, b, x) - y); if e < best, best = e; s = [a, b]; end, end, end
    end
end
function [c, e] = fitls_(A, y)
    t = A' * A; if ~(rcond(t) > 1e-14), c = zeros(size(A, 2), 1); e = Inf; return, end, c = t \ (A' * y); e = norm(A * c - y);
end
function [pp, p, sp] = fitinterp_(name, x, y, w, sp)
    [t, ~, j] = unique(x); if numel(t) < numel(x) && ~strcmp(name, 'smoothingspline'), warning('curvefit:fit:repeatedX', 'Points with the same X value are averaged.'); y = accumarray(j(:), y) ./ accumarray(j(:), 1); w = ones(size(t)); else, [t, i] = sort(x); y = y(i); w = w(i); end
    x = t; h = diff(x); p = numel(x);
    switch name
        case 'linearinterp', pp = mkpp(x, [diff(y) ./ h, y(1:end-1)]);
        case 'nearestinterp', pp = mkpp([x(1); x(1:end-1) + h / 2; x(end)], y);
        case 'pchipinterp', pp = pchip(x, y);
        case 'smoothingspline'
            if isempty(sp), sp = 1 / (1 + mean(diff(unique(x))) ^ 3 / 6); end, pp = csaps(x, y, sp, [], w);
            % Effective parameters: the trace of the matrix from data to fitted values
            x = unique(x); n = numel(x); p = n; if n > 2 && n <= 400, h = diff(x); H = zeros(n); for k = 1:n, e = zeros(n, 1); e(k) = 1; H(:, k) = ppval(csaps(x, e, sp), x); end, p = trace(H); end
        otherwise, pp = spline(x, y);
    end
end
function y = fitpp_(pp, x)
    % Interpolants say NaN outside the data, except the splines, which go on
    y = ppval(pp, x); if pp.order <= 2 && pp.pieces > 0, b = pp.breaks; y(x < b(1) | x > b(end)) = NaN; end
end
function s = fittitle_(t)
    n = t.name; k = find(strcmp(n, {'linearinterp', 'nearestinterp', 'cubicinterp', 'cubicspline', 'splineinterp', 'pchipinterp', 'smoothingspline'}));
    if ~isempty(k), q = {'Linear interpolant', 'Nearest neighbor interpolant', 'Cubic interpolant', 'Cubic spline interpolant', 'Cubic spline interpolant', 'Shape-preserving (pchip) interpolant', 'Smoothing spline'}; s = q{k}; return, end
    if t.linear, s = 'Linear model'; else, s = 'General model'; end, if ~strcmp(n, 'custom'), s = [s, ' ', upper(n(1)), n(2:end)]; end
end
function s = fithead_(t, n, all)
    a = t.indep; if nargin > 2 && all, a = [t.coeffs, t.problem, t.indep]; end, s = sprintf('%s(%s) = %s', n, strjoin(a, ','), t.text);
end
function fitshow_(f)
    if ~isempty(fitraw_(f).R) && fitraw_(f).dfe > 0, c = confint(f); end, f = fitraw_(f); t = f.model; fprintf('     %s:\n     %s\n', fittitle_(t), fithead_(t, 'f')); if f.normalized, for k = 1:numel(t.indep), fprintf('       where %s is normalized by mean %.4g and std %.4g\n', t.indep{k}, f.centre(k), f.scale(k)); end, end
    if ~isempty(f.values)
        ok = ~isempty(f.R) && f.dfe > 0; if ok, fprintf('     Coefficients (with 95%% confidence bounds):\n'); else, fprintf('     Coefficients:\n'); end
        w = max(cellfun(@numel, t.coeffs));
        for k = 1:numel(f.values), fprintf('       %*s = %11.4g', w, t.coeffs{k}, f.values(k)); if ok && f.fixed(k), fprintf('  (fixed at bound)'); elseif ok, fprintf('  (%.4g, %.4g)', c(1, k), c(2, k)); end, fprintf('\n'); end
    end
    if ~isempty(f.given), fprintf('     Problem parameters:\n'); for k = 1:numel(f.given), fprintf('       %s = %11.4g\n', t.problem{k}, f.given{k}); end, end
end
function h = fitplot_(f, a)
    i = find(cellfun(@isnumeric, a)); if ~isempty(i) && i(1) > 1, a = [a(i), a(max(i)+1:end), a(1:i(1)-1)]; end
    x = []; y = []; pred = 0; style = {}; resid = false; s = fitraw_(f); t = s.model; in = t.indep; dep = t.dep; d = numel(in);
    if ~isempty(a) && isnumeric(a{1}), x = a{1}; a(1) = []; if ~isempty(a) && isnumeric(a{1}), y = a{1}; a(1) = []; end, end
    for k = 1:numel(a), if ischar(a{k}) || isstring(a{k}), switch lower(char(a{k})), case {'predobs', 'predfunc', 'predfun'}, pred = lower(a{k}(5)); case 'residuals', resid = true; case 'fit', otherwise, style{end+1} = char(a{k}); end, end, end
    if d == 2
        if isempty(x) && ~isempty(s.data), x = s.data{1}; end
        u = linspace(min(x(:, 1)), max(x(:, 1)), 40); v = linspace(min(x(:, 2)), max(x(:, 2)), 40); [u, v] = meshgrid(u, v); h = surf(u, v, feval(f, u, v)); if ~isempty(y), hold on; plot3(x(:, 1), x(:, 2), y, 'k.'); hold off; end, xlabel(in{1}); ylabel(in{2}); zlabel(dep); return
    end
    have = ~isempty(y); if isempty(x), if isempty(s.data), error('curvefit:cfit:plot', 'Give the points to plot.'); end, x = s.data{1}; end
    if resid, if ~have, x = s.data{1}; y = s.data{2}; end, h = plot(x(:), y(:) - feval(f, x(:)), 'b.', [min(x(:)) max(x(:))], [0 0], 'k--'); legend('data', 'zero line'); xlabel(in{1}); ylabel(dep); return, end
    t = linspace(min(x(:)), max(x(:)), 501).'; if isempty(style), style = {'r-'}; if have, style = {'b.', 'r-'}; end, elseif isscalar(style) && have, style = {'b.', style{1}}; end
    p = {}; names = {}; if have, p = {x(:), y(:), style{1}}; names = {'data'}; end, p = [p, {t, feval(f, t), style{end}}]; names{end+1} = 'fitted curve';
    if pred, if pred == 'o', q = 'observation'; else, q = 'functional'; end, c = predint(f, t, 0.95, q); p = [p, {t, c(:, 1), 'r--', t, c(:, 2), 'r--'}]; names{end+1} = 'prediction bounds'; end
    held = ishold; h = plot(p{:}); if have || ~held, legend(names{:}); end, xlabel(in{1}); ylabel(dep);
end
function varargout = prepareCurveData(varargin)
    varargout = cell(1, nargin); ok = true; for k = 1:nargin, v = double(varargin{k}(:)); if isempty(v), v = (1:numel(varargin{end})).'; end, varargout{k} = v; ok = ok & isfinite(v); end
    for k = 1:nargin, varargout{k} = varargout{k}(ok); end
end
function [x, y, z] = prepareSurfaceData(x, y, z)
    if isvector(x) && isvector(y) && ~isvector(z), [x, y] = meshgrid(x, y); end
    [x, y, z] = prepareCurveData(x, y, z);
end

% --- parabolic and elliptic equations in one space variable ---
function [sol, tsol] = pdepe(m, pde, ic, bc, x, t, o, varargin)
    % Finite volumes around the mesh points, then a stiff solver; rows without a time derivative are algebraic
    if nargin < 7, o = []; end, x = double(x(:).'); t = double(t(:).'); n = numel(x);
    if ~any(m == [0 1 2]), error('MATLAB:pdepe:InvalidM', 'M must be 0, 1 or 2.'); end
    if n < 3 || any(diff(x) <= 0), error('MATLAB:pdepe:InvalidXmesh', 'XMESH must have at least three increasing points.'); end
    if numel(t) < 3 || any(diff(t) <= 0), error('MATLAB:pdepe:InvalidTspan', 'TSPAN must have at least three increasing times.'); end
    if m > 0 && x(1) < 0, error('MATLAB:pdepe:InvalidXmesh', 'With M > 0 the interval must not reach below zero.'); end
    pde = optfun_(pde); ic = optfun_(ic); bc = optfun_(bc); u = reshape(double(ic(x(1), varargin{:})), [], 1); p = numel(u); u(:, n) = 0; for i = 2:n, u(:, i) = ic(x(i), varargin{:}); end
    mid = (x(1:end-1) + x(2:end)) / 2; e = [x(1), mid, x(end)]; v = diff(e .^ (m + 1)) / (m + 1); w = e .^ m; g = struct('n', n, 'p', p, 'x', x, 'mid', mid, 'h', diff(x), 'v', v, 'w', w, 'centre', m > 0 && x(1) == 0);
    if ~g.centre, [~, q, ~, ~] = bc(x(1), u(:, 1), x(n), u(:, n), t(1), varargin{:}); u(:, 1) = pdefix_(@(v) pdeside_(bc, x, v, u(:, n), t(1), varargin, 1), u(:, 1), q(:) .* ones(p, 1) == 0); end
    [~, ~, ~, q] = bc(x(1), u(:, 1), x(n), u(:, n), t(1), varargin{:}); u(:, n) = pdefix_(@(v) pdeside_(bc, x, u(:, 1), v, t(1), varargin, 3), u(:, n), q(:) .* ones(p, 1) == 0);
    [~, M] = pderate_(t(1), u(:), g, pde, bc, varargin); r = kron(spdiags(ones(n, 3), -1:1, n, n), ones(p)); q = odeset(o, 'Mass', spdiags(double(M(:)), 0, n * p, n * p), 'JPattern', r);
    [tsol, y] = ode15s(@(t, y) pderate_(t, y, g, pde, bc, varargin), t, u(:), q); sol = permute(reshape(y.', p, n, []), [3 2 1]);
end
function r = pdeside_(bc, x, a, b, t, extra, k), o = cell(1, 4); [o{:}] = bc(x(1), a, x(end), b, t, extra{:}); r = reshape(o{k}, [], 1); end
function u = pdefix_(f, u, k)
    % Values that meet the conditions without a flux, so that the start is consistent
    if ~any(k), return, end
    for it = 1:10
        r = f(u); r = r(k); if norm(r) <= 1e-13 * max(1, norm(u)), return, end
        i = find(k); J = zeros(numel(i)); for j = 1:numel(i), h = 1e-7 * max(1, abs(u(i(j)))); v = u; v(i(j)) = v(i(j)) + h; q = f(v); J(:, j) = (q(k) - r) / h; end
        if rcond(J) < 1e-14, return, end, u(k) = u(k) - J \ r;
    end
end
function [r, M] = pderate_(t, y, g, pde, bc, extra)
    n = g.n; p = g.p; u = reshape(y, p, n); F = zeros(p, n + 1); d = diff(u, 1, 2) ./ g.h; a = (u(:, 1:n-1) + u(:, 2:n)) / 2; r = zeros(p, n); M = true(p, n);
    for i = 1:n-1, [~, f, ~] = pde(g.mid(i), t, a(:, i), d(:, i), extra{:}); F(:, i+1) = f; end
    [pl, ql, pr, qr] = bc(g.x(1), u(:, 1), g.x(n), u(:, n), t, extra{:}); pl = pl(:); ql = ql(:) .* ones(p, 1); pr = pr(:); qr = qr(:) .* ones(p, 1); L = ql ~= 0; R = qr ~= 0; F(L, 1) = -pl(L) ./ ql(L); F(R, n+1) = -pr(R) ./ qr(R); if g.centre, L(:) = true; F(:, 1) = 0; end
    s = [d(:, 1), (d(:, 1:n-2) .* g.h(2:n-1) + d(:, 2:n-1) .* g.h(1:n-2)) ./ (g.h(1:n-2) + g.h(2:n-1)), d(:, n-1)];
    for i = 1:n, [c, ~, b] = pde(g.x(i), t, u(:, i), s(:, i), extra{:}); c = c(:) .* ones(p, 1); q = (g.w(i+1) * F(:, i+1) - g.w(i) * F(:, i)) / g.v(i) + b(:); k = c ~= 0; q(k) = q(k) ./ c(k); r(:, i) = q; M(:, i) = k; end
    r(~L, 1) = pl(~L); M(~L, 1) = false; r(~R, n) = pr(~R); M(~R, n) = false; r = r(:);
end
function [u, d] = pdeval(m, x, ui, xq), pp = spline(x, ui); u = ppval(pp, xq); d = ppval(fnder(pp), xq); end
