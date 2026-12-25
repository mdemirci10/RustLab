% Signal processing.

% --- helpers ---
function [x, back] = sigcol_(x)
    % Work on columns; back tells that a row must be returned.
    if ~isnumeric(x) && ~islogical(x), error('signal:input', 'The signal must be a numeric array.'); end
    back = isrow(x) && ~isscalar(x);
    if back, x = x.'; end
    if ~isfloat(x), x = double(x); end
end
function n = sigcount_(n, what)
    if ~isnumeric(n) || ~isscalar(n) || ~(n >= 0) || n ~= round(n) || n > 1e8, error('signal:count', '%s must be a nonnegative integer.', what); end
    n = double(n);
end
function [args, found] = sigflag_(args, varargin)
    % Take one of the given words out of an argument list.
    found = '';
    for k = numel(args):-1:1
        if ischar(args{k}) || (isstring(args{k}) && isscalar(args{k}))
            if any(strcmpi(char(args{k}), varargin)), found = lower(char(args{k})); args(k) = []; end
        end
    end
end
function v = sigarg_(args, k, d)
    v = d;
    if numel(args) >= k && ~isempty(args{k}), v = args{k}; end
end
function w = sigwin_(w, n)
    if isscalar(w), w = hamming(w); end
    w = w(:);
end

% --- windows ---
function w = cosine_(n, args, a)
    n = sigcount_(n, 'The window length');
    if ~isempty(args) && strcmp(args{1}, 'periodic'), m = n; else, m = n - 1; end
    if n == 1, w = 1; return, end
    t = 2 * pi * (0:n-1)' / m;
    w = a(1) * ones(n, 1);
    for k = 2:numel(a), w = w + (-1) ^ (k - 1) * a(k) * cos((k - 1) * t); end
    if m == n - 1, w = (w + flipud(w)) / 2; end
end
function w = hamming(n, varargin), w = cosine_(n, varargin, [0.54 0.46]); end
function w = hann(n, varargin), w = cosine_(n, varargin, [0.5 0.5]); end
function w = hanning(n, varargin)
    if nargin > 1 && strcmp(varargin{1}, 'periodic'), w = hann(n, 'periodic'); return, end
    w = hann(n + 2); w = w(2:end-1);
