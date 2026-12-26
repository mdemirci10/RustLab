% System identification: polynomial models by prediction errors, transfer functions and state-space models.

function [y, u, ts] = idsplit_(z, who)
    if isa(z, 'iddata'), y = z.OutputData; u = z.InputData; ts = z.Ts;
    elseif isnumeric(z) && ~isempty(z), if isrow(z), z = z(:); end, y = double(z(:, 1)); u = double(z(:, 2:end)); ts = 1;
    else, error('Ident:estimation:data', '%s needs data from iddata or a matrix [y u].', who);
    end
    if isempty(y), error('Ident:estimation:data', '%s needs measured outputs.', who); end
    if any(~isfinite([y(:); u(:)])) || ~isreal(y) || ~isreal(u), error('Ident:estimation:finite', 'The data must be real and finite.'); end
end
function idorder_(v, n, what)
    if ~isnumeric(v) || numel(v) ~= n || any(v(:) < 0 | v(:) ~= round(v(:))), error('Ident:estimation:orders', 'The orders must be %s, all nonnegative whole numbers.', what); end
end
function s = zpoly_(p)
    s = ''; p = p(:).'; d = 0:numel(p) - 1; t = find(p);
    for k = t
        c = sprintf('%.4g', abs(p(k))); if d(k), if abs(p(k)) == 1, c = ''; else, c = [c ' ']; end, c = sprintf('%sz^-%d', c, d(k)); end
        if isempty(s), if p(k) < 0, s = ['-' c]; else, s = c; end, elseif p(k) < 0, s = [s ' - ' c]; else, s = [s ' + ' c]; end
    end
    if isempty(s), s = '0'; end
end
function idfitline_(m)
    if isfield(m.Report, 'Fit'), f = m.Report.Fit; fprintf('Estimated using %s\nFit to estimation data: %.4g%%\nFPE: %.4g, MSE: %.4g\n', m.Report.Method, f.FitPercent(1), f.FPE, f.MSE); end
