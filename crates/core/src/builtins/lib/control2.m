% Control systems, second part: frequency response data, connections by name, and optimal and robust design.

% --- frequency response data ---
function g = ltiplain_(g)
    % An identified model as a tf or ss; frequency response data has no such form.
    if isa(g, 'idmodel'), g = plainmodel(g); elseif isa(g, 'frd'), error('Control:ltiobject:frdconvert', 'This needs a tf, zpk or ss model; frequency response data (frd) can only be combined, plotted and evaluated. Fit a model first.'); end
end
function h = frdresp_(g, w)
    % Response at the frequencies w, a page for each.
    if isnumeric(g), h = repmat(double(g), [1 1 numel(w)]); return, end
    if ~isa(g, 'frd'), h = freqresp(g, w); return, end
    if isequal(w, g.Frequency), h = g.ResponseData; return, end
    [m, p] = frdmagphase_(g, w); h = m .* exp(1i * pi / 180 * p);
end
function [m, p] = frdmagphase_(g, w)
    % Between the data, straight lines in the Bode diagram; outside of it, NaN.
    f = g.Frequency; s = size(g); w = w(:); n = numel(w); m = zeros([s n]); p = m;
    for i = 1:s(1)
        for j = 1:s(2)
            h = reshape(g.ResponseData(i, j, :), [], 1); a = abs(h); q = unwrap(angle(h)) * 180 / pi;
            if ~isequal(w, f)
                x = log(max(f, realmin)); v = log(max(w, realmin)); if numel(f) < 2, a = a ./ (w == f); q = q ./ (w == f); else, a = exp(interp1(x, log(max(a, realmin)), v)); q = interp1(x, q, v); end
            end
            m(i, j, :) = a; p(i, j, :) = q;
        end
    end
end
function [w, ts] = frdgrid_(a, b)
    if isa(a, 'frd'), w = a.Frequency; ts = a.Ts; else, w = b.Frequency; ts = b.Ts; end
    if isa(a, 'frd') && isa(b, 'frd') && ~(numel(w) == numel(b.Frequency) && all(abs(w - b.Frequency) <= 1e-10 * w)), error('Control:combination:frdFreq', 'Models with frequency data can only be combined when their frequencies agree.'); end
    if isa(a, 'lti') && isa(b, 'lti') && a.Ts ~= b.Ts && ~(~isa(a, 'frd') && ltistatic_(a)) && ~(~isa(b, 'frd') && ltistatic_(b)), error('Control:combination:SampleTimes', 'Sample times must agree.'); end
end
function c = frdop_(op, a, b, left)
    [w, ts] = frdgrid_(a, b); x = frdresp_(a, w); y = frdresp_(b, w); n = numel(w);
    if op == '/'
        if left, x = pageinv_(x); else, y = pageinv_(y); end
        op = '*';
    end
    sx = size(x(:, :, 1)); sy = size(y(:, :, 1));
    if op == '+'
        if ~isequal(sx, sy) && prod(sx) ~= 1 && prod(sy) ~= 1, error('Control:combination:IOSizeMismatch', 'The I/O dimensions of the models must agree.'); end
        h = x + y;
    elseif prod(sx) == 1 || prod(sy) == 1, h = x .* y;
    else
        if sx(2) ~= sy(1), error('Control:combination:IOSizeMismatch', 'The number of inputs of the first model must equal the number of outputs of the second.'); end
        h = zeros([sx(1), sy(2), n]); for k = 1:n, h(:, :, k) = x(:, :, k) * y(:, :, k); end
    end
    c = frd(reshape(h, [size(h, 1), size(h, 2), n]), w); c.Ts = ts;
end
function x = pageinv_(x)
    if size(x, 1) ~= size(x, 2), error('Control:combination:inverse', 'Only square models have an inverse.'); end
    for k = 1:size(x, 3), x(:, :, k) = inv(x(:, :, k)); end
end
function t = frdfeedback_(g, h, s)
    [w, ts] = frdgrid_(g, h); x = frdresp_(g, w); y = frdresp_(h, w); [p, m, n] = size(x);
    if isequal(size(y(:, :, 1)), [1 1]) && p == m, y = y .* eye(p); end
    if size(y, 1) ~= m || size(y, 2) ~= p, error('Control:combination:IOSizeMismatch', 'The I/O dimensions of the models must agree.'); end
    for k = 1:n, x(:, :, k) = x(:, :, k) / (eye(m) - s * y(:, :, k) * x(:, :, k)); end
    t = frd(x, w); t.Ts = ts;
