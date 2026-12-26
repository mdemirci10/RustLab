% Control systems. The classes tf, zpk, ss and pid share the class lti, whose
% operators call the ltiXXX_ helpers of this file.

% --- models and their conversions ---
function [ts, rest] = ltiopts_(args)
    % A leading sample time, then name-value pairs.
    ts = 0; rest = {};
    if ~isempty(args) && isnumeric(args{1})
        if ~isempty(args{1}), ts = args{1}; end
        args(1) = [];
        if ~isscalar(ts) || ~isreal(ts) || isnan(ts) || (ts < 0 && ts ~= -1), error('Control:ltiobject:Ts', 'The sample time must be a nonnegative number, or -1 when it is not known.'); end
    end
    if mod(numel(args), 2) ~= 0, error('Control:ltiobject:pairs', 'Specify properties as pairs of names and values.'); end
    for k = 1:2:numel(args)
        if strcmpi(args{k}, 'Ts'), ts = args{k+1}; else, rest = [rest, args(k:k+1)]; end
    end
end
function [n, d] = ltipoly_(n, d)
    if ~(isnumeric(n) && isnumeric(d)) || isempty(n) || isempty(d) || ~(isvector(n) && isvector(d))
        error('Control:ltiobject:tf2', 'Numerators and denominators must be nonempty vectors of coefficients.');
    end
    n = double(n(:).'); d = double(d(:).');
    if ~any(d) || any(~isfinite([n d])), error('Control:ltiobject:tf3', 'The denominator must not be zero and all coefficients must be finite.'); end
    k = max(numel(n), numel(d));
    n = [zeros(1, k - numel(n)), n]; d = [zeros(1, k - numel(d)), d];
    k = min(find(n | d, 1), numel(n));
    n = n(k:end); d = d(k:end);
end
function p = ltitrim_(p)
    p = p(find(p, 1):end);
    if isempty(p), p = 0; end
end
function p = ltiroots_(r)
    % Polynomial with the given roots, real when they come in conjugate pairs.
    r = r(:).';
    p = 1;
    if isempty(r), return, end
    p = poly(r);
    if ~isreal(p) && norm(sort(imag(r)) + fliplr(sort(imag(r)))) <= 1e-8 * max(abs(r)), p = real(p); end
end
function k = ltirank_(g)
    if isa(g, 'idmodel'), g = plainmodel(g); end
    k = find(strcmp(class(g), {'pid', 'tf', 'zpk', 'ss', 'frd'}));
    if isempty(k)
        k = 0;
        if ~isnumeric(g) || ndims(g) > 2, error('Control:ltiobject:operand', 'Models can only be combined with models and numeric matrices.'); end
    end
end
function s = ltikind_(g)
    s = {'PID controller', 'Transfer function', 'Zero-pole-gain model', 'State-space model', 'Frequency response data model'}{ltirank_(g)};
end
function g = ltias_(g, k)
    % Convert to the class of rank k.
    if isa(g, 'idmodel'), g = plainmodel(g); end
    if k == ltirank_(g), return, end
    switch k
        case {1, 2}, g = tf(g);
        case 3, g = zpk(g);
        otherwise, g = ss(g);
    end
end
function g = ltineed_(g)
    if isnumeric(g) && ~isempty(g), g = ss(double(g)); end
    if ~isa(g, 'lti'), error('Control:ltiobject:needsModel', 'The argument must be a dynamic system model such as tf, zpk or ss.'); end
    if isa(g, 'idmodel'), g = plainmodel(g); end
end
function s = ltisize_(g)
    if isa(g, 'idmodel'), g = plainmodel(g); end
    switch class(g)
        case 'tf', s = size(g.Numerator);
        case 'zpk', s = size(g.K);
        case 'ss', s = [size(g.C, 1), size(g.B, 2)];
        case 'pid', s = [1 1];
        case 'frd', s = [size(g.ResponseData, 1), size(g.ResponseData, 2)];
        otherwise, s = size(g);
    end
end
function n = ltiname_(g, n)
    % Full property name for the short forms num, den, a, b, z, ...
    if isprop(g, n), return, end
    short = {'num', 'den', 'a', 'b', 'c', 'd', 'z', 'p', 'k'};
    long = {'Numerator', 'Denominator', 'A', 'B', 'C', 'D', 'Z', 'P', 'K'};
    k = find(strcmp(n, short) | strcmpi(n, long));
    if ~isempty(k) && isprop(g, long{k(1)}), n = long{k(1)}; return, end
    for p = properties(g)'
        if strcmpi(p{1}, n), n = p{1}; return, end
    end
    error('MATLAB:noSuchMethodOrField', 'Unrecognized method, property, or field ''%s'' for class ''%s''.', n, class(g));
end
function [num, den] = ltitf_(g)
    g = ltiplain_(g);
    switch class(g)
        case 'tf'
            num = g.Numerator; den = g.Denominator;
        case 'zpk'
            num = cell(size(g.K)); den = num;
            for k = 1:numel(num)
                [num{k}, den{k}] = ltipoly_(g.K(k) * ltiroots_(g.Z{k}), ltiroots_(g.P{k}));
            end
        case 'ss'
            s = ltisize_(g);
            num = cell(s); den = num;
            d = ltiroots_(eig(g.A));
            for j = 1:s(2)
                for i = 1:s(1)
                    [z, k] = zerogain_(g.A, g.B(:, j), g.C(i, :), g.D(i, j));
                    [num{i, j}, den{i, j}] = ltipoly_(k * ltiroots_(z), d);
                end
            end
        case 'pid'
            if g.Ts == 0
                % Kp + Ki/s + Kd s/(Tf s + 1)
                n = [g.Kp * g.Tf + g.Kd, g.Kp + g.Ki * g.Tf, g.Ki]; d = [g.Tf 1 0];
            else
                % Forward Euler for both the integral and the filter
                t = abs(g.Ts); f = g.Tf;
                i = [0 g.Ki * t]; a = [1 -1]; q = [f, t - f];
                n = conv(g.Kp * a + i, q) + conv(g.Kd * [1 -1], a); d = conv(a, q);
            end
            if g.Ki == 0
                n = deconv(n, [1 -(g.Ts ~= 0)]); d = deconv(d, [1 -(g.Ts ~= 0)]);
            end
            [n, d] = ltipoly_(n, d);
            num = {n}; den = {d};
        otherwise
            num = num2cell(double(g)); den = repmat({1}, size(num));
    end
end
function [z, p, k] = ltizpk_(g)
    g = ltiplain_(g);
    switch class(g)
        case 'zpk'
            z = g.Z; p = g.P; k = g.K;
        case 'ss'
            s = ltisize_(g);
            z = cell(s); p = cell(s); k = zeros(s);
            e = eig(g.A);
            for j = 1:s(2)
                for i = 1:s(1)
                    [z{i, j}, k(i, j)] = zerogain_(g.A, g.B(:, j), g.C(i, :), g.D(i, j));
                    p{i, j} = reshape(e, [], 1);
                end
            end
        otherwise
            [num, den] = ltitf_(g);
            z = cell(size(num)); p = z; k = zeros(size(num));
            for i = 1:numel(num)
                n = ltitrim_(num{i}); d = ltitrim_(den{i});
                z{i} = reshape(roots(n), [], 1); p{i} = reshape(roots(d), [], 1);
                k(i) = n(1) / d(1);
                if k(i) == 0, z{i} = zeros(0, 1); p{i} = z{i}; end
            end
    end
end
function [a, b, c, d] = ltiss_(g)
    g = ltiplain_(g);
    if isa(g, 'ss')
        a = g.A; b = g.B; c = g.C; d = g.D;
        return
    end
    [num, den] = ltitf_(g);
    [p, m] = size(num);
    a = []; b = zeros(0, m); c = zeros(p, 0); d = zeros(p, m);
    for j = 1:m
        % One realization for a whole column when its denominators agree.
        same = all(cellfun(@(q) isequal(ltitrim_(q), ltitrim_(den{1, j})), den(:, j)));
        if same, groups = {1:p}; else, groups = num2cell(1:p); end
        for q = groups
            i = q{1};
            dd = ltitrim_(den{i(1), j});
            nn = zeros(numel(i), numel(dd));
            for r = 1:numel(i)
                t = ltitrim_(num{i(r), j});
                if numel(t) > numel(dd), error('Control:transformation:improper', 'Models with more zeros than poles have no state-space form.'); end
                nn(r, end-numel(t)+1:end) = t;
            end
            [a1, b1, c1, d1] = tf2ss(nn, dd);
            n1 = size(a1, 1); n0 = size(a, 1);
            a = [a, zeros(n0, n1); zeros(n1, n0), a1];
            t = zeros(n1, m); t(:, j) = b1; b = [b; t];
            t = zeros(p, n1); t(i, :) = c1; c = [c, t];
            d(i, j) = d1;
        end
    end
    if isempty(a), a = zeros(0); end
end
function [kp, ki, kd, tf] = pidfrom_(g)
    if isa(g, 'pid'), kp = g.Kp; ki = g.Ki; kd = g.Kd; tf = g.Tf; return, end
    [n, d] = tfdata(g, 'v');
    n = ltitrim_(n); d = ltitrim_(d);
    if g.Ts ~= 0 || numel(d) > 3 || numel(n) > 3, error('Control:ltiobject:pid2', 'The model cannot be written as a continuous PID controller.'); end
    % d = Tf s^2 + s, s, Tf s + 1 or 1, up to a factor
    if d(end) ~= 0, n = [n 0]; d = [d 0]; end
    n = [zeros(1, 3 - numel(n)) n]; d = [zeros(1, 3 - numel(d)) d];
    if d(3) ~= 0 || d(2) == 0, error('Control:ltiobject:pid2', 'The model cannot be written as a continuous PID controller.'); end
    n = n / d(2); tf = d(1) / d(2);
    ki = n(3); kp = n(2) - ki * tf; kd = n(1) - kp * tf;
end
function g = ltimake_(k, like)
    % Copy the sample time and delay of another model.
    g = k; g.Ts = like.Ts; g.InputDelay = like.InputDelay;
    if g.Ts ~= 0 && isprop(g, 'Variable'), g.Variable = 'z'; end
end
function r = ltichannel_(g, i, j)
    if nargin < 3
        if isequal(ltisize_(g), [1 1]) || ltisize_(g)(1) == 1, j = i; i = 1; else, j = ':'; end
    end
    switch class(g)
        case 'tf'
            r = tf(g.Numerator(i, j), g.Denominator(i, j));
        case 'zpk'
            r = zpk(g.Z(i, j), g.P(i, j), g.K(i, j));
        case 'ss'
            r = ss(g.A, g.B(:, j), g.C(i, :), g.D(i, j));
        case 'frd'
            r = frd(g.ResponseData(i, j, :), g.Frequency);
        otherwise
            r = g;
    end
    r = ltimake_(r, g);