end
function w = blackman(n, varargin), w = max(cosine_(n, varargin, [0.42 0.5 0.08]), 0); end
function w = blackmanharris(n, varargin), w = cosine_(n, varargin, [0.35875 0.48829 0.14128 0.01168]); end
function w = nuttallwin(n, varargin), w = cosine_(n, varargin, [0.3635819 0.4891775 0.1365995 0.0106411]); end
function w = flattopwin(n, varargin), w = cosine_(n, varargin, [0.21557895 0.41663158 0.277263158 0.083578947 0.006947368]); end
function w = rectwin(n), w = ones(sigcount_(n, 'The window length'), 1); end
function w = boxcar(n), w = rectwin(n); end
function w = bartlett(n)
    n = sigcount_(n, 'The window length');
    if n == 1, w = 1; else, w = 1 - abs(2 * (0:n-1)' / (n - 1) - 1); end
end
function w = triang(n)
    n = sigcount_(n, 'The window length');
    w = 1 - abs(2 * (0:n-1)' - (n - 1)) / (n + mod(n, 2));
end
function w = kaiser(n, beta)
    n = sigcount_(n, 'The window length');
    if nargin < 2, beta = 0.5; end
    if n == 1, w = 1; return, end
    w = besseli(0, beta * sqrt(max(1 - (2 * (0:n-1)' / (n - 1) - 1) .^ 2, 0))) / besseli(0, beta);
end
function w = gausswin(n, a)
    if nargin < 2, a = 2.5; end
    n = sigcount_(n, 'The window length');
    if n == 1, w = 1; return, end
    w = exp(-0.5 * (a * (2 * (0:n-1)' / (n - 1) - 1)) .^ 2);
end
function w = tukeywin(n, r)
    n = sigcount_(n, 'The window length');
    if nargin < 2, r = 0.5; end
    if r <= 0, w = rectwin(n); return, elseif r >= 1, w = hann(n); return, end
    t = linspace(0, 1, n)'; t = min(t, 1 - t); if n == 1, w = 1; return, end
    w = ones(n, 1);
    k = t < r / 2;
    w(k) = (1 + cos(2 * pi / r * (t(k) - r / 2))) / 2;
end
function w = parzenwin(n)
    n = sigcount_(n, 'The window length');
    t = abs((0:n-1)' - (n - 1) / 2) / (n / 2);
    w = 2 * (1 - t) .^ 3;
    k = t <= 0.5;
    w(k) = 1 - 6 * t(k) .^ 2 .* (1 - t(k));
end
function w = chebwin(n, r)
    n = sigcount_(n, 'The window length');
    if nargin < 2, r = 100; end
    if n < 2, w = ones(n, 1); return, end
    b = cosh(acosh(10 ^ (r / 20)) / (n - 1));
    x = b * cos(pi * (0:n-1)' / n);
    p = zeros(n, 1);
    k = abs(x) <= 1;
    p(k) = cos((n - 1) * acos(x(k)));
    p(~k) = sign(x(~k)) .^ (n - 1) .* cosh((n - 1) * acosh(abs(x(~k))));
    if mod(n, 2)
        w = real(fft(p)); m = (n + 1) / 2;
        w = [w(m:-1:2); w(1:m)];
    else
        w = real(fft(p .* exp(1i * pi * (0:n-1)' / n))); m = n / 2 + 1;
        w = [w(m:-1:2); w(2:m)];
    end
    w = w / max(w);
end
function w = window(f, n, varargin), w = f(n, varargin{:}); end

% --- analog prototypes: zeros, poles and gain for a cutoff of 1 rad/s ---
function [z, p, k] = buttap(n)
    n = sigcount_(n, 'The filter order');
    z = zeros(0, 1);
    p = exp(1i * pi * (2 * (1:n)' + n - 1) / (2 * n));
    if mod(n, 2), p((n + 1) / 2) = -1; end
    k = 1;
end
function [z, p, k] = cheb1ap(n, rp)
    [z, p] = buttap(n);
    e = sqrt(10 ^ (rp / 10) - 1);
    m = asinh(1 / e) / n;
    p = sinh(m) * real(p) + 1i * cosh(m) * imag(p);
    k = real(prod(-p));
    if ~mod(n, 2), k = k / sqrt(1 + e ^ 2); end
end
function [z, p, k] = cheb2ap(n, rs)
    [z, p] = buttap(n);
    m = asinh(sqrt(10 ^ (rs / 10) - 1)) / n;
    p = 1 ./ (sinh(m) * real(p) + 1i * cosh(m) * imag(p));
    c = cos(pi * (2 * (1:n)' - 1) / (2 * n));
    if mod(n, 2), c((n + 1) / 2) = []; end
    z = 1i ./ c;
    k = real(prod(-p) / prod(-z));
end
function v = landen_(k)
    v = [];
    while k > eps && numel(v) < 12, k = (k / (1 + sqrt((1 - k) * (1 + k)))) ^ 2; v(end+1) = k; end
end
function w = cde_(u, k)
    % Jacobi cd(uK, k) by ascending Landen transformations; sn(uK) = cd((1-u)K).
    w = cos(u * pi / 2);
    for v = fliplr(landen_(k)), w = (1 + v) * w ./ (1 + v * w .^ 2); end
end
function u = acde_(w, k)
    for v = landen_(k), w = 2 * w ./ ((1 + v) * (1 + sqrt(1 - (w * k) .^ 2))); k = v; end
    u = 2 / pi * acos(w);
end
function [z, p, k] = ellipap(n, rp, rs)
    n = sigcount_(n, 'The filter order');
    if n > 30 || ~(rp > 0) || ~(rs > rp), error('signal:ellip', 'The stopband attenuation must exceed the passband ripple.'); end
    ep = sqrt(10 ^ (rp / 10) - 1); k1 = ep / sqrt(10 ^ (rs / 10) - 1);
    if n == 1, z = zeros(0, 1); p = -1 / ep; k = -p; return, end
    u = (2 * (1:floor(n / 2))' - 1) / n;
    q = sqrt((1 - k1) * (1 + k1));
    % Selectivity from the degree equation
    m = sqrt(1 - (q ^ n * prod(cde_(1 - u, q)) ^ 4) ^ 2);
    z = 1i ./ (m * cde_(u, m));
    v = -1i / n * (1 - acde_(1i / ep, k1));
    p = 1i * cde_(u - 1i * v, m);
    z = [z; conj(z)]; p = [p; conj(p)];
    if mod(n, 2), p(end+1, 1) = real(1i * cde_(1 - 1i * v, m)); end
    k = real(prod(-p) / prod(-z));
    if ~mod(n, 2), k = k / sqrt(1 + ep ^ 2); end
end
function [z, p, k] = besselap(n)
    n = sigcount_(n, 'The filter order');
    if n > 25, error('signal:bessel', 'The order must not exceed 25.'); end
    i = 0:n;
    c = exp(gammaln(2 * n - i + 1) - gammaln(i + 1) - gammaln(n - i + 1) - (n - i) * log(2));
    p = roots(fliplr(c)) / c(1) ^ (1 / n);
    z = zeros(0, 1); k = 1;
end

% --- IIR design ---
function varargout = iirfinish_(nout, z, p, k, wn, rest)
    % Move the prototype to the wanted band and, unless analog, to the z plane.
    wn = double(wn(:).');
    if isempty(wn) || numel(wn) > 2, error('signal:cutoff', 'The cutoff frequency must have one or two elements.'); end
    [rest, analog] = sigflag_(rest, 's');
    [rest, kind] = sigflag_(rest, 'low', 'high', 'stop', 'bandpass', 'z');
    if isempty(analog)
        if any(~(wn > 0 & wn < 1)), error('signal:cutoff', 'The cutoff frequencies must be within the interval of (0,1).'); end
        wn = 4 * tan(pi * wn / 2);
    elseif any(~(wn > 0)), error('signal:cutoff', 'The cutoff frequencies must be positive.');
    end
    if ~isempty(rest), error('signal:type', 'Unknown filter type.'); end
    if numel(wn) == 2
        if wn(1) >= wn(2), error('signal:cutoff', 'The cutoff frequencies must increase.'); end
        if strcmp(kind, 'stop'), [z, p, k] = zpkband_(z, p, k, sqrt(prod(wn)), wn(2) - wn(1), true);
        else, [z, p, k] = zpkband_(z, p, k, sqrt(prod(wn)), wn(2) - wn(1), false);
        end
    elseif strcmp(kind, 'high')
        k = k * real(prod(-z) / prod(-p));
        d = numel(p) - numel(z);
        z = [wn ./ z; zeros(d, 1)]; p = wn ./ p;
    else
        k = k * wn ^ (numel(p) - numel(z));
        z = z * wn; p = p * wn;
    end
    if isempty(analog), [z, p, k] = bilinear(z, p, k, 2); end
    varargout = filterform_(nout, z, p, k);
end
function out = filterform_(nout, z, p, k)
    if nout <= 2, [b, a] = zp2tf(z, p, k); out = {b, a};
    elseif nout == 3, out = {z, p, k};
    else, [a, b, c, d] = zp2ss(z, p, k); out = {a, b, c, d};
    end
end
function [z, p, k] = zpkband_(z, p, k, w0, bw, stop)
    d = numel(p) - numel(z);
    if stop
        k = k * real(prod(-z) / prod(-p));
        z = bw / 2 ./ z; p = bw / 2 ./ p;
        extra = [1i * w0 * ones(d, 1); -1i * w0 * ones(d, 1)];
    else
        k = k * bw ^ d;
        z = z * bw / 2; p = p * bw / 2;
        extra = zeros(d, 1);
    end
    q = sqrt(z .^ 2 - w0 ^ 2); z = [z + q; z - q; extra];
    q = sqrt(p .^ 2 - w0 ^ 2); p = [p + q; p - q];
end
function varargout = butter(n, wn, varargin)
    [z, p, k] = buttap(iirorder_(n));
    [varargout{1:max(nargout, 1)}] = iirfinish_(nargout, z, p, k, wn, varargin);
end
function varargout = cheby1(n, rp, wn, varargin)
    [z, p, k] = cheb1ap(iirorder_(n), iirripple_(rp));
    [varargout{1:max(nargout, 1)}] = iirfinish_(nargout, z, p, k, wn, varargin);
end
function varargout = cheby2(n, rs, wn, varargin)
    [z, p, k] = cheb2ap(iirorder_(n), iirripple_(rs));
    [varargout{1:max(nargout, 1)}] = iirfinish_(nargout, z, p, k, wn, varargin);
end
function varargout = ellip(n, rp, rs, wn, varargin)
    [z, p, k] = ellipap(iirorder_(n), iirripple_(rp), iirripple_(rs));
    [varargout{1:max(nargout, 1)}] = iirfinish_(nargout, z, p, k, wn, varargin);
end
function varargout = besself(n, wn, varargin)
    [z, p, k] = besselap(iirorder_(n));
    [varargout{1:max(nargout, 1)}] = iirfinish_(nargout, z, p, k, wn, [varargin, {'s'}]);
end
function n = iirorder_(n)
    n = sigcount_(n, 'The filter order');
    if n < 1 || n > 500, error('signal:order', 'The filter order must lie between 1 and 500.'); end
end
function r = iirripple_(r)
    if ~isscalar(r) || ~isreal(r) || ~(r > 0), error('signal:ripple', 'Ripple and attenuation must be positive numbers of decibels.'); end
end
function varargout = bilinear(varargin)
    % bilinear(z, p, k, fs), bilinear(num, den, fs) or bilinear(A, B, C, D, fs), with an optional prewarping frequency
    fp = [];
    if nargin >= 6 || (nargin == 5 && nargout < 4) || (nargin == 4 && isscalar(varargin{4}) && isrow(varargin{1}) && isrow(varargin{2}) && numel(varargin{2}) > 1), fp = varargin{end}; varargin(end) = []; end
    fs = varargin{end};
    if ~isempty(fp), fs = 2 * pi * fp / tan(pi * fp / fs) / 2; end
    f = 2 * fs;
    switch numel(varargin)
        case 3
            num = varargin{1}; den = varargin{2};
            [z, p, k] = tf2zp(num, den);
            [z, p, k] = bilinear(z, p, k, fs);
            [b, a] = zp2tf(z, p, k);
            varargout = {b, a};
        case 4
            z = reshape(varargin{1}, [], 1); p = reshape(varargin{2}, [], 1);
            k = varargin{3} * real(prod(f - z) / prod(f - p));
            d = numel(p) - numel(z);
            if d < 0, error('signal:bilinear', 'The filter must not have more zeros than poles.'); end
            varargout = {[(f + z) ./ (f - z); -ones(d, 1)], (f + p) ./ (f - p), k};
        case 5
            [a, b, c, d] = varargin{1:4};
            m = eye(size(a, 1)) - a / f;
            varargout = {m \ (eye(size(a, 1)) + a / f), m \ b / sqrt(fs), c / m / sqrt(fs), d + c * (m \ b) / f};
        otherwise
            error('MATLAB:minrhs', 'Not enough input arguments.');
    end
end
function varargout = lp2lp(varargin), varargout = lpmove_(varargin, 'l'); end
function varargout = lp2hp(varargin), varargout = lpmove_(varargin, 'h'); end
function varargout = lp2bp(varargin), varargout = lpmove_(varargin, 'p'); end
function varargout = lp2bs(varargin), varargout = lpmove_(varargin, 's'); end
function out = lpmove_(args, kind)
    % Frequency transformations of (num, den, w0, bw) or (A, B, C, D, w0, bw)
    m = numel(args) - 1 - any(kind == 'ps');
    if m ~= 2 && m ~= 4, error('MATLAB:minrhs', 'Give the filter as num, den or A, B, C, D, followed by the frequencies.'); end
    if m == 2, [a, b, c, d] = tf2ss(args{1}, args{2}); else, [a, b, c, d] = args{1:4}; end
    w = args{m + 1}; n = size(a, 1); i = eye(n);
    switch kind
        case 'l', a = w * a; b = w * b;
        case 'h', q = inv(a); d = d - c * q * b; c = c * q; b = -w * q * b; a = w * q;
        case 'p'
            bw = args{m + 2}; a = [bw * a, w * i; -w * i, zeros(n)]; b = [bw * b; zeros(size(b))]; c = [c, zeros(size(c))];
        otherwise
            bw = args{m + 2}; q = inv(a);
            d = d - c * q * b; c = [c * q, zeros(size(c))]; b = -[bw * q * b; zeros(size(b))]; a = [bw * q, w * i; -w * i, zeros(n)];
    end
    out = {a, b, c, d};
    if m == 2, [num, den] = ss2tf(a, b, c, d); out = {num, den}; end
end
function [n, wn] = iirord_(kind, wp, ws, rp, rs, rest)
    [rest, analog] = sigflag_(rest, 's');
    if numel(wp) ~= numel(ws) || ~any(numel(wp) == [1 2]) || any(~([wp(:); ws(:)] > 0)) || (isempty(analog) && any([wp(:); ws(:)] >= 1)), error('signal:edges', 'The band edges must be one or two frequencies within (0,1).'); end
    if ~(rp > 0) || ~(rs > rp), error('signal:ripple', 'The stopband attenuation must exceed the passband ripple.'); end
    wp = double(wp(:).'); ws = double(ws(:).');
    if isempty(analog), wp = tan(pi * wp / 2); ws = tan(pi * ws / 2); end
    stop = numel(wp) == 2 && wp(1) < ws(1);
    if numel(wp) == 1
        if wp < ws, wa = ws / wp; else, wa = wp / ws; end
    elseif stop
        % Move the passband edges inwards as far as the order allows.
        for k = 1:2
            f = @(x) iirneed_(kind, stopratio_(subs_(wp, k, x), ws), rp, rs);
            r = sort([wp(k), ws(k)]);
            q = fminbnd(f, r(1), r(1) + (r(2) - r(1)) * (1 - 1e-9));
            if f(q) < f(wp(k)), wp(k) = q; end
        end
        wa = stopratio_(wp, ws);
    else
        wa = min(abs((ws .^ 2 - prod(wp)) ./ (ws * (wp(2) - wp(1)))));
    end
    n = ceil(iirneed_(kind, wa, rp, rs) - 1e-10);
    if ~isfinite(n) || n < 1, n = 1; end
    e = 10 ^ (rs / 10) - 1;
    switch kind
        case 'butter', w0 = wa / e ^ (1 / (2 * n));
        case 'cheby2', w0 = wa / cosh(acosh(sqrt(e / (10 ^ (rp / 10) - 1))) / n) ; w0 = [];
        otherwise, w0 = [];
    end
    if strcmp(kind, 'butter')
        wn = bandedge_(w0, wp, wp < ws, stop);
    elseif strcmp(kind, 'cheby2')
        % Stopband edge that meets the passband exactly
        wn = bandedge_(cosh(acosh(sqrt(e / (10 ^ (rp / 10) - 1))) / n), wp, wp < ws, stop);
    else
        wn = wp;
    end
    if isempty(analog), wn = 2 / pi * atan(wn); end
end
function v = subs_(v, k, x), v(k) = x; end
function r = stopratio_(wp, ws), r = min(abs(ws * (wp(2) - wp(1)) ./ (ws .^ 2 - prod(wp)))); end
function w = bandedge_(w0, wp, low, stop)
    if numel(wp) == 1
        if low, w = wp * w0; else, w = wp / w0; end
        return
    end
    b = wp(2) - wp(1); c = prod(wp);
    if stop, x = b / (2 * w0); else, x = w0 * b / 2; end
    w = sqrt(x ^ 2 + c) + [-x x];
end
function n = iirneed_(kind, wa, rp, rs)
    r = (10 ^ (rs / 10) - 1) / (10 ^ (rp / 10) - 1);
    switch kind
        case 'butter', n = log(r) / (2 * log(wa));
        case 'ellip'
            k = 1 / wa; k1 = 1 / sqrt(r);
            n = ellipke(k ^ 2) * ellipke(1 - k1 ^ 2) / (ellipke(1 - k ^ 2) * ellipke(k1 ^ 2));
        otherwise, n = acosh(sqrt(r)) / acosh(wa);
    end
    if ~isreal(n) || isnan(n), n = Inf; end
end
function [n, wn] = buttord(wp, ws, rp, rs, varargin), [n, wn] = iirord_('butter', wp, ws, rp, rs, varargin); end
function [n, wn] = cheb1ord(wp, ws, rp, rs, varargin), [n, wn] = iirord_('cheby1', wp, ws, rp, rs, varargin); end
function [n, wn] = cheb2ord(wp, ws, rp, rs, varargin), [n, wn] = iirord_('cheby2', wp, ws, rp, rs, varargin); end
function [n, wn] = ellipord(wp, ws, rp, rs, varargin), [n, wn] = iirord_('ellip', wp, ws, rp, rs, varargin); end

% --- FIR design ---
function [b, a] = fir1(n, wn, varargin)
    n = sigcount_(n, 'The filter order');
    [rest, scale] = sigflag_(varargin, 'scale', 'noscale');
    [rest, kind] = sigflag_(rest, 'low', 'high', 'stop', 'bandpass', 'DC-0', 'DC-1');
    wn = double(wn(:).');
    if isempty(wn) || any(~(wn > 0 & wn < 1)) || any(diff(wn) <= 0), error('signal:cutoff', 'The cutoff frequencies must increase within the interval of (0,1).'); end
    first = isempty(kind) && numel(wn) == 1 || any(strcmp(kind, {'low', 'stop', 'dc-1'}));
    last = xor(first, mod(numel(wn), 2) == 1);
    if last && mod(n, 2) == 1
        warning('signal:fir1:order', 'Odd order symmetric FIR filters must have a gain of zero at the Nyquist frequency. The order is being increased by one.');
        n = n + 1;
    end
    w = hamming(n + 1);
    if ~isempty(rest), w = reshape(rest{1}, [], 1); end
    if numel(w) ~= n + 1, error('signal:window', 'The window length must be the same as the filter length.'); end
    t = (0:n) - n / 2;
    % Sum of ideal low-pass filters with alternating signs
    e = [wn, 1]; s = first; b = zeros(1, n + 1);
    prev = 0;
    for f = e
        if s, b = b + f * sinc(f * t) - prev * sinc(prev * t); end
        s = ~s; prev = f;
    end
    b = b .* w.';
    if ~strcmp(scale, 'noscale')
        % Unit gain in the middle of the first passband
        if first, f = 0; elseif numel(wn) == 1, f = 1; else, f = (wn(1) + wn(2)) / 2; end
        b = b / abs(sum(b .* exp(-1i * pi * f * (0:n))));
    end
    a = 1;
end
function b = fir2(n, f, m, varargin)
    n = sigcount_(n, 'The filter order');
    f = double(f(:).'); m = double(m(:).');
    if numel(f) ~= numel(m) || numel(f) < 2 || f(1) ~= 0 || f(end) ~= 1 || any(diff(f) < 0), error('signal:fir2', 'The frequencies must increase from 0 to 1, with one amplitude each.'); end
    if m(end) ~= 0 && mod(n, 2) == 1, n = n + 1; end
    w = hamming(n + 1); npt = 512;
    for a = varargin, if numel(a{1}) > 1, w = a{1}(:); elseif isscalar(a{1}), npt = a{1}; end, end
    npt = max(npt, 2 ^ nextpow2(n + 1));
    if numel(w) ~= n + 1, error('signal:window', 'The window length must be the same as the filter length.'); end
    k = find(diff(f) == 0);
    f(k) = f(k) - 1e-9; f(k + 1) = f(k + 1) + 1e-9;
    x = linspace(0, 1, npt + 1);
    h = interp1(f, m, x) .* exp(-1i * pi * n / 2 * x);
    h = [h, conj(h(npt:-1:2))];
    b = real(ifft(h));
    b = b(1:n + 1) .* w.';
end
function b = firls(n, f, a, w)
    % Weighted least squares with piecewise linear desired response, by closed-form integrals.
    n = sigcount_(n, 'The filter order');
    f = double(f(:).') * pi; a = double(a(:).');
    if mod(numel(f), 2) || numel(f) ~= numel(a) || any(diff(f) < 0) || any(f < 0 | f > pi + 1e-12), error('signal:firls', 'F and A must hold pairs of increasing band edges within [0,1].'); end
    if nargin < 4, w = ones(1, numel(f) / 2); end
    if mod(n, 2) && a(end) ~= 0 && f(end) > pi - 1e-9, n = n + 1; end
    k = (0:floor(n / 2)) + mod(n, 2) / 2;
    L = numel(k); q = zeros(L); r = zeros(L, 1);
    c = @(x, t) x * sinc(x * t / pi);
    for i = 1:numel(w)
        f1 = f(2*i-1); f2 = f(2*i);
        if f2 == f1, continue, end
        d = k - k'; s = k + k';
        q = q + w(i) / 2 * (c(f2, d) - c(f1, d) + c(f2, s) - c(f1, s));
        g = (a(2*i) - a(2*i-1)) / (f2 - f1); h = a(2*i-1) - g * f1;
        kk = k'; z = kk == 0; p = kk; p(z) = 1;
        v = (g * f2 + h) * sin(p * f2) ./ p - (g * f1 + h) * sin(p * f1) ./ p + g * (cos(p * f2) - cos(p * f1)) ./ p .^ 2;
        v(z) = g * (f2 ^ 2 - f1 ^ 2) / 2 + h * (f2 - f1);
        r = r + w(i) * v;
    end
    x = (q \ r).';
    if mod(n, 2), b = [fliplr(x), x] / 2; else, b = [fliplr(x(2:end)) / 2, x(1), x(2:end) / 2]; end
end
function [b, err] = firpm(n, f, a, w)
    % Parks-McClellan: exchange of extremal frequencies with barycentric interpolation.
    n = sigcount_(n, 'The filter order');
    f = double(f(:).'); a = double(a(:).');
    if n < 3 || n > 2000 || mod(numel(f), 2) || numel(f) ~= numel(a) || any(diff(f) <= 0) || any(f < 0 | f > 1), error('signal:firpm', 'F and A must hold pairs of increasing band edges within [0,1], and the order must be at least 3.'); end
    if nargin < 4, w = ones(1, numel(f) / 2); end
    odd = mod(n, 2);
    if odd && a(end) ~= 0 && f(end) == 1, n = n + 1; odd = 0; end
    m = floor(n / 2) + 1;
    x = []; d = []; g = [];
    step = 1 / (16 * m);
    for i = 1:numel(w)
        top = f(2*i);
        if odd && top == 1, top = 1 - step; end
        t = linspace(f(2*i-1), top, max(ceil((top - f(2*i-1)) / step), 4) + 1);
        x = [x, t]; g = [g, w(i) * ones(size(t))];
        d = [d, a(2*i-1) + (a(2*i) - a(2*i-1)) * (t - f(2*i-1)) / (f(2*i) - f(2*i-1))];
    end
    band = [0, find(diff(x) > 1.5 * step), numel(x)];
    if odd, q = cos(pi * x / 2); d = d ./ q; g = g .* q; end
    c = cos(pi * x);
    e = round(linspace(1, numel(x), m + 1));
    for it = 1:60
        ce = c(e);
        % Barycentric weights, scaled to avoid underflow
        bw = zeros(1, m + 1);
        for i = 1:m+1, u = 2 * (ce(i) - ce([1:i-1, i+1:end])); bw(i) = prod(sign(u)) * exp(-sum(log(abs(u)))); end
        s = (-1) .^ (0:m);
        dev = sum(bw .* d(e)) / sum(bw .* s ./ g(e));
        y = d(e) - s * dev ./ g(e);
        v = bw(1:m) .* (ce(1:m) - ce(m + 1));
        D = c.' - ce(1:m);
        hit = D == 0; D(hit) = 1;
        h = ((v .* y(1:m)) * (1 ./ D).') ./ (v * (1 ./ D).');
        [r, j] = find(hit); h(r) = y(j);
        E = g .* (d - h);
        % Local extrema of the error in every band, at least as large as the deviation
        k = [];
        for i = 1:numel(band) - 1
            j = band(i)+1:band(i+1); z = E(j);
            l = [true, z(2:end) .* sign(z(2:end)) >= z(1:end-1) .* sign(z(2:end))] & [z(1:end-1) .* sign(z(1:end-1)) >= z(2:end) .* sign(z(1:end-1)), true];
            k = [k, j(l)];
        end
        k = k(abs(E(k)) >= abs(dev) * (1 - 1e-6) - 1e-14);
        % Keep the largest of every run with the same sign
        t = [];
        for i = k
            if ~isempty(t) && sign(E(t(end))) == sign(E(i))
                if abs(E(i)) > abs(E(t(end))), t(end) = i; end
            else, t(end+1) = i;
            end
        end
        while numel(t) > m + 1
            if numel(t) == m + 2, if abs(E(t(1))) < abs(E(t(end))), t(1) = []; else, t(end) = []; end
            else
                [~, i] = min(max(abs(E(t(1:end-1))), abs(E(t(2:end))))); t(i:i+1) = [];
            end
        end
        if numel(t) < m + 1, break, end
        same = isequal(t, e); e = t;
        if same || max(abs(E)) - abs(dev) < 1e-7 * abs(dev), break, end
    end
    % Coefficients from samples of the optimal response
    N = n + 1;
    t = cos(2 * pi * (0:m-1) / N);
    D = t.' - ce(1:m); hit = abs(D) < 1e-14; D(hit) = 1;
    h = ((v .* y(1:m)) * (1 ./ D).') ./ (v * (1 ./ D).');
    [r, j] = find(hit); h(r) = y(j);
    if odd, h = h .* cos(pi * (0:m-1) / N); end
    t = (0:n) - n / 2;
    b = h(1) * ones(1, N);
    for i = 1:m-1, if odd || i <= n / 2, b = b + 2 * h(i + 1) * cos(2 * pi * i / N * t); end, end
    if odd, b = b - 0; end
    b = b / N;
    err = abs(dev);
end
function [n, wn, beta, kind] = kaiserord(f, a, dev, fs)
    if nargin < 4, fs = 2; end
    f = 2 * f(:).' / fs; a = a(:).';
    if numel(f) ~= 2 * numel(a) - 2, error('signal:kaiserord', 'F must have two elements less than twice the number of amplitudes.'); end
    A = -20 * log10(min(dev(:).' ./ (abs(a) + (a == 0))));
    if A > 50, beta = 0.1102 * (A - 8.7); elseif A >= 21, beta = 0.5842 * (A - 21) ^ 0.4 + 0.07886 * (A - 21); else, beta = 0; end
    w = min(f(2:2:end) - f(1:2:end));
    n = ceil((A - 7.95) / (2.285 * pi * w));
    wn = (f(1:2:end) + f(2:2:end)) / 2;
    if numel(wn) == 1, kind = 'low'; if a(1) == 0, kind = 'high'; end
    elseif numel(wn) == 2, kind = 'bandpass'; if a(1) ~= 0, kind = 'stop'; end
    else, kind = 'DC-0'; if a(1) ~= 0, kind = 'DC-1'; end
    end
    if a(end) ~= 0 && mod(n, 2), n = n + 1; end
end

% --- filter forms ---
function [sos, g] = zp2sos(z, p, k, varargin)
    if nargin < 3, k = 1; end
    z = z(:); p = p(:);
    n = max(ceil(max(numel(z), numel(p)) / 2), 1);
    z = [z; zeros(max(numel(p) - numel(z), 0), 1)]; p = [p; zeros(max(numel(z) - numel(p), 0), 1)];
    sos = zeros(n, 6);
    [~, i] = sort(abs(p)); p = p(i);
    for s = n:-1:1
        % The pole closest to the unit circle, with its conjugate or the next real pole
        [q, p] = takepair_(p, []);
        [r, z] = takepair_(z, q);
        sos(s, :) = [real(poly2_(r)), real(poly2_(q))];
    end
    g = k;
    if nargout < 2, sos(1, 1:3) = sos(1, 1:3) * k; end
end
function c = poly2_(r)
    c = [1, zeros(1, 2)];
    if numel(r) == 1, c(2) = -r; elseif numel(r) == 2, c(2:3) = [-sum(r), prod(r)]; end
end
function [q, r] = takepair_(r, near)
    q = zeros(0, 1);
    if isempty(r), return, end
    tol = 1e-8;
    if isempty(near)
        [~, i] = min(abs(abs(r) - 1));
        if sum(imag(r) == 0) == 1 && mod(numel(r), 2) == 1 && imag(r(i)) == 0 && numel(r) > 1
            % Keep the single real root for the last section.
            c = find(imag(r) ~= 0); [~, j] = min(abs(abs(r(c)) - 1)); i = c(j);
        end
    else
        [~, i] = min(abs(r - near(1)));
        if sum(abs(imag(r)) <= tol) == 1 && mod(numel(r), 2) == 1 && numel(r) > 1 && abs(imag(r(i))) <= tol
            c = find(abs(imag(r)) > tol); [~, j] = min(abs(r(c) - near(1))); i = c(j);
        end
    end
    q = r(i); r(i) = [];
    if isempty(r), return, end
    if abs(imag(q)) > tol, [~, j] = min(abs(r - conj(q)));
    else
        c = find(abs(imag(r)) <= tol);
        if isempty(c), return, end
        if isempty(near), [~, j] = min(abs(abs(r(c)) - 1)); else, [~, j] = min(abs(r(c) - near(end))); end
        j = c(j);
    end
    q = [q; r(j)]; r(j) = [];
end
function [sos, g] = tf2sos(b, a, varargin)
    b = b(:).'; a = a(:).'; n = max(numel(b), numel(a));
    b(end+1:n) = 0; a(end+1:n) = 0;
    [z, p, k] = tf2zp(b, a);
    if nargout < 2, sos = zp2sos(z, p, k); else, [sos, g] = zp2sos(z, p, k); end
end
function [b, a] = sos2tf(sos, g)
    if nargin < 2, g = 1; end
    if size(sos, 2) ~= 6, error('signal:sos', 'SOS must have 6 columns.'); end
    b = prod(g); a = 1;
    for k = 1:size(sos, 1), b = conv(b, sos(k, 1:3)); a = conv(a, sos(k, 4:6)); end
    while numel(b) > 1 && b(end) == 0 && a(end) == 0, b(end) = []; a(end) = []; end
end
function [z, p, k] = sos2zp(sos, g)
    if nargin < 2, g = 1; end
    z = zeros(0, 1); p = z; k = prod(g);
    for i = 1:size(sos, 1)
        z = [z; reshape(roots(sos(i, 1:3)), [], 1)]; p = [p; reshape(roots(sos(i, 4:6)), [], 1)];
        k = k * sos(i, find(sos(i, 1:3), 1)) / sos(i, 4);
    end
end
function y = sosfilt(sos, x, varargin)
    if size(sos, 2) ~= 6, error('signal:sos', 'SOS must have 6 columns.'); end
    y = x;
    for k = 1:size(sos, 1), y = filter(sos(k, 1:3), sos(k, 4:6), y, [], varargin{:}); end
end
function y = filtfilt(b, a, x)
    if nargin < 3, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    if size(b, 2) == 6 && size(b, 1) > 1
        x = x * prod(a) ^ 2; y = x;
        for k = 1:size(b, 1), y = filtfilt(b(k, 1:3), b(k, 4:6), y); end
        return
    end
    [x, back] = sigcol_(x);
    b = b(:); a = a(:);
    if isempty(a) || a(1) == 0, error('signal:filter', 'First denominator filter coefficient must be non-zero.'); end
    n = max(numel(a), numel(b));
    b = [b; zeros(n - numel(b), 1)] / a(1); a = [a; zeros(n - numel(a), 1)] / a(1);
    m = 3 * (n - 1); N = size(x, 1);
    if N <= m, error('signal:filtfilt:InvalidDimensionsDataShortForFiltOrder', 'Data length must be larger than %d samples.', m); end
    if n == 1, y = b ^ 2 * x; if back, y = y.'; end, return, end
    % Initial state of the step response, and odd reflection at both ends
    zi = (eye(n - 1) - [-a(2:n), eye(n - 1, n - 2)]) \ (b(2:n) - b(1) * a(2:n));
    y = [2 * x(1, :) - x(m+1:-1:2, :); x; 2 * x(N, :) - x(N-1:-1:N-m, :)];
    y = filter(b, a, y, zi * y(1, :), 1); y = flipud(y);
    y = filter(b, a, y, zi * y(1, :), 1); y = flipud(y);
    y = y(m+1:m+N, :);
    if back, y = y.'; end
end
function y = fftfilt(b, x, n)
    if isvector(x), y = reshape(filter(b, 1, x(:)), size(x)); else, y = filter(b, 1, x, [], 1); end
end
function y = medfilt1(x, n, varargin)
    % Zeros are assumed beyond the ends.
    if nargin < 2 || isempty(n), n = 3; end
    [x, back] = sigcol_(x);
    b = floor(n / 2); f = n - 1 - b;
    z = @(k) zeros(k, size(x, 2));
    if any(strcmpi(varargin, 'truncate')), y = movmedian(x, [b f], 1);
    else, y = movmedian([z(b); x; z(f)], [b f], 1); y = y(b+1:end-f, :);
    end
    if back, y = y.'; end
end
function [y, d] = lowpass(x, varargin), [y, d] = bandfilt_(x, varargin, 'low'); end
function [y, d] = highpass(x, varargin), [y, d] = bandfilt_(x, varargin, 'high'); end
function [y, d] = bandpass(x, varargin), [y, d] = bandfilt_(x, varargin, 'bandpass'); end
function [y, d] = bandstop(x, varargin), [y, d] = bandfilt_(x, varargin, 'stop'); end
function [y, d] = bandfilt_(x, args, kind)
    % Kaiser-window FIR filter with the delay taken out; short signals get a zero-phase elliptic one.
    steep = 0.85; att = 60;
    k = find(cellfun(@(a) ischar(a) || isstring(a), args), 1);
    if ~isempty(k)
        for i = k:2:numel(args) - 1
            if strcmpi(args{i}, 'Steepness'), steep = args{i+1}(1); elseif strcmpi(args{i}, 'StopbandAttenuation'), att = args{i+1}; end
        end
        args = args(1:k-1);
    end
    if isempty(args), error('MATLAB:minrhs', 'Not enough input arguments.'); end
    w = double(args{1}(:).');
    if numel(args) > 1, w = 2 * w / args{2}; end
    if numel(w) ~= 1 + any(kind(1) == 'bs') || any(~(w > 0 & w < 1)) || any(diff(w) <= 0), error('signal:cutoff', 'The passband frequencies must lie between 0 and half the sample rate.'); end
    if ~(steep >= 0.5 && steep < 1), error('signal:steepness', 'Steepness must be in [0.5, 1).'); end
    [x, back] = sigcol_(x);
    switch kind
        case 'low', t = (1 - steep) * (1 - w); wn = w + t / 2;
        case 'high', t = (1 - steep) * w; wn = w - t / 2;
        case 'bandpass', t = (1 - steep) * min(w(1), 1 - w(2)); wn = w + [-t t] / 2;
        otherwise, t = (1 - steep) * (w(2) - w(1)) / 2; wn = w + [t -t] / 2;
    end
    beta = 0.1102 * (att - 8.7); if att <= 50, beta = 0.5842 * max(att - 21, 0) ^ 0.4 + 0.07886 * max(att - 21, 0); end
    n = 2 * ceil((att - 7.95) / (2.285 * pi * t) / 2);
    N = size(x, 1);
    if n < N / 2
        b = fir1(n, wn, kind, kaiser(n + 1, beta));
        y = filter(b, 1, [x; zeros(n / 2, size(x, 2))], [], 1);
        y = y(n/2+1:end, :);
        d = struct('Numerator', b, 'Denominator', 1);
    else
        [z, p, g] = ellip(4 + 2 * (numel(w) == 1), 0.05, att / 2, w, kind);
        [sos, g] = zp2sos(z, p, g);
        y = x;
        if N > 6
            % Reflect the whole signal, so that the edges settle.
            y = filtfilt(sos, g, [2 * x(1, :) - x(N:-1:2, :); x; 2 * x(N, :) - x(N-1:-1:1, :)]);
            y = y(N:2*N-1, :);
        end
        [b, a] = sos2tf(sos, g); d = struct('Numerator', b, 'Denominator', a);
    end
    if back, y = y.'; end
end

% --- filter analysis ---
function varargout = freqz(b, varargin)
    a = 1;
    [args, whole] = sigflag_(varargin, 'whole', 'half');
    if size(b, 1) > 1 && size(b, 2) == 6, [b, a] = sos2tf(b);
    elseif ~isempty(args), a = args{1}; args(1) = [];
    end
    n = sigarg_(args, 1, 512); fs = sigarg_(args, 2, []);
    w = freqgrid_(n, fs, strcmp(whole, 'whole'));
    t = w; if ~isempty(fs), t = 2 * pi * w / fs; end
    z = exp(-1i * t);
    h = polyval(fliplr(b(:).'), z) ./ polyval(fliplr(a(:).'), z);
    if nargout > 0, varargout = {h, w}; return, end
    f = w / pi; l = 'Normalized Frequency (\times\pi rad/sample)';
    if ~isempty(fs), f = w; l = 'Frequency (Hz)'; end
    subplot(2, 1, 1); plot(f, 20 * log10(abs(h))); grid on; ylabel('Magnitude (dB)'); xlabel(l);
    subplot(2, 1, 2); plot(f, unwrap(angle(h)) * 180 / pi); grid on; ylabel('Phase (degrees)'); xlabel(l);
end
function w = freqgrid_(n, fs, whole)
    if ~isscalar(n), w = reshape(double(n), [], 1); return, end
    n = sigcount_(n, 'The number of points');
    top = pi; if ~isempty(fs), top = fs / 2; end
    w = (0:n-1)' / max(n, 1) * top * (1 + whole);
end
function [h, w] = freqs(b, a, w)
    if nargin < 3 || isscalar(w)
        n = 200; if nargin > 2, n = w; end
        r = abs([roots(b); roots(a)]); r = r(r > 0); if isempty(r), r = 1; end
        w = logspace(floor(log10(min(r))) - 1, ceil(log10(max(r))) + 1, n);
    end
    h = polyval(b, 1i * w) ./ polyval(a, 1i * w);
    if nargout == 0
        subplot(2, 1, 1); loglog(w, abs(h)); grid on; ylabel('Magnitude'); xlabel('Frequency (rad/s)');
        subplot(2, 1, 2); semilogx(w, angle(h) * 180 / pi); grid on; ylabel('Phase (degrees)'); xlabel('Frequency (rad/s)');
        clear h w
    end
end
function [g, w] = grpdelay(b, varargin)
    a = 1; [args, whole] = sigflag_(varargin, 'whole');
    if ~isempty(args), a = args{1}; args(1) = []; end
    fs = sigarg_(args, 2, []);
    w = freqgrid_(sigarg_(args, 1, 512), fs, ~isempty(whole));
    t = w; if ~isempty(fs), t = 2 * pi * w / fs; end
    b = b(:).'; a = a(:).';
    c = conv(b, conj(fliplr(a)));
    z = exp(-1i * t); k = 0:numel(c)-1;
    num = polyval(fliplr(c .* k), z); den = polyval(fliplr(c), z);
    bad = abs(den) < 10 * eps * max(abs(c)); num(bad) = 0; den(bad) = 1;
    g = real(num ./ den) - (numel(a) - 1);
    if nargout == 0, plot(w, g); grid on; xlabel('Frequency'); ylabel('Group delay (samples)'); clear g w, end
end
function [p, w] = phasez(b, varargin)
    [h, w] = freqz(b, varargin{:}); p = unwrap(angle(h));
    if nargout == 0, plot(w, p); grid on; ylabel('Phase (radians)'); clear p w, end
end
function n = impzlength(b, a)
    if nargin < 2, a = 1; end
    b = b(:).'; a = a(:).';
    n = numel(b);
    if numel(a) > 1 && any(a(2:end))
        r = max(abs(roots(a)));
        if r > 1.0001, n = ceil(6 / log10(r)); elseif r > 0.9999, n = 5 * n + 100; else, n = n + ceil(-4.3 / log10(r)); end
        n = min(max(n, numel(b)), 10000);
    end
end
function varargout = impz(b, a, n, fs), if nargin < 2, a = 1; end, if nargin < 3, n = []; end, if nargin < 4, fs = 1; end, [varargout{1:nargout}] = respz_(b, a, n, fs, false); end
function varargout = stepz(b, a, n, fs), if nargin < 2, a = 1; end, if nargin < 3, n = []; end, if nargin < 4, fs = 1; end, [varargout{1:nargout}] = respz_(b, a, n, fs, true); end
function varargout = respz_(b, a, n, fs, step)
    if isempty(n), n = impzlength(b, a); end
    n = sigcount_(n, 'The number of samples');
    x = zeros(n, 1); if n > 0, x(1) = 1; end
    if step, x(:) = 1; end
    h = filter(b, a, x); t = (0:n-1)' / fs;
    if nargout > 0, varargout = {h, t}; return, end
    stem(t, h, 'filled'); xlabel('n (samples)'); ylabel('Amplitude');
    if step, title('Step Response'); else, title('Impulse Response'); end
end
function zplane(z, p)
    if nargin < 2, p = []; if isrow(z), p = 1; end, end
    if isrow(z) || isrow(p), n = max(numel(z), numel(p)); z(end+1:n) = 0; p(end+1:n) = 0; z = roots(z); p = roots(p); end
    t = linspace(0, 2 * pi, 200);
    held = ishold;
    plot(cos(t), sin(t), 'k:', real(z), imag(z), 'bo', real(p), imag(p), 'bx');
    hold on; xline(0, 'k:'); yline(0, 'k:');
    if ~held, hold off, end
    axis equal; xlabel('Real Part'); ylabel('Imaginary Part');
end
function t = isminphase(b, a), if nargin < 2, a = 1; end, t = all(abs([roots(b); roots(a)]) < 1); end

% --- spectra ---
function [pxx, f] = periodogram(x, win, nfft, fs, varargin)
    if nargin < 2, win = []; end
    if nargin < 3, nfft = []; end
    if nargin < 4, fs = []; end
    [x, ~] = sigcol_(x);
    N = size(x, 1);
    if isempty(win), win = rectwin(N); end
    if numel(win) ~= N, error('signal:window', 'The window length must equal the signal length.'); end
    if isempty(nfft), nfft = max(256, 2 ^ nextpow2(N)); end
    args = varargin;
    if ischar(fs) || isstring(fs), args = [{fs}, args]; fs = []; end
    [p, f] = welch_(x, x, win(:), 0, nfft, fs, args);
    if nargout > 0, pxx = real(p); return, end
    psdplot_(f, real(p), fs, 'Periodogram Power Spectral Density Estimate');
end
function psdplot_(f, p, fs, name)
    if isempty(fs), f = f / pi; l = 'Normalized Frequency (\times\pi rad/sample)'; u = 'Power/frequency (dB/(rad/sample))';
    else, l = 'Frequency (Hz)'; u = 'Power/frequency (dB/Hz)'; end
    plot(f, 10 * log10(p)); grid on; title(name); xlabel(l); ylabel(u);
end
function [args, win, nov, nfft, fs] = welchargs_(args, N)
    text = {};
    k = find(cellfun(@(a) ischar(a) || isstring(a), args), 1);
    if ~isempty(k), text = args(k:end); args = args(1:k-1); end
    win = sigarg_(args, 1, []); nov = sigarg_(args, 2, []); nfft = sigarg_(args, 3, []); fs = sigarg_(args, 4, []);
    if isempty(win)
        % Eight sections that overlap by half
        if isempty(nov), win = floor(N / 4.5); else, win = floor((N + 7 * nov) / 8); end
        win = max(win, 1);
    end
    if isscalar(win), win = hamming(sigcount_(win, 'The window length')); end
    win = win(:);
    if isempty(win) || numel(win) > N, error('signal:window', 'The window must not be longer than the signal.'); end
    if isempty(nov), nov = floor(numel(win) / 2); end
    nov = sigcount_(nov, 'The overlap');
    if nov >= numel(win), error('signal:overlap', 'The overlap must be smaller than the window length.'); end
    if isempty(nfft), nfft = max(256, 2 ^ nextpow2(numel(win))); end
    args = text;
end
function [p, f] = welch_(x, y, win, nov, nfft, fs, args)
    [args, side] = sigflag_(args, 'onesided', 'twosided', 'centered');
    [~, power] = sigflag_(args, 'power', 'psd');
    real_ = isreal(x) && isreal(y);
    if isempty(side), if real_, side = 'onesided'; else, side = 'twosided'; end, end
    if ~isscalar(nfft)
        f = nfft(:); w = f; if ~isempty(fs), w = 2 * pi * f / fs; end
        side = 'twosided';
    end
    L = numel(win); N = size(x, 1); step = L - nov;
    m = max(floor((N - nov) / step), 1);
    p = 0; same = isequal(x, y);
    for k = 0:m-1
        i = k * step + (1:L);
        X = spec_(x(i, :) .* win, nfft, fs);
        if same, p = p + abs(X) .^ 2; else, p = p + X .* conj(spec_(y(i, :) .* win, nfft, fs)); end
    end
    p = p / m;
    if strcmp(power, 'power'), p = p / sum(win) ^ 2; else
        u = sum(win .^ 2);
        if isempty(fs), p = p / (u * 2 * pi); else, p = p / (u * fs); end
    end
    if ~isscalar(nfft), return, end
    top = 2 * pi; if ~isempty(fs), top = fs; end
    f = (0:nfft-1)' / nfft * top;
    if strcmp(side, 'onesided')
        n = floor(nfft / 2) + 1;
        p = p(1:n, :); f = f(1:n);
        last = n - (mod(nfft, 2) == 0);
        p(2:last, :) = 2 * p(2:last, :);
    elseif strcmp(side, 'centered')
        n = floor((nfft - 1) / 2);
        p = [p(n+2:end, :); p(1:n+1, :)]; f = [f(n+2:end) - top; f(1:n+1)];
    end
end
function X = spec_(x, nfft, fs)
    if isscalar(nfft)
        nfft = sigcount_(nfft, 'The transform length');
        if nfft < 1, error('signal:nfft', 'The transform length must be positive.'); end
        % Longer sections wrap around.
        while size(x, 1) > nfft, n = size(x, 1) - nfft; m = min(n, nfft); x(1:m, :) = x(1:m, :) + x(nfft+1:nfft+m, :); x(nfft+1:nfft+m, :) = []; end
        X = fft(x, nfft, 1);
    else
        w = nfft(:); if ~isempty(fs), w = 2 * pi * w / fs; end
        X = exp(-1i * w * (0:size(x, 1)-1)) * x;
    end
end
function [pxx, f] = pwelch(x, varargin)
    [x, ~] = sigcol_(x);
    [args, win, nov, nfft, fs] = welchargs_(varargin, size(x, 1));
    [p, f] = welch_(x, x, win, nov, nfft, fs, args);
    if nargout > 0, pxx = real(p); return, end
    psdplot_(f, real(p), fs, 'Welch Power Spectral Density Estimate');
end
function [x, y] = pair_(x, y)
    x = sigcol_(x); y = sigcol_(y);
    if size(x, 1) ~= size(y, 1), error('signal:pair', 'The signals must have the same length.'); end
end
function [pxy, f] = cpsd(x, y, varargin)
    [x, y] = pair_(x, y);
    [args, win, nov, nfft, fs] = welchargs_(varargin, size(x, 1));
    [p, f] = welch_(x, y, win, nov, nfft, fs, args);
    if nargout > 0, pxy = p; return, end
    psdplot_(f, abs(p), fs, 'Welch Cross Power Spectral Density Estimate');
end
function [c, f] = mscohere(x, y, varargin)
    [x, y] = pair_(x, y);
    [args, win, nov, nfft, fs] = welchargs_(varargin, size(x, 1));
    [pxy, f] = welch_(x, y, win, nov, nfft, fs, args);
    c = abs(pxy) .^ 2 ./ (real(welch_(x, x, win, nov, nfft, fs, args)) .* real(welch_(y, y, win, nov, nfft, fs, args)));
    if nargout == 0, plot(f, c); grid on; title('Coherence Estimate via Welch'); xlabel('Frequency'); ylabel('Magnitude-Squared Coherence'); clear c f, end
end
function [t, f] = tfestimate(x, y, varargin)
    [x, y] = pair_(x, y);
    [args, win, nov, nfft, fs] = welchargs_(varargin, size(x, 1));
    [pyx, f] = welch_(y, x, win, nov, nfft, fs, args);
    t = pyx ./ real(welch_(x, x, win, nov, nfft, fs, args));
end
function varargout = spectrogram(x, varargin)
    x = sigcol_(x); x = x(:);
    [args, win, nov, nfft, fs] = welchargs_(varargin, numel(x));
    if ~isscalar(nfft), error('signal:nfft', 'The transform length must be a scalar.'); end
    [args, yaxis] = sigflag_(args, 'yaxis', 'xaxis');
    L = numel(win); m = floor((numel(x) - nov) / (L - nov));
    i = (1:L)' + (0:m-1) * (L - nov);
    s = spec_(reshape(x(i), L, m) .* win, nfft, fs);
    top = 2 * pi; r = 1; if ~isempty(fs), top = fs; r = fs; end
    f = (0:nfft-1)' / nfft * top;
    p = abs(s) .^ 2 / (sum(win .^ 2) * top);
    if isreal(x)
        n = floor(nfft / 2) + 1; s = s(1:n, :); f = f(1:n); p = p(1:n, :);
        last = n - (mod(nfft, 2) == 0); p(2:last, :) = 2 * p(2:last, :);
    end
    t = ((0:m-1) * (L - nov) + L / 2) / r;
    if nargout > 0, varargout = {s, f, t, p}; return, end
    d = 10 * log10(p + realmin);
    if strcmp(yaxis, 'yaxis') || isempty(yaxis)
        imagesc(t, f, d); axis xy; xlabel('Time'); ylabel('Frequency');
    else
        imagesc(f, t, d.'); axis xy; xlabel('Frequency'); ylabel('Time');
    end
    colorbar; m = max(d(:)); if isfinite(m), clim([m - 100, m]); end
end
function p = bandpower(x, fs, range)
    x = sigcol_(x);
    if nargin < 2, p = mean(abs(x) .^ 2, 1); return, end
    [pxx, f] = periodogram(x, hamming(size(x, 1)), size(x, 1), fs);
    k = f >= range(1) & f <= range(2);
    p = trapz(f(k), pxx(k, :));
end
function f = meanfreq(x, fs)
    if nargin < 2, fs = 2 * pi; end
    x = sigcol_(x); [p, w] = periodogram(x, kaiser(size(x, 1), 38), size(x, 1), fs);
    f = sum(p .* w, 1) ./ sum(p, 1);
end
function f = medfreq(x, fs)
    if nargin < 2, fs = 2 * pi; end
    x = sigcol_(x); [p, w] = periodogram(x, kaiser(size(x, 1), 38), size(x, 1), fs);
    f = zeros(1, size(x, 2));
    for k = 1:size(x, 2), c = cumsum(p(:, k)); i = find(c >= c(end) / 2, 1); f(k) = w(i); end
end
function [a, e, k] = levinson(r, n)
    r = r(:); if nargin < 2, n = numel(r) - 1; end
    a = 1; e = r(1); k = zeros(n, 1);
    for m = 1:n
        g = -(a * r(m+1:-1:2)) / e;
        a = [a, 0] + g * conj(fliplr([a, 0])); e = e * (1 - abs(g) ^ 2); k(m) = g;
    end
    a = real_(a);
end
function x = real_(x), if ~isreal(x) && all(imag(x(:)) == 0), x = real(x); end, end
function [a, e, k] = aryule(x, n)
    x = x(:); n = sigcount_(n, 'The model order'); N = numel(x);
    if n >= N, error('signal:order', 'The model order must be less than the signal length.'); end
    r = zeros(n + 1, 1);
    for m = 0:n, r(m + 1) = x(m+1:end).' * conj(x(1:N-m)) / N; end
    [a, e, k] = levinson(r, n);
end
function [a, g] = lpc(x, n)
    if nargin < 2, n = numel(x) - 1; end
    [a, g] = aryule(x, n);
end

% --- transforms ---
function y = hilbert(x, n)
    [x, back] = sigcol_(x);
    if ~isreal(x), x = real(x); end
    if nargin < 2 || isempty(n), n = size(x, 1); end
    f = fft(x, n, 1);
    h = zeros(n, 1);
    if n > 0, h(1) = 1; h(2:ceil(n / 2)) = 2; if ~mod(n, 2), h(n / 2 + 1) = 1; end, end
    y = complex(ifft(f .* h, n, 1));
    if back, y = y.'; end
end
function [up, lo] = envelope(x, n, kind)
    [x, back] = sigcol_(x);
    N = size(x, 1);
    if nargin < 3, kind = 'analytic'; end
    m = mean(x, 1);
    if nargin < 2
        a = abs(hilbert(x - m)); u = m + a; l = m - a;
    elseif strcmp(kind, 'rms')
        a = sqrt(movmean((x - m) .^ 2, n, 1)); u = m + a; l = m - a;
    elseif strcmp(kind, 'peak')
        u = x; l = x;
        for k = 1:size(x, 2), u(:, k) = peakline_(x(:, k), n); l(:, k) = -peakline_(-x(:, k), n); end
    else
        % Hilbert transformer of n taps
        n = sigcount_(n, 'The filter length'); t = (1 - n) / 2:(n - 1) / 2;
        if n < 1, error('signal:envelope', 'The filter length must be positive.'); end
        h = sinc(t / 2) .* exp(1i * pi * t / 2);
        w = kaiser(n, 8)'; h = h .* w; h = h / sum(real(h) .* 1);
        a = zeros(size(x));
        for k = 1:size(x, 2), a(:, k) = abs(conv(x(:, k) - m(k), h.', 'same')); end
        u = m + a; l = m - a;
    end
    if back, u = u.'; l = l.'; end
    if nargout == 0, plot([reshape(x, N, []), reshape(u, N, []), reshape(l, N, [])]); return, end
    up = u; lo = l;
end
function y = peakline_(x, n)
    N = numel(x); y = x;
    [~, l] = findpeaks(x, 'MinPeakDistance', min(n, max(N - 2, 0)));
    if N < 2, return, end
    if numel(l) < 2, l = [1; l(:); N]; end
    y = interp1(l(:), x(l(:)), (1:N)', 'spline', 'extrap');
end
function y = dct(x, n, varargin)
    [x, back] = sigcol_(x);
    if nargin > 1 && ~isempty(n), x(end+1:n, :) = 0; x = x(1:n, :); end
    N = size(x, 1); if N == 0, y = x; return, end
    f = fft([x; flipud(x)], [], 1);
    y = f(1:N, :) .* exp(-1i * pi * (0:N-1)' / (2 * N)) / sqrt(2 * N);
    y(1, :) = y(1, :) / sqrt(2);
    if isreal(x), y = real(y); end
    if back, y = y.'; end
end
function y = idct(x, n, varargin)
    [x, back] = sigcol_(x);
    if nargin > 1 && ~isempty(n), x(end+1:n, :) = 0; x = x(1:n, :); end
    N = size(x, 1); if N == 0, y = x; return, end
    x = x * sqrt(2 * N); x(1, :) = x(1, :) * sqrt(2);
    f = x .* exp(1i * pi * (0:N-1)' / (2 * N));
    f = [f; zeros(1, size(x, 2)); conj(f(N:-1:2, :))];
    if ~isreal(x), y = complex(idct(real(x) / sqrt(2 * N) ./ [sqrt(2); ones(N - 1, 1)]), idct(imag(x) / sqrt(2 * N) ./ [sqrt(2); ones(N - 1, 1)])); else
        y = real(ifft(f, [], 1)); y = y(1:N, :);
    end
    if back, y = y.'; end
end
function y = dct2(x, varargin), y = dct(dct(double(x)).').'; if isvector(x), y = dct(double(x)); end, end
function y = idct2(x, varargin), y = idct(idct(double(x)).').'; if isvector(x), y = idct(double(x)); end, end
function y = czt(x, m, w, a)
    % Chirp z-transform by Bluestein's convolution
    [x, back] = sigcol_(x);
    N = size(x, 1);
    if nargin < 2 || isempty(m), m = N; end
    if nargin < 3 || isempty(w), w = exp(-2i * pi / m); end
    if nargin < 4, a = 1; end
    m = sigcount_(m, 'The number of points');
    k = (-(N - 1):max(m, N) - 1)';
    c = w .^ (k .^ 2 / 2);
    if m == 0 || N == 0, y = zeros(m, size(x, 2)); return, end
    L = 2 ^ nextpow2(N + m - 1);
    n = (0:N-1)';
    f = fft(x .* (a .^ -n .* c(N + n)), L, 1);
    v = fft(1 ./ c(1:m+N-1), L);
    y = ifft(f .* v, [], 1);
    y = y(N:N+m-1, :) .* c(N:N+m-1);
    if back, y = y.'; end
end
function y = goertzel(x, k, dim)
    [x, back] = sigcol_(x);
    N = size(x, 1);
    if nargin < 2 || isempty(k), k = 1:N; end
    k = double(k(:));
    y = exp(-2i * pi * (k - 1) * (0:N-1) / N) * x;
    if back, y = y.'; end
end
function [r, lags] = xcorr(x, varargin)
    y = []; [args, scale] = sigflag_(varargin, 'none', 'biased', 'unbiased', 'normalized', 'coeff');
    if ~isempty(args) && (numel(args{1}) > 1 || numel(args) > 1), y = args{1}; args(1) = []; end
    lag = sigarg_(args, 1, []);
    row = isrow(x);
    if ~isvector(x) && ~isempty(x) && isempty(y)
        % All pairs of columns
        n = size(x, 2); r = [];
        for i = 1:n, for j = 1:n, r = [r, corr_(x(:, i), x(:, j), lag, scale)]; end, end
        lags = (size(r, 1) - 1) / 2; lags = -lags:lags;
        return
    end
    self = isempty(y);
    if self, y = x; end
    [r, m] = corr_(x(:), y(:), lag, scale);
    lags = -m:m;
    if row, r = r.'; end
    if nargout == 0, stem(lags, r); clear r lags, end
end
function [r, m] = corr_(x, y, lag, scale)
    if ~isfloat(x), x = double(x); end
    if ~isfloat(y), y = double(y); end
    nx = numel(x); ny = numel(y); n = max(nx, ny);
    x(end+1:n, 1) = 0; y(end+1:n, 1) = 0;
    if n > 400
        L = 2 ^ nextpow2(2 * n - 1);
        c = ifft(fft(x, L) .* conj(fft(y, L)));
        if isreal(x) && isreal(y), c = real(c); end
        r = [c(L-n+2:L); c(1:n)];
    else
        r = conv(x, conj(flipud(y)));
    end
    r = r(:);
    m = n - 1;
    if ~isempty(lag)
        lag = sigcount_(lag, 'The maximum lag');
        if lag <= m, r = r(m - lag + 1:m + lag + 1); else, r = [zeros(lag - m, 1); r; zeros(lag - m, 1)]; end
        m = lag;
    end
    if any(strcmp(scale, {'biased', 'unbiased', 'normalized', 'coeff'}))
        switch scale
            case 'biased', r = r / n;
            case 'unbiased', r = r ./ max(n - abs((-m:m)'), 1);
            otherwise, r = r / sqrt(sum(abs(x) .^ 2) * sum(abs(y) .^ 2));
        end
    end
end
function [r, lags] = xcov(x, varargin)
    c = @(v) v - mean(v);
    if isvector(x), x = x - mean(x(:)); else, x = c(x); end
    if ~isempty(varargin) && isnumeric(varargin{1}) && numel(varargin{1}) > 1, varargin{1} = varargin{1} - mean(varargin{1}(:)); end
    [r, lags] = xcorr(x, varargin{:});
end
function d = finddelay(x, y)
    [r, l] = xcorr(y(:), x(:));
    [m, ~] = max(abs(r)); k = l(abs(r) >= m * (1 - 1e-12));
    [~, i] = min(abs(k)); d = k(i);
end

% --- rate changes ---
function y = upsample(x, n, phase)
    if nargin < 3, phase = 0; end
    n = sigcount_(n, 'The factor');
    if n < 1 || phase < 0 || phase >= n, error('signal:factor', 'The factor must be positive and the offset smaller than it.'); end
    [x, back] = sigcol_(x);
    y = zeros(size(x, 1) * n, size(x, 2));
    y(phase+1:n:end, :) = x;
    if back, y = y.'; end
end
function y = downsample(x, n, phase)
    if nargin < 3, phase = 0; end
    n = sigcount_(n, 'The factor');
    if n < 1 || phase < 0 || phase >= n, error('signal:factor', 'The factor must be positive and the offset smaller than it.'); end
    [x, back] = sigcol_(x);
    y = x(phase+1:n:end, :);
    if back, y = y.'; end
end
function y = upfirdn(x, h, p, q)
    if nargin < 3, p = 1; end
    if nargin < 4, q = 1; end
    p = sigcount_(p, 'The factor'); q = sigcount_(q, 'The factor');
    if p < 1 || q < 1, error('signal:factor', 'The factors must be positive.'); end
    [x, back] = sigcol_(x);
    if isempty(x) || isempty(h), y = zeros(0, size(x, 2)); return, end
    u = upsample(x, p); if size(x, 1) == 1, u = [x; zeros(p - 1, size(x, 2))]; end
    u = u(1:end-p+1, :);
    y = filter(h(:), 1, [u; zeros(numel(h) - 1, size(x, 2))], [], 1);
    y = y(1:q:end, :);
    if back, y = y.'; end
end
function [y, h] = resample(x, p, q, n, beta)
    if nargin < 3, q = 1; end
    if nargin < 4 || isempty(n), n = 10; end
    if nargin < 5, beta = 5; end
    if ~isscalar(p) || ~isscalar(q) || ~(p >= 1) || ~(q >= 1) || p ~= round(p) || q ~= round(q) || p > 1e5 || q > 1e5, error('signal:factor', 'P and Q must be positive integers.'); end
    [x, back] = sigcol_(x);
    g = gcd(p, q); p = p / g; q = q / g;
    N = size(x, 1); L = ceil(N * p / q);
    if p == 1 && q == 1, h = 1; y = x; if back, y = y.'; end, return, end
    m = max(p, q);
    if numel(n) > 1
        h = n(:); half = (numel(h) - 1) / 2;
    else
        half = n * m; t = (-half:half)';
        h = sinc(t / m) .* kaiser(2 * half + 1, beta);
        h = p * h / sum(h);
    end
    % Delay the filter to a multiple of q, so that whole output samples can be dropped.
    pad = mod(-half, q); d = ceil(half / q);
    y = upfirdn(x, [zeros(floor(pad), 1); h], p, q);
    y(end+1:d+L, :) = 0;
    y = y(d+1:d+L, :);
    if back, y = y.'; end
end
function y = decimate(x, r, n, kind)
    fir = false;
    if nargin > 2 && ischar(n), fir = strcmp(n, 'fir'); n = 30; elseif nargin > 3, fir = strcmp(kind, 'fir'); elseif nargin < 3, n = 8; end
    r = sigcount_(r, 'The factor'); if r < 1, error('signal:factor', 'The factor must be positive.'); end
    if r == 1, y = x; return, end
    if fir
        b = fir1(n, 1 / r); m = floor(n / 2);
        x2 = [2 * x(1) - reshape(x(min(n+1, end):-1:2), [], 1); x(:); 2 * x(end) - reshape(x(end-1:-1:max(end-n, 1)), [], 1)];
        k = min(n, numel(x) - 1);
        y = filter(b, 1, x2); y = y(k + m + (1:r:numel(x)));
        if isrow(x), y = y.'; end
        return
    end
    [z, p, k] = cheby1(n, 0.05, 0.8 / r);
    [b, a] = zp2tf(z, p, k);
    y = filtfilt(b, a, x); y = y(1:r:end);
end
function [y, b] = interp(x, r, n, alpha)
    if nargin < 3, n = 4; end
    r = sigcount_(r, 'The factor'); if r < 1, error('signal:factor', 'The factor must be positive.'); end
    if r == 1, y = x; b = 1; return, end
    n = max(sigcount_(n, 'The filter length'), 1);
    if numel(x) <= 2 * n, error('signal:interp', 'The signal must have more than %d samples.', 2 * n); end
    % Windowed sinc: passes the original samples and removes the images
    t = (-n * r + 1:n * r - 1)' / r;
    b = sinc(t) .* kaiser(numel(t), 5);
    v = x(:); N = numel(v);
    v = [2 * v(1) - v(n+1:-1:2); v; 2 * v(N) - v(N-1:-1:N-n)];
    y = conv(upsample(v, r), b);
    y = y(n * r + n * r - 1 + (1:N * r));
    if isrow(x), y = y.'; end
end
function [y, z] = buffer(x, n, p, opt)
    % Columns of n samples that overlap by p (or skip -p)
    if nargin < 3, p = 0; end
    n = sigcount_(n, 'The frame size');
    if n < 1 || ~isscalar(p) || p ~= round(p) || p >= n || abs(p) > 1e8, error('signal:buffer', 'The overlap must be an integer smaller than the frame size.'); end
    x = x(:); step = n - p;
    if p > 0
        if nargin > 3 && ischar(opt) && strcmp(opt, 'nodelay'), else
            v = zeros(p, 1); if nargin > 3 && ~ischar(opt), v = opt(:); end
            x = [v; x];
        end
        m = ceil((numel(x) - p) / step);
    else
        m = ceil(numel(x) / step);
    end
    if nargout > 1, m = floor((numel(x) - max(p, 0)) / step); end
    m = max(m, 0);
    z = x(min(m * step + 1, end + 1):end);
    x(end+1:m * step + n) = 0;
    y = reshape(x((1:n)' + (0:m-1) * step), n, m);
end

% --- waveforms ---
function y = chirp(t, f0, t1, f1, method, phi)
    if nargin < 2, f0 = 0; end
    if nargin < 3, t1 = 1; end
    if nargin < 4, f1 = 100; end
    if nargin < 5, method = 'linear'; end
    if nargin < 6, phi = 0; end
    switch lower(method(1:2))
        case 'li', p = f0 * t + (f1 - f0) / (2 * t1) * t .^ 2;
        case 'qu', p = f0 * t + (f1 - f0) / (3 * t1 ^ 2) * t .^ 3;
        case 'lo'
            b = (f1 / f0) ^ (1 / t1);
            if b == 1, p = f0 * t; else, p = f0 * (b .^ t - 1) / log(b); end
        otherwise, error('signal:chirp', 'Unknown chirp method.');
    end
    y = cos(2 * pi * p + phi * pi / 180);
end
function y = rectpuls(t, w)
    if nargin < 2, w = 1; end
    y = double(t >= -w / 2 & t < w / 2);
end
function y = tripuls(t, w, s)
    if nargin < 2, w = 1; end
    if nargin < 3, s = 0; end
    p = s * w / 2; y = zeros(size(t));
    k = t > -w / 2 & t < p; y(k) = (t(k) + w / 2) / (p + w / 2);
    k = t >= p & t < w / 2; y(k) = (w / 2 - t(k)) / (w / 2 - p);
    y(t == p) = 1;
end
function [yi, yq, ye] = gauspuls(t, fc, bw, bwr)
    if nargin < 2, fc = 1e3; end
    if nargin < 3, bw = 0.5; end
    if nargin < 4, bwr = -6; end
    if ischar(t)
        tpe = -60; if ~isempty(bwr) && nargin > 4, end
        v = -(bw * fc / 2) ^ 2 / (2 * log(10 ^ (bwr / 20)));
        yi = sqrt(-2 * log(10 ^ (tpe / 20)) / (4 * pi ^ 2 * v));
        return
    end
    v = -(bw * fc / 2) ^ 2 / (2 * log(10 ^ (bwr / 20)));
    ye = exp(-t .^ 2 * 2 * pi ^ 2 * v);
    yi = ye .* cos(2 * pi * fc * t); yq = ye .* sin(2 * pi * fc * t);
end
function y = pulstran(t, d, f, varargin)
    y = zeros(size(t));
    if isvector(d), d = d(:); end
    if size(d, 2) == 1, d(:, 2) = 1; end
    if ischar(f), f = str2func(f); end
    if isnumeric(f)
        fs = 1; if ~isempty(varargin), fs = varargin{1}; end
        p = f(:); q = (0:numel(p)-1) / fs;
        f = @(t) interp1(q, p, t, 'linear', 0); varargin = {};
    end
    for k = 1:size(d, 1), y = y + d(k, 2) * f(t - d(k, 1), varargin{:}); end
end

% --- measures ---
function y = rms(x, varargin), y = sqrt(mean(abs(x) .^ 2, varargin{:})); end
function y = peak2peak(x, varargin)
    d = {}; if nargin > 1, d = [{[]}, varargin]; end
    y = max(x, d{:}) - min(x, d{:});
end
function y = peak2rms(x, varargin)
    d = {}; if nargin > 1, d = [{[]}, varargin]; end
    y = max(abs(x), d{:}) ./ rms(x, varargin{:});
end
function y = rssq(x, varargin), y = sqrt(sum(abs(x) .^ 2, varargin{:})); end
function y = mag2db(x), x(x < 0) = NaN; y = 20 * log10(x); end
function y = db2mag(x), y = 10 .^ (x / 20); end
function y = pow2db(x)
    if any(x(:) < 0), error('signal:pow2db', 'The power must be nonnegative.'); end
    y = 10 * log10(x);
end
function y = db2pow(x), y = 10 .^ (x / 10); end
function y = db(x, kind, r)
    if nargin < 2, kind = 'voltage'; end
    if isnumeric(kind), r = kind; kind = 'voltage'; elseif nargin < 3, r = 1; end
    if strncmpi(kind, 'p', 1), y = 10 * log10(abs(x) / r); else, y = 20 * log10(abs(x)) - 10 * log10(r); end
end
function [p, f, harm] = tones_(x, fs, n)
    % Power of the fundamental and its harmonics in a windowed periodogram, and of what is left
    x = x(:); N = numel(x);
    if ~isreal(x) || N < 16, error('signal:tone', 'The signal must be real with at least 16 samples.'); end
    w = kaiser(N, 38);
    [q, v] = periodogram(x - mean(x), w, N, fs);
    b = fs / N;
    s = q * b; used = false(size(s));
    enbw = N * sum(w .^ 2) / sum(w) ^ 2;
    [i, l] = lobe_(s, used, 1); used(l) = true;
    used(1:i) = true;
    [~, c] = max(s .* ~used); l = lobe2_(s, c);
    p = sum(s(l)); f = sum(v(l) .* s(l)) / p; used(l) = true;
    harm = zeros(1, n - 1);
    for k = 2:n
        g = mod(k * f, fs); if g > fs / 2, g = fs - g; end
        c = min(round(g / b) + 1, numel(s));
        j = max(c - 2, 1):min(c + 2, numel(s)); [~, m] = max(s(j)); c = j(m);
        l = lobe2_(s, c); l = l(~used(l));
        harm(k - 1) = sum(s(l)); used(l) = true;
    end
    p(2) = sum(s(~used)); m = sum(~used);
    % The noise under the removed lines is estimated from the median.
    if m > 0, p(2) = p(2) + median(s(~used)) * (numel(s) - m); end
end
function [i, l] = lobe_(s, ~, c)
    i = c; while i < numel(s) && s(i + 1) <= s(i), i = i + 1; end
    l = c:i;
end
function l = lobe2_(s, c)
    i = c; while i < numel(s) && s(i + 1) <= s(i), i = i + 1; end
    j = c; while j > 1 && s(j - 1) <= s(j), j = j - 1; end
    l = j:i;
end
function [r, np] = snr(x, y, n)
    if nargin > 1 && numel(y) > 1
        r = 10 * log10(sum(abs(x(:)) .^ 2) / sum(abs(y(:)) .^ 2)); np = 10 * log10(mean(abs(y(:)) .^ 2));
        return
    end
    if nargin < 2, y = 1; end
    if nargin < 3, n = 6; end
    p = tones_(x, y, n);
    r = 10 * log10(p(1) / p(2)); np = 10 * log10(p(2));
end
function [r, h, f] = thd(x, fs, n)
    if nargin < 2, fs = 1; end
    if nargin < 3, n = 6; end
    [p, f0, harm] = tones_(x, fs, n);
    r = 10 * log10(sum(harm) / p(1)); h = 10 * log10([p(1); harm(:)]); f = (1:n)' * f0;
end
function r = sinad(x, fs)
    if nargin < 2, fs = 1; end
    [p, ~, harm] = tones_(x, fs, 6); r = 10 * log10(p(1) / (p(2) + sum(harm)));
end
function [b, g] = sgolay(k, f, w)
    f = sigcount_(f, 'The frame length'); k = sigcount_(k, 'The order');
    if ~mod(f, 2) || k >= f || f > 5000, error('signal:sgolay', 'The frame length must be odd and exceed the polynomial order.'); end
    x = (-(f - 1) / 2:(f - 1) / 2)';
    s = x .^ (0:k);
    if nargin < 3, w = ones(f, 1); end
    w = sqrt(w(:));
    [q, r] = qr(w .* s, 0);
    g = (w .* q) / r';
    b = s * g';
end
function y = sgolayfilt(x, k, f, w, dim)
    if nargin < 3, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    if nargin < 4 || isempty(w), b = sgolay(k, f); else, b = sgolay(k, f, w); end
    [x, back] = sigcol_(x);
    if nargin > 4 && dim == 2 && ~back, y = sgolayfilt(x.', k, f).'; return, end
    if size(x, 1) < f, error('signal:sgolayfilt', 'The signal must be at least as long as the frame.'); end
    h = (f - 1) / 2; N = size(x, 1);
    y = filter(b(h + 1, end:-1:1), 1, x, [], 1);
    y = [b(1:h, :) * x(1:f, :); y(f:N, :); b(h+2:end, :) * x(N-f+1:N, :)];
    if back, y = y.'; end
end
function [pk, loc, wd, pr] = findpeaks(y, varargin)
    x = []; args = varargin;
    if isempty(y) || ~isnumeric(y) || ~isreal(y) || ~isvector(y), error('signal:findpeaks', 'The signal must be a real vector.'); end
    if ~isempty(args) && isnumeric(args{1}), x = args{1}; args(1) = []; end
    o = struct('MinPeakHeight', -Inf, 'MinPeakProminence', 0, 'Threshold', 0, 'MinPeakDistance', 0, 'NPeaks', Inf, 'SortStr', 'none', 'MinPeakWidth', 0, 'MaxPeakWidth', Inf, 'WidthReference', 'halfprom', 'Annotate', '');
    if mod(numel(args), 2), error('signal:findpeaks', 'Specify options as pairs of names and values.'); end
    n = fieldnames(o);
    for k = 1:2:numel(args)
        i = find(strncmpi(n, char(args{k}), numel(char(args{k}))), 1);
        if isempty(i), error('signal:findpeaks', 'Unknown option ''%s''.', char(args{k})); end
        o.(n{i}) = args{k+1};
    end
    row = isrow(y); v = double(y(:)); N = numel(v);
    if isempty(x), x = (1:N)'; elseif isscalar(x), x = (0:N-1)' / x; else, x = x(:); end
    if numel(x) ~= N, error('signal:findpeaks', 'The locations must have as many elements as the signal.'); end
    % Plateaus count once, at their first sample.
    u = v; u(isnan(u)) = -Inf;
    j = [1; find(diff(u) ~= 0) + 1]; z = u(j);
    k = find(z(2:end-1) > z(1:end-2) & z(2:end-1) > z(3:end)) + 1;
    l = j(k);
    l = l(v(l) >= o.MinPeakHeight);
    if o.Threshold > 0, l = l(min(v(l) - v(l - 1), v(l) - v(l + 1)) >= o.Threshold); end
    needs = o.MinPeakProminence > 0 || o.MinPeakWidth > 0 || isfinite(o.MaxPeakWidth) || nargout > 2;
    p = zeros(size(l)); w = p;
    if needs
        for i = 1:numel(l), [p(i), w(i)] = prominence_(u, x, l(i), o.WidthReference); end
        k = p >= o.MinPeakProminence & w >= o.MinPeakWidth & w <= o.MaxPeakWidth;
        l = l(k); p = p(k); w = w(k);
    end
    if o.MinPeakDistance > 0
        % Higher peaks win over their neighbours.
        [~, i] = sort(v(l), 'descend'); keep = true(size(l));
        for m = i(:).'
            if keep(m), c = abs(x(l) - x(l(m))) < o.MinPeakDistance; c(m) = false; keep(c) = false; end
        end
        l = l(keep); p = p(keep); w = w(keep);
    end
    if ~strcmp(o.SortStr, 'none'), [~, i] = sort(v(l), o.SortStr); l = l(i); p = p(i); w = w(i); end
    m = min(numel(l), o.NPeaks); l = l(1:m); p = p(1:m); w = w(1:m);
    pk = reshape(y(l), [], 1); loc = x(l); wd = w; pr = p;
    if row, pk = pk.'; loc = loc.'; wd = wd.'; pr = pr.'; end
    if nargout == 0, plot(x, v, x(l), v(l), 'v'); clear pk loc wd pr, end
end
function [p, w] = prominence_(v, x, l, ref)
    h = v(l);
    i = find(v(1:l-1) > h, 1, 'last'); if isempty(i), i = 0; end
    j = find(v(l+1:end) > h, 1); if isempty(j), j = numel(v) + 1; else, j = j + l; end
    a = min(v(i+1:l)); b = min(v(l:j-1));
    p = h - max(a, b);
    r = h - p / 2; if strcmp(ref, 'halfheight'), r = h / 2; end
    a = find(v(1:l) < r, 1, 'last'); b = find(v(l:end) < r, 1);
    if isempty(a), a = x(1); else, a = x(a) + (x(a+1) - x(a)) * (r - v(a)) / (v(a+1) - v(a)); end
    if isempty(b), b = x(end); else, b = b + l - 1; b = x(b-1) + (x(b) - x(b-1)) * (r - v(b-1)) / (v(b) - v(b-1)); end
    w = b - a;
end