end

% --- connections by name ---
function s = signames_(n, k, letter)
    % Names of k signals: one name for several becomes name(1), name(2), ...
    if isempty(n), s = arrayfun(@(i) sprintf('#%s%d', letter, i), 1:k, 'UniformOutput', false); return, end
    s = cellstr(n); s = s(:).';
    if numel(s) == 1 && k > 1, s = arrayfun(@(i) sprintf('%s(%d)', s{1}, i), 1:k, 'UniformOutput', false); end
    if numel(s) ~= k, error('Control:ltiobject:names', 'The model has %d signals but %d names.', k, numel(s)); end
end
function g = sumblk(varargin)
    if nargin == 0, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    sizes = varargin(cellfun(@isnumeric, varargin)); forms = varargin(~cellfun(@isnumeric, varargin)); g = [];
    for f = forms
        p = regexp(char(f{1}), '^\s*([^=]+?)\s*=\s*(.+?)\s*$', 'tokens', 'once');
        if isempty(p), error('Control:combination:sumblk1', 'A sum is written as ''e = r - y''.'); end
        t = regexp(p{2}, '([+-]?)\s*([A-Za-z]\w*(?:\([\w:,]*\))?%?)', 'tokens');
        if isempty(t) || ~isempty(regexprep(p{2}, '[+-]?\s*[A-Za-z]\w*(\([\w:,]*\))?%?|\s', '')), error('Control:combination:sumblk1', 'The formula ''%s'' is not a sum of signal names.', char(f{1})); end
        n = 1; if ~isempty(sizes), n = sizes{1}; end
        d = []; in = {};
        for k = 1:numel(t), s = 1 - 2 * strcmp(t{k}{1}, '-'); d = [d, s * eye(n)]; in = [in, signames_(t{k}{2}, n)]; end
        h = ss(d); h.InputName = in; h.OutputName = signames_(p{1}, n);
        if isempty(g), g = h; else, o = [g.OutputName, h.OutputName]; i = [g.InputName, h.InputName]; g = append(g, h); g.InputName = i; g.OutputName = o; end
    end
end
function t = connect(varargin)
    % connect(sys1, ..., sysN, inputs, outputs) by names, or connect(blocks, Q, inputs, outputs) by numbers
    if nargin < 3, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    if isnumeric(varargin{end})
        if nargin ~= 4, error('Control:combination:connect1', 'Connections by number are written connect(blocks, Q, inputs, outputs).'); end
        [g, q, i, o] = varargin{:}; g = ss(ltineed_(g)); s = size(g); M = zeros(s(2), s(1));
        for r = q.'
            for k = reshape(r(2:end), 1, [])
                if k, if abs(k) > s(1) || r(1) < 1 || r(1) > s(2), error('Control:combination:connect2', 'The connections name a signal that does not exist.'); end, M(r(1), abs(k)) = sign(k); end
            end
        end
        if any(i < 1 | i > s(2)) || any(o < 1 | o > s(1)), error('Control:combination:connect2', 'The connections name a signal that does not exist.'); end
        N = eye(s(2)); N = N(:, i); S = eye(s(1)); S = S(o, :); T = zeros(numel(o), numel(i)); t = close_(g, M, N, S, T); return
    end
    n = nargin; while n > 0 && ~isa(varargin{n}, 'lti') && ~isnumeric(varargin{n}), n = n - 1; end
    if nargin - n > 3 || nargin - n < 2, error('Control:combination:connect1', 'Give the names of the inputs and of the outputs after the models.'); end
    in = cellstr(varargin{n+1}); out = cellstr(varargin{n+2}); g = []; u = {}; y = {}; ts = 0;
    if any(cellfun(@(x) isa(x, 'frd'), varargin(1:n))), error('Control:combination:connect3', 'connect does not support frequency response data.'); end
    for k = 1:n
        h = ltineed_(varargin{k}); s = size(h); u = [u, signames_(h.InputName, s(2), sprintf('u%d_', k))]; y = [y, signames_(h.OutputName, s(1), sprintf('y%d_', k))];
        if h.InputDelay, error('Control:combination:Delays', 'Replace delays with rational approximations (pade) first.'); end
        h = ss(h); if isempty(g), g = h; else, g = append(g, h); end
    end
    if numel(unique(y)) < numel(y), error('Control:combination:connect4', 'Two models have an output of the same name.'); end
    in = signals_(in, [u y]); out = signals_(out, [y u in]);
    M = double(strcmp(u(:), y)); N = double(strcmp(u(:), in));
    for k = find(~any(M, 2) & ~any(N, 2)).', if u{k}(1) ~= '#', warning('Control:combination:connect5', 'Nothing is connected to the input "%s".', u{k}); end, end
    for k = 1:numel(in), if ~any(N(:, k)), error('Control:combination:connect6', 'No model has an input named "%s".', in{k}); end, end
    S = zeros(numel(out), numel(y)); T = zeros(numel(out), numel(in));
    for k = 1:numel(out)
        i = find(strcmp(out{k}, y)); j = find(strcmp(out{k}, u), 1); m = find(strcmp(out{k}, in));
        if ~isempty(i), S(k, i) = 1; elseif ~isempty(m), T(k, m) = 1; elseif ~isempty(j), S(k, :) = M(j, :); T(k, :) = N(j, :); else, error('Control:combination:connect6', 'No model has an output named "%s".', out{k}); end
    end
    t = close_(g, M, N, S, T); t.InputName = in; t.OutputName = out;