end
function p = idparams_(m)
    switch class(m)
        case 'idpoly', b = idcell_(m, 'B'); f = idcell_(m, 'F'); for k = 1:numel(b), b{k} = b{k}(find(b{k}, 1):end).'; f{k} = f{k}(2:end).'; end
            p = [m.A(2:end).'; vertcat(b{:}); m.C(2:end).'; m.D(2:end).'; vertcat(f{:})];
        case 'idtf', p = [m.Numerator(:); m.Denominator(2:end).'];
        otherwise, p = [m.A(:); m.B(:); m.C(:); m.D(:); m.K(:)];
    end
end
function v = idcell_(m, n), v = builtin('subsref', m, substruct('.', n)); end
function m = idreport_(m, method, y, yp, e, d)
    % Fit, final prediction error and information criteria of the errors e with d parameters.
    N = size(e, 1); ny = size(e, 2); S = e' * e / N; V = det(S); q = N * log(max(V, realmin)) + N * (ny * log(2 * pi) + ny); f = 100 * (1 - sqrt(sum((y - yp) .^ 2)) ./ sqrt(sum((y - mean(y)) .^ 2)));
    fit = struct('FitPercent', f.', 'LossFcn', V, 'MSE', trace(S), 'FPE', V * (1 + d / N) / (1 - d / N), 'AIC', q + 2 * d, 'AICc', q + 2 * d + 2 * d * (d + 1) / max(N - d - 1, 1), 'nAIC', log(max(V, realmin)) + 2 * d / N, 'BIC', q + d * log(N));
    m.Report = struct('Method', method, 'Fit', fit, 'DataUsed', struct('Length', N, 'Ts', m.Ts)); m.NoiseVariance = e' * e / max(N - d, 1);
end
function varargout = fpe(varargin), for k = 1:nargin, varargout{k} = idcrit_(varargin{k}, 'FPE'); end, end
function varargout = aic(varargin)
    n = 'nAIC'; if nargin > 1 && ~isobject(varargin{end}), n = char(varargin{end}); varargin(end) = []; end
    i = find(strcmpi(n, {'nAIC', 'aic', 'AICc', 'BIC'})); if isempty(i), error('Ident:analysis:aic', 'The measure must be nAIC, aic, AICc or BIC.'); end, all = {'nAIC', 'AIC', 'AICc', 'BIC'};
    for k = 1:numel(varargin), varargout{k} = idcrit_(varargin{k}, all{i}); end
end
function v = idcrit_(m, n)
    if ~isa(m, 'idmodel') || ~isfield(m.Report, 'Fit'), error('Ident:analysis:estimated', 'The model must be estimated from data.'); end, v = m.Report.Fit.(n);
end
function s = idlag_(x, k), s = [zeros(min(k, size(x, 1)), size(x, 2)); x(1:max(end - k, 0), :)]; end

% --- polynomial models ---
function m = arx(z, varargin)
    % arx(z, [na nb nk]): least squares
    [y, u, ts] = idsplit_(z, 'arx'); nu = size(u, 2); if size(y, 2) > 1, error('Ident:estimation:mimo', 'arx supports one output; use n4sid or ssest for several.'); end
    if isempty(varargin), error('MATLAB:minrhs', 'Not enough input arguments.'); end
    o = varargin{1}; idorder_(o, 1 + 2 * nu, sprintf('[na nb nk] with %d values', 1 + 2 * nu)); [a, b, C, n0, e, yp] = arxls_(y, u, o(1), o(2:1+nu), o(2+nu:end));
    m = idpoly(a, b, 1, 1, [], 1, ts); y = y(n0+1:end); m = idreport_(m, 'ARX', y, yp, e, sum(o(1:1+nu))); m.Covariance = m.NoiseVariance * C;
end
function m = ar(y, n, varargin), if isa(y, 'iddata'), y = y.OutputData; end, m = arx(y(:), n); end
function [a, b, C, n0, e, yp] = arxls_(y, u, na, nb, nk)
    N = numel(y); n0 = max([na, nb + nk - 1, 0]); X = zeros(N, 0);
    for k = 1:na, X = [X, -idlag_(y, k)]; end
    for i = 1:numel(nb), for k = 0:nb(i) - 1, X = [X, idlag_(u(:, i), nk(i) + k)]; end, end
    if N - n0 <= size(X, 2), error('Ident:estimation:short', 'There are too few samples for this order.'); end
    X = X(n0+1:end, :); y = y(n0+1:end); if isempty(X), t = zeros(0, 1); C = []; else, [Q, R] = qr(X, 0); if rcond(R) < 1e-14, t = pinv(X) * y; C = pinv(X' * X); else, t = R \ (Q' * y); C = inv(R); C = C * C'; end, end
    yp = X * t; e = y - yp; a = [1, t(1:na).']; t = t(na+1:end); b = cell(1, numel(nb)); for i = 1:numel(nb), b{i} = [zeros(1, nk(i)), t(1:nb(i)).']; t = t(nb(i)+1:end); end
end
function m = oe(z, o, varargin)
    n = size(idinputs_(z), 2); idorder_(o, 3 * n, sprintf('[nb nf nk] with %d values', 3 * n)); m = pem_(z, 'OE', 0, o(1:n), 0, 0, o(n+1:2*n), o(2*n+1:end));
end
function m = armax(z, o, varargin)
    n = size(idinputs_(z), 2); idorder_(o, 2 + 2 * n, sprintf('[na nb nc nk] with %d values', 2 + 2 * n)); m = pem_(z, 'ARMAX', o(1), o(2:1+n), o(2+n), 0, zeros(1, n), o(3+n:end));
end
function m = bj(z, o, varargin)
    n = size(idinputs_(z), 2); idorder_(o, 2 + 3 * n, sprintf('[nb nc nd nf nk] with %d values', 2 + 3 * n)); m = pem_(z, 'BJ', 0, o(1:n), o(n+1), o(n+2), o(n+3:2*n+2), o(2*n+3:end));
end
function m = polyest(z, o, varargin)
    n = size(idinputs_(z), 2); idorder_(o, 3 + 3 * n, sprintf('[na nb nc nd nf nk] with %d values', 3 + 3 * n)); m = pem_(z, 'polynomial models', o(1), o(2:1+n), o(2+n), o(3+n), o(4+n:3+2*n), o(4+2*n:end));
end
function u = idinputs_(z), [~, u] = idsplit_(z, 'The estimation'); end
function m = pem_(z, name, na, nb, nc, nd, nf, nk)
    [y, u, ts] = idsplit_(z, name); if size(y, 2) > 1, error('Ident:estimation:mimo', '%s supports one output; use n4sid or ssest for several.', name); end
    np = na + sum(nb) + nc + nd + sum(nf); N = numel(y); if N <= 2 * np + 5, error('Ident:estimation:short', 'There are too few samples for this order.'); end
    s = struct('na', na, 'nb', nb, 'nc', nc, 'nd', nd, 'nf', nf, 'nk', nk); nu = size(u, 2); top = min(floor(N / (4 * (nu + 1))), max(20, 3 * max([na, nf, nc, nd])));
    % Start: B and F by repeated filtering (Steiglitz and McBride), the noise from a long autoregression.
    f = repmat({1}, 1, nu); b = f; a = 1; best = Inf;
    if any(nf)
        g = f;
        for it = 1:20
            yf = filter(1, stable_(g{1}), y); uf = u; for i = 1:nu, uf(:, i) = filter(1, stable_(g{min(i, end)}), u(:, i)); end
            if nu == 1, [q, c] = arxls_(yf, uf, nf, nb, nk); g = {stable_(q)}; else, [q, c] = arxls_(yf, uf, max(nf), nb, nk); g = repmat({stable_(q)}, 1, nu); end
            v = y; for i = 1:nu, v = v - filter(c{i}, g{i}, u(:, i)); end
            if ~(norm(v) < best * (1 - 1e-10)), if it > 3, break, end, else, best = norm(v); b = c; f = g; end
        end
        for i = 1:nu, t = roots(f{i}); if numel(t) > nf(i), [~, j] = sort(abs(t), 'descend'); t = t(j(1:nf(i))); f{i} = real(poly(t)); end, f{i} = [f{i}, zeros(1, nf(i) + 1 - numel(f{i}))]; end
        v = y; for i = 1:nu, v = v - filter(b{i}, f{i}, u(:, i)); end
        c = 1; d = 1; if nc + nd, [~, ~, ~, n0, e] = arxls_(v, zeros(N, 0), top, [], []); e = [zeros(n0, 1); e]; [d, c] = arxls_(v, e, nd, nc, 1); c = c{1}; c = [1, c(2:end)]; end
    elseif nc + nd
        [~, ~, ~, n0, e] = arxls_(y, u, top, top * ones(1, nu), nk); e = [zeros(n0, 1); e]; [a, b] = arxls_(y, [u, e], na, [nb, nc], [nk, 1]); c = [1, b{end}(2:end)]; b = b(1:nu); d = 1;
        if nd, v = filter(a, 1, y); for i = 1:nu, v = v - filter(b{i}, 1, u(:, i)); end, [d, c] = arxls_(v, e, nd, nc, 1); c = [1, c{1}(2:end)]; end
    else, [a, b] = arxls_(y, u, na, nb, nk); c = 1; d = 1;
    end
    c = stable_(c); c = [c, zeros(1, nc + 1 - numel(c))]; p = a(2:end).'; for i = 1:nu, p = [p; b{i}(nk(i)+1:end).']; end, p = [p; c(2:end).'; d(2:end).']; for i = 1:nu, p = [p; f{i}(2:end).']; end
    [p, e, J] = gnfit_(@(p) pemerr_(p, s, y, u), p);
    [a, b, c, d, f] = pemparts_(p, s); if ~nu, b = []; f = []; end
    m = idpoly(a, b, c, d, f, 1, ts); m = idreport_(m, name, y, y - e, e, np); m.Covariance = m.NoiseVariance * pinv(J' * J);
end
function p = stable_(p)
    r = roots(p); k = abs(r) >= 1; if any(k), r(k) = 0.98 * r(k) ./ abs(r(k)) .^ 2; q = real(poly(r)); p = [q, zeros(1, numel(p) - numel(q))]; end
end
function [a, b, c, d, f] = pemparts_(p, s)
    p = p(:).'; a = [1, p(1:s.na)]; p(1:s.na) = []; nu = numel(s.nb); b = cell(1, nu); f = b;
    for i = 1:nu, b{i} = [zeros(1, s.nk(i)), p(1:s.nb(i))]; p(1:s.nb(i)) = []; end
    c = [1, p(1:s.nc)]; p(1:s.nc) = []; d = [1, p(1:s.nd)]; p(1:s.nd) = []; for i = 1:nu, f{i} = [1, p(1:s.nf(i))]; p(1:s.nf(i)) = []; end
end
function [e, J] = pemerr_(p, s, y, u)
    % One-step errors e = D/C (A y - sum B/F u) and their derivatives
    [a, b, c, d, f] = pemparts_(p, s); J = []; e = Inf; if any(abs(roots(c)) >= 1), return, end
    nu = numel(b); x = u; for i = 1:nu, if any(abs(roots(f{i})) >= 1.0001), return, end, x(:, i) = filter(b{i}, f{i}, u(:, i)); end
    v = filter(a, 1, y) - sum(x, 2); e = filter(d, c, v); if nargout < 2, return, end
    g = filter(d, c, y); for k = 1:s.na, J = [J, idlag_(g, k)]; end
    for i = 1:nu, g = filter(d, conv(c, f{i}), u(:, i)); for k = 0:s.nb(i) - 1, J = [J, -idlag_(g, s.nk(i) + k)]; end, end
    g = filter(1, c, e); for k = 1:s.nc, J = [J, -idlag_(g, k)]; end
    g = filter(1, c, v); for k = 1:s.nd, J = [J, idlag_(g, k)]; end
    for i = 1:nu, g = filter(d, conv(c, f{i}), x(:, i)); for k = 1:s.nf(i), J = [J, idlag_(g, k)]; end, end
end
function [p, e, J] = gnfit_(fun, p, most)
    % Least squares by Levenberg and Marquardt; fun gives [errors, derivatives], Inf where the model is not allowed.
    if nargin < 3, most = 60; end
    [e, J] = fun(p); if any(~isfinite(e(:))), error('Ident:estimation:start', 'No stable start was found for this order.'); end
    V = e(:)' * e(:); l = 1e-4;
    for it = 1:most
        w = sqrt(sum(J .^ 2)).'; w(w == 0) = 1; Js = J ./ w.'; H = Js' * Js; g = Js' * e(:); ok = false;
        for t = 1:12
            q = p - ((H + l * eye(numel(p))) \ g) ./ w; e1 = fun(q); V1 = e1(:)' * e1(:);
            if V1 < V, ok = true; break, end, l = l * 6;
        end
        if ~ok, break, end
        done = V - V1 <= 1e-10 * V; p = q; V = V1; l = max(l / 10, 1e-12); [e, J] = fun(p); if done || V < 1e-28 * numel(e), break, end
    end
end
function J = numjac_(f, p, e)
    J = zeros(numel(e), numel(p)); h = 1e-6 * max(abs(p), 1e-2 * max(abs(p)) + 1e-8);
    for k = 1:numel(p), q = p; q(k) = q(k) + h(k); a = f(q); if ~isfinite(a(1)), h(k) = -h(k); q(k) = p(k) + h(k); a = f(q); end, J(:, k) = (a(:) - e(:)) / h(k); end
end

% --- transfer functions ---
function m = tfest(z, np, nz, delay, varargin)
    % Continuous transfer function by output errors, for an input held between samples
    if nargin < 2, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    [y, u, ts] = idsplit_(z, 'tfest'); if size(y, 2) > 1 || size(u, 2) ~= 1, error('Ident:estimation:mimo', 'tfest supports one input and one output; use ssest for several.'); end
    if nargin < 3 || isempty(nz), nz = np - 1; end
    if nargin < 4 || isempty(delay) || ischar(delay), if nargin > 3 && ischar(delay), varargin = [{delay}, varargin]; end, delay = 0; end
    idorder_([np nz], 2, 'np and nz'); if nz > np || np < 1, error('Ident:estimation:tf', 'The number of poles must be positive and not less than the number of zeros.'); end
    for k = 1:2:numel(varargin) - 1, if strcmpi(varargin{k}, 'Ts') && varargin{k+1} ~= 0, m = oe(z, [nz + 1, np, np - nz]); [n, d] = tfdata(m, 'v'); q = idtf(n, d, m.Ts); q.Report = m.Report; q.NoiseVariance = m.NoiseVariance; m = q; return, end, end
    if ~isscalar(delay) || isnan(delay) || delay < 0, error('Ident:estimation:delay', 'The delay must be a known nonnegative number; it is not estimated.'); end
    N = numel(y); lag = delay / ts; ud = u; if lag > 0, k = floor(lag); r = lag - k; ud = idlag_(u, k); if r > 1e-9, error('Ident:estimation:delay', 'The delay must be a multiple of the sample time.'); end, end
    if N <= 2 * (np + nz + 1), error('Ident:estimation:short', 'There are too few samples for this order.'); end
    best = Inf;
    for w = logspace(log10(4 * pi / (N * ts)), log10(0.8 * pi / ts), 7)
        % The time is measured in units of 1/w; first linear fits with filtered signals, then output errors.
        h = ts * w; [~, d] = butter(np, 1, 's'); p = []; V = Inf;
        for it = 1:15
            [xu, au] = svf_(d, ud, h, false); xy = svf_(d, y, h, true); X = xu(:, 1:min(nz + 1, np)); yd = y - xy * d(end:-1:2).';
            if nz == np, X = [X, ud]; end
            t = [X, -xy] \ yd; q = t(size(X, 2)+1:end); d1 = [1, q(end:-1:1).']; if any(~isfinite(d1)), break, end
            r = roots(d1); r(real(r) > 0) = -r(real(r) > 0); r(abs(real(r)) < 1e-6) = -1e-3; r = r .* min(1, 3 * pi / h ./ abs(r)); d1 = real(poly(r));
            p1 = [t(1:size(X, 2)); d1(end:-1:2).']; e = tferr_(p1, y, ud, h, np, nz); V1 = e' * e; if V1 < V, V = V1; p = p1; end
            if norm(d1 - d) < 1e-8 * norm(d), break, end, d = d1;
        end
        if isempty(p) || ~isfinite(V), continue, end
        [p, e, J] = gnfit_(@(p) tferr_(p, y, ud, h, np, nz), p, 40); V = e' * e;
        if V < best * (1 - 1e-9), best = V; B = {p, e, J, w}; end
        if best < 1e-20 * (y' * y), break, end
    end
    if ~isfinite(best), error('Ident:estimation:start', 'No stable start was found for this order.'); end
    [p, e, J, w] = B{:}; k = min(nz + 1, np); d = [1, p(end:-1:end-np+1).']; n = p(k:-1:1).'; if nz == np, n = ltisum_(n, p(k + 1) * d); end
    s = w .^ (0:np); d = d .* s; n = n .* w .^ (np - (numel(n)-1:-1:0)); m = idtf(n, d, 0); m.IODelay = delay; m = idreport_(m, 'TFEST', y, y - e, e, np + nz + 1);
end
function [x, a] = svf_(d, u, h, linear)
    % The signals s^k/d(s) u, k = 0..n-1, for u held or joined by straight lines
    n = numel(d) - 1; a = [zeros(n - 1, 1), eye(n - 1); -d(end:-1:2)]; b = [zeros(n - 1, 1); 1];
    if linear
        e = expm([a, b, zeros(n, 1); zeros(1, n + 1), 1; zeros(1, n + 2)] * h); f = e(1:n, 1:n); g1 = e(1:n, n+1); g2 = e(1:n, n+2) / h;
        [~, x] = ssfilt_(f, [g1 - g2, g2], zeros(1, n), [0 0], [u, [u(2:end); u(end)]]);
    else, e = expm([a, b; zeros(1, n + 1)] * h); [~, x] = ssfilt_(e(1:n, 1:n), e(1:n, n+1), zeros(1, n), 0, u);
    end
end
function [e, J] = tferr_(p, y, u, h, n, nz)
    % x: s^k/d u; the derivatives by the denominator are s^k/d of the model output
    k = min(nz + 1, n); d = p(end-n+1:end).'; c = [p(1:k).', zeros(1, n - k)]; q = 0; if nz == n, q = p(k + 1); end, J = []; e = Inf;
    r = roots([1, d(end:-1:1)]); if any(real(r) > 0) || any(abs(r) * h > 50), return, end
    a = [zeros(n - 1, 1), eye(n - 1); -d]; b = [zeros(n - 1, 1); 1];
    if nargout < 2, E = expm([a, b; zeros(1, n + 1)] * h); e = y - ssfilt_(E(1:n, 1:n), E(1:n, n+1), c, q, u); return, end
    A = [a, zeros(n); b * c, a]; E = expm([A, [b; zeros(n, 1)]; zeros(1, 2 * n + 1)] * h); [~, x] = ssfilt_(E(1:end-1, 1:end-1), E(1:end-1, end), zeros(1, 2 * n), 0, u);
    e = y - x(:, 1:n) * c.' - q * u; J = -x(:, 1:k); if nz == n, J = [J, -u]; end, J = [J, x(:, n+1:end)];
end

% --- state-space models ---
function [m, x0] = n4sid(z, nx, varargin)
    % Subspace method: past data projected on the future outputs
    [y, u, ts] = idsplit_(z, 'n4sid'); if nargin < 2 || isempty(nx) || ischar(nx), nx = 1:10; end
    o = idoptions_(varargin); m = subspace_(y, u, ts, nx, o); x0 = m.X0; m = idfinish_(m, y, u, 'N4SID'); if o.ts == 0, m = idcont_(m); end
end
function m = ssest(z, nx, varargin)
    % n4sid, then prediction errors made small; continuous unless 'Ts' is given
    [y, u, ts] = idsplit_(z, 'ssest'); if nargin < 2 || isempty(nx) || ischar(nx), nx = 1:10; end
    o = idoptions_([{'Ts', 0}, varargin]); m = subspace_(y, u, ts, nx, o); n = size(m.A, 1); [p, ny] = deal(size(u, 2), size(y, 2)); D = o.feedthrough && p;
    t = [m.A(:); m.B(:); m.C(:); m.K(:); m.X0]; if D, t = [t; m.D(:)]; end
    f = @(t) sserr_(t, y, u, n, D); g = @(t) ssjac_(f, t); [t, e] = gnfit_(g, t, 20); [a, b, c, d, k, x0] = ssparts_(t, n, p, ny, D);
    r = idss(a, b, c, d, k, x0, ts); m = idfinish_(r, y, u, 'SSEST'); if o.ts == 0, m = idcont_(m); end
end
function [e, J] = ssjac_(f, t), e = f(t); J = []; if nargout > 1, J = numjac_(f, t, e); end, end
function o = idoptions_(v)
    o = struct('ts', -1, 'feedthrough', false, 'disturbancemodel', 'estimate', 'form', 'free'); v = v(~cellfun(@isstruct, v)); o = testopts_(o, v);
end
function m = subspace_(y, u, ts, nx, o)
    [N, p] = size(y); q = size(u, 2); if any(nx < 1 | nx ~= round(nx)), error('Ident:estimation:orders', 'The order must be a positive whole number.'); end
    nx = nx(nx <= max(1, floor(N / (6 * (p + q))))); if isempty(nx), error('Ident:estimation:short', 'There are too few samples for this order.'); end
    top = max(nx); i = max(ceil(top / p) + 2, min(15, floor(N / (4 * (p + q) + 2)))); j = N - 2 * i + 1; if j < 2 * i * (p + q), error('Ident:estimation:short', 'There are too few samples for this order.'); end
    H = @(s, a) reshape(permute(reshape(s((1:j).' + (a:a+i-1), :), j, i, []), [1 3 2]), j, []);
    U = H(u, i); W = [H(u, 0), H(y, 0)]; Y = H(y, i); if q == 0, U = zeros(j, 0); W = H(y, 0); end
    [~, R] = qr([U, W, Y] / sqrt(j), 0); a = size(U, 2); b = a + size(W, 2); [P, S] = svd(R(a+1:b, b+1:end).'); s = diag(S);
    if numel(nx) > 1, r = s(1:min(top + 1, end)) + 1e-9 * s(1); [~, k] = max(log(r(1:end-1) ./ r(2:end)) .* ismember(1:numel(r) - 1, nx).' - 1e9 * ~ismember(1:numel(r) - 1, nx).'); nx = k; end
    n = nx; O = P(:, 1:n) .* sqrt(max(s(1:n), 1e-12 * s(1))).'; C = O(1:p, :); A = O(1:end-p, :) \ O(p+1:end, :);
    e = max(abs(eig(A))); if e > 1.0001, [V, E] = eig(A); E = diag(E); k = abs(E) > 1; E(k) = 1 ./ conj(E(k)); A = real(V * diag(E) / V); end
    % B, D and the first state from the outputs, which depend linearly on them.
    D = o.feedthrough && q; X = zeros(N * p, n * q + n + p * q * D); r = 0;
    for v = 1:q, for k = 1:n, r = r + 1; g = zeros(n, 1); g(k) = 1; X(:, r) = reshape(ssfilt_(A, g, C, zeros(p, 1), u(:, v)), [], 1); end, end
    for k = 1:n, r = r + 1; g = zeros(n, 1); g(k) = 1; X(:, r) = reshape(ssfilt_(A, zeros(n, 1), C, zeros(p, 1), zeros(N, 1), g), [], 1); end
    if D, for v = 1:q, for k = 1:p, r = r + 1; g = zeros(N, p); g(:, k) = u(:, v); X(:, r) = g(:); end, end, end
    t = pinv(X) * y(:); B = reshape(t(1:n*q), n, q); x0 = t(n*q+1:n*q+n); d = zeros(p, q); if D, d = reshape(t(n*q+n+1:end), p, q); end
    K = zeros(n, p); v = y - ssim_(A, B, C, d, u, x0); if ~strcmpi(o.disturbancemodel, 'none'), K = noisegain_(A, C, v); end
    m = idss(A, B, C, d, K, x0, ts);
end
function y = ssim_(A, B, C, D, u, x0), if size(u, 2) == 0, u = zeros(size(u, 1), 1); B = zeros(size(A, 1), 1); D = zeros(size(C, 1), 1); end, y = ssfilt_(A, B, C, D, u, x0); end
function K = noisegain_(A, C, v)
    % Gain of the innovations from the covariances of the noise
    [N, p] = size(v); n = size(A, 1); K = zeros(n, p); if norm(v) < 1e-9 * sqrt(N), return, end
    L0 = v' * v / N; O = []; L = []; M = C; for k = 1:max(2 * n, 10), O = [O; M]; M = M * A; L = [L; v(k+1:end, :)' * v(1:end-k, :) / N]; end
    G = pinv(O, 1e-6) * L; P = zeros(n);
    for k = 1:2000
        S = L0 - C * P * C'; if min(real(eig((S + S') / 2))) <= 1e-8 * norm(L0), return, end
        T = (G - A * P * C'); Q = A * P * A' + T / S * T'; d = norm(Q - P); P = (Q + Q') / 2; if ~isfinite(d), return, end, if d < 1e-10 * norm(P), break, end
    end
    K1 = (G - A * P * C') / (L0 - C * P * C'); if max(abs(eig(A - K1 * C))) < 1, K = K1; end
end
function [a, b, c, d, k, x0] = ssparts_(t, n, q, p, D)
    i = 0; s = {[n n], [n q], [p n], [n p], [n 1], [p q] * D}; r = cell(1, 6); for j = 1:6, m = prod(s{j}); r{j} = reshape(t(i+1:i+m), s{j}); i = i + m; end, [a, b, c, k, x0, d] = r{:}; if ~D, d = zeros(p, q); end
end
function e = sserr_(t, y, u, n, D)
    [a, b, c, d, k, x0] = ssparts_(t, n, size(u, 2), size(y, 2), D); f = a - k * c; if max(abs(eig(f))) > 1, e = Inf; return, end
    e = y - ssfilt_(f, [b - k * d, k], c, [d, zeros(size(y, 2))], [u, y], x0); e = e(:);
end
function m = idfinish_(m, y, u, name)
    t = [m.A(:); m.B(:); m.C(:); m.K(:); m.X0; m.D(:)]; e = sserr_(t, y, u, size(m.A, 1), true); if any(~isfinite(e)), m.K = 0 * m.K; e = y - ssim_(m.A, m.B, m.C, m.D, u, m.X0); end, e = reshape(e, size(y)); [n, p] = size(m.B); q = size(m.C, 1);
    m = idreport_(m, name, y, y - e, e, n * (p + 2 * q) + p * q * any(m.D(:)));
end
function m = idcont_(m)
    n = size(m.A, 1); q = size(m.B, 2); p = size(m.C, 1);
    try, g = d2c(ss(m.A, [m.B, m.K], m.C, [m.D, zeros(p)], m.Ts)); catch, error('Ident:estimation:continuous', 'The estimated model has no continuous form of the same order; ask for a discrete model with ''Ts'', %g.', m.Ts); end
    m.A = g.A; m.B = g.B(:, 1:q); m.K = g.B(:, q+1:end); m.Ts = 0;
end

% --- use of the models ---
function [A, B, C, D, K, x0] = iddisc_(m, ts)
    % Innovation form at the sample time ts
    x0 = []; if isa(m, 'idss'), A = m.A; B = m.B; C = m.C; D = m.D; K = m.K; x0 = m.X0; q = size(B, 2); if m.Ts == 0, g = c2d(ss(A, [B, K], C, [D, zeros(size(C, 1))]), ts); A = g.A; K = g.B(:, q+1:end); B = g.B(:, 1:q); end, return, end
    g = m; if isa(g, 'idpoly') && isempty(idcell_(g, 'B')), g = ss(zeros(1, 0)); else, g = ss(ltiplain_(ltineed_(m))); if g.Ts == 0 && ~ltistatic_(g), k = g.InputDelay; g.InputDelay = 0; g = c2d(g, ts); g.InputDelay = round(k / ts); end, end
    k = g.InputDelay; if k, q = size(g, 2); z = ss(zeros(q), eye(q), eye(q), zeros(q), g.Ts); g.InputDelay = 0; for i = 1:k, g = g * z; end, end
    [A, B, C, D] = ssdata(g); K = zeros(size(A, 1), size(C, 1)); x0 = zeros(size(A, 1), 1);
end
function r = idsim_(m, u)
    d = isa(u, 'iddata'); ts = m.Ts; if d, z = u; ts = z.Ts; u = z.InputData; if isempty(u), u = z.OutputData; end, end
    if isrow(u), u = u(:); end
    if ts == 0, error('Ident:simulation:Ts', 'Give the input as iddata with its sample time.'); end
    [A, B, C, D] = iddisc_(m, ts); if size(u, 2) ~= size(D, 2), error('Ident:simulation:input', 'The input must have a column for each of the %d inputs.', size(D, 2)); end
    r = ssfilt_(A, B, C, D, double(u)); if d, r = iddata(r, [], ts); end
end
function yp = idpred_(m, y, u, ts, k)
    % What the model expects k steps ahead; Inf is a simulation
    if m.Ts > 0 && abs(m.Ts - ts) > 1e-9 * ts, error('Ident:analysis:Ts', 'The sample times of the model and of the data must agree.'); end
    if size(u, 2) ~= size(m, 2) && ~(isa(m, 'idpoly') && isempty(u)), error('Ident:analysis:inputs', 'The model and the data must have the same number of inputs.'); end
    if isa(m, 'idpoly') && isfinite(k)
        a = m.A; c = m.C; d = m.D; w = 0 * y; b = idcell_(m, 'B'); f = idcell_(m, 'F'); for i = 1:numel(b), w = w + filter(b{i}, conv(a, f{i}), u(:, i)); end
        h = filter(c, conv(d, a), [1, zeros(1, k - 1)]); yp = y - filter(h, 1, filter(conv(d, a), c, y - w)); return
    end
    [A, B, C, D, K, x0] = iddisc_(m, ts); if size(u, 2) == 0, u = zeros(size(y, 1), 1); B = zeros(size(A, 1), 1); D = zeros(size(C, 1), 1); end
    if size(C, 1) ~= size(y, 2), error('Ident:analysis:outputs', 'The model and the data must have the same number of outputs.'); end
    if ~isfinite(k) || ~any(K(:)), yp = ssfilt_(A, B, C, D, u, x0); return, end
    q = size(u, 2); [yp, x] = ssfilt_(A - K * C, [B - K * D, K], C, [D, zeros(size(y, 2))], [u, y], x0);
    if k > 1
        % Carry the state of time t-k+1 over k-1 steps with the known inputs.
        o = ssfilt_(A, B, C, D, u, x0); x = x.'; N = size(y, 1); M = A ^ (k - 1); s = M * x(:, 1:N-k+1); for i = 1:k - 1, s = s + A ^ (k - 1 - i) * B * u(i:N-k+i, :).'; end, yp = [o(1:k-1, :); (C * s).' + u(k:N, :) * D.'];
    end
end
function r = idpredict_(m, z, k, varargin)
    [y, u, ts] = idsplit_(z, 'predict'); if ~isa(z, 'iddata') && m.Ts > 0, ts = m.Ts; end, if nargin < 3, k = 1; end
    if ~isscalar(k) || k < 1 || (isfinite(k) && k ~= round(k)), error('Ident:analysis:horizon', 'The horizon must be a positive whole number or Inf.'); end
    r = idpred_(m, y, u, ts, k); if isa(z, 'iddata'), r = iddata(r, [], ts); end
end
function y = idforecast_(m, z, n, uf)
    [y0, u, ts] = idsplit_(z, 'forecast'); N = size(y0, 1); if nargin < 4, uf = zeros(n, size(u, 2)); end, if isa(uf, 'iddata'), uf = uf.InputData; end
    if size(uf, 1) ~= n || size(uf, 2) ~= size(u, 2), error('Ident:analysis:forecast', 'The future input must have a row for each step.'); end
    y = y0; ut = [u; uf]; for k = 1:n, p = idpred_(m, [y; zeros(1, size(y, 2))], ut(1:N+k, :), ts, 1); y = [y; p(end, :)]; end
    y = y(N+1:end, :); if isa(z, 'iddata'), y = iddata(y, [], ts); end
end
function varargout = compare(z, varargin)
    % compare(data, model, ..., horizon): fit = 100 (1 - |y - yp| / |y - mean(y)|)
    [y, u, ts] = idsplit_(z, 'compare'); k = Inf; use = cellfun(@(m) isa(m, 'lti'), varargin); r = varargin(~use); for i = 1:numel(r), if isnumeric(r{i}) && isscalar(r{i}), k = r{i}; end, end, ms = varargin(use);
    if isempty(ms), error('Ident:analysis:compare', 'compare needs a model.'); end
    Y = {}; F = {}; X = {};
    for i = 1:numel(ms)
        m = ms{i}; if isfinite(k) && isa(m, 'idmodel'), p = idpred_(m, y, u, ts, k); x0 = []; else
            % A simulation from the first state that fits best
            [A, B, C, D] = iddisc_(m, ts); if size(u, 2) ~= size(D, 2) || size(y, 2) ~= size(D, 1), error('Ident:analysis:inputs', 'The model and the data must have the same number of inputs and outputs.'); end
            p = ssfilt_(A, B, C, D, u); n = size(A, 1); x0 = zeros(n, 1);
            if n && n <= 60, O = zeros(numel(y), n); for j = 1:n, g = zeros(n, 1); g(j) = 1; O(:, j) = reshape(ssfilt_(A, zeros(n, 1), C, zeros(size(C, 1), 1), zeros(size(y, 1), 1), g), [], 1); end, if all(isfinite(O(:))), x0 = pinv(O) * (y(:) - p(:)); p = p + reshape(O * x0, size(p)); end, end
        end
        Y{i} = p; F{i} = (100 * (1 - sqrt(sum((y - p) .^ 2)) ./ sqrt(sum((y - mean(y)) .^ 2)))).'; X{i} = x0;
    end
    if nargout == 0
        t = (1:size(y, 1)).' * ts; plot(t, y(:, 1), 'k'); held = ishold; hold on; l = {'Data'}; for i = 1:numel(Y), plot(t, Y{i}(:, 1)); l{end+1} = sprintf('Model %d: %.4g%%', i, F{i}(1)); end, if ~held, hold off, end, legend(l{:}); title('Simulated Response Comparison'); xlabel('Time (seconds)'); ylabel('Amplitude'); return
    end
    if isa(z, 'iddata'), Y = cellfun(@(p) iddata(p, [], ts), Y, 'UniformOutput', false); end
    if isscalar(Y), Y = Y{1}; F = F{1}; X = X{1}; end, varargout = {Y, F, X}; varargout = varargout(1:nargout);
end
function [e, r] = resid(m, z, varargin)
    % One-step errors and their correlations: r(:, 1) of e with itself, then of e with each input, lags 0 to 25
    if ~isa(m, 'lti'), t = m; m = z; z = t; end
    [y, u, ts] = idsplit_(z, 'resid'); E = y - idpred_(m, y, u, ts, 1); M = min(25, size(y, 1) - 1); N = size(y, 1); e0 = E(:, 1); s = @(a, b) arrayfun(@(k) a(k+1:end)' * b(1:end-k) / N, (0:M).'); r = s(e0, e0); R = r / max(r(1), realmin);
    for i = 1:size(u, 2), c = s(e0, u(:, i)); r = [r, c]; R = [R, c / max(sqrt(r(1) * mean(u(:, i) .^ 2)), realmin)]; end
    e = E; if isa(z, 'iddata'), e = iddata(E, u, ts); end
    if nargout == 0
        q = 2.58 / sqrt(N); for i = 1:size(R, 2), subplot(size(R, 2), 1, i); stem(0:M, R(:, i)); yline(q, 'r--'); yline(-q, 'r--'); if i == 1, title('Residual Correlation'); ylabel('e'); else, ylabel(sprintf('u%d', i - 1)); end, end, xlabel('Lag'); clear e r
    end
end
function g = etfe(z, varargin)
    % Quotient of the Fourier transforms
    [y, u, ts] = idsplit_(z, 'etfe'); if size(u, 2) ~= 1 || size(y, 2) ~= 1, error('Ident:estimation:mimo', 'etfe supports one input and one output.'); end
    N = numel(y); k = 2:floor(N / 2) + 1; Y = fft(y); U = fft(u); h = Y(k) ./ U(k); g = frd(h, 2 * pi * (k - 1) / (N * ts), ts);
end
function g = spa(z, M, w)
    % Spectra of the windowed covariances
    [y, u, ts] = idsplit_(z, 'spa'); if size(u, 2) ~= 1 || size(y, 2) ~= 1, error('Ident:estimation:mimo', 'spa supports one input and one output.'); end
    N = numel(y); if nargin < 2 || isempty(M), M = min(ceil(N / 10), 30); end, if nargin < 3, w = (1:128) * pi / 128 / ts; end
    v = 0.5 * (1 + cos(pi * (-M:M).' / M)); E = exp(-1i * w(:) * ts * (-M:M)); g = frd((E * (v .* xcorr(y, u, M))) ./ (E * (v .* xcorr(u, M))), w, ts);
end
function u = idinput(n, kind, band, levels)
    % Test signals: random binary, pseudorandom binary, Gaussian and sums of sines
    if nargin < 2, kind = 'rbs'; end, if nargin < 3 || isempty(band), band = [0 1]; end, if nargin < 4, levels = [-1 1]; end
    N = n(1); m = 1; if numel(n) > 1, m = n(2); end, u = zeros(N, m); lo = levels(1); hi = levels(2);
    for j = 1:m
        switch lower(char(kind))
            case 'rgs', v = randn(N, 1); if band(1) > 0 || band(2) < 1, [b, a] = idband_(band); v = filter(b, a, v); v = v / std(v); end, u(:, j) = (lo + hi) / 2 + v * (hi - lo) / 2;
            case 'rbs', v = randn(N, 1); if band(1) > 0 || band(2) < 1, [b, a] = idband_(band); v = filter(b, a, v); end, u(:, j) = lo + (hi - lo) * (v > 0);
            case 'prbs'
                hold_ = max(1, floor(1 / band(2))); L = ceil(N / hold_); q = min(max(ceil(log2(L + 1)), 3), 18);
                taps = {[], [], [3 2], [4 3], [5 3], [6 5], [7 6], [8 6 5 4], [9 5], [10 7], [11 9], [12 6 4 1], [13 4 3 1], [14 5 3 1], [15 14], [16 15 13 4], [17 14], [18 11]}{q}; s = ones(1, q); if j > 1, s = mod(j * (1:q), 2); s(1) = 1; end
                v = zeros(L, 1); for k = 1:L, v(k) = s(end); s = [mod(sum(s(taps)), 2), s(1:end-1)]; end, v = repelem(v, hold_); u(:, j) = lo + (hi - lo) * v(1:N);
            case 'sine', k = unique(round(linspace(max(1, band(1) * N / 2), max(1, band(2) * N / 2 - 1), 10))); t = (0:N-1).' * 2 * pi / N; v = sum(cos(t * k - pi * (1:numel(k)) .* (0:numel(k) - 1) / numel(k)), 2); u(:, j) = lo + (hi - lo) * (v - min(v)) / (max(v) - min(v));
            otherwise, error('Ident:idinput:type', 'The type must be ''rbs'', ''prbs'', ''rgs'' or ''sine''.');
        end
    end
end
function [b, a] = idband_(w), if w(1) <= 0, [b, a] = butter(4, w(2)); elseif w(2) >= 1, [b, a] = butter(4, w(1), 'high'); else, [b, a] = butter(4, w); end, end