end
function g = ltitranspose_(g, conjugate)
    if isa(g, 'pid'), g = tf(g); end
    if conjugate && g.Ts ~= 0, error('The conjugate transpose is supported for continuous models only.'); end
    switch class(g)
        case 'ss'
            s = 1 - 2 * conjugate;
            g = ltimake_(ss(s * g.A.', s * g.C.', g.B.', g.D.'), g);
        case 'zpk'
            g = ltimake_(zpk(tf(g).'), g);
        otherwise
            n = g.Numerator.'; d = g.Denominator.';
            if conjugate
                f = @(p) p .* (-1) .^ (numel(p)-1:-1:0);
                n = cellfun(f, n, 'UniformOutput', false); d = cellfun(f, d, 'UniformOutput', false);
            end
            g = ltimake_(tf(n, d), g);
    end
end

% --- arithmetic ---
function [ts, delay] = ltitogether_(op, a, b)
    ts = 0; delay = 0;
    if isnumeric(a), ts = b.Ts; delay = b.InputDelay; return, end
    if isnumeric(b), ts = a.Ts; delay = a.InputDelay; return, end
    ts = a.Ts;
    if a.Ts ~= b.Ts
        if a.Ts == -1 && b.Ts > 0, ts = b.Ts;
        elseif ~(b.Ts == -1 && a.Ts > 0) && ~ltistatic_(a) && ~ltistatic_(b)
            error('Control:combination:SampleTimes', 'Sample times must agree.');
        elseif ltistatic_(a), ts = b.Ts;
        end
    end
    if op == '*', delay = a.InputDelay + b.InputDelay;
    elseif op == '/', delay = a.InputDelay - b.InputDelay;
    else, delay = a.InputDelay;
    end
    if delay < 0 || (op == '+' && a.InputDelay ~= b.InputDelay)
        error('Control:combination:Delays', 'This combination of delays is not supported. Replace them with rational approximations (pade) first.');
    end
end
function t = ltistatic_(g)
    switch class(g)
        case 'tf', t = all(cellfun(@numel, g.Denominator(:)) == 1);
        case 'zpk', t = all(cellfun(@isempty, [g.Z(:); g.P(:)]));
        case 'ss', t = isempty(g.A);
        case 'pid', t = g.Ki == 0 && g.Kd == 0;
        otherwise, t = true;
    end
end
function c = ltiop_(op, a, b)
    if op == '\', op = '/'; left = true; else, left = false; end
    if isa(a, 'frd') || isa(b, 'frd'), c = frdop_(op, a, b, left); return, end
    k = max(ltirank_(a), ltirank_(b));
    if k == 1, k = 2; end
    if left, [ts, delay] = ltitogether_(op, b, a); else, [ts, delay] = ltitogether_(op, a, b); end
    if op == '/' && isnumeric(a) && ~left && b.InputDelay ~= 0, error('Control:combination:Delays', 'A model with a delay has no causal inverse.'); end
    a = ltias_(a, k); b = ltias_(b, k);
    if op == '/'
        if left, a = ltiinv_(a); else, b = ltiinv_(b); end
        op = '*';
    end
    sa = ltisize_(a); sb = ltisize_(b);
    if op == '+'
        if ~isequal(sa, sb)
            if prod(sa) == 1, a = ltirep_(a, sb); elseif prod(sb) == 1, b = ltirep_(b, sa);
            else, error('Control:combination:IOSizeMismatch', 'The I/O dimensions of the models must agree.'); end
        end
    elseif sa(2) ~= sb(1)
        if prod(sa) == 1, a = ltidiag_(a, sb(1)); elseif prod(sb) == 1, b = ltidiag_(b, sa(2));
        else, error('Control:combination:IOSizeMismatch', 'The number of inputs of the first model must equal the number of outputs of the second.'); end
    end
    switch class(a)
        case 'ss'
            na = size(a.A, 1); nb = size(b.A, 1);
            if op == '+'
                c = ss([a.A, zeros(na, nb); zeros(nb, na), b.A], [a.B; b.B], [a.C, b.C], a.D + b.D);
            else
                c = ss([a.A, a.B * b.C; zeros(nb, na), b.A], [a.B * b.D; b.B], [a.C, a.D * b.C], a.D * b.D);
            end
        case 'tf'
            c = tf(ltifold_(op, a, b, @tfadd_, @(x, y) {conv(x{1}, y{1}), conv(x{2}, y{2})}));
        otherwise
            c = zpk(ltifold_(op, a, b, @zpkadd_, @(x, y) {[x{1}; y{1}], [x{2}; y{2}], x{3} * y{3}}));
    end
    c.Ts = ts; c.InputDelay = delay;
    if ts ~= 0 && isprop(c, 'Variable'), c.Variable = 'z'; end
end
function c = ltifold_(op, a, b, add, mul)
    % Channel by channel sums, or sums of products.
    pick = @(g, i, j) ltiparts_(g, i, j);
    sa = ltisize_(a); sb = ltisize_(b);
    if op == '+', s = sa; else, s = [sa(1) sb(2)]; end
    out = cell(s);
    for i = 1:s(1)
        for j = 1:s(2)
            if op == '+'
                out{i, j} = add(pick(a, i, j), pick(b, i, j));
            else
                t = mul(pick(a, i, 1), pick(b, 1, j));
                for q = 2:sa(2), t = add(t, mul(pick(a, i, q), pick(b, q, j))); end
                out{i, j} = t;
            end
        end
    end
    if isa(a, 'tf')
        c = tf(cellfun(@(x) x{1}, out, 'UniformOutput', false), cellfun(@(x) x{2}, out, 'UniformOutput', false));
    else
        c = zpk(cellfun(@(x) x{1}, out, 'UniformOutput', false), cellfun(@(x) x{2}, out, 'UniformOutput', false), cellfun(@(x) x{3}, out));
    end
end
function p = ltiparts_(g, i, j)
    if isa(g, 'tf'), p = {g.Numerator{i, j}, g.Denominator{i, j}}; else, p = {g.Z{i, j}, g.P{i, j}, g.K(i, j)}; end
end
function p = ltisum_(a, b)
    n = max(numel(a), numel(b));
    p = [zeros(1, n - numel(a)), a] + [zeros(1, n - numel(b)), b];
end
function c = tfadd_(x, y)
    if ~any(x{1}), c = y; return, end
    if ~any(y{1}), c = x; return, end
    if isequal(x{2}, y{2}) && numel(ltitrim_(x{2})) == 1
        c = {ltisum_(x{1}, y{1}), x{2}};
    else
        c = {ltisum_(conv(x{1}, y{2}), conv(y{1}, x{2})), conv(x{2}, y{2})};
    end
end
function c = zpkadd_(x, y)
    if x{3} == 0, c = y; return, end
    if y{3} == 0, c = x; return, end
    n = ltitrim_(ltisum_(x{3} * conv(ltiroots_(x{1}), ltiroots_(y{2})), y{3} * conv(ltiroots_(y{1}), ltiroots_(x{2}))));
    c = {reshape(roots(n), [], 1), [x{2}; y{2}], n(1)};
    if n(1) == 0, c = {zeros(0, 1), zeros(0, 1), 0}; end
end
function g = ltiinv_(g)
    s = ltisize_(g);
    if s(1) ~= s(2), error('Control:combination:square', 'Only models with as many outputs as inputs can be inverted.'); end
    if isa(g, 'ss')
        if rcond(g.D) < eps
            error('Control:combination:singularD', 'The model has no state-space inverse because its "D" matrix is singular. Use tf or zpk models.');
        end
        d = inv(g.D);
        g = ltimake_(ss(g.A - g.B * d * g.C, g.B * d, -d * g.C, d), g);
    elseif s(1) > 1
        t = ltimake_(ss(g), g);
        g = ltias_(ltiinv_(t), ltirank_(g));
    elseif isa(g, 'tf')
        if ~any(g.Numerator{1}), error('Control:combination:zero', 'Division by a zero model.'); end
        g = ltimake_(tf(g.Denominator, g.Numerator), g);
    else
        if g.K == 0, error('Control:combination:zero', 'Division by a zero model.'); end
        g = ltimake_(zpk(g.P, g.Z, 1 / g.K), g);
    end
    g.InputDelay = 0;
end
function g = ltirep_(g, s)
    switch class(g)
        case 'tf', g = tf(repmat(g.Numerator, s), repmat(g.Denominator, s));
        case 'zpk', g = zpk(repmat(g.Z, s), repmat(g.P, s), repmat(g.K, s));
        otherwise, g = ss(g.A, repmat(g.B, 1, s(2)), repmat(g.C, s(1), 1), repmat(g.D, s));
    end
end
function g = ltidiag_(g, n)
    h = g;
    for k = 2:n, h = append(h, g); end
    g = h;
end
function c = ltipow_(a, n)
    if ~isnumeric(n) || ~isscalar(n) || n ~= round(n) || abs(n) > 100, error('Control:combination:power', 'Models can only be raised to integer powers.'); end
    if n < 0, a = ltiinv_(ltias_(a, max(ltirank_(a), 2))); n = -n; end
    c = ltimake_(ltias_(eye(ltisize_(a)(1)), max(ltirank_(a), 2)), a);
    c.InputDelay = 0;
    for k = 1:n, c = c * a; end
end
function c = ltijoin_(dim, varargin)
    k = max(cellfun(@ltirank_, varargin));
    if k == 1, k = 2; end
    c = [];
    for a = varargin
        g = a{1};
        if isnumeric(g) && isempty(g), continue, end
        old = g;
        g = ltias_(g, k);
        if isempty(c), c = g; continue, end
        [ts, delay] = ltitogether_('+', c, g);
        s = ltisize_(c); t = ltisize_(g);
        if s(3 - dim) ~= t(3 - dim), error('Control:combination:IOSizeMismatch', 'The I/O dimensions of the models must agree.'); end
        switch class(g)
            case 'tf', c = tf(cat(dim, c.Numerator, g.Numerator), cat(dim, c.Denominator, g.Denominator));
            case 'zpk', c = zpk(cat(dim, c.Z, g.Z), cat(dim, c.P, g.P), cat(dim, c.K, g.K));
            otherwise
                n = size(c.A, 1); m = size(g.A, 1);
                a2 = [c.A, zeros(n, m); zeros(m, n), g.A];
                if dim == 2
                    c = ss(a2, [c.B, zeros(n, t(2)); zeros(m, s(2)), g.B], [c.C, g.C], [c.D, g.D]);
                else
                    c = ss(a2, [c.B; g.B], [c.C, zeros(s(1), m); zeros(t(1), n), g.C], [c.D; g.D]);
                end
        end
        c.Ts = ts; c.InputDelay = delay;
        if ts ~= 0 && isprop(c, 'Variable'), c.Variable = 'z'; end
    end
end
function c = append(varargin)
    if ~any(cellfun(@(x) isa(x, 'lti'), varargin))
        % append(str1, str2, ...) joins text
        c = strcat(varargin{:});
        return
    end
    c = varargin{1};
    for k = 2:nargin
        g = varargin{k};
        s = ltisize_(c); t = ltisize_(g);
        c = [c, zeros(s(1), t(2)); zeros(t(1), s(2)), g];
    end
end
function c = series(a, b, out, in)
    if nargin == 4, a = ltichannel_(ltineed_(a), out, ':'); b = ltichannel_(ltineed_(b), ':', in); end
    c = b * a;
end
function c = parallel(a, b), c = a + b; end
function t = feedback(g, h, varargin)
    % feedback(G, H, sign) or feedback(G, H, inputs, outputs, sign)
    if nargin < 2, h = 1; end
    s = -1;
    if mod(numel(varargin), 2) == 1, s = varargin{end}; end
    if isnumeric(g) && isnumeric(h), g = ss(g); end
    if isa(g, 'frd') || isa(h, 'frd'), t = frdfeedback_(g, h, s); return, end
    k = max(ltirank_(g), ltirank_(h));
    if k == 1, k = 2; end
    sg = ltisize_(g);
    if numel(varargin) >= 2
        in = varargin{1}; out = varargin{2};
        e = eye(sg(1)); f = eye(sg(2));
        h = f(:, in) * h * e(out, :);
    end
    [ts, delay] = ltitogether_('*', g, h);
    if delay ~= 0, error('Control:combination:Delays', 'Feedback around a delay has no rational form. Replace the delay with pade first.'); end
    sh = ltisize_(h);
    if prod(sh) == 1 && prod(sg) > 1 && sg(1) == sg(2), h = ltidiag_(ltias_(h, k), sg(1)); sh = sg; end
    if ~isequal(sh, [sg(2) sg(1)]), error('Control:combination:IOSizeMismatch', 'The I/O dimensions of the models must agree.'); end
    g = ltias_(g, k); h = ltias_(h, k);
    if k == 4 || prod(sg) > 1
        a = ss(g); b = ss(h);
        % u = r + s y2, y2 = H y
        e = eye(sg(2)) - s * b.D * a.D;
        if rcond(e) < eps, error('Control:combination:algebraicLoop', 'The feedback loop is not well posed (singular algebraic loop).'); end
        e = inv(e);
        f = eye(sg(1)) + s * a.D * e * b.D;
        t = ss([a.A + s * a.B * e * b.D * a.C, s * a.B * e * b.C; b.B * f * a.C, b.A + s * b.B * a.D * e * b.C], ...
            [a.B * e; b.B * a.D * e], [f * a.C, s * a.D * e * b.C], a.D * e);
        t = ltias_(t, k);
    elseif k == 2
        n = conv(g.Numerator{1}, h.Denominator{1});
        d = ltisum_(conv(g.Denominator{1}, h.Denominator{1}), -s * conv(g.Numerator{1}, h.Numerator{1}));
        if ~any(d), error('Control:combination:algebraicLoop', 'The feedback loop is not well posed (singular algebraic loop).'); end
        t = tf(n, d);
    else
        d = ltisum_(conv(ltiroots_(g.P{1}), ltiroots_(h.P{1})), -s * g.K * h.K * conv(ltiroots_(g.Z{1}), ltiroots_(h.Z{1})));
        d = ltitrim_(d);
        if ~any(d), error('Control:combination:algebraicLoop', 'The feedback loop is not well posed (singular algebraic loop).'); end
        t = zpk([g.Z{1}; h.P{1}], roots(d), g.K / d(1));
    end
    t.Ts = ts;
    if ts ~= 0 && isprop(t, 'Variable'), t.Variable = 'z'; end
end

% --- display ---
function s = ltinum_(x, neg)
    if ~isreal(x)
        s = sprintf('(%s%+.4gi)', sprintf('%.4g', real(x)), imag(x));
    else
        s = sprintf('%.4g', x);
    end
    s = strrep(s, 'e+', 'e');
end
function s = ltitext_(p, v)
    % Polynomial as text: 2 s^2 - s + 1
    n = numel(p);
    s = '';
    for k = 1:n
        c = p(k);
        if c == 0, continue, end
        e = n - k;
        if isreal(c) && c < 0
            if isempty(s), sign = '-'; else, sign = ' - '; end
            c = -c;
        elseif isempty(s), sign = '';
        else, sign = ' + ';
        end
        t = ltinum_(c);
        if e > 0
            if strcmp(t, '1'), t = ''; else, t = [t ' ']; end
            t = [t v];
            if e > 1, t = sprintf('%s^%d', t, e); end
        end
        s = [s sign t];
    end
    if isempty(s), s = '0'; end
end
function s = ltifactors_(r, v)
    % Roots as text: (s+1)^2 (s^2 + 2s + 5)
    s = '';
    r = r(:);
    t = {};
    r(abs(imag(r)) < 1e-10 * abs(r)) = real(r(abs(imag(r)) < 1e-10 * abs(r)));
    re = sort(real(r(imag(r) == 0)), 'descend');
    for k = 1:numel(re)
        if re(k) == 0, t{end+1} = v; elseif re(k) > 0, t{end+1} = sprintf('(%s-%s)', v, ltinum_(re(k))); else, t{end+1} = sprintf('(%s+%s)', v, ltinum_(-re(k))); end
    end
    c = r(imag(r) > 0);
    if numel(c) * 2 == sum(imag(r) ~= 0)
        for k = 1:numel(c)
            b = -2 * real(c(k)); a = abs(c(k)) ^ 2;
            if abs(b) < 1e-14 * abs(c(k)), m = ''; elseif b < 0, m = sprintf(' - %s%s', ltinum_(-b), v); else, m = sprintf(' + %s%s', ltinum_(b), v); end
            t{end+1} = strrep(sprintf('(%s^2%s + %s)', v, m, ltinum_(a)), ' 1s ', ' s ');
        end
    else
        for k = find(imag(r) ~= 0).', t{end+1} = sprintf('(%s-%s)', v, ltinum_(r(k))); end
    end
    k = 1;
    while k <= numel(t)
        m = 1;
        while k + m <= numel(t) && strcmp(t{k + m}, t{k}), m = m + 1; end
        if m > 1, t{k} = sprintf('%s^%d', t{k}, m); end
        s = [s ' ' t{k}];
        k = k + m;
    end
    s = strtrim(s);
end
function l = ltifraction_(n, d)
    % Three lines of a fraction, or one when the denominator is 1.
    if strcmp(d, '1'), l = {n}; return, end
    w = max(numel(n), numel(d));
    c = @(x) [blanks(floor((w - numel(x)) / 2)) x];
    l = {c(n), repmat('-', 1, w), c(d)};
end
function ltidisp_(g)
    s = ltisize_(g);
    if isa(g, 'ss')
        if isempty(g.A) && isempty(g.D), fprintf('  Empty state-space model.\n'); return, end
        x = arrayfun(@(k) sprintf('x%d', k), 1:size(g.A, 1), 'UniformOutput', false);
        u = arrayfun(@(k) sprintf('u%d', k), 1:s(2), 'UniformOutput', false);
        y = arrayfun(@(k) sprintf('y%d', k), 1:s(1), 'UniformOutput', false);
        if ~isempty(g.StateName), x = g.StateName; end
        if ~isempty(g.InputName), u = cellstr(g.InputName); end
        if ~isempty(g.OutputName), y = cellstr(g.OutputName); end
        if ~isempty(g.A)
            ltimat_('A', g.A, x, x); ltimat_('B', g.B, x, u); ltimat_('C', g.C, y, x);
        end
        ltimat_('D', g.D, y, u);
        kind = 'state-space model';
        if isempty(g.A), kind = ''; end
    elseif isa(g, 'pid')
        v = 's'; if g.Ts ~= 0, v = 'z-1'; end
        terms = {}; letters = ''; vals = {};
        top = '  '; mid = '  '; low = '  ';
        parts = {g.Kp, 'P', 'Kp', '', ''; g.Ki, 'I', 'Ki * ', '1', v; g.Kd, 'D', 'Kd * ', v, 'Tf*s+1'};
        if g.Ts ~= 0, parts(2, 4) = {'Ts'}; parts(3, 4:5) = {'1', 'Tf+Ts/(z-1)'}; end
        for k = 1:3
            if parts{k, 1} == 0, continue, end
            letters = [letters parts{k, 2}];
            vals{end+1} = sprintf('%s = %s', parts{k, 3}(1:2), ltinum_(parts{k, 1}));
            if numel(mid) > 2, mid = [mid ' + ']; end
            mid = [mid parts{k, 3}];
            if k > 1
                d = parts{k, 5};
                if k == 3 && g.Tf == 0
                    if g.Ts == 0, mid = [mid 's']; continue, end
                    d = 'Ts/(z-1)';
                end
                f = ltifraction_(parts{k, 4}, [' ' d ' ']);
                top = [top blanks(numel(mid) - numel(top)) f{1}]; low = [low blanks(numel(mid) - numel(low)) f{3}];
                mid = [mid f{2}];
            end
        end
        if g.Kd ~= 0 && g.Tf ~= 0, vals{end+1} = sprintf('Tf = %s', ltinum_(g.Tf)); letters = [letters 'F']; end
        if g.Ts ~= 0, vals{end+1} = sprintf('Ts = %s', ltinum_(g.Ts)); end
        if isempty(letters), letters = 'P'; vals = {'Kp = 0'}; mid = '  Kp'; end
        if numel(top) > 2, fprintf('%s\n', top); end
        fprintf('%s\n', mid);
        if numel(low) > 2, fprintf('%s\n', low); end
        fprintf('\n  with %s\n', strjoin(vals, ', '));
        kind = sprintf('%s controller in parallel form', letters);
    else
        kind = 'transfer function';
        if isa(g, 'zpk'), kind = 'zero/pole/gain model'; end
        v = g.Variable;
        lead = '';
        if g.InputDelay ~= 0
            if g.Ts == 0, lead = sprintf('exp(-%s*%s) * ', ltinum_(g.InputDelay), v); else, lead = sprintf('%s^(-%d) * ', v, g.InputDelay); end
        end
        for j = 1:s(2)
            if prod(s) > 1
                if j > 1, fprintf('\n'); end
                fprintf('  From input %d to output...\n', j);
            end
            for i = 1:s(1)
                if isa(g, 'tf')
                    l = ltifraction_(ltitext_(g.Numerator{i, j}, v), ltitext_(g.Denominator{i, j}, v));
                else
                    n = ltifactors_(g.Z{i, j}, v); d = ltifactors_(g.P{i, j}, v); k = g.K(i, j);
                    if k == 0, n = '0'; d = '';
                    elseif isempty(n), n = ltinum_(k);
                    elseif k == -1, n = ['-' n];
                    elseif k ~= 1, n = [ltinum_(k) ' ' n];
                    end
                    if isempty(d), d = '1'; end
                    l = ltifraction_(n, d);
                end
                m = '  ';
                if prod(s) > 1, m = sprintf('   %d:  ', i); end
                m = [m lead];
                if numel(l) == 1
                    fprintf('%s%s\n', m, l{1});
                else
                    fprintf('%s%s\n%s%s\n%s%s\n', blanks(numel(m)), l{1}, m, l{2}, blanks(numel(m)), l{3});
                end
                if prod(s) > 1, fprintf(' \n'); end
            end
        end
        if ltistatic_(g), kind = ''; end
    end
    if prod(s) == 1 && ~isa(g, 'ss'), fprintf(' \n'); end
    if isempty(kind)
        fprintf('Static gain.\n');
    elseif g.Ts == 0
        fprintf('Continuous-time %s.\n', kind);
    else
        if g.Ts > 0, fprintf('Sample time: %s seconds\n', ltinum_(g.Ts)); else, fprintf('Sample time: unspecified\n'); end
        fprintf('Discrete-time %s.\n', kind);
    end
end
function ltimat_(name, m, rows, cols)
    t = cell(size(m, 1) + 1, size(m, 2) + 1);
    t{1, 1} = '';
    t(2:end, 1) = rows(:); t(1, 2:end) = cols(:).';
    for k = 1:numel(m), [i, j] = ind2sub(size(m), k); t{i + 1, j + 1} = ltinum_(m(k)); end
    w = max(cellfun(@numel, t), [], 1);
    fprintf('  %s = \n', name);
    for i = 1:size(t, 1)
        fprintf('   %s', [t{i, 1} blanks(w(1) - numel(t{i, 1}))]);
        for j = 2:size(t, 2), fprintf('  %s', [blanks(w(j) - numel(t{i, j})) t{i, j}]); end
        fprintf('\n');
    end
    fprintf(' \n');
end

% --- data of a model ---
function [num, den, ts] = tfdata(g, v)
    g = ltineed_(g);
    [num, den] = ltitf_(g); ts = g.Ts;
    if nargin > 1 && numel(num) == 1, num = num{1}; den = den{1}; end
end
function [z, p, k, ts] = zpkdata(g, v)
    g = ltineed_(g);
    [z, p, k] = ltizpk_(g); ts = g.Ts;
    if nargin > 1 && numel(z) == 1, z = z{1}; p = p{1}; end
end
function t = hasdelay(g), g = ltineed_(g); t = any(g.InputDelay(:) ~= 0); end
function [a, b, c, d, ts] = ssdata(g)
    g = ltineed_(g);
    [a, b, c, d] = ltiss_(g); ts = g.Ts;
end
function p = pole(g)
    g = ltineed_(g);
    if ~isa(g, 'ss') && prod(ltisize_(g)) == 1
        [~, p, ~] = ltizpk_(g); p = p{1};
    else
        p = eig(ltiss_(g));
    end
    p = reshape(p, [], 1);
end
function [z, k] = zero(g)
    g = ltineed_(g);
    if prod(ltisize_(g)) == 1
        [z, ~, k] = ltizpk_(g); z = z{1};
    else
        z = tzero(g); k = [];
    end
end
function z = tzero(a, b, c, d)
    % Transmission zeros by repeated compression of the system matrix.
    if nargin == 1, [a, b, c, d] = ltiss_(ltineed_(a)); end
    if size(a, 1) ~= size(b, 1) || size(c, 1) ~= size(d, 1), error('The sizes of the state-space matrices do not agree.'); end
    tol = 1e-12 * max([norm(a, 'fro'), norm(b, 'fro'), norm(c, 'fro'), norm(d, 'fro'), realmin]) * max(size(a, 1), 1);
    [a, b, c, d] = zerostep_(a, b, c, d, tol);
    [a, c, b, d] = zerostep_(a.', c.', b.', d.', tol);
    a = a.'; b = b.'; c = c.'; d = d.';
    if isempty(a), z = zeros(0, 1); return, end
    if isempty(d)
        if isempty(b) || isempty(c), z = eig(a); return, end
    end
    if size(d, 1) ~= size(d, 2), z = zeros(0, 1); return, end
    z = reshape(eig(a - b * (d \ c)), [], 1);
end
function [a, b, c, d] = zerostep_(a, b, c, d, tol)
    % Remove states until D has full row rank.
    while true
        p = size(d, 1); n = size(a, 1);
        if p == 0 || n == 0, return, end
        if isempty(d), r = 0; u = eye(p); else, [u, s, ~] = svd(d); r = sum(diagpart_(s) > tol); end
        if r == p, return, end
        d = u' * d; c = u' * c;
        c2 = c(r+1:end, :);
        [~, s, v] = svd(c2);
        m = sum(diagpart_(s) > tol);
        c = c(1:r, :); d = d(1:r, :);
        if m == 0, continue_ = false; if r == 0, c = zeros(0, n); end, return, end
        v = [v(:, m+1:n), v(:, 1:m)];
        a = v' * a * v; b = v' * b; c = c * v;
        k = n - m;
        c = [c(:, 1:k); a(k+1:end, 1:k)]; d = [d; b(k+1:end, :)];
        a = a(1:k, 1:k); b = b(1:k, :);
    end
end
function d = diagpart_(s)
    if min(size(s)) == 1, d = s(1); else, d = diag(s); end
end
function [z, k] = zerogain_(a, b, c, d)
    % Zeros and gain of one channel.
    n = size(a, 1);
    if d == 0 && (~any(b) || ~any(c)), z = zeros(0, 1); k = 0; return, end
    z = tzero(a, b, c, d);
    if d ~= 0, k = d; return, end
    % The first nonzero Markov parameter is the leading coefficient.
    m = n - numel(z);
    x = b;
    for i = 1:m-1, x = a * x; end
    k = c * x;
end
function varargout = pzmap(varargin)
    [sys, style] = ltiargs_(varargin);
    if nargout > 0, varargout = {pole(sys{1}), tzero(sys{1})}; return, end
    held = ishold;
    for k = 1:numel(sys)
        p = pole(sys{k}); z = tzero(sys{k});
        plot(real(p), imag(p), 'bx', real(z), imag(z), 'bo'); hold on
    end
    if ~held, ltiplane_(sys{1}); hold off, end
    title('Pole-Zero Map');
end
function varargout = pzplot(varargin), [varargout{1:nargout}] = pzmap(varargin{:}); end
function ltiplane_(g)
    if g.Ts ~= 0
        t = linspace(0, 2 * pi, 200); plot(cos(t), sin(t), 'k:'); axis equal
        xlabel('Real Axis'); ylabel('Imaginary Axis');
    else
        xline(0, 'k:'); yline(0, 'k:');
        xlabel('Real Axis (seconds^{-1})'); ylabel('Imaginary Axis (seconds^{-1})');
    end
end
function [wn, zeta, p] = damp(g)
    ts = 0;
    if isnumeric(g)
        if size(g, 1) == size(g, 2) && ~isscalar(g), p = eig(g); else, p = roots(g); end
    else
        p = pole(g); ts = g.Ts;
    end
    s = p;
    if ts ~= 0, s = log(p) / abs(ts); end
    w = abs(s);
    [w, i] = sort(w); s = s(i); p = p(i);
    z = -cos(angle(s)); z(w == 0) = -1;
    if nargout > 0, wn = w; zeta = z; return, end
    fprintf('\n        Pole              Damping       Frequency      Time Constant\n');
    fprintf('                                       (rad/seconds)      (seconds)\n\n');
    for k = 1:numel(p)
        if imag(p(k)) == 0, t = sprintf('%.2e', real(p(k))); else, t = sprintf('%.2e %s %.2ei', real(p(k)), '+-'(1 + (imag(p(k)) < 0)), abs(imag(p(k)))); end
        fprintf(' %-24s %9.2e       %9.2e        %9.2e\n', t, z(k), w(k), 1 / (z(k) * w(k)));
    end
end
function t = isstable(g)
    p = pole(g);
    if ltineed_(g).Ts == 0, t = all(real(p) < 0); else, t = all(abs(p) < 1); end
end
function t = isproper(g)
    [n, d] = ltitf_(ltineed_(g));
    t = all(cellfun(@(a, b) numel(ltitrim_(a)) <= numel(ltitrim_(b)), n(:), d(:)));
end
function t = issiso(g), t = prod(ltisize_(ltineed_(g))) == 1; end
function t = isct(g), t = ltineed_(g).Ts == 0; end
function t = isdt(g), t = ltineed_(g).Ts ~= 0; end
function k = dcgain(g)
    g = ltineed_(g);
    k = evalfr_(g, double(g.Ts ~= 0));
end
function h = evalfr(g, x)
    g = ltineed_(g);
    if ~isscalar(x), error('The frequency must be a complex number. Use freqresp for vectors.'); end
    h = evalfr_(g, x);
    if g.InputDelay ~= 0
        if g.Ts == 0, h = h * exp(-x * g.InputDelay); else, h = h * x ^ -g.InputDelay; end
    end
end
function h = evalfr_(g, x)
    if isa(g, 'ss')
        m = x * eye(size(g.A, 1)) - g.A;
        if isempty(g.A), h = g.D; return, end
        if rcond(m) > eps, h = g.D + g.C * (m \ g.B); return, end
    end
    [n, d] = ltitf_(g);
    h = zeros(size(n));
    for k = 1:numel(n)
        a = polyval(n{k}, x); b = polyval(d{k}, x);
        if isa(g, 'ss') && abs(b) < 1e-12 * max(abs(d{k})), b = 0; end
        if b == 0 && a == 0
            % Cancel common roots at x.
            p = ltitrim_(n{k}); q = ltitrim_(d{k});
            while numel(q) > 1 && numel(p) > 1 && polyval(p, x) == 0 && polyval(q, x) == 0, p = deconv(p, [1 -x]); q = deconv(q, [1 -x]); end
            a = polyval(p, x); b = polyval(q, x);
        end
        if b == 0, h(k) = Inf * sign(real(a)); else, h(k) = a / b; end
    end
end
function [h, w] = freqresp(g, w)
    g = ltineed_(g);
    if nargin < 2, w = ltifreq_(g); end
    [m, p] = ltimagphase_(g, w);
    h = m .* exp(1i * pi / 180 * p);
end
function r = minreal(g, tol, varargin)
    if nargin < 2 || isempty(tol), tol = sqrt(eps); end
    g = ltineed_(g);
    if isa(g, 'ss')
        [a, b, c, d] = deal(g.A, g.B, g.C, g.D);
        v = ctrbspace_(a, b, tol); a = v' * a * v; b = v' * b; c = c * v;
        v = ctrbspace_(a', c', tol); a = v' * a * v; b = v' * b; c = c * v;
        r = ltimake_(ss(a, b, c, d), g);
        return
    end
    k = ltirank_(g);
    [z, p, gain] = ltizpk_(g);
    for i = 1:numel(gain)
        q = z{i}; s = p{i};
        for j = numel(q):-1:1
            [e, m] = min(abs(s - q(j)));
            if ~isempty(e) && e <= tol * max(1, abs(q(j)))
                % Conjugates leave together with their partner.
                s(m) = []; q(j) = [];
            end
        end
        z{i} = q; p{i} = s;
    end
    r = zpk(z, p, gain);
    if k < 3, r = tf(r); end
    r = ltimake_(r, g);
end
function v = ctrbspace_(a, b, tol)
    % Orthonormal basis of the controllable subspace.
    n = size(a, 1);
    v = zeros(n, 0);
    w = b;
    while size(v, 2) < n
        w = w - v * (v' * w); w = w - v * (v' * w);
        if isempty(w), break, end
        [u, s, ~] = svd(w, 0);
        s = diagpart_(s);
        k = sum(s > tol * max(1, norm(a, 'fro')));
        if k == 0, break, end
        v = [v, u(:, 1:k)];
        w = a * u(:, 1:k);
    end
end
function g = sminreal(g), g = minreal(g); end

% --- polynomial, factored and state-space forms ---
function [a, b, c, d] = tf2ss(num, den)
    den = ltitrim_(den(:).');
    if ~any(den), error('The denominator must not be zero.'); end
    if isvector(num), num = num(:).'; end
    n = numel(den) - 1;
    k = size(num, 2) - n - 1;
    if k > 0
        if any(any(num(:, 1:k))), error('Control:tf2ss:improper', 'The order of the denominator must be at least that of the numerator.'); end
        num = num(:, k+1:end);
    end
    num = [zeros(size(num, 1), n + 1 - size(num, 2)), num] / den(1);
    den = den / den(1);
    d = num(:, 1);
    a = [-den(2:end); eye(n - 1, n)];
    if n == 0, a = zeros(0); end
    b = eye(n, 1);
    c = num(:, 2:end) - d * den(2:end);
end
function [num, den] = ss2tf(a, b, c, d, iu)
    if nargin == 1, [num, den] = tfdata(a, 'v'); return, end
    if nargin < 5, iu = 1; end
    den = ltiroots_(eig(a));
    b = b(:, iu); d = d(:, iu);
    num = zeros(size(c, 1), numel(den));
    for i = 1:size(c, 1)
        [z, k] = zerogain_(a, b, c(i, :), d(i));
        p = k * ltiroots_(z);
        num(i, end-numel(p)+1:end) = p;
    end
end
function [z, p, k] = tf2zp(num, den)
    den = ltitrim_(den(:).');
    p = reshape(roots(den), [], 1);
    if isvector(num), num = num(:).'; end
    q = cell(size(num, 1), 1); k = zeros(size(num, 1), 1);
    for i = 1:size(num, 1)
        n = ltitrim_(num(i, :));
        q{i} = reshape(roots(n), [], 1); k(i) = n(1) / den(1);
    end
    z = Inf(max(cellfun(@numel, q)), numel(q));
    for i = 1:numel(q), z(1:numel(q{i}), i) = q{i}; end
end
function [num, den] = zp2tf(z, p, k)
    den = ltiroots_(p);
    if isrow(z) && numel(k) == 1, z = z(:); end
    num = zeros(numel(k), numel(den));
    for i = 1:numel(k)
        q = [];
        if ~isempty(z), q = z(isfinite(z(:, i)), i); end
        q = k(i) * ltiroots_(q);
        if numel(q) > size(num, 2), num = [zeros(numel(k), numel(q) - size(num, 2)), num]; end
        num(i, end-numel(q)+1:end) = q;
    end
end
function [z, p, k] = ss2zp(a, b, c, d, iu)
    if nargin < 5, iu = 1; end
    p = reshape(eig(a), [], 1);
    [z, k] = zerogain_(a, b(:, iu), c(1, :), d(1, iu));
    for i = 2:size(c, 1)
        [q, k(i, 1)] = zerogain_(a, b(:, iu), c(i, :), d(i, iu));
        z(end+1:numel(q), :) = Inf; q(end+1:size(z, 1)) = Inf;
        z(:, i) = q;
    end
end
function [a, b, c, d] = zp2ss(z, p, k)
    [n, d] = zp2tf(z, p, k);
    [a, b, c, d] = tf2ss(n, d);
end
function varargout = ord2(wn, z)
    if nargout == 2, varargout = {1, [1, 2 * z * wn, wn ^ 2]};
    elseif nargout == 4, varargout = {[0 1; -wn^2, -2*z*wn], [0; 1], [1 0], 0};
    else, varargout = {tf(1, [1, 2 * z * wn, wn ^ 2])};
    end
end
function [num, den] = pade(t, n)
    if nargin < 2, n = 1; end
    if isa(t, 'lti')
        [a, b] = pade(t.InputDelay * max(t.Ts, t.Ts == 0), n);
        d = t.InputDelay; g = t; g.InputDelay = 0;
        if t.Ts ~= 0
            z = tf([1 0], 1, t.Ts); num = g * z ^ -d;
        elseif isa(t, 'ss'), num = g * ss(tf(a, b));
        else, num = g * tf(a, b);
        end
        return
    end
    if ~isscalar(t) || ~(t >= 0) || ~isscalar(n) || n < 0 || n ~= round(n) || n > 50, error('The delay and the order must be nonnegative.'); end
    k = 0:n;
    c = ones(1, n + 1);
    for i = 1:n, c(i + 1) = c(i) * (n - i + 1) / ((2 * n - i + 1) * i) * t; end
    den = fliplr(c); num = fliplr(c .* (-1) .^ k);
    s = den(1);
    if s > 0, num = num / s; den = den / s; end
    if nargout < 2, num = tf(num, den); end
end
function g = filt(num, den, varargin)
    % Polynomials in z^-1
    n = max(numel(num), numel(den));
    if isempty(varargin), varargin = {-1}; end
    g = tf([num(:).', zeros(1, n - numel(num))], [den(:).', zeros(1, n - numel(den))], varargin{:});
end
function g = ss2ss(g, t)
    g = ltimake_(ss(t * g.A / t, t * g.B, g.C / t, g.D), g);
end
function [r, t] = canon(g, kind)
    if nargin < 2, kind = 'modal'; end
    g = ltimake_(ss(g), g);
    n = size(g.A, 1);
    if strcmp(kind, 'companion')
        t = inv(ctrb(g.A, g.B(:, 1)));
    else
        [v, e] = eig(g.A);
        e = diag(e); k = 1; w = zeros(n);
        while k <= n
            if imag(e(k)) == 0, w(:, k) = real(v(:, k)); k = k + 1; else, w(:, k:k+1) = [real(v(:, k)), imag(v(:, k))]; k = k + 2; end
        end
        t = inv(w);
    end
    r = ss2ss(g, t);
end
function [r, hsv, t, ti] = balreal(g)
    g = ltimake_(ss(g), g);
    if ~isstable(g), error('balreal needs a stable model.'); end
    r = chol(gram(g, 'c'))';
    [u, s, ~] = svd(r' * gram(g, 'o') * r);
    hsv = sqrt(diagpart_(s));
    ti = r * u * diag(hsv .^ -0.5); t = diag(hsv .^ 0.5) * u' / r;
    r = ss2ss(g, t);
end
function s = hsvd(g)
    g = ltimake_(ss(g), g);
    s = sort(sqrt(abs(eig(gram(g, 'c') * gram(g, 'o')))), 'descend');
    if nargout == 0, bar(s); title('Hankel Singular Values'); xlabel('State'); clear s, end
end
function r = balred(g, n)
    % Balanced truncation that keeps the DC gain.
    g = balreal(g);
    [a, b, c, d] = ssdata(g);
    i = 1:n; j = n+1:size(a, 1);
    e = double(g.Ts ~= 0) * eye(numel(j)) - a(j, j);
    r = ltimake_(ss(a(i, i) + a(i, j) * (e \ a(j, i)), b(i, :) + a(i, j) * (e \ b(j, :)), c(:, i) + c(:, j) * (e \ a(j, i)), d + c(:, j) * (e \ b(j, :))), g);
end

% --- sampling ---
function [r, x] = c2d(g, ts, method, w)
    if nargin < 3, method = 'zoh'; end
    g = ltineed_(g);
    if g.Ts ~= 0, error('Control:transformation:c2d', 'The model is already discrete.'); end
    if ~isscalar(ts) || ~(ts > 0) || ~isfinite(ts), error('Control:transformation:c2dTs', 'The sample time must be a positive number.'); end
    k = ltirank_(g);
    [a, b, c, d] = ltiss_(g);
    n = size(a, 1); m = size(b, 2);
    x = eye(n);
    switch lower(method)
        case 'zoh'
            e = expm([a, b; zeros(m, n + m)] * ts);
            r = ss(e(1:n, 1:n), e(1:n, n+1:end), c, d, ts);
        case 'foh'
            e = expm([a, b, zeros(n, m); zeros(m, n + m), eye(m) / ts; zeros(m, n + 2 * m)] * ts);
            f = e(1:n, 1:n); g1 = e(1:n, n+1:n+m); g2 = e(1:n, n+m+1:end);
            r = ss(f, g1 + f * g2 - g2, c, d + c * g2, ts);
        case 'impulse'
            f = expm(a * ts);
            r = ss(f, f * b * ts, c, c * b * ts, ts);
        case {'tustin', 'bilinear', 'prewarp'}
            q = ts / 2;
            if nargin > 3 && w > 0, q = tan(w * ts / 2) / w; end
            p = inv(eye(n) - a * q);
            r = ss(p * (eye(n) + a * q), 2 * q * p * p * b, c, d + q * c * p * b, ts);
            % With this B the states stay close to the continuous ones.
            r.B = 2 * q * p * b; r.C = c * p;
        case 'matched'
            [z, p, q] = ltizpk_(g);
            if numel(q) ~= 1, error('The matched method needs a model with one input and one output.'); end
            z = z{1}; p = p{1};
            zd = exp(z * ts); pd = exp(p * ts);
            zd = [zd; -ones(max(numel(p) - numel(z) - 1, 0), 1)];
            % Same gain at DC, or slightly away from it when there is a root there.
            s0 = 0;
            while any(abs([z; p] - s0) < 1e-6), s0 = s0 + 0.1 / ts; end
            h = q * prod(s0 - z) / prod(s0 - p);
            z0 = exp(s0 * ts);
            r = zpk(zd, pd, real(h * prod(z0 - pd) / prod(z0 - zd)), ts);
        otherwise
            error('Control:transformation:method', 'Unknown conversion method ''%s''.', char(method));
    end
    if k < 3, r = tf(r); elseif k == 3, r = zpk(r); else, r = ss(r); end
    if g.InputDelay ~= 0
        q = g.InputDelay / ts;
        if abs(q - round(q)) > 1e-8, error('The delay must be a multiple of the sample time.'); end
        r.InputDelay = round(q);
    end
end
function r = d2c(g, method, w)
    if nargin < 2, method = 'zoh'; end
    g = ltineed_(g);
    if g.Ts <= 0, error('Control:transformation:d2c', 'The model must be discrete with a known sample time.'); end
    k = ltirank_(g); ts = g.Ts;
    [a, b, c, d] = ltiss_(g);
    n = size(a, 1); m = size(b, 2);
    switch lower(method)
        case 'zoh'
            e = eig(a);
            if any(abs(e) < 1e-12) || any(imag(e) == 0 & real(e) < 0), error('Control:transformation:d2cLog', 'Models with poles at zero or on the negative real axis have no zoh equivalent of the same order.'); end
            % logm([a b; 0 I]) without the defective eigenvalue 1: series of the logarithm after square roots.
            e = [a, b; zeros(m, n), eye(m)];
            q = 0;
            while norm(e - eye(n + m), 1) > 0.05 && q < 60, e = dbsqrt_(e); q = q + 1; end
            x = e - eye(n + m); t = x; l = x;
            for i = 2:14, t = -t * x; l = l + t / i; end
            l = l * 2 ^ q / ts;
            r = ss(l(1:n, 1:n), l(1:n, n+1:end), c, d);
        case {'tustin', 'bilinear', 'prewarp'}
            q = 2 / ts;
            if nargin > 2 && w > 0, q = w / tan(w * ts / 2); end
            p = inv(a + eye(n));
            r = ss(q * p * (a - eye(n)), 2 * q * p * p * b, c, d - c * p * b);
            r.B = 2 * p * b; r.C = q * c * p;
        otherwise
            error('Control:transformation:method', 'Unknown conversion method ''%s''.', char(method));
    end
    r = ltias_(r, max(k, 2));
    r.InputDelay = g.InputDelay * ts;
end
function y = dbsqrt_(a)
    % Matrix square root by the scaled Denman-Beavers iteration.
    y = a; z = eye(size(a));
    for k = 1:50
        w = y;
        yi = inv(y); y2 = (y + inv(z)) / 2; z = (z + yi) / 2; y = y2;
        if norm(y - w, 1) <= 1e-15 * norm(y, 1), break, end
    end
end
function r = d2d(g, ts), r = c2d(d2c(g), ts); end

% --- time responses ---
function [sys, style, t, rest] = ltiargs_(args)
    % Split plot arguments into models, line styles and numbers.
    sys = {}; style = {}; t = []; rest = {};
    for a = args
        x = a{1};
        if isa(x, 'lti'), if isa(x, 'idmodel'), x = plainmodel(x); end, sys{end+1} = x; style{end+1} = '';
        elseif ischar(x) || isstring(x)
            if isempty(sys), error('The first argument must be a model.'); end
            style{end} = char(x);
        elseif isempty(sys) && isnumeric(x) && ~isempty(x), sys{end+1} = ss(double(x)); style{end+1} = '';
        elseif isempty(t), t = x;
        else, rest{end+1} = x;
        end
    end
    if isempty(sys), error('Control:ltiobject:needsModel', 'The argument must be a dynamic system model such as tf, zpk or ss.'); end
end
function t = ltitime_(g, tf)
    % Time axis that shows the slowest mode settle and resolves the fastest.
    p = pole(g);
    if g.Ts ~= 0
        ts = abs(g.Ts); p = p(abs(p) > 1e-6); p = log(p) / ts;
    end
    r = real(p); w = abs(p);
    s = 1e-6 * max([w; 1e-3]);
    slow = -r(r < -s);
    if any(r > s)
        T = min(7 / max(r(r > s)), 1e6);
    elseif ~isempty(slow)
        T = 7 / min(slow);
        if any(abs(r) <= s), T = 1.5 * T; end
    elseif any(w > s), T = 10 * 2 * pi / min(w(w > s));
    else, T = 10;
    end
    if any(abs(r) <= s & w > s), T = max(T, 5 * 2 * pi / min(w(abs(r) <= s & w > s))); end
    T = T + g.InputDelay * max(abs(g.Ts), g.Ts == 0);
    if ~isempty(tf), T = tf; end
    if g.Ts ~= 0
        t = (0:min(max(ceil(T / ts - 1e-9), 1 + 9 * isempty(tf)), 5000)).' * ts;
        return
    end
    osc = abs(imag(p));
    n = max([200, 30 * T * max([osc; 0]) / (2 * pi), 5 * T * min([max([w; 0]), 100 / T])]);
    t = linspace(0, T, min(ceil(n), 5000) + 1).';
end
function t = ltigrid_(g, t)
    if isempty(t), t = ltitime_(g, []);
    elseif isscalar(t)
        if ~(t > 0) || ~isfinite(t), error('The final time must be positive.'); end
        t = ltitime_(g, t);
    else
        t = double(t(:));
        if any(diff(t) <= 0) || any(~isfinite(t)), error('Control:analysis:time', 'The time vector must be increasing.'); end
    end
end
function [y, x] = ltirun_(g, t, kind, x0)
    % Exact response at the times t to a step, an impulse or initial states.
    [a, b, c, d] = ltiss_(g);
    n = size(a, 1); m = size(b, 2); p = size(c, 1);
    delay = g.InputDelay;
    if g.Ts ~= 0, ts = abs(g.Ts); t = round(t / ts); end
    if kind == 0, m = 1; b = zeros(n, 1); d = zeros(p, 1); delay = 0; end
    N = numel(t);
    y = zeros(N, p, m); x = zeros(N, n, m);
    q = t - delay;
    for j = 1:m
        s = zeros(n, 1); u = 1; dj = d(:, j); bj = b(:, j);
        if kind == 0, s = x0(:); u = 0; elseif kind == 2 && g.Ts == 0, s = bj; u = 0; end
        last = -1; now = 0;
        X = zeros(n, N);
        on = q >= -1e-12 * max(abs(t(end)), 1);
        if g.Ts ~= 0
            v = u;
            for k = 1:N
                while now < q(k)
                    s = a * s + bj * v; now = now + 1;
                    if kind == 2, v = 0; end
                end
                X(:, k) = s;
            end
            if kind == 2
                y(:, :, j) = ((c * X).' + (q == 0) * dj.') / ts;
                X = X / ts;
            else
                y(:, :, j) = (c * X).' + u * ones(N, 1) * dj.';
            end
        else
            for k = 1:N
                h = q(k) - now;
                if h > 0
                    if abs(h - last) > 1e-10 * h
                        e = expm([a, bj; zeros(1, n + 1)] * h); last = h;
                        f = e(1:n, 1:n); w = e(1:n, n+1) * u;
                    end
                    s = f * s + w; now = q(k);
                end
                X(:, k) = s;
            end
            y(:, :, j) = (c * X).' + u * ones(N, 1) * dj.';
        end
        X(:, ~on) = 0; y(~on, :, j) = 0;
        x(:, :, j) = X.';
    end
end
function varargout = ltirespond_(args, kind, name, nout)
    [sys, style, t, rest] = ltiargs_(args);
    x0 = [];
    if kind == 0
        x0 = t; t = [];
        if ~isempty(rest), t = rest{1}; end
        if numel(x0) ~= size(ltiss_(sys{1}), 1), error('Control:analysis:x0', 'The initial state must have as many elements as the model has states.'); end
    end
    if nout > 0
        g = sys{1};
        t = ltigrid_(g, t);
        [y, x] = ltirun_(g, t, kind, x0);
        varargout = {y, t, x};
        return
    end
    s = ltisize_(sys{1});
    if kind == 0, s(2) = 1; end
    if isempty(t) && numel(sys) > 1
        t = max(cellfun(@(g) ltigrid_(g, [])(end), sys));
    end
    for i = 1:numel(sys)
        g = sys{i};
        q = ltigrid_(g, t);
        y = ltirun_(g, q, kind, x0);
        for r = 1:s(1)
            for c = 1:s(2)
                if prod(s) > 1, subplot(s(1), s(2), (r - 1) * s(2) + c); end
                f = @plot; if g.Ts ~= 0, f = @stairs; end
                if isempty(style{i}), f(q, y(:, r, c)); else, f(q, y(:, r, c), style{i}); end
                if i == 1, held = ishold; hold on, end
                if i == numel(sys)
                    if ~held, hold off, end
                    if r == 1 && c == 1, title(name); end
                    xlabel('Time (seconds)'); ylabel('Amplitude'); grid on
                end
            end
        end
    end
end
function varargout = step(varargin), [varargout{1:nargout}] = ltirespond_(varargin, 1, 'Step Response', nargout); end
function varargout = impulse(varargin), [varargout{1:nargout}] = ltirespond_(varargin, 2, 'Impulse Response', nargout); end
function varargout = initial(varargin), [varargout{1:nargout}] = ltirespond_(varargin, 0, 'Response to Initial Conditions', nargout); end
function varargout = stepplot(varargin), step(varargin{:}); end
function varargout = impulseplot(varargin), impulse(varargin{:}); end
function [yo, to, xo] = lsim(g, u, t, x0, method)
    g = ltineed_(g);
    if nargin < 3, t = []; end
    if nargin < 4, x0 = []; end
    if nargin < 5, method = ''; end
    if ischar(x0), method = x0; x0 = []; end
    [a, b, c, d] = ltiss_(g);
    n = size(a, 1); m = size(b, 2);
    if isvector(u) && m == 1, u = u(:); end
    if size(u, 2) ~= m && size(u, 1) == m, u = u.'; end
    if size(u, 2) ~= m, error('Control:analysis:lsimU', 'The input data must have one column for each input.'); end
    N = size(u, 1);
    if isempty(t)
        if g.Ts == 0, error('Control:analysis:lsimT', 'Continuous models need a time vector.'); end
        t = (0:N-1)' * abs(g.Ts);
    end
    t = t(:);
    if numel(t) ~= N, error('Control:analysis:lsimU', 'The number of input samples must equal the number of times.'); end
    if N < 2 || any(diff(t) <= 0), error('Control:analysis:time', 'The time vector must be increasing.'); end
    if isempty(x0), x0 = zeros(n, 1); end
    if numel(x0) ~= n, error('Control:analysis:x0', 'The initial state must have as many elements as the model has states.'); end
    h = t(2) - t(1);
    if any(abs(diff(t) - h) > 1e-4 * h), error('Control:analysis:lsimT', 'The time samples must be evenly spaced.'); end
    delay = g.InputDelay;
    if delay ~= 0
        if g.Ts ~= 0, k = delay; else, k = delay / h; end
        if k == round(k), u = [zeros(min(k, N), m); u(1:max(N - k, 0), :)];
        else
            for j = 1:m, v = interp1(t, u(:, j), t - delay, 'linear', 0); u(:, j) = v; end
        end
    end
    if g.Ts ~= 0
        f = a; g1 = b; g2 = zeros(n, m); cm = c; dm = d;
    else
        if isempty(method)
            % Inputs that jump are held, smooth ones are joined by lines.
            r = max(u, [], 1) - min(u, [], 1);
            jump = max(abs(diff(u, 1, 1)), [], 1);
            if any(jump > 0.75 * r & r > 0) && N > 3, method = 'zoh'; else, method = 'foh'; end
        end
        e = expm([a, b, zeros(n, m); zeros(m, n + m), eye(m); zeros(m, n + 2 * m)] * h);
        f = e(1:n, 1:n); g1 = e(1:n, n+1:n+m); g2 = e(1:n, n+m+1:end) / h;
        if strcmp(method, 'zoh'), g2 = zeros(n, m); end
    end
    x = zeros(n, N);
    s = x0(:);
    x(:, 1) = s;
    U = u.';
    V = g1 * U(:, 1:end-1) + g2 * diff(U, 1, 2);
    for k = 1:N-1
        s = f * s + V(:, k);
        x(:, k + 1) = s;
    end
    y = (c * x + d * U).';
    if nargout == 0
        if g.Ts ~= 0, stairs(t, y); else, plot(t, y); end
        held = ishold; hold on
        plot(t, u, 'Color', [0.6 0.6 0.6]);
        if ~held, hold off, end
        title('Linear Simulation Results'); xlabel('Time (seconds)'); ylabel('Amplitude'); grid on
        return
    end
    yo = y; to = t; xo = x.';
end
function [u, t] = gensig(kind, tau, tf, ts)
    if nargin < 3, tf = 5 * tau; end
    if nargin < 4, ts = tau / 64; end
    t = (0:ts:tf)';
    switch lower(kind(1:2))
        case 'si', u = sin(2 * pi * t / tau);
        case 'sq', u = double(mod(t + 1e-9 * tau, tau) >= tau / 2);
        otherwise, u = double(mod(t + ts / 2, tau) < ts);
    end
end
function s = stepinfo(y, t, yf, varargin)
    lim = [0.1 0.9]; st = 0.02;
    args = {};
    if nargin > 1, args{end+1} = t; end
    if nargin > 2, args{end+1} = yf; end
    args = [args, varargin];
    k = 1;
    while k <= numel(args)
        if ischar(args{k}) || isstring(args{k})
            if startsWith(lower(args{k}), 'r'), lim = args{k+1}; else, st = args{k+1}; end
            args(k:k+1) = [];
        else, k = k + 1;
        end
    end
    y0 = 0;
    if isa(y, 'lti')
        g = y;
        if prod(ltisize_(g)) ~= 1
            sz = ltisize_(g);
            for i = 1:sz(1), for j = 1:sz(2), s(i, j) = stepinfo(ltichannel_(g, i, j), 'RiseTimeLimits', lim, 'SettlingTimeThreshold', st); end, end
            return
        end
        if ~isstable(minreal(g))
            s = struct('RiseTime', NaN, 'TransientTime', NaN, 'SettlingTime', NaN, 'SettlingMin', NaN, 'SettlingMax', NaN, 'Overshoot', NaN, 'Undershoot', NaN, 'Peak', Inf, 'PeakTime', Inf);
            return
        end
        t = ltitime_(g, []);
        if g.Ts == 0, t = linspace(0, 2 * t(end), min(8 * numel(t), 20000))'; end
        y = ltirun_(g, t, 1, []);
        yf = dcgain(g);
    else
        y = y(:);
        if isempty(args), t = (1:numel(y))'; else, t = args{1}(:); end
        if numel(args) > 1, yf = args{2}; else, yf = y(end); end
    end
    if numel(t) ~= numel(y) || isempty(y), error('The response and its times must have the same length.'); end
    s = struct('RiseTime', NaN, 'TransientTime', NaN, 'SettlingTime', NaN, 'SettlingMin', NaN, 'SettlingMax', NaN, 'Overshoot', NaN, 'Undershoot', NaN, 'Peak', NaN, 'PeakTime', NaN);
    e = y - yf;
    cross = @(k, v) t(k) + (t(k+1) - t(k)) * (v - y(k)) / (y(k+1) - y(k));
    r = yf - y0;
    if r ~= 0
        z = (y - y0) / r;
        lo = find(z >= lim(1), 1); hi = find(z >= lim(2), 1);
        if ~isempty(hi)
            t1 = t(lo); if lo > 1, t1 = cross(lo - 1, y0 + lim(1) * r); end
            t2 = t(hi); if hi > 1, t2 = cross(hi - 1, y0 + lim(2) * r); end
            s.RiseTime = t2 - t1;
            s.SettlingMin = min(y(hi:end)); s.SettlingMax = max(y(hi:end));
        end
        s.Overshoot = max(0, 100 * (max(z) - 1)); s.Undershoot = max(0, -100 * min(z));
    end
    [settle, ok] = settle_(t, y, yf, st * abs(r));
    if ok, s.SettlingTime = settle; end
    [settle, ok] = settle_(t, y, yf, st * max(abs(e)));
    if ok, s.TransientTime = settle; end
    [s.Peak, k] = max(abs(y)); s.PeakTime = t(k);
end
function [v, ok] = settle_(t, y, yf, tol)
    k = find(abs(y - yf) > tol, 1, 'last');
    ok = true;
    if isempty(k), v = t(1);
    elseif k == numel(y), v = NaN; ok = false;
    else
        a = abs(y(k) - yf); b = abs(y(k+1) - yf);
        if (y(k) - yf) * (y(k+1) - yf) < 0, b = -b; end
        v = t(k) + (t(k+1) - t(k)) * (a - tol) / (a - b);
    end
end

% --- frequency responses ---
function w = ltifreq_(g)
    if isa(g, 'frd'), w = g.Frequency; return, end
    [z, p] = ltizpk_(g);
    r = [cat(1, z{:}); cat(1, p{:})];
    ts = abs(g.Ts);
    if g.Ts ~= 0, r = r(abs(r) > 1e-10); r = log(r) / ts; end
    a = abs(r);
    a = a(a > 1e-8 * max([a; 0]) & isfinite(a));
    if isempty(a), a = 1; if ts, a = 0.1 / ts; end, end
    lo = floor(log10(min(a)) - 0.5); hi = ceil(log10(max(a)) + 0.5);
    if hi - lo < 2, lo = lo - 1; end
    if ts, hi = log10(pi / ts); lo = min(lo, hi - 2); end
    w = logspace(lo, hi, min(max(200, ceil(60 * (hi - lo))), 2000));
    % Extra points around resonances
    q = r(imag(r) > 0 & abs(real(r)) < 0.3 * abs(r));
    for k = 1:numel(q)
        d = max(abs(real(q(k))), 1e-3 * abs(q(k)));
        w = [w, imag(q(k)) + d * [-4 -2 -1 -0.5 -0.2 0 0.2 0.5 1 2 4]];
    end
    w = unique(w(w > 0));
    if ts, w = w(w <= pi / ts * (1 + 1e-12)); end
    w = w(:);
end
function [m, p] = ltimagphase_(g, w)
    if isa(g, 'frd'), [m, p] = frdmagphase_(g, double(w(:))); return, end
    % Magnitude and continuous phase (degrees), outputs x inputs x frequencies.
    w = double(w(:)).';
    [z, q, k] = ltizpk_(g);
    s = size(k);
    m = zeros([s, numel(w)]); p = m;
    for i = 1:numel(k)
        if g.Ts == 0
            [a, f] = ltifactor_(z{i}, w); [b, h] = ltifactor_(q{i}, w);
            f = f - h - 180 / pi * w * g.InputDelay;
        else
            e = exp(1i * w * abs(g.Ts));
            a = zeros(size(w)); f = a; b = a;
            for r = z{i}.', d = e - r; a = a + log(abs(d)); f = f + angle(d); end
            for r = q{i}.', d = e - r; b = b + log(abs(d)); f = f - angle(d); end
            f = unwrap(f) * 180 / pi;
            % Integrators start at -90 degrees each.
            if ~isempty(f)
                n = sum(abs(q{i} - 1) < 1e-6) - sum(abs(z{i} - 1) < 1e-6);
                f = f - 360 * round((f(1) + 90 * n) / 360) - 180 / pi * w * abs(g.Ts) * g.InputDelay;
            end
        end
        [r, c] = ind2sub(s, i);
        f = f + 180 * (k(i) < 0);
        a = abs(k(i)) * exp(a - b);
        if isa(g, 'tf') || isa(g, 'pid')
            % Multiple roots are known less exactly than the polynomials.
            if g.Ts == 0, e = 1i * w; end
            [n, d] = ltitf_(g);
            h = polyval(n{i}, e) ./ polyval(d{i}, e);
            t = angle(h) * 180 / pi;
            if g.InputDelay == 0, u = isfinite(h) & h ~= 0; f(u) = t(u) + 360 * round((f(u) - t(u)) / 360); a = abs(h); end
        end
        m(r, c, :) = a; p(r, c, :) = f;
    end
end
function [a, f] = ltifactor_(r, w)
    a = zeros(size(w)); f = a;
    for q = r(:).'
        x = real(q); d = 1i * w - q;
        a = a + log(abs(d));
        if x <= 0, f = f + atan2(w - imag(q), -x);
        elseif imag(q) == 0, f = f + pi - atan2(w, x);
        else, f = f - atan2(w - imag(q), x);
        end
    end
    f = f * 180 / pi;
end
function w = ltiwspec_(g, w)
    if isempty(w), w = ltifreq_(g);
    elseif iscell(w), w = logspace(log10(w{1}), log10(w{2}), 300).';
    elseif ~isnumeric(w), error('The frequencies must be a vector or {wmin, wmax}.');
    else, w = double(w(:));
    end
end
function varargout = bode(varargin)
    [sys, style, w] = ltiargs_(varargin);
    if nargout > 0
        w = ltiwspec_(sys{1}, w);
        [m, p] = ltimagphase_(sys{1}, w);
        varargout = {m, p, w};
        return
    end
    ltibode_(sys, style, w, true);
end
function varargout = bodeplot(varargin), bode(varargin{:}); end
function varargout = bodemag(varargin)
    [sys, style, w] = ltiargs_(varargin);
    ltibode_(sys, style, w, false);
end
function ltibode_(sys, style, w, phase)
    s = ltisize_(sys{1});
    rows = s(1) * (1 + phase);
    if isempty(w) && numel(sys) > 1
        q = cellfun(@(g) ltifreq_(g)([1 end]).', sys, 'UniformOutput', false);
        q = cat(1, q{:}); w = {min(q(:, 1)), max(q(:, 2))};
    end
    for i = 1:numel(sys)
        v = ltiwspec_(sys{i}, w);
        [m, p] = ltimagphase_(sys{i}, v);
        for r = 1:s(1)
            for c = 1:s(2)
                for part = 1:1+phase
                    if rows * s(2) > 1, subplot(rows, s(2), ((r - 1) * (1 + phase) + part - 1) * s(2) + c); end
                    if part == 1, y = 20 * log10(squeeze(m(r, c, :))); else, y = squeeze(p(r, c, :)); end
                    if isempty(style{i}), semilogx(v, y); else, semilogx(v, y, style{i}); end
                    if i == 1, hold on, end
                    if i == numel(sys)
                        hold off, grid on
                        if part == 1, ylabel('Magnitude (dB)'); else, ylabel('Phase (deg)'); end
                        if part == 1 && r == 1 && c == 1, title('Bode Diagram'); end
                        if part == 1 + phase && r == s(1), xlabel('Frequency (rad/s)'); end
                        if sys{i}.Ts > 0 && numel(sys) == 1, xline(pi / sys{i}.Ts, 'k'); end
                    end
                end
            end
        end
    end
end
function varargout = nyquist(varargin)
    [sys, style, w] = ltiargs_(varargin);
    if nargout > 0
        w = ltiwspec_(sys{1}, w);
        h = freqresp(sys{1}, w);
        varargout = {real(h), imag(h), w};
        return
    end
    held = ishold;
    big = 0;
    for i = 1:numel(sys)
        v = ltiwspec_(sys{i}, w); k = dcgain(sys{i});
        if isempty(w) && isfinite(k(1)), v = [logspace(log10(v(1)) - 2, log10(v(1)) - 0.02, 40)'; v]; end
        h = reshape(freqresp(ltichannel_(sys{i}, 1, 1), v), [], 1);
        if isempty(w) && isfinite(k(1)), h = [k(1); h]; end
        st = style{i}; if isempty(st), st = 'b'; end
        plot(real(h), imag(h), st, real(h), -imag(h), [st '--']); hold on
        big = max([big; abs(h)]);
    end
    plot(-1, 0, 'r+'); xline(0, 'k:'); yline(0, 'k:');
    if big > 50, axis([-20 20 -20 20]); end
    if ~held, hold off, end
    title('Nyquist Diagram'); xlabel('Real Axis'); ylabel('Imaginary Axis');
end
function varargout = nichols(varargin)
    [sys, style, w] = ltiargs_(varargin);
    if nargout > 0, [varargout{1:nargout}] = bode(sys{1}, ltiwspec_(sys{1}, w)); return, end
    held = ishold;
    for i = 1:numel(sys)
        [m, p] = ltimagphase_(sys{i}, ltiwspec_(sys{i}, w));
        plot(squeeze(p(1, 1, :)), 20 * log10(squeeze(m(1, 1, :)))); hold on
    end
    plot(-180, 0, 'r+');
    if ~held, hold off, end
    title('Nichols Chart'); xlabel('Open-Loop Phase (deg)'); ylabel('Open-Loop Gain (dB)'); grid on
end
function [s, w] = sigma(g, w)
    if nargin < 2, w = []; end
    w = ltiwspec_(g, w);
    h = freqresp(g, w);
    n = min(ltisize_(g));
    s = zeros(n, numel(w));
    for k = 1:numel(w), s(:, k) = svd(h(:, :, k)); end
    if nargout == 0
        semilogx(w, 20 * log10(s.')); title('Singular Values'); xlabel('Frequency (rad/s)'); ylabel('Singular Values (dB)'); grid on
        clear s w
    end
end
function b = bandwidth(g, db)
    if nargin < 2, db = -3; end
    g = ltineed_(g);
    k = abs(dcgain(g));
    if ~isfinite(k) || k == 0, b = NaN; if isinf(k), b = Inf; end, return, end
    f = @(w) log(reshape(ltimagphase_(g, w), [], 1)) - log(k) - db * log(10) / 20;
    w = ltifreq_(g); w = unique([w; w(end) * logspace(0, 3, 200)']);
    if g.Ts ~= 0, w = w(w <= pi / abs(g.Ts)); end
    i = find(f(w) < 0, 1);
    if isempty(i), b = Inf; elseif i == 1, b = w(1); else, b = bisect_(f, w(i-1), w(i)); end
end
function x = bisect_(f, a, b)
    fa = f(a);
    for k = 1:200
        x = (a + b) / 2; fx = f(x);
        if fx == 0 || b - a <= 4 * eps(b), return, end
        if (fx > 0) == (fa > 0), a = x; else, b = x; end
    end
end
function s = allmargin(g)
    g = ltineed_(g);
    if prod(ltisize_(g)) ~= 1, error('The margins are defined for models with one input and one output.'); end
    w = ltifreq_(g);
    w = unique([w; logspace(log10(w(1)) - 3, log10(w(end)) + 3, 4000)']);
    if g.Ts ~= 0, w = w(w <= pi / abs(g.Ts)); end
    lm = @(w) log(reshape(ltimagphase_(g, w), [], 1));
    ang = @(w) angle(-reshape(freqresp(g, w), [], 1));
    l = lm(w); a = ang(w);
    wc = [];
    for k = find((l(1:end-1) > 0) ~= (l(2:end) > 0)).', wc(end+1) = bisect_(lm, w(k), w(k+1)); end
    wp = [];
    for k = find((a(1:end-1) > 0) ~= (a(2:end) > 0) & abs(diff(a)) < pi / 2 & max(abs(a(1:end-1)), abs(a(2:end))) > 1e-9).', wp(end+1) = bisect_(ang, w(k), w(k+1)); end
    h = dcgain(g);
    if isfinite(h) && h < 0, wp = [0 wp]; end
    if g.Ts ~= 0
        h = evalfr(g, -1);
        if isfinite(h) && real(h) < 0, wp = unique([wp, pi / abs(g.Ts)]); if numel(wp) > 1 && wp(end) - wp(end-1) < 1e-8 * wp(end), wp(end-1) = []; end, end
    end
    gm = [];
    for v = wp, gm(end+1) = 1 / abs(freqresp(g, v)); end
    if any(wp == 0), gm(wp == 0) = 1 / abs(dcgain(g)); end
    pm = zeros(1, 0);
    for v = wc, pm(end+1) = angle(-freqresp(g, v)) * 180 / pi; end
    dm = mod(pm, 360) * pi / 180 ./ wc;
    if g.Ts ~= 0, dm = dm / abs(g.Ts); end
    ok = false;
    if g.InputDelay == 0, try, ok = isstable(feedback(g, 1)); end, end
    s = struct('GainMargin', gm, 'GMFrequency', wp, 'PhaseMargin', pm, 'PMFrequency', wc, 'DelayMargin', dm, 'DMFrequency', wc, 'Stable', ok);
end
function [gm, pm, wcg, wcp] = margin(g, varargin)
    if nargin > 1
        % margin(mag, phase, w)
        [gm, pm, wcg, wcp] = margindata_(g, varargin{:});
        return
    end
    s = allmargin(g);
    a = Inf; b = Inf; c = NaN; d = NaN;
    [~, k] = min(abs(log(s.GainMargin)));
    if ~isempty(k), a = s.GainMargin(k); c = s.GMFrequency(k); end
    [~, k] = min(abs(s.PhaseMargin));
    if ~isempty(k), b = s.PhaseMargin(k); d = s.PMFrequency(k); end
    if nargout > 0, gm = a; pm = b; wcg = c; wcp = d; return, end
    bode(g);
    subplot(2, 1, 1);
    if isfinite(c) && c > 0, xline(c, 'k:'); end
    if isfinite(d), xline(d, 'k:'); end
    yline(0, 'k:');
    title(sprintf('Gm = %.3g dB (at %.3g rad/s) ,  Pm = %.3g deg (at %.3g rad/s)', 20 * log10(a), c, b, d));
    subplot(2, 1, 2); yline(-180, 'k:');
end
function [gm, pm, wcg, wcp] = margindata_(m, p, w)
    m = log(m(:)); p = p(:); w = w(:);
    gm = Inf; pm = Inf; wcg = NaN; wcp = NaN;
    k = find((p(1:end-1) + 180) .* (p(2:end) + 180) <= 0, 1);
    if ~isempty(k)
        f = (-180 - p(k)) / (p(k+1) - p(k)); wcg = w(k) * (w(k+1) / w(k)) ^ f; gm = exp(-(m(k) + f * (m(k+1) - m(k))));
    end
    k = find(m(1:end-1) .* m(2:end) <= 0, 1);
    if ~isempty(k)
        f = -m(k) / (m(k+1) - m(k)); wcp = w(k) * (w(k+1) / w(k)) ^ f; pm = 180 + p(k) + f * (p(k+1) - p(k));
    end
end
function [n, w] = ltinorm_(g, kind)
    w = NaN;
    if isequal(kind, 2)
        n = Inf;
        if ~isstable(g), return, end
        [a, b, c, d] = ltiss_(g);
        if g.Ts == 0
            if any(d(:)), return, end
            n = sqrt(max(trace(c * lyap(a, b * b') * c'), 0));
        else
            n = sqrt(max(trace(c * dlyap(a, b * b') * c' + d * d'), 0));
        end
        return
    end
    % Peak gain: a grid, then golden section around the best point.
    f = @(w) ltipeak_(g, w);
    v = [0; ltifreq_(g)];
    y = f(v);
    [n, k] = max(y); w = v(k);
    if ~isfinite(n), n = Inf; return, end
    a = v(max(k - 1, 1)); b = v(min(k + 1, numel(v)));
    q = fminbnd(@(x) -f(x), a, b);
    if f(q) > n, n = f(q); w = q; end
end
function y = ltipeak_(g, w)
    y = zeros(size(w));
    for k = 1:numel(w)
        if w(k) == 0, h = dcgain(g); else, h = freqresp(g, w(k)); end
        if any(~isfinite(h(:))), y(k) = Inf; else, y(k) = norm(h); end
    end
end
function [r, k] = rlocus(varargin)
    [sys, style, k] = ltiargs_(varargin);
    g = sys{1};
    if prod(ltisize_(g)) ~= 1, error('The root locus needs a model with one input and one output.'); end
    [n, d] = ltitf_(g);
    n = n{1}; d = d{1};
    given = ~isempty(k);
    if ~given
        % Gains where the roots move: around |D/N| on the scale of the roots, and at breakaway points.
        q = roots(ltitrim_(ltisum_(conv(derive_(n), d), -conv(n, derive_(d)))));
        b = -polyval(d, q) ./ polyval(n, q);
        b = real(b(abs(imag(b)) < 1e-6 * abs(b) & real(b) > 0 & isfinite(b)));
        s = max(abs([roots(ltitrim_(d)); roots(ltitrim_(n)); 1e-3]));
        v = s * exp(1i * linspace(0.01, pi, 40));
        c = sort(abs(polyval(d, v) ./ polyval(n, v))); c = c(isfinite(c) & c > 0);
        if isempty(c), c = 1; end
        c = c(1:ceil(0.8 * end));
        k = [0, logspace(log10(min(c)) - 4, log10(max(c)) + 3, 400), b(:).', b(:).' * 1.001, b(:).' * 0.999];
        k = unique(k);
    end
    k = k(:).';
    m = max(numel(ltitrim_(n)), numel(ltitrim_(d))) - 1;
    r = NaN(m, numel(k));
    for i = 1:numel(k)
        q = roots(ltitrim_(d + k(i) * n));
        q = q(:); q(end+1:m, 1) = Inf;
        if i > 1
            % Follow the branches: nearest root first.
            old = r(:, i-1); new = NaN(m, 1);
            e = abs(old - q.'); e(isnan(e)) = 0;
            for j = 1:m
                [~, at] = min(e(:)); [x, y] = ind2sub([m m], at);
                new(x) = q(y); e(x, :) = Inf; e(:, y) = Inf;
            end
            q = new;
        end
        r(:, i) = q;
    end
    if nargout > 0, return, end
    held = ishold;
    r(~isfinite(r)) = NaN;
    plot(real(r).', imag(r).'); hold on
    p = roots(ltitrim_(d)); z = roots(ltitrim_(n));
    plot(real(p), imag(p), 'kx', real(z), imag(z), 'ko');
    s = 3 * max([abs([p(:); z(:)]); 0.5]);
    if ~given, axis([-s s -s s]); end
    ltiplane_(g);
    if ~held, hold off, end
    title('Root Locus');
    clear r k
end
function p = derive_(p)
    n = numel(p) - 1;
    p = p(1:n) .* (n:-1:1);
    if isempty(p), p = 0; end
end

% --- state feedback and matrix equations ---
function c = ctrb(a, b)
    if nargin == 1, [a, b] = ssdata(a); end
    if size(a, 1) ~= size(a, 2) || size(a, 1) ~= size(b, 1), error('A must be square with as many rows as B.'); end
    c = b; x = b;
    for k = 2:size(a, 1), x = a * x; c = [c, x]; end
end
function o = obsv(a, c)
    if nargin == 1, [a, ~, c] = ssdata(a); end
    o = ctrb(a.', c.').';
end
function w = gram(g, kind)
    if nargin < 2, kind = 'c'; end
    if ~isstable(g), error('Control:analysis:gram', 'The gramians exist for stable models only.'); end
    [a, b, c] = ssdata(g);
    if kind(1) == 'o', a = a'; b = c'; end
    if g.Ts == 0, w = lyap(a, b * b'); else, w = dlyap(a, b * b'); end
end
function x = lyap(a, b, c)
    % A X + X A' + Q = 0, or A X + X B + C = 0
    if nargin < 3, c = b; b = a'; end
    n = size(a, 1); m = size(b, 1);
    if size(a, 2) ~= n || size(b, 2) ~= m || ~isequal(size(c), [n m]), error('Control:foundation:lyap', 'The sizes of the matrices do not agree.'); end
    if n * m <= 225
        k = kron(eye(m), a) + kron(b.', eye(n));
        if rcond(k) < eps, error('Control:foundation:lyapSingular', 'The solution of this Lyapunov equation does not exist or is not unique.'); end
        x = reshape(-k \ c(:), n, m);
    else
        [u, d] = eig(a); [v, e] = eig(b);
        s = diag(d) + diag(e).';
        x = zeros(n, m);
        for k = 1:4
            r = a * x + x * b + c;
            x = x - u * ((u \ r * v) ./ s) / v;
        end
        if isreal(a) && isreal(b) && isreal(c), x = real(x); end
        if any(~isfinite(x(:))), error('Control:foundation:lyapSingular', 'The solution of this Lyapunov equation does not exist or is not unique.'); end
    end
    if nargin < 3 && isequal(c, c'), x = (x + x') / 2; end
end
function x = dlyap(a, q, c)
    % A X A' - X + Q = 0, or A X B - X + C = 0
    b = a';
    if nargin > 2, b = q; q = c; end
    n = size(a, 1); m = size(b, 1);
    if size(a, 2) ~= n || size(b, 2) ~= m || ~isequal(size(q), [n m]), error('Control:foundation:lyap', 'The sizes of the matrices do not agree.'); end
    if n * m > 225 && max(abs(eig(a))) < 1 && max(abs(eig(b))) < 1
        x = q;
        for k = 1:60
            d = a * x * b; x = x + d; a = a * a; b = b * b;
            if norm(d, 'fro') <= eps * norm(x, 'fro'), break, end
        end
    else
        k = eye(n * m) - kron(b.', a);
        if rcond(k) < eps, error('Control:foundation:lyapSingular', 'The solution of this Lyapunov equation does not exist or is not unique.'); end
        x = reshape(k \ q(:), n, m);
    end
    if nargin < 3 && isequal(q, q'), x = (x + x') / 2; end
end
function [x, l, g] = care(a, b, q, r, s, e)
    % A'X + XA - (XB + S) R^-1 (B'X + S') + Q = 0
    n = size(a, 1); m = size(b, 2);
    if nargin < 3 || isempty(q), q = eye(n); end
    if nargin < 4 || isempty(r), r = eye(m); end
    if nargin < 5 || isempty(s), s = zeros(n, m); end
    if nargin > 5 && ~isempty(e) && ~isequal(e, eye(n)), a = a / e; q = e' \ q / e; s = e' \ s; else, e = eye(n); end
    riccheck_(a, b, q, r, s);
    a1 = a - b * (r \ s'); q1 = q - s * (r \ s'); w = b * (r \ b');
    h = [a1, -w; -q1, -a1'];
    % Matrix sign function by Newton's method with determinant scaling.
    z = h; ok = false;
    for k = 1:100
        if rcond(z) < 1e-18 || any(~isfinite(z(:))), break, end
        c = 1;
        if k < 20, c = abs(det(z)) ^ (-1 / (2 * n)); if ~(c > 1e-6 && c < 1e6), c = 1; end, end
        y = (c * z + inv(z) / c) / 2;
        d = norm(y - z, 1); z = y;
        if d <= 1e-13 * norm(z, 1), ok = true; break, end
    end
    if ~ok && k == 100, ok = d < 1e-6 * norm(z, 1); end
    if ~ok, error('Control:foundation:care', 'The Riccati equation has no stabilizing solution: the Hamiltonian matrix has eigenvalues on the imaginary axis.'); end
    x = [z(1:n, n+1:end); z(n+1:end, n+1:end) + eye(n)] \ -[z(1:n, 1:n) + eye(n); z(n+1:end, 1:n)];
    x = real(x + x') / 2;
    for k = 1:3
        % Newton-Kleinman refinement
        f = a1 - w * x;
        if any(real(eig(f)) >= 0), error('Control:foundation:care', 'The Riccati equation has no stabilizing solution. Check that (A,B) is stabilizable.'); end
        y = lyap(f', q1 + x * w * x);
        d = norm(y - x, 1); x = (y + y') / 2;
        if d <= 1e-14 * norm(x, 1), break, end
    end
    g = r \ (b' * x + s');
    l = eig(a - b * g);
    x = e' * x * e; g = g * e;
end
function riccheck_(a, b, q, r, s)
    n = size(a, 1); m = size(b, 2);
    if ~isnumeric(a) || ~isequal(size(a), [n n], size(q)) || size(b, 1) ~= n || ~isequal(size(r), [m m]) || ~isequal(size(s), [n m]) || n == 0
        error('Control:foundation:riccatiSize', 'The sizes of the matrices A, B, Q, R and N do not agree.');
    end
    if any(~isfinite([a(:); b(:); q(:); r(:); s(:)])), error('Control:foundation:riccatiSize', 'The matrices must be finite.'); end
    if rcond(r) < eps, error('Control:foundation:riccatiR', 'The weighting matrix R must be invertible.'); end
end
function [x, k, l] = icare(a, b, q, varargin)
    if nargin < 3, q = []; end
    [x, l, k] = care(a, b, q, varargin{:});
end
function [x, l, g] = dare(a, b, q, r, s, e)
    % A'XA - X - (A'XB + S)(B'XB + R)^-1 (B'XA + S') + Q = 0, by the doubling algorithm
    n = size(a, 1); m = size(b, 2);
    if nargin < 3 || isempty(q), q = eye(n); end
    if nargin < 4 || isempty(r), r = eye(m); end
    if nargin < 5 || isempty(s), s = zeros(n, m); end
    if nargin > 5 && ~isempty(e) && ~isequal(e, eye(n)), a = e \ a; b = e \ b; else, e = []; end
    riccheck_(a, b, q, r, s);
    f = a - b * (r \ s'); h = q - s * (r \ s'); w = b * (r \ b');
    ok = false; i = eye(n);
    for k = 1:100
        t = i + w * h;
        if rcond(t) < eps * eps || any(~isfinite(t(:))), break, end
        u = t \ f; v = (t \ w);
        h2 = h + f' * h * u;
        w = w + f * v * f'; f = f * u;
        w = (w + w') / 2;
        d = norm(h2 - h, 1); h = (h2 + h2') / 2;
        if d <= 1e-15 * norm(h, 1), ok = true; break, end
    end
    x = h;
    g = (b' * x * b + r) \ (b' * x * a + s');
    l = eig(a - b * g);
    if ~ok || any(abs(l) >= 1), error('Control:foundation:dare', 'The Riccati equation has no stabilizing solution. Check that (A,B) is stabilizable and (Q,A) detectable.'); end
    if ~isempty(e), x = (e' \ x) / e; x = (x + x') / 2; end
end
function [x, k, l] = idare(a, b, q, varargin)
    if nargin < 3, q = []; end
    [x, l, k] = dare(a, b, q, varargin{:});
end
function [k, s, e] = lqr(a, b, q, r, n)
    if isa(a, 'lti')
        if nargin < 4, n = []; else, n = r; end
        ts = a.Ts; r = q; q = b;
        [a, b] = ssdata(a);
        if ts ~= 0, [k, s, e] = dlqr(a, b, q, r, n); return, end
    elseif nargin < 5, n = [];
    end
    [s, e, k] = care(a, b, q, r, n);
end
function [k, s, e] = dlqr(a, b, q, r, n)
    if nargin < 5, n = []; end
    [s, e, k] = dare(a, b, q, r, n);
end
function [k, s, e] = lqry(g, q, r, n)
    [a, b, c, d] = ssdata(g);
    if nargin < 4, n = zeros(size(c, 1), size(b, 2)); end
    q1 = c' * q * c; r1 = r + d' * q * d + d' * n + n' * d; n1 = c' * (q * d + n);
    if g.Ts == 0, [k, s, e] = lqr(a, b, q1, r1, n1); else, [k, s, e] = dlqr(a, b, q1, r1, n1); end
end
function [k, s, e] = lqi(g, varargin)
    % Integral action on the outputs: states [x; integral of r - y]
    [a, b, c, d] = ssdata(g);
    n = size(a, 1); p = size(c, 1);
    if g.Ts == 0, [k, s, e] = lqr([a, zeros(n, p); -c, zeros(p)], [b; -d], varargin{:});
    else, h = abs(g.Ts); [k, s, e] = dlqr([a, zeros(n, p); -c * h, eye(p)], [b; -d * h], varargin{:});
    end
end
function [l, p, e] = lqe(a, g, c, q, r, n)
    if nargin < 6, n = zeros(size(q, 1), size(r, 1)); end
    [p, e, k] = care(a', c', g * q * g', r, g * n);
    l = k';
end
function [l, m, p, e] = dlqe(a, g, c, q, r)
    [m, e] = dare(a', c', g * q * g', r);
    l = m * c' / (c * m * c' + r);
    p = (eye(size(a)) - l * c) * m;
end
function [kest, l, p] = kalman(g, q, r, n)
    % Inputs of g are [u; w], where w is the process noise.
    [a, b, c, d] = ssdata(g);
    m = size(q, 1); u = size(b, 2) - m; i = u+1:u+m; j = 1:u;
    if u < 0, error('Control:design:kalman', 'The covariance QN has more rows than the model has inputs.'); end
    if nargin < 4, n = zeros(m, size(c, 1)); end
    w = b(:, i); h = d(:, i);
    q1 = w * q * w'; r1 = r + h * n + n' * h' + h * q * h'; n1 = w * (q * h' + n);
    if g.Ts == 0, [p, ~, k] = care(a', c', q1, r1, n1); else, [p, ~, k] = dare(a', c', q1, r1, n1); end
    l = k';
    nx = size(a, 1); ny = size(c, 1);
    kest = ss(a - l * c, [b(:, j) - l * d(:, j), l], [c; eye(nx)], [d(:, j), zeros(ny); zeros(nx, u + ny)], g.Ts);
end
function e = estim(g, l)
    [a, b, c, d] = ssdata(g);
    n = size(a, 1); p = size(c, 1);
    e = ss(a - l * c, l, [c; eye(n)], zeros(p + n, p), g.Ts);
end
function r = reg(g, k, l)
    [a, b, c, d] = ssdata(g);
    r = ss(a - b * k - l * c + l * d * k, l, -k, zeros(size(k, 1), size(c, 1)), g.Ts);
end
function k = acker(a, b, p)
    n = size(a, 1);
    if size(b, 2) ~= 1 || numel(p) ~= n, error('Control:design:acker', 'acker needs one input and as many poles as states.'); end
    c = ctrb(a, b);
    if rcond(c) < eps, error('Control:design:acker', 'The system must be controllable.'); end
    k = c' \ [zeros(n - 1, 1); 1];
    k = k' * polyvalm(ltiroots_(p), a);
end
function [k, prec] = place(a, b, p)
    % Eigenvectors are chosen from their admissible subspaces to be as independent as possible.
    n = size(a, 1); p = p(:);
    if numel(p) ~= n || size(a, 2) ~= n || size(b, 1) ~= n, error('Control:design:place1', 'The number of poles must equal the number of states.'); end
    if any(~isfinite(p)) || abs(sum(imag(p))) > 1e-8 * max(abs(p)), error('Control:design:place2', 'Complex poles must come in conjugate pairs.'); end
    r = rank(b);
    for q = p.'
        if sum(abs(p - q) < 1e-10 * max(1, abs(q))) > r, error('Control:design:place3', 'The "place" command cannot place poles with multiplicity greater than rank(B).'); end
    end
    if rank(ctrb(a, b)) < n && size(a, 1) <= 10, error('Control:design:place4', 'The system must be controllable.'); end
    p = [sort(real(p(imag(p) == 0))); p(imag(p) > 0)];
    m = numel(p);
    s = cell(1, m); v = zeros(n, m); w = zeros(size(b, 2), m);
    for i = 1:m
        [~, ~, x] = svd([[real(p(i)) * eye(n) - a, -imag(p(i)) * eye(n), b, zeros(size(b))]; [imag(p(i)) * eye(n), real(p(i)) * eye(n) - a, zeros(size(b)), b]]);
        x = x(:, 2*n+1:end);
        s{i} = [x(1:n, :) + 1i * x(n+1:2*n, :); x(2*n+1:2*n+size(b, 2), :) + 1i * x(2*n+size(b, 2)+1:end, :)];
        if imag(p(i)) == 0, s{i} = real([x(1:n, :), x(n+1:2*n, :); x(2*n+1:2*n+size(b, 2), :), x(2*n+size(b, 2)+1:end, :)]); end
        c = s{i} * cos((1:size(s{i}, 2))' * i);
        v(:, i) = c(1:n) / norm(c(1:n)); w(:, i) = c(n+1:end) / norm(c(1:n));
    end
    pairs = imag(p) ~= 0;
    if size(b, 2) > 1
        for sweep = 1:20
            for i = 1:m
                % Direction orthogonal to all the other eigenvectors, projected on the admissible ones
                o = v(:, [1:i-1, i+1:m]); o = [o, conj(o(:, pairs([1:i-1, i+1:m])))];
                if pairs(i), o = [o, conj(v(:, i))]; end
                y = v(:, i); y = y - o * (pinv_(o) * y);
                if norm(y) < 1e-8, continue, end
                c = s{i} * (pinv_(s{i}(1:n, :)) * (y / norm(y)));
                q = norm(c(1:n));
                if q < 1e-8, continue, end
                v(:, i) = c(1:n) / q; w(:, i) = c(n+1:end) / q;
            end
        end
    end
    v = [real(v), imag(v(:, pairs))]; w = [real(w), imag(w(:, pairs))];
    k = w / v;
    e = eig(a - b * k); d = 0; q = [p; conj(p(pairs))];
    for i = 1:n, [t, j] = min(abs(e - q(i))); d = max(d, t / max(abs(q(i)), 1e-3)); e(j) = []; end
    prec = floor(-log10(max(d, 1e-16)));
    if d > 0.1, warning('Control:design:place', 'The pole locations are more than 10%% in error.'); end
end
function x = pinv_(a)
    if isempty(a), x = zeros(size(a, 2), size(a, 1)); else, x = (a' * a + 1e-14 * eye(size(a, 2))) \ a'; end
end

% --- PID tuning ---
function [c, info] = pidtune(g, kind, wc, varargin)
    % Phase margin of 60 degrees at the highest crossover that leaves a good gain margin.
    if nargin < 2, kind = 'PID'; end
    if nargin < 3, wc = []; end
    if ~(ischar(kind) || isstring(kind)), kind = 'PID'; end
    kind = upper(char(kind));
    if ~any(strcmp(kind, {'P', 'I', 'PI', 'PD', 'PDF', 'PID', 'PIDF'})), error('Control:design:pidtune', 'Unknown controller type ''%s''.', kind); end
    g = ltineed_(g);
    if prod(ltisize_(g)) ~= 1, error('Control:design:pidtune', 'pidtune needs a plant with one input and one output.'); end
    pm = 60;
    if isstruct(wc)
        if isfield(wc, 'PhaseMargin'), pm = wc.PhaseMargin; end
        if isfield(wc, 'CrossoverFrequency'), wc = wc.CrossoverFrequency; else, wc = []; end
    end
    ts = g.Ts;
    flip = dcsign_(g) < 0 && isstable(g);
    if flip, g = -g; end
    if isempty(wc)
        w = ltifreq_(g);
        w = logspace(log10(w(1)), log10(w(end)), 120);
        if ts, w = w(w < 0.3 * pi / ts); end
    else, w = wc;
    end
    best = []; score = -Inf;
    [m, p] = ltimagphase_(g, w(:));
    m = m(:); p = p(:);
    % Speeds far above the plant's own are not worth their control effort.
    f = 1; if isfinite(dcgain(g)) && isempty(wc), f = abs(dcgain(g)); end
    for i = 1:numel(w)
        for q = [pm, pm + 10, pm - 10, pm - 20, pm - 30]
            [k, phi] = pidshape_(kind, w(i), q - 180 - p(i), ts);
            if isempty(k), continue, end
            k(1:3) = k(1:3) / (m(i) * k(5));
            [ok, gm] = pidcheck_(g, k, ts);
            if ~ok, continue, end
            v = log(w(i)) * 0.6 - 4 * max(0, log(2.5 / gm)) - abs(q - pm) * 0.06;
            if isempty(wc) && isfinite(f), v = v - 1.2 * max(0, log(1 / (m(i) / f) / 2.5)); end
            % A PI controller needs some lag for its integral action to be quick.
            if strcmp(kind, 'PI'), v = v - 1.5 * max(0, 1 - k(2) / (0.6 * w(i) * abs(k(1)))); end
            if ~isempty(wc), v = gm - abs(q - pm); end
            if v > score, score = v; best = [k(1:4), w(i), q]; end
        end
    end
    if isempty(best)
        c = pid(0, 0, 0, 0); c.Ts = ts;
        warning('Control:design:pidtuneFail', 'No stabilizing controller of this type was found.');
        info = struct('Stable', false, 'CrossoverFrequency', NaN, 'PhaseMargin', NaN);
        return
    end
    if flip, best(1:3) = -best(1:3); g = -g; end
    c = pid(best(1), best(2), best(3), best(4)); c.Ts = ts;
    s = allmargin(g * tf(c));
    info = struct('Stable', true, 'CrossoverFrequency', best(5), 'PhaseMargin', min([abs(s.PhaseMargin), Inf]));
end
function s = dcsign_(g)
    [~, ~, k] = ltizpk_(g); [z, p] = ltizpk_(g);
    s = sign(real(k * prod(-z{1}(z{1} ~= 0)) / prod(-p{1}(p{1} ~= 0))));
    if g.Ts ~= 0, s = sign(real(k * prod(1 - z{1}(abs(z{1} - 1) > 1e-9)) / prod(1 - p{1}(abs(p{1} - 1) > 1e-9)))); end
end
function [k, phi] = pidshape_(kind, w, phi, ts)
    % Gains [Kp Ki Kd Tf |C|] of a controller with phase phi (degrees) at w, up to a factor.
    phi = mod(phi + 180, 360) - 180;
    k = [];
    if ts, phi = phi + 90 * w * ts / pi * any(kind == 'I'); end
    t = 0; x = 0;
    if any(kind == 'F'), t = 1 / (20 * w); end
    switch kind
        case 'P', if phi > 12, return, end, k = [1 0 0];
        case 'I', if phi + 90 > 12, return, end, k = [0 w 0];
        case 'PI'
            if phi < -80 || phi > 0, return, end
            % Keep some integral action even when no lag is needed.
            k = [1, w * tand(max(-phi, 5)), 0];
        case {'PD', 'PDF'}
            if phi > 80, return, end
            k = [1, 0, tand(max(phi, 0)) / w];
        otherwise
            if phi < -80 || phi > 70, return, end
            % Double zero: phase 2 atan(w T) - 90
            T = tand((phi + 90) / 2) / w;
            k = [2 * T, 1, T ^ 2];
            if phi < -45, k = [1, w * tand(-phi), 0]; end
    end
    k(4) = t;
    c = k(1) + k(2) / (1i * w) + k(3) * 1i * w / (1i * w * t + 1);
    k(5) = abs(c);
end
function [ok, gm] = pidcheck_(g, k, ts)
    c = pid(k(1), k(2), k(3), k(4)); c.Ts = ts;
    l = tf(g) * tf(c);
    if l.InputDelay ~= 0
        [n, d] = pade(l.InputDelay * max(ts, ts == 0), 4); l.InputDelay = 0;
        if ts == 0, l = l * tf(n, d); end
    end
    ok = false; gm = 0;
    [n, d] = ltitf_(l);
    q = roots(ltitrim_(n{1} + d{1}));
    if ts == 0, ok = all(real(q) < 0); else, ok = all(abs(q) < 1); end
    if ~ok, return, end
    % Largest common factor on the loop gain, up or down, that keeps stability
    gm = 4;
    for f = [1.5 2 2.5 3 4]
        q = roots(ltitrim_(f * n{1} + d{1}));
        if ts == 0, s = all(real(q) < 0); else, s = all(abs(q) < 1); end
        if ~s, gm = f / 1.25; return, end
    end
end

% --- partial fractions ---
function [r, p, k] = residue(b, a, k)
    if nargin == 3
        % Back to polynomials from residues, poles and direct term
        res = b(:); pol = a(:);
        a = ltiroots_(pol); b = 0; m = 0;
        for i = 1:numel(res)
            if i > 1 && abs(pol(i) - pol(i-1)) < 1e-3 * max(1, abs(pol(i))), m = m + 1; else, m = 1; end
            q = pol; j = find(abs(q - pol(i)) < 1e-3 * max(1, abs(pol(i))));
            q(j(1:m)) = [];
            b = ltisum_(b, res(i) * ltiroots0_(q));
        end
        if ~isempty(k), b = ltisum_(b, conv(k(:).', a)); end
        if norm(imag(b)) <= 1e-10 * norm(b), b = real(b); end
        r = b; p = a;
        return
    end
    b = ltitrim_(b(:).'); a = ltitrim_(a(:).');
    if ~any(a), error('The denominator must not be zero.'); end
    b = b / a(1); a = a / a(1);
    k = [];
    if numel(b) >= numel(a), [k, b] = deconv(b, a); b = ltitrim_(b); end
    p = reshape(roots(a), [], 1);
    [~, i] = sort(abs(p), 'descend'); p = p(i);
    n = numel(p); r = zeros(n, 1);
    % Gather multiple poles and use their mean.
    q = p; p = zeros(0, 1); m = zeros(0, 1);
    while ~isempty(q)
        j = abs(q - q(1)) < 1e-3 * max(1, abs(q(1)));
        c = sum(j); v = mean(q(j));
        if abs(imag(v)) < 1e-12 * abs(v), v = real(v); end
        p = [p; v * ones(c, 1)]; m = [m; (1:c)']; q = q(~j);
    end
    % Residues from the linear system of coefficients
    M = zeros(n);
    for i = 1:n
        j = find(abs(p - p(i)) < 1e-12 * max(1, abs(p(i)))); q = p; q(j(1:m(i))) = [];
        c = ltiroots0_(q); M(end-numel(c)+1:end, i) = c.';
    end
    if n > 0, r = M \ [zeros(n - numel(b), 1); b(:)]; end
    if all(abs(imag(r)) < 1e-14 * max(abs(r))), r = real(r); end
end
function p = ltiroots0_(r)
    p = 1;
    for x = r(:).', p = conv(p, [1 -x]); end
end