end
function s = signals_(s, all)
    % A name that stands for a vector signal becomes its elements.
    r = {};
    for n = s(:).'
        if ~any(strcmp(n{1}, all))
            v = unique(all(strncmp(all, [n{1} '('], numel(n{1}) + 1)), 'stable');
            if ~isempty(v), r = [r, v]; continue, end
        end
        r = [r, n];
    end
    s = r;
end
function t = close_(g, M, N, S, T)
    % u = M y + N r, z = S y + T r
    [a, b, c, d] = ssdata(g); e = eye(size(M, 1)) - M * d;
    if rcond(e) < eps, error('Control:combination:algebraicLoop', 'The feedback loop is not well posed (singular algebraic loop).'); end
    x = e \ (M * c); r = e \ N;
    t = ss(a + b * x, b * r, S * (c + d * x), S * d * r + T); t.Ts = g.Ts;
end
function t = lft(p, k, nu, ny)
    % Close the last inputs and outputs of P with K: u = K y.
    p = ss(ltineed_(p)); k = ss(ltineed_(k)); sp = size(p); sk = size(k);
    if nargin < 3, nu = min(sk(1), sp(2)); ny = min(sk(2), sp(1)); end
    if nu > min(sp(2), sk(1)) || ny > min(sp(1), sk(2)), error('Control:combination:IOSizeMismatch', 'The I/O dimensions of the models must agree.'); end
    M = zeros(sp(2) + sk(2), sp(1) + sk(1)); iu = sp(2)-nu+1:sp(2); iy = sp(1)-ny+1:sp(1);
    M(iu, sp(1)+(1:nu)) = eye(nu); M(sp(2)+(1:ny), iy) = eye(ny);
    i = [1:sp(2)-nu, sp(2)+(ny+1:sk(2))]; o = [1:sp(1)-ny, sp(1)+(nu+1:sk(1))]; ts = max(p.Ts, k.Ts); if ~ltistatic_(p) && ~ltistatic_(k) && p.Ts ~= k.Ts, error('Control:combination:SampleTimes', 'Sample times must agree.'); end
    p.Ts = ts; k.Ts = ts; N = eye(size(M, 1)); S = eye(size(M, 2));
    t = close_(append(p, k), M, N(:, i), S(o, :), zeros(numel(o), numel(i)));
end

% --- optimal design ---
function [k, info] = lqg(g, qxu, qwv, qi, varargin)
    % Regulator u = K y; with QI, a servo controller with the inputs [r; y].
    if nargin < 3, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    [a, b, c, d] = ssdata(ltineed_(g)); n = size(a, 1); m = size(b, 2); p = size(c, 1);
    if ~isequal(size(qxu), [n + m, n + m]) || ~isequal(size(qwv), [n + p, n + p]), error('Control:design:lqg1', 'QXU must have %d rows and QWV %d, both square.', n + m, n + p); end
    if nargin > 3 && ~isnumeric(qi), if strcmpi(qi, 'current'), error('Control:design:lqg2', 'Only delayed estimators are supported.'); end, qi = []; elseif nargin < 4, qi = []; end
    x = 1:n; u = n+1:n+m; v = n+1:n+p; Q = qxu(x, x); R = qxu(u, u); N = qxu(x, u); W = qwv(x, x); V = qwv(v, v); C = qwv(x, v);
    if g.Ts == 0, [P, ~, L] = care(a', c', W, V, C); else, [P, ~, L] = dare(a', c', W, V, C); end
    L = L';
    if isempty(qi)
        if g.Ts == 0, F = lqr(a, b, Q, R, N); else, F = dlqr(a, b, Q, R, N); end
        k = reg(g, F, L); info = struct('Kx', F, 'Kw', [], 'L', L);
    else
        if ~isequal(size(qi), [p p]), error('Control:design:lqg3', 'QI must have %d rows and columns.', p); end
        F = lqi(g, blkdiag(Q, qi), R, [N; zeros(p, m)]); fx = F(:, 1:n); fi = F(:, n+1:end); t = g.Ts; h = 1; e = zeros(p); if t, h = abs(t); e = eye(p); end
        % x^ = a x^ + b u + L (y - c x^ - d u), xi' = r - y, u = -fx x^ - fi xi
        f = a - L * c - (b - L * d) * fx; k = ss([f, -(b - L * d) * fi; zeros(p, n), e], [zeros(n, p), L; h * eye(p), -h * eye(p)], -F, zeros(m, 2 * p), t);
        info = struct('Kx', fx, 'Ki', fi, 'L', L);
    end
    info.P = P;
end
function r = lqgreg(kest, k, varargin)
    % The regulator from the estimator of kalman, whose inputs are [u; y]: u = -k x^
    [a, b, c, d] = ssdata(kest); [m, n] = size(k); ny = size(b, 2) - m;
    if size(a, 1) ~= n, error('Control:design:lqgreg', 'The gain must have as many columns as the estimator has states.'); end
    r = ss(a - b(:, 1:m) * k, b(:, m+1:end), -k, zeros(m, ny), kest.Ts);
end
function r = lqgtrack(kest, k, varargin)
    [a, b, c, d] = ssdata(kest); n = size(a, 1); [m, q] = size(k); p = q - n; ny = size(b, 2) - m;
    if p < 1 || p ~= ny, error('Control:design:lqgtrack', 'The gain must have one column for each state and each output, as from lqi.'); end
    t = kest.Ts; h = 1; e = zeros(p); if t, h = abs(t); e = eye(p); end
    r = ss([a - b(:, 1:m) * k(:, 1:n), -b(:, 1:m) * k(:, n+1:end); zeros(p, n), e], [zeros(n, p), b(:, m+1:end); h * eye(p), -h * eye(p)], -k, zeros(m, 2 * p), t);
end
function [a, b1, b2, c1, c2, d11, d12, d21, d22] = plant_(p, ny, nu)
    p = ss(ltineed_(p)); [a, b, c, d] = ssdata(p); [q, m] = size(d);
    if ~isscalar(ny) || ~isscalar(nu) || ny < 1 || nu < 1 || ny >= q || nu >= m, error('Robust:design:sizes', 'The plant must have outputs [z; y] and inputs [w; u] with NMEAS measurements and NCON controls.'); end
    i = 1:m-nu; j = m-nu+1:m; r = 1:q-ny; s = q-ny+1:q;
    b1 = b(:, i); b2 = b(:, j); c1 = c(r, :); c2 = c(s, :); d11 = d(r, i); d12 = d(r, j); d21 = d(s, i); d22 = d(s, j);
    if rank(d12) < nu, error('Robust:design:D12', 'The matrix D12 must have full column rank. Give every control signal a weight in z.'); end
    if rank(d21) < ny, error('Robust:design:D21', 'The matrix D21 must have full row rank. Give every measurement some noise in w.'); end
end
function [k, cl, gam, info] = h2syn(p, ny, nu, varargin)
    if nargin < 3, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    [a, b1, b2, c1, c2, d11, d12, d21, d22] = plant_(p, ny, nu); if p.Ts ~= 0, error('Robust:design:h2discrete', 'h2syn supports continuous plants only.'); end
    [x, ~, f] = care(a, b2, c1' * c1, d12' * d12, c1' * d12); [y, ~, l] = care(a', c2', b1 * b1', d21 * d21', b1 * d21'); f = -f; l = -l';
    k = ss(a + b2 * f + l * c2 + l * d22 * f, -l, f, zeros(nu, ny)); cl = lft(p, k); gam = norm(cl, 2);
    info = struct('X', x, 'Y', y, 'Ku', f, 'Lx', l);
end
function [k, cl, gam, info] = hinfsyn(p, ny, nu, varargin)
    % Two Riccati equations and bisection on gamma (Glover and Doyle's central controller).
    if nargin < 3, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    tol = 0.01; lo = 0; hi = Inf; v = varargin;
    while ~isempty(v)
        if isnumeric(v{1}), r = v{1}; if isscalar(r), hi = r; lo = r; else, lo = min(r); hi = max(r); end, v(1) = [];
        elseif isstruct(v{1}), if isfield(v{1}, 'RelTol'), tol = v{1}.RelTol; end, v(1) = [];
        elseif numel(v) > 1, switch lower(char(v{1})), case {'tolgam', 'reltol'}, tol = v{2}; case 'gmin', lo = v{2}; case 'gmax', hi = v{2}; case {'method', 'display'}, otherwise, error('Robust:design:option', 'Unknown option ''%s''.', char(v{1})); end, v(1:2) = [];
        else, error('Robust:design:option', 'Options must be given as pairs of names and values.');
        end
    end
    p = ss(ltineed_(p)); ts = p.Ts; q = p; if ts, q.Ts = abs(ts); q = d2c(q, 'tustin'); end
    s = struct(); [s.a, s.b1, s.b2, s.c1, s.c2, s.d11, s.d12, s.d21, s.d22] = plant_(q, ny, nu);
    if any(real(eig(s.a)) >= 0)
        o = eye(size(s.a, 1)); e = eig(s.a); e = e(real(e) >= 0);
        for z = e.', if rank([s.a - z * o, s.b2]) < size(o, 1) || rank([s.a - z * o; s.c2]) < size(o, 1), error('Robust:design:stabilizable', 'No controller stabilizes this plant: an unstable mode cannot be controlled or observed.'); end, end
    end
    best = [];
    if isfinite(hi), best = hinfgam_(s, hi, ny, nu); if isempty(best), k = []; cl = []; gam = Inf; info = struct('gamma', Inf); return, end, top = hi;
    else
        top = max(1, 2 * lo); while isempty(best) && top < 1e10, best = hinfgam_(s, top, ny, nu); if isempty(best), lo = top; top = top * 4; end, end
        if isempty(best), error('Robust:design:hinf', 'No controller was found; the plant may have zeros on the imaginary axis from u to z or from w to y.'); end
    end
    for i = 1:100
        if top - lo <= tol * top || top < 1e-8, break, end
        if lo > 0 && top / lo > 4, g = sqrt(lo * top); elseif lo == 0, g = top / 4; else, g = (lo + top) / 2; end
        r = hinfgam_(s, g, ny, nu); if isempty(r), lo = g; else, best = r; top = g; end
    end
    k = best.K; if ts, k = c2d(k, abs(ts), 'tustin'); k.Ts = ts; end
    cl = lft(p, k); gam = norm(cl, Inf); info = struct('gamma', top, 'X', best.X, 'Y', best.Y);
end
function r = hinfgam_(s, g, ny, nu)
    % The central controller for the bound g, or [] when there is none.
    r = []; [q, m] = size(s.d11); n = size(s.a, 1); a = s.a;
    % Turn z and w, scale u and y until D12 = [0; I] and D21 = [0 I].
    [U, S, V] = svd(s.d12); U = U(:, [nu+1:q, 1:nu]); su = V / S(1:nu, 1:nu);
    [W, S, V] = svd(s.d21); V = V(:, [ny+1:m, 1:ny]); sy = S(1:ny, 1:ny) \ W';
    b1 = s.b1 * V; b2 = s.b2 * su; c1 = U' * s.c1; c2 = sy * s.c2; d11 = U' * s.d11 * V; d12 = [zeros(q - nu, nu); eye(nu)]; d21 = [zeros(ny, m - ny), eye(ny)];
    i1 = 1:q-nu; i2 = q-nu+1:q; j1 = 1:m-ny; j2 = m-ny+1:m; dd = d11(i1, j1); de = d11(i1, j2); df = d11(i2, j1); dg = d11(i2, j2);
    if g <= max([norm([dd, de]), norm([dd; df]), 0]), return, end
    b = [b1, b2]; c = [c1; c2]; dr = [d11, d12]; dc = [d11; d21];
    R = dr' * dr - blkdiag(g ^ 2 * eye(m), zeros(nu)); T = dc * dc' - blkdiag(g ^ 2 * eye(q), zeros(ny));
    try
        [X, ~, F] = care(a, b, c1' * c1, R, c1' * dr); [Y, ~, L] = care(a', c', b1 * b1', T, b1 * dc');
    catch
        return
    end
    small = @(z) min(real(eig((z + z') / 2))) < -1e-7 * max(norm(z), 1);
    if small(X) || small(Y) || max(abs(eig(X * Y))) >= g ^ 2 * (1 - 1e-10), return, end
    F = -F; L = -L'; f12 = F(j2, :); f2 = F(m+1:end, :); l12 = L(:, i2); l2 = L(:, q+1:end); G = g ^ 2;
    h11 = -df * dd' * ((G * eye(numel(i1)) - dd * dd') \ de) - dg;
    [h12, e] = chol(eye(nu) - df * ((G * eye(numel(j1)) - dd' * dd) \ df')); if e, return, end, h12 = h12';
    [h21, e] = chol(eye(ny) - de' * ((G * eye(numel(i1)) - dd * dd') \ de)); if e, return, end
    Z = inv(eye(n) - Y * X / G); hb2 = Z * (b2 + l12) * h12; hc2 = -h21 * (c2 + f12);
    hb1 = -Z * l2 + hb2 * (h12 \ h11); hc1 = f2 + h11 * (h21 \ hc2);
    k = ss(a + b * F + hb1 * (h21 \ hc2), hb1 * sy, su * hc1, su * h11 * sy);
    if any(s.d22(:)), k = feedback(k, ss(s.d22)); end
    if any(~isfinite([k.A(:); k.B(:); k.C(:)])), return, end
    r = struct('K', k, 'X', X, 'Y', Y);
end
function p = augw(g, w1, w2, w3)
    % Weights on the error, the control and the output: z = [W1 e; W2 u; W3 y], e = w - G u
    if nargin < 3, w2 = []; end
    if nargin < 4, w3 = []; end
    g = ss(ltineed_(g)); [ny, nu] = size(g); ts = g.Ts; parts = {g}; w = {w1, w2, w3}; k = [ny nu ny]; n = nu; S = {}; M = zeros(0, ny); use = false(1, 3);
    for i = 1:3
        if isempty(w{i}), continue, end
        x = ss(ltineed_(w{i})); x.Ts = ts; if isequal(size(x), [1 1]) && k(i) > 1, x = ltidiag_(x, k(i)); end
        if size(x, 2) ~= k(i), error('Robust:design:weights', 'Weight %d must have %d inputs.', i, k(i)); end
        parts{end+1} = x; use(i) = true;
    end
    h = append(parts{:}); s = size(h); M = zeros(s(2), s(1)); N = zeros(s(2), ny + nu); N(1:nu, ny+(1:nu)) = eye(nu); r = nu;
    for i = find(use)
        j = r+(1:k(i)); r = r + k(i);
        if i == 1, M(j, 1:ny) = -eye(ny); N(j, 1:ny) = eye(ny); elseif i == 2, N(j, ny+(1:nu)) = eye(nu); else, M(j, 1:ny) = eye(ny); end
    end
    nz = s(1) - ny; S = [zeros(nz, ny), eye(nz); -eye(ny), zeros(ny, nz)]; T = [zeros(nz, ny + nu); eye(ny), zeros(ny, nu)];
    p = close_(h, M, N, S, T);
end
function [k, cl, gam, info] = mixsyn(g, w1, w2, w3, varargin)
    if nargin < 3, w2 = []; end
    if nargin < 4, w3 = []; end
    s = size(g); [k, cl, gam, info] = hinfsyn(augw(g, w1, w2, w3), s(1), s(2), varargin{:});
end
function [n, w] = hinfnorm(g, varargin)
    g = ltineed_(g); w = NaN; if ~isa(g, 'frd') && ~isstable(g), n = Inf; return, end
    [n, w] = norm(g, Inf);
end
function [n, w] = getPeakGain(g, tol, band)
    g = ltineed_(g);
    if nargin < 3, [n, w] = norm(g, Inf); return, end
    if numel(band) ~= 2 || ~(band(1) < band(2)) || band(1) < 0, error('Control:analysis:band', 'The frequency band must be [wmin, wmax].'); end
    if isa(g, 'frd'), [n, w] = norm(fselect(g, band(1), band(2)), Inf); return, end
    v = ltifreq_(g); v = [band(1); v(v > band(1) & v < band(2)); logspace(log10(max(band(1), 1e-6 * band(2))), log10(band(2)), 100)']; v = unique(v); v = v(v >= band(1) & v <= band(2));
    y = ltipeak_(g, v); [n, i] = max(y); w = v(i); if ~isfinite(n), return, end
    q = fminbnd(@(x) -ltipeak_(g, x), v(max(i - 1, 1)), v(min(i + 1, numel(v)))); if ltipeak_(g, q) > n, n = ltipeak_(g, q); w = q; end
end
