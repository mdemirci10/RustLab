% Radar and phased arrays: equations, detection, waves, arrays, direction finding and tracking.
function v = physconst(name)
    names = {'LightSpeed', 'Boltzmann', 'EarthRadius'}; k = strcmpi(name, names);
    if ~any(k), error('phased:physconst:Name', 'The constant must be ''LightSpeed'', ''Boltzmann'' or ''EarthRadius''.'); end
    v = [299792458 1.380649e-23 6371000]; v = v(k);
end
function radarcheck_(varargin)
    for k = 1:nargin
        x = varargin{k}; if ~isnumeric(x) || ~isreal(x) || isempty(x) || any(x(:) < 0), error('phased:input:Type', 'The inputs must be real numbers that are not negative.'); end
    end
end

% ---- ranges, times and frequencies ----
function l = freq2wavelen(f, c), if nargin < 2, c = physconst('LightSpeed'); end, radarcheck_(f, c); l = c ./ f; end
function f = wavelen2freq(l, c), if nargin < 2, c = physconst('LightSpeed'); end, radarcheck_(l, c); f = c ./ l; end
function t = range2time(r, c), if nargin < 2, c = physconst('LightSpeed'); end, radarcheck_(r, c); t = 2 * r / c; end
function r = time2range(t, c), if nargin < 2, c = physconst('LightSpeed'); end, radarcheck_(t, c); r = c * t / 2; end
function b = range2bw(r, c), if nargin < 2, c = physconst('LightSpeed'); end, radarcheck_(r, c); b = c ./ (2 * r); end
function r = bw2rangeres(b, c), if nargin < 2, c = physconst('LightSpeed'); end, radarcheck_(b, c); r = c ./ (2 * b); end
function f = range2beat(r, slope, c), if nargin < 3, c = physconst('LightSpeed'); end, radarcheck_(abs(r), abs(slope)); f = 2 * r * slope / c; end
function r = beat2range(f, slope, c)
    % With two columns, the beat frequencies of the rising and the falling sweep.
    if nargin < 3, c = physconst('LightSpeed'); end
    if ~isnumeric(f) || size(f, 2) > 2 || ~isscalar(slope), error('phased:beat2range:Size', 'The beat frequencies must have one or two columns, and the slope must be a scalar.'); end
    if size(f, 2) == 2, f = (f(:, 1) - f(:, 2)) / 2; end
    r = c * f / (2 * slope);
end
function r = stretchfreq2rng(f, slope, r0, c), if nargin < 4, c = physconst('LightSpeed'); end, r = r0 - c * f / (2 * slope); end
function r = rdcoupling(f, slope, c), if nargin < 3, c = physconst('LightSpeed'); end, r = -c * f / (2 * slope); end
function v = dop2speed(f, l), v = f * l; end
function f = speed2dop(v, l), f = v / l; end
function r = effearthradius(g), if nargin < 1, g = -39e-9; end, r = 1 ./ (1 / physconst('EarthRadius') + g); end
function r = horizonrange(h, re), if nargin < 2, re = effearthradius; end, radarcheck_(h, re); r = sqrt(2 * re * h + h .^ 2); end

% ---- losses and noise ----
function l = fspl(r, lambda)
    % In dB; near the source, where the formula gives a gain, zero.
    radarcheck_(r, lambda); l = max(20 * log10(4 * pi * r(:) * (1 ./ lambda(:).')), 0);
end
function [k, a] = raincoef_(f)
    % ITU-R P.838-3: horizontal and vertical polarization, f in GHz.
    x = log10(f(:).');
    fit = @(a, b, c, m, q) sum(a(:) .* exp(-((x - b(:)) ./ c(:)) .^ 2), 1) + m * x + q;
    k = 10 .^ [fit([-5.33980 -0.35351 -0.23789 -0.94158], [-0.10008 1.26970 0.86036 0.64552], [1.13098 0.45400 0.15354 0.16817], -0.18961, 0.71147)
        fit([-3.80595 -3.44965 -0.39902 0.50167], [0.56934 -0.22911 0.73042 1.07319], [0.81061 0.51059 0.11899 0.27195], -0.16398, 0.63297)];
    a = [fit([-0.14318 0.29591 0.32177 -5.37610 16.1721], [1.82442 0.77564 0.63773 -0.96230 -3.29980], [-0.55187 0.19822 0.13164 1.47828 3.43990], 0.67849, -1.95537)
        fit([-0.07771 0.56727 -0.20238 -48.2991 48.5833], [2.33840 0.95545 1.14520 0.791669 0.791459], [-0.76284 0.54039 0.26809 0.116226 0.116479], -0.053739, 0.83433)];
end
function l = rainpl(r, f, rr, el, tau)
    % Rain rate in mm/h; attenuation of ITU-R P.838-3 with the effective length of P.530.
    if nargin < 4, el = 0; end, if nargin < 5, tau = 0; end
    radarcheck_(r, f, rr); if any(f(:) < 1e9 | f(:) > 1000e9), error('phased:rainpl:Frequency', 'The frequencies must be from 1 to 1000 GHz.'); end
    [k, a] = raincoef_(f / 1e9); c = cosd(el(:)) .^ 2 .* cosd(2 * tau(:)); d = r(:) / 1000; g = f(:).' / 1e9;
    kk = (sum(k, 1) + (k(1, :) - k(2, :)) .* c) / 2; aa = (sum(k .* a, 1) + (k(1, :) .* a(1, :) - k(2, :) .* a(2, :)) .* c) ./ (2 * kk);
    s = 0.477 * d .^ 0.633 .* rr .^ (0.073 * aa) .* g .^ 0.123 - 10.579 * (1 - exp(-0.024 * d));
    l = kk .* rr .^ aa .* d ./ max(s, 0.4);
end
function l = fogpl(r, f, t, den)
    % Liquid water of ITU-R P.840: temperature in degrees Celsius, density in g/m^3.
    radarcheck_(r, f, den); f = f(:).' / 1e9; if any(f < 10 | f > 1000), error('phased:fogpl:Frequency', 'The frequencies must be from 10 to 1000 GHz.'); end
    q = 300 ./ (t(:) + 273.15); e0 = 77.66 + 103.3 * (q - 1); e1 = 0.0671 * e0; e2 = 3.52; fp = 20.20 - 146 * (q - 1) + 316 * (q - 1) .^ 2; fs = 39.8 * fp;
    im = f .* (e0 - e1) ./ (fp .* (1 + (f ./ fp) .^ 2)) + f .* (e1 - e2) ./ (fs .* (1 + (f ./ fs) .^ 2)); re = (e0 - e1) ./ (1 + (f ./ fp) .^ 2) + (e1 - e2) ./ (1 + (f ./ fs) .^ 2) + e2;
    n = (2 + re) ./ im; l = 0.819 * f ./ (im .* (1 + n .^ 2)) .* den(:) .* r(:) / 1000;
end
function p = noisepow(bw, nf, t), if nargin < 2, nf = 0; end, if nargin < 3, t = 290; end, radarcheck_(bw, t); p = physconst('Boltzmann') * systemp(nf, t) .* bw; end
function t = systemp(nf, t0), if nargin < 2, t0 = 290; end, t = t0 * 10 .^ (nf / 10); end

% ---- radar equation ----
function [q, unit] = radaropts_(a, unit)
    q = struct('RCS', 1, 'Ts', 290, 'Gain', 20, 'Loss', 0, 'AtmosphericLoss', 0, 'PropagationFactor', 0, 'CustomFactor', 0); n = fieldnames(q); k = 1;
    while k <= numel(a)
        i = strcmpi(a{k}, n);
        if any(i) && k < numel(a), q.(n{i}) = a{k + 1}; k = k + 2;
        elseif ~isempty(unit) && any(strcmpi(a{k}, {'m', 'km', 'mi', 'nmi'})), unit = lower(a{k}); k = k + 1;
        else, error('phased:radareq:Option', 'Unknown option ''%s''.', char(string(a{k})));
        end
    end
    g = q.Gain; if isscalar(g), g = [g g]; end
    % Everything but power, wavelength, duration and range.
    q = q.RCS .* 10 .^ ((sum(g) - q.Loss - q.AtmosphericLoss + q.PropagationFactor + q.CustomFactor) / 10) ./ ((4 * pi) ^ 3 * physconst('Boltzmann') * q.Ts);
end
function s = radareqsnr(lambda, r, p, tau, varargin)
    radarcheck_(lambda, r, p, tau); if isscalar(r), r = [r r]; end
    s = 10 * log10(p .* tau .* lambda .^ 2 .* radaropts_(varargin, '') ./ (r(:, 1) .^ 2 .* r(:, end) .^ 2));
    if size(r, 2) > 2 || size(r, 1) > 1 && size(r, 2) == 1, s = 10 * log10(p .* tau .* lambda .^ 2 .* radaropts_(varargin, '') ./ r .^ 4); end
end
function p = radareqpow(lambda, r, snr, tau, varargin)
    p = 10 .^ (snr / 10) ./ 10 .^ (radareqsnr(lambda, r, 1, tau, varargin{:}) / 10);
end
function r = radareqrng(lambda, snr, p, tau, varargin)
    radarcheck_(lambda, p, tau); [q, unit] = radaropts_(varargin, 'm'); r = (p .* tau .* lambda .^ 2 .* q ./ 10 .^ (snr / 10)) .^ 0.25;
    k = [1 1000 1609.344 1852]; r = r / k(strcmp(unit, {'m', 'km', 'mi', 'nmi'}));
end

% ---- detection ----
function detprob_(p, what), if ~isnumeric(p) || ~isreal(p) || isempty(p) || any(~(p(:) > 0 & p(:) < 1)), error('phased:detection:Probability', '%s must be between 0 and 1.', what); end, end
function pulsecount_(n), if ~isnumeric(n) || ~isscalar(n) || ~(n >= 1) || n ~= round(n) || n > 1e5, error('phased:detection:Pulses', 'The number of pulses must be a whole number from 1 to 100000.'); end, end
function s = albersheim(pd, pfa, n)
    if nargin < 3, n = 1; end
    detprob_(pd, 'The probability of detection'); detprob_(pfa, 'The probability of false alarm'); pulsecount_(n); a = log(0.62 ./ pfa); b = log(pd ./ (1 - pd));
    s = -5 * log10(n) + (6.2 + 4.54 / sqrt(n + 0.44)) * log10(a + 0.12 * a .* b + 1.7 * b);
end
function s = shnidman(pd, pfa, n, sw)
    if nargin < 3, n = 1; end, if nargin < 4, sw = 0; end
    detprob_(pd, 'The probability of detection'); detprob_(pfa, 'The probability of false alarm'); pulsecount_(n); if ~isscalar(sw) || ~any(sw == 0:4), error('phased:shnidman:Case', 'The Swerling case must be from 0 to 4.'); end
    k = [Inf 1 n 2 2 * n]; k = k(sw + 1); a = 0.25 * (n >= 40);
    e = sqrt(-0.8 * log(4 * pfa .* (1 - pfa))) + sign(pd - 0.5) .* sqrt(-0.8 * log(4 * pd .* (1 - pd))); x = e .* (e + 2 * sqrt(n / 2 + (a - 0.25)));
    c = (((17.7006 * pd - 18.4496) .* pd + 14.5339) .* pd - 3.525) / k; d = (exp(27.31 * pd - 25.14) + (pd - 0.8) .* (0.7 * log(1e-5 ./ pfa) + (2 * n - 20) / 80)) / k;
    s = 10 * log10(x / n) + c + d .* (pd > 0.872);
end
function [snr, t] = npwgnthresh(pfa, n, type)
    % Threshold over the noise, in dB, and as a number.
    if nargin < 2, n = 1; end, if nargin < 3, type = 'noncoherent'; end
    detprob_(pfa, 'The probability of false alarm'); pulsecount_(n);
    switch lower(char(type))
        case 'noncoherent', p = gammaincinv(pfa, n, 'upper');
        case 'coherent', p = n * erfcinv(2 * pfa) .^ 2;
        case 'real', p = 2 * n * erfcinv(2 * pfa) .^ 2;
        otherwise, error('phased:npwgnthresh:Type', 'The type must be ''noncoherent'', ''coherent'' or ''real''.');
    end
    snr = 10 * log10(p); t = sqrt(p);
end
function p = marcumq(a, b, m)
    if nargin < 3, m = 1; end
    radarcheck_(a, b); pulsecount_(m); if isscalar(a), a = repmat(a, size(b)); elseif isscalar(b), b = repmat(b, size(a)); end
    if ~isequal(size(a), size(b)), error('phased:marcumq:Size', 'The inputs must have the same size, or be scalars.'); end
    p = zeros(size(a)); for k = 1:numel(a), p(k) = fluctpd_(a(k) ^ 2 / 2, b(k) ^ 2 / 2, m, Inf); end
end
function p = fluctpd_(s, t, n, k)
    % Detection of n pulses with the total signal-to-noise ratio s over the threshold t. The number of
    % added degrees of freedom follows Poisson, mixed with a gamma distribution of shape k.
    if s == 0 || isinf(t) || t == 0, p = gammainc(t, n, 'upper'); return; end
    m = 0:ceil(max(t + 12 * sqrt(t) + 60 - n, 0));
    if isinf(k), w = -s + m * log(s) - gammaln(m + 1);
    else, w = gammaln(k + m) - gammaln(k) - gammaln(m + 1) + m * log(s / (s + k)) + k * log(k / (s + k));
    end
    p = min(max(1 - sum(exp(w) .* gammainc(t, n + m)), 0), 1);
end
function p = rocpd_(pfa, snr, type, n)
    s = 10 .^ (snr / 10);
    switch lower(char(type))
        case 'real', p = erfc(erfcinv(2 * pfa) - sqrt(n * s / 2)) / 2; return
        case 'nonfluctuatingcoherent', p = erfc(erfcinv(2 * pfa) - sqrt(n * s)) / 2; return
        case 'nonfluctuatingnoncoherent', k = Inf;
        case 'swerling1', k = 1;
        case 'swerling2', k = n;
        case 'swerling3', k = 2;
        case 'swerling4', k = 2 * n;
        otherwise, error('phased:roc:Type', 'Unknown signal type ''%s''.', char(type));
    end
    p = fluctpd_(n * s, gammaincinv(pfa, n, 'upper'), n, k);
end
function q = rocopts_(q, a)
    if mod(numel(a), 2), error('phased:roc:Option', 'Options come as names and values.'); end
    n = fieldnames(q);
    for k = 1:2:numel(a)
        i = strcmpi(a{k}, n); if ~any(i), error('phased:roc:Option', 'Unknown option ''%s''.', char(string(a{k}))); end
        q.(n{i}) = a{k + 1};
    end
    pulsecount_(q.NumPulses); pulsecount_(q.NumPoints);
end
function [pd, pfa] = rocsnr(snr, varargin)
    q = rocopts_(struct('SignalType', 'NonfluctuatingCoherent', 'MinPfa', 1e-10, 'MaxPfa', 1, 'NumPoints', 101, 'NumPulses', 1), varargin); if ~isnumeric(snr) || isempty(snr), error('phased:roc:SNR', 'The signal-to-noise ratios must be numbers.'); end
    pfa = logspace(log10(q.MinPfa), log10(q.MaxPfa), q.NumPoints).'; pd = zeros(numel(pfa), numel(snr));
    for i = 1:numel(pfa), for j = 1:numel(snr), pd(i, j) = rocpd_(pfa(i), snr(j), q.SignalType, q.NumPulses); end, end
    if nargout == 0, semilogx(pfa, pd), grid on, xlabel('P_{fa}'), ylabel('P_d'), title('Receiver operating characteristic'), legend(compose('%g dB', snr(:))), clear pd, end
end
function [pd, snr] = rocpfa(pfa, varargin)
    q = rocopts_(struct('SignalType', 'NonfluctuatingCoherent', 'MinSNR', 0, 'MaxSNR', 20, 'NumPoints', 101, 'NumPulses', 1), varargin); detprob_(pfa, 'The probability of false alarm');
    snr = linspace(q.MinSNR, q.MaxSNR, q.NumPoints).'; pd = zeros(numel(snr), numel(pfa));
    for i = 1:numel(snr), for j = 1:numel(pfa), pd(i, j) = rocpd_(pfa(j), snr(i), q.SignalType, q.NumPulses); end, end
    if nargout == 0, plot(snr, pd), grid on, xlabel('SNR (dB)'), ylabel('P_d'), title('Receiver operating characteristic'), legend(compose('P_{fa} = %g', pfa(:))), clear pd, end
end
function y = pulsint(x, method)
    if nargin < 2, method = 'noncoherent'; end
    if ~isnumeric(x) || ~ismatrix(x), error('phased:pulsint:Type', 'The pulses must be the columns of a matrix.'); end
    switch lower(char(method))
        case 'noncoherent', y = sqrt(sum(abs(x) .^ 2, 2));
        case 'coherent', y = sum(x, 2);
        otherwise, error('phased:pulsint:Method', 'The method must be ''coherent'' or ''noncoherent''.');
    end
end
function a = cfarfactor_(method, pfa, n, k)
    % What the mean of n training cells (of a half of them, or the k-th smallest) is multiplied with.
    m = n / 2; j = 0:m - 1; b = @(a, e) sum(exp(gammaln(m + j) - gammaln(j + 1) - gammaln(m) - e * log(2 + a / m)));
    switch method
        case 'CA', a = n * (pfa ^ (-1 / n) - 1); return
        case 'SOCA', f = @(a) 2 * b(a, m + j);
        case 'GOCA', f = @(a) 2 * ((1 + a / m) ^ -m - b(a, m + j));
        case 'OS', f = @(a) prod((n - (0:k - 1)) ./ (n - (0:k - 1) + a));
        otherwise, error('phased:cfar:Method', 'The method must be ''CA'', ''GOCA'', ''SOCA'' or ''OS''.');
    end
    lo = 0; hi = 1; while f(hi) > pfa, hi = 2 * hi; end
    for i = 1:100, a = (lo + hi) / 2; if f(a) > pfa, lo = a; else, hi = a; end, end
end
function y = dechirp(x, ref)
    if size(x, 1) ~= numel(ref), error('phased:dechirp:Size', 'The reference must have as many samples as the signal.'); end
    y = ref(:) .* conj(x);
end
function [mag, delay, dop] = ambgfun(x, fs, prf, varargin)
    % Magnitude of the ambiguity function: rows for Doppler shifts, columns for delays.
    if ~isnumeric(x) || ~isvector(x) || numel(x) < 2, error('phased:ambgfun:Signal', 'The signal must be a vector.'); end
    if nargin < 2, error('phased:ambgfun:SampleRate', 'A sample rate is needed.'); end
    cut = '2D'; at = 0; x = x(:) / norm(x); n = numel(x);
    for k = 1:2:numel(varargin)
        if strcmpi(varargin{k}, 'Cut'), cut = varargin{k + 1}; elseif strcmpi(varargin{k}, 'CutValue'), at = varargin{k + 1}; else, error('phased:ambgfun:Option', 'Unknown option ''%s''.', char(string(varargin{k}))); end
    end
    t = (0:n - 1).' / fs; delay = (-(n - 1):n - 1) / fs; nf = 2 ^ nextpow2(2 * n - 1); dop = (-nf / 2:nf / 2 - 1).' / nf * fs;
    shifted = @(d) interp1((0:n - 1).', x, (0:n - 1).' - d * fs, 'linear', 0);
    switch lower(char(cut))
        case '2d', mag = zeros(nf, 2 * n - 1); for k = 1:2 * n - 1, d = k - n; i = max(1, 1 + d):min(n, n + d); y = zeros(n, 1); y(i) = x(i) .* conj(x(i - d)); mag(:, k) = abs(fftshift(fft(y, nf))); end
        case 'doppler', mag = abs(xcorr(x .* exp(2i * pi * at * t), x)).'; mag = mag(:).'; dop = delay; delay = dop;
        case 'delay', mag = abs(fftshift(fft(x .* conj(shifted(at)), nf))); delay = dop;
        otherwise, error('phased:ambgfun:Cut', 'The cut must be ''2D'', ''Doppler'' or ''Delay''.');
    end
end

% ---- angles and arrays ----
function u = azel2dir_(a)
    % Unit vectors for azimuth and elevation in degrees, one for each column.
    if ~isnumeric(a) || ~isreal(a) || isempty(a) || size(a, 1) > 2, error('phased:angle:Size', 'The angles must be azimuths, or a matrix with azimuths and elevations as rows.'); end
    if size(a, 1) == 1, a = [a; zeros(size(a))]; end
    u = [cosd(a(2, :)) .* cosd(a(1, :)); cosd(a(2, :)) .* sind(a(1, :)); sind(a(2, :))];
end
function a = phitheta2azel(p)
    aerosize_(p.', 2, 'The transpose of the angles'); a = [atan2d(sind(p(2, :)) .* cosd(p(1, :)), cosd(p(2, :))); asind(max(min(sind(p(1, :)) .* sind(p(2, :)), 1), -1))];
end
function p = azel2phitheta(a)
    u = azel2dir_(a); p = [mod(atan2d(u(3, :), u(2, :)), 360); acosd(max(min(u(1, :), 1), -1))];
end
function u = azel2uv(a), u = azel2dir_(a); u = u(2:3, :); end
function a = uv2azel(u)
    if ~isnumeric(u) || size(u, 1) ~= 2 || any(sum(u .^ 2, 1) > 1 + 1e-12), error('phased:uv:Range', 'u and v must be rows with u^2+v^2 up to 1.'); end
    a = [atan2d(u(1, :), sqrt(max(1 - sum(u .^ 2, 1), 0))); asind(u(2, :))];
end
function [r, a] = rangeangle(p, ref, ax)
    if nargin < 2, ref = [0; 0; 0]; end, if nargin < 3, ax = eye(3); end
    if ~isnumeric(p) || size(p, 1) ~= 3 || size(ref, 1) ~= 3 || ~isequal(size(ax), [3 3]), error('phased:rangeangle:Size', 'Positions must have three rows, and the axes must be a 3-by-3 matrix.'); end
    d = ax.' * (p - ref); r = sqrt(sum(d .^ 2, 1)); a = [atan2d(d(2, :), d(1, :)); atan2d(d(3, :), hypot(d(1, :), d(2, :)))];
end
function v = radialspeed(p, v, ref, vref)
    % Positive when they come closer.
    if nargin < 3, ref = [0; 0; 0]; end, if nargin < 4, vref = [0; 0; 0]; end
    d = p - ref; v = (-sum((v - vref) .* d, 1) ./ max(sqrt(sum(d .^ 2, 1)), realmin)).';
end
function p = arraypos_(p)
    if ~isnumeric(p) || ~isreal(p) || isempty(p) || size(p, 1) > 3, error('phased:array:Position', 'Element positions must have one to three rows.'); end
    if size(p, 1) == 1, p = [0 * p; p; 0 * p]; elseif size(p, 1) == 2, p = [0 * p(1, :); p]; end
end
function s = steervec(pos, ang, bits)
    % Element positions in wavelengths: along y, in y and z, or in space.
    s = exp(2i * pi * (arraypos_(pos).' * azel2dir_(ang)));
    if nargin > 2 && bits > 0, q = 2 * pi / 2 ^ bits; s = exp(1i * q * round(angle(s) / q)); end
end
function y = arrayfactor(pos, ang, w)
    if nargin < 3, w = ones(size(pos, 2), 1); end
    y = (w(:)' * steervec(pos, ang)).';
end
function w = cbfweights(pos, ang), s = steervec(pos, ang); w = s / size(s, 1); end
function covsize_(r, n), if ~isnumeric(r) || ~ismatrix(r) || size(r, 1) ~= size(r, 2) || isempty(r) || nargin > 1 && size(r, 1) ~= n, error('phased:cov:Size', 'The covariance must be a square matrix with a row for each element.'); end, end
function w = mvdrweights(pos, ang, cov)
    s = steervec(pos, ang); covsize_(cov, size(s, 1)); w = cov \ s; w = w ./ sum(conj(s) .* w, 1);
end
function w = lcmvweights(c, resp, cov)
    if ~isnumeric(c) || size(c, 2) ~= numel(resp), error('phased:lcmvweights:Size', 'Each column of the constraints needs a response.'); end
    covsize_(cov, size(c, 1)); x = cov \ c; w = x * ((c' * x) \ resp(:));
end
function r = sensorcov(pos, ang, ncov, scov)
    if nargin < 3, ncov = 0; end, if nargin < 4, scov = 1; end
    s = steervec(pos, ang); [n, m] = size(s); if isscalar(ncov), ncov = ncov * eye(n); end
    if isscalar(scov), scov = scov * eye(m); elseif isvector(scov), scov = diag(scov); end
    r = s * scov * s' + ncov; r = (r + r') / 2;
end
function y = khatrirao_(a, b), y = reshape(reshape(b, size(b, 1), 1, []) .* reshape(a, 1, size(a, 1), []), [], size(a, 2)); end
function [r, d] = doaopts_(r, n, a)
    covsize_(r); d = 0.5; if ~isscalar(n) || ~any(n == 1:size(r, 1) - 1), error('phased:doa:Signals', 'The number of signals must be a whole number from 1 to %d.', size(r, 1) - 1); end
    for k = 1:2:numel(a)
        if strcmpi(a{k}, 'ElementSpacing'), d = a{k + 1};
        elseif strcmpi(a{k}, 'ForwardBackwardAveraging'), if a{k + 1}, r = (r + rot90(conj(r), 2)) / 2; end
        else, error('phased:doa:Option', 'Unknown option ''%s''.', char(string(a{k})));
        end
    end
end
function e = subspaces_(r)
    [e, l] = eig((r + r') / 2); [~, k] = sort(real(diag(l)), 'descend'); e = e(:, k);
end
function a = rootmusicdoa(r, n, varargin)
    [r, d] = doaopts_(r, n, varargin); e = subspaces_(r); m = size(r, 1); e = e(:, n + 1:end); q = e * e'; c = zeros(1, 2 * m - 1);
    for k = -(m - 1):m - 1, c(m - k) = sum(diag(q, k)); end
    z = roots(c); z = z(abs(z) < 1 + 1e-6); [~, k] = sort(abs(abs(z) - 1)); u = [];
    % Noise-free roots come in pairs on the circle, so equal ones count once.
    for i = k(:).', if all(abs(z(i) - u) > 1e-4), u(end + 1) = z(i); end, if numel(u) == n, break; end, end, u(end + 1:n) = NaN;
    a = asind(max(min(angle(u) / (2 * pi * d), 1), -1)); a = a(:).';
end
function a = espritdoa(r, n, varargin)
    [r, d] = doaopts_(r, n, varargin); e = subspaces_(r); e = e(:, 1:n); a = eig(e(1:end - 1, :) \ e(2:end, :)); a = asind(max(min(angle(a(:).') / (2 * pi * d), 1), -1));
end
function [a, p, scan] = musicdoa(r, n, varargin)
    scan = -90:90; k = find(cellfun(@(x) (ischar(x) || isstring(x)) && strcmpi(x, 'ScanAngles'), varargin), 1); if ~isempty(k), scan = varargin{k + 1}; varargin(k:k + 1) = []; end
    [r, d] = doaopts_(r, n, varargin); m = size(r, 1); p = musicspec_(r, n, steervec((0:m - 1) * d, scan)).'; a = peakangles_(p(:), [scan; 0 * scan], n); a = a(1, :);
end
function p = musicspec_(r, n, s)
    e = subspaces_(r); p = (sum(abs(s) .^ 2, 1) ./ max(sum(abs(e(:, n + 1:end)' * s) .^ 2, 1), eps)).';
end
function a = peakangles_(p, scan, n)
    % The highest peaks, in the order of their height; missing ones are NaN.
    k = find(p > [-Inf; p(1:end - 1)] & p >= [p(2:end); -Inf]); [~, i] = sort(p(k), 'descend'); k = k(i(1:min(n, numel(k)))); a = [scan(:, k), NaN(2, n - numel(k))];
end
function w = taylorwin(n, nbar, sll)
    if nargin < 2, nbar = 4; end, if nargin < 3, sll = -30; end
    pulsecount_(n); pulsecount_(nbar); if ~(sll < 0), error('signal:taylorwin:Level', 'The level of the sidelobes must be negative.'); end
    a = acosh(10 ^ (-sll / 20)) / pi; s2 = nbar ^ 2 / (a ^ 2 + (nbar - 0.5) ^ 2); w = ones(n, 1); x = ((0:n - 1).' - (n - 1) / 2) / n;
    for m = 1:nbar - 1
        i = 1:nbar - 1; f = (-1) ^ (m + 1) / 2 * prod(1 - m ^ 2 / s2 ./ (a ^ 2 + (i - 0.5) .^ 2)) / prod(1 - m ^ 2 ./ i(i ~= m) .^ 2); w = w + 2 * f * cos(2 * pi * m * x);
    end
end

% ---- motion models and tracking ----
function n = dims_(x, per)
    n = numel(x) / per; if ~isnumeric(x) || ~any(n == 1:3), error('fusion:state:Size', 'The state must hold %d numbers for each of 1 to 3 dimensions.', per); end
end
function y = perdim_(x, a), y = x; m = size(a, 1); y(:) = reshape(a * reshape(x, m, []), size(x)); end
function y = constvel(x, varargin)
    % State [x; vx; y; vy; z; vz]; with noise it holds accelerations.
    [w, dt] = noisy_(varargin); n = dims_(x, 2); y = perdim_(x, [1 dt; 0 1]); if ~isempty(w), y = y + reshape([dt ^ 2 / 2; dt] * w(1:n).', size(y)); end
end
function [w, dt] = noisy_(a)
    w = []; dt = 1; if numel(a) == 1, dt = a{1}; elseif numel(a) >= 2, w = a{1}(:); dt = a{2}; end
end
function [f, g] = constveljac(x, varargin)
    [~, dt] = noisy_(varargin); e = eye(dims_(x, 2)); f = kron(e, [1 dt; 0 1]); g = kron(e, [dt ^ 2 / 2; dt]);
end
function y = constacc(x, varargin)
    [w, dt] = noisy_(varargin); n = dims_(x, 3); y = perdim_(x, [1 dt dt ^ 2 / 2; 0 1 dt; 0 0 1]); if ~isempty(w), y = y + reshape([dt ^ 2 / 2; dt; 1] * w(1:n).', size(y)); end
end
function [f, g] = constaccjac(x, varargin)
    [~, dt] = noisy_(varargin); e = eye(dims_(x, 3)); f = kron(e, [1 dt dt ^ 2 / 2; 0 1 dt; 0 0 1]); g = kron(e, [dt ^ 2 / 2; dt; 1]);
end
function [p, v, ax] = seen_(x, per, from, moving, ax)
    % Position and velocity seen from a sensor with its own axes.
    n = dims_(x, per); [p, v] = deal(zeros(3, 1)); p(1:n) = x(1:per:end); v(1:n) = x(2:per:end);
    if nargin > 2, p = p - from(:); end, if nargin > 3, v = v - moving(:); end, if nargin < 5, ax = eye(3); end, p = ax.' * p; v = ax.' * v;
end
function z = measure_(x, per, frame, varargin)
    [p, v] = seen_(x, per, varargin{:});
    switch lower(char(frame))
        case 'rectangular', z = p;
        case 'spherical', z = [atan2d(p(2), p(1)); atan2d(p(3), hypot(p(1), p(2))); norm(p); p.' * v / norm(p)];
        otherwise, error('fusion:measure:Frame', 'The frame must be ''rectangular'' or ''spherical''.');
    end
end
function h = measurejac_(x, per, frame, varargin)
    n = dims_(x, per); [p, v, ax] = seen_(x, per, varargin{:}); j = eye(3); w = zeros(3);
    if strcmpi(frame, 'spherical')
        d = hypot(p(1), p(2)); r = norm(p); k = 180 / pi; j = [-p(2) * k / d ^ 2, p(1) * k / d ^ 2, 0; -p(1) * p(3) * k / (d * r ^ 2), -p(2) * p(3) * k / (d * r ^ 2), d * k / r ^ 2; p.' / r; v.' / r - p.' * (p.' * v) / r ^ 3]; w = [zeros(3); p.' / r];
    elseif ~strcmpi(frame, 'rectangular'), measure_(x, per, frame);
    end
    j = j * ax.'; w = w * ax.'; h = zeros(size(j, 1), numel(x)); h(:, 1:per:end) = j(:, 1:n); h(:, 2:per:end) = w(:, 1:n);
end
function z = cvmeas(x, frame, varargin), if nargin < 2, frame = 'rectangular'; end, z = measure_(x, 2, frame, varargin{:}); end
function j = cvmeasjac(x, frame, varargin), if nargin < 2, frame = 'rectangular'; end, j = measurejac_(x, 2, frame, varargin{:}); end
function z = cameas(x, frame, varargin), if nargin < 2, frame = 'rectangular'; end, z = measure_(x, 3, frame, varargin{:}); end
function j = cameasjac(x, frame, varargin), if nargin < 2, frame = 'rectangular'; end, j = measurejac_(x, 3, frame, varargin{:}); end
function [x, p, r, n] = firststate_(d, per)
    z = d.Measurement(:); n = numel(z); r = d.MeasurementNoise; if isscalar(r), r = r * eye(n); end
    if ~any(n == 1:3) || ~isequal(size(r), [n n]), error('fusion:detection:Size', 'The measurement must have one to three elements, with a noise covariance of that size.'); end
    x = zeros(per * n, 1); x(1:per:end) = z; q = zeros(per); q(2:end, 2:end) = 100 * eye(per - 1); p = kron(eye(n), q); p(1:per:end, 1:per:end) = r;
end
function f = initcvkf(d)
    [x, p, r, n] = firststate_(d, 2); f = trackingKF('MotionModel', sprintf('%dD Constant Velocity', n), 'State', x, 'StateCovariance', p, 'MeasurementNoise', r, 'ProcessNoise', eye(n));
end
function f = initcakf(d)
    [x, p, r, n] = firststate_(d, 3); f = trackingKF('MotionModel', sprintf('%dD Constant Acceleration', n), 'State', x, 'StateCovariance', p, 'MeasurementNoise', r, 'ProcessNoise', eye(n));
end
function f = initcvekf(d)
    [x, p, r, n] = firststate_(d, 2); f = trackingEKF(@constvel, @(x) firstof_(cvmeas(x), n), x, 'StateCovariance', p, 'MeasurementNoise', r, 'ProcessNoise', eye(n), 'HasAdditiveProcessNoise', false, 'StateTransitionJacobianFcn', @constveljac, 'MeasurementJacobianFcn', @(x) firstof_(cvmeasjac(x), n));
end
function f = initcvukf(d)
    [x, p, r, n] = firststate_(d, 2); f = trackingUKF(@constvel, @(x) firstof_(cvmeas(x), n), x, 'StateCovariance', p, 'MeasurementNoise', r, 'ProcessNoise', eye(n), 'HasAdditiveProcessNoise', false);
end
function y = firstof_(x, n), y = x(1:n, :); end
function j = numjac_(f, x)
    y = f(x); j = zeros(numel(y), numel(x)); for k = 1:numel(x), h = 1e-6 * max(1, abs(x(k))); e = 0 * x; e(k) = h; j(:, k) = (f(x + e) - f(x - e)) / (2 * h); end
end
function r = noisesize_(r, n, what)
    if isscalar(r), r = r * eye(n); end
    if ~isnumeric(r) || ~isequal(size(r), [n n]), error('fusion:filter:Noise', '%s must be a scalar or a %d-by-%d matrix.', what, n, n); end
end
function r = lowroot_(p)
    [r, k] = chol((p + p') / 2, 'lower'); if k, error('fusion:filter:Covariance', 'The covariance is not positive definite.'); end
end
function [pairs, left, over] = assignmunkres(cost, alone)
    % Pairs of rows and columns with the least total cost, where being alone costs `alone`.
    if ~isnumeric(cost) || ~ismatrix(cost) || ~isreal(cost) || any(isnan(cost(:))) || ~isscalar(alone) || ~(alone > 0) || isinf(alone), error('fusion:assign:Cost', 'The costs must be a real matrix, and the cost of non-assignment a positive number.'); end
    [n, m] = size(cost); s = n + m; big = 1e3 * (alone + 1) * (s + 1); c = zeros(s); c(1:n, 1:m) = min(cost, big); c(1:n, m + 1:end) = big; c(n + 1:end, 1:m) = big;
    c(sub2ind([s s], 1:n, m + (1:n))) = alone; c(sub2ind([s s], n + (1:m), 1:m)) = alone;
    % Shortest paths with potentials, one row after the other.
    u = zeros(1, s + 1); v = u; at = u; way = u;
    for i = 1:s
        at(1) = i; j0 = 1; low = Inf(1, s + 1); used = false(1, s + 1);
        while true
            used(j0) = true; i0 = at(j0); j = find(~used); r = c(i0, j - 1) - u(i0) - v(j); b = r < low(j); low(j(b)) = r(b); way(j(b)) = j0; [d, k] = min(low(j)); j1 = j(k);
            q = find(used); u(at(q)) = u(at(q)) + d; v(q) = v(q) - d; low(j) = low(j) - d; j0 = j1; if at(j0) == 0, break; end
        end
        while j0 ~= 1, j1 = way(j0); at(j0) = at(j1); j0 = j1; end
    end
    a = at(2:m + 1); k = find(a <= n); if n == 0 || m == 0, k = zeros(1, 0); end
    pairs = [a(k).', k.']; pairs = sortrows(pairs); left = setdiff((1:n).', pairs(:, 1)); over = setdiff((1:m).', pairs(:, 2)); left = left(:); over = over(:);
end

% ---- for the System objects ----
function p = sweep_(t, tau, b, dir, span)
    % Phase of a linear sweep over b in the time tau.
    o = 0; if strcmpi(span, 'Symmetric'), o = -b / 2; elseif ~strcmpi(span, 'Positive'), error('phased:Waveform:Interval', 'SweepInterval must be ''Positive'' or ''Symmetric''.'); end
    switch lower(char(dir))
        case 'up', f = o * t + b / tau * t .^ 2 / 2;
        case 'down', f = (o + b) * t - b / tau * t .^ 2 / 2;
        otherwise, error('phased:Waveform:Direction', 'SweepDirection must be ''Up'' or ''Down''.');
    end
    p = exp(2i * pi * f);
end
function c = chips_(code, n, u)
    m = round(sqrt(n)); k = (0:n - 1).';
    if any(strcmpi(code, {'Frank', 'P1'})) && m ^ 2 ~= n, error('phased:Waveform:Chips', 'The number of chips of this code must be a square number.'); end
    i = mod(k, m); j = floor(k / m);
    switch lower(char(code))
        case 'frank', p = 2 * pi / m * i .* j;
        case 'p1', p = -pi / m * (m - (2 * j + 1)) .* (j * m + i);
        case 'p3', p = pi / n * k .^ 2;
        case 'p4', p = pi / n * k .^ 2 - pi * k;
        case 'zadoff-chu', if gcd(n, u) ~= 1, error('phased:Waveform:Sequence', 'SequenceIndex and NumChips must not have a common divisor.'); end, p = -pi * u / n * k .* (k + mod(n, 2));
        case 'barker'
            b = {[1 -1], [1 1 -1], [1 1 -1 1], [1 1 1 -1 1], [1 1 1 -1 -1 1 -1], [1 1 1 -1 -1 -1 1 -1 -1 1 -1], [1 1 1 1 1 -1 -1 1 1 -1 1 -1 1]}; f = find(n == [2 3 4 5 7 11 13]);
            if isempty(f), error('phased:Waveform:Chips', 'A Barker code has 2, 3, 4, 5, 7, 11 or 13 chips.'); end
            c = b{f}.'; return
        otherwise, error('phased:Waveform:Code', 'The code must be ''Barker'', ''Frank'', ''P1'', ''P3'', ''P4'' or ''Zadoff-Chu''.');
    end
    c = exp(1i * p);
end
function [r, v] = path_(p1, p2, v1, v2, m)
    if size(p1, 1) ~= 3 || size(p2, 1) ~= 3 || size(v1, 1) ~= 3 || size(v2, 1) ~= 3, error('phased:Channel:Size', 'Positions and velocities must have three rows.'); end
    d = p2 - p1; r = sqrt(sum(d .^ 2, 1)); v = -sum((v2 - v1) .* d, 1) ./ max(r, realmin);
    if size(r, 2) == 1, r = repmat(r, 1, m); v = repmat(v, 1, m); end
    if numel(r) ~= m, error('phased:Channel:Size', 'The signal needs a column for each path.'); end
end
function [y, tail] = delayline_(tail, x, r, v, g, o, ways)
    % Delay, loss, phase and Doppler shift; what comes after this frame waits for the next ones.
    [n, m] = size(x); l = o.PropagationSpeed / o.OperatingFrequency; fs = o.SampleRate; d = ways * r / o.PropagationSpeed * fs; k = floor(d + 1e-9); f = max(d - k, 0);
    z = zeros(max(n + max(k) + 1, size(tail, 1)), m); if ~isempty(tail), z(1:size(tail, 1), :) = tail; end, t = (0:n - 1).' / fs;
    for i = 1:m
        a = g(i) * (1 / max(4 * pi * r(i) / l, 1)) ^ ways; w = a * exp(-2i * pi * ways * r(i) / l) * x(:, i) .* exp(2i * pi * ways * v(i) / l * t);
        z(k(i) + (1:n), i) = z(k(i) + (1:n), i) + (1 - f(i)) * w; z(k(i) + 1 + (1:n), i) = z(k(i) + 1 + (1:n), i) + f(i) * w;
    end
    y = z(1:n, :); tail = z(n + 1:end, :);
end
function [u, s] = seeded_(s, n, m)
    % Uniform numbers of a generator of its own.
    s = mod(round(double(s)), 2147483646) + 1; u = zeros(n, m); for k = 1:n * m, s = mod(s * 16807, 2147483647); u(k) = s / 2147483647; end
end
function p = cfarlevel_(o, l, r)
    % Noise in the training cells, which are the rows of l and r.
    n = size(l, 1) + size(r, 1);
    switch o.Method
        case 'CA', p = (sum(l, 1) + sum(r, 1)) / n;
        case 'GOCA', p = max(mean(l, 1), mean(r, 1));
        case 'SOCA', p = min(mean(l, 1), mean(r, 1));
        case 'OS', if ~any(o.Rank == 1:n), error('phased:CFAR:Rank', 'Rank must be from 1 to the number of training cells.'); end, p = sort([l; r], 1); p = p(o.Rank, :);
        otherwise, error('phased:cfar:Method', 'The method must be ''CA'', ''GOCA'', ''SOCA'' or ''OS''.');
    end
    if any(isempty(l) + isempty(r)) && any(strcmp(o.Method, {'GOCA', 'SOCA'})), p = sum([l; r], 1) / n; end
end
function a = cfarscale_(o, n, a)
    switch lower(o.ThresholdFactor)
        case 'auto', detprob_(o.ProbabilityFalseAlarm, 'ProbabilityFalseAlarm'); a = cfarfactor_(o.Method, o.ProbabilityFalseAlarm, n, o.Rank);
        case 'custom', a = o.CustomThresholdFactor;
        case 'input port'
        otherwise, error('phased:CFAR:Factor', 'ThresholdFactor must be ''Auto'', ''Custom'' or ''Input port''.');
    end
end
function r = snapcov_(x), r = x.' * conj(x) / size(x, 1); r = (r + r') / 2; end
function r = arraypattern_(o, fc, az, el, opt, show)
    % In dB of power, one column for each azimuth.
    c = physconst('LightSpeed'); type = 'powerdb'; w = []; norm = true;
    for k = 1:2:numel(opt)
        switch lower(opt{k})
            case 'type', type = lower(opt{k + 1});
            case 'propagationspeed', c = opt{k + 1};
            case 'weights', w = opt{k + 1}(:);
            case 'normalize', norm = opt{k + 1};
            case 'coordinatesystem'
            otherwise, error('phased:pattern:Option', 'Unknown option ''%s''.', char(opt{k}));
        end
    end
    p = getElementPosition(o); if isempty(w), w = ones(size(p, 2), 1); end, if isa(o, 'phased.Array_'), w = w .* getTaper(o); end
    r = zeros(numel(el), numel(az)); for i = 1:numel(el), a = [az(:).'; repmat(el(i), 1, numel(az))]; r(i, :) = abs(w' * steervec(p * fc / c, a)) .* abs(response_(o, a)).'; end
    if any(strcmp(type, {'directivity'})), error('phased:pattern:Type', 'Directivity is not supported. Use ''powerdb'', ''power'' or ''efield''.'); end
    if norm, r = r / max(r(:)); end
    switch type, case 'powerdb', r = 20 * log10(r); case 'power', r = r .^ 2; case 'efield', otherwise, error('phased:pattern:Type', 'The type must be ''powerdb'', ''power'' or ''efield''.'); end
    if show
        if isscalar(el), plot(az, r), grid on, xlabel('Azimuth (degrees)'), elseif isscalar(az), plot(el, r), grid on, xlabel('Elevation (degrees)'), else, imagesc(az, el, r), axis xy, colorbar, xlabel('Azimuth (degrees)'), ylabel('Elevation (degrees)'), end
    end
end
function f = fcn_(f), if ischar(f) || isstring(f), f = str2func(char(f)); end, end
function r = semiroot_(p)
    % A root also where some directions have no spread.
    p = (p + p.') / 2; [r, k] = chol(p, 'lower'); if k == 0, return; end
    [v, d] = eig(p); d = diag(d); if min(d) < -1e-9 * max(abs(d)), error('fusion:filter:Covariance', 'The covariance is not positive semidefinite.'); end, r = v .* sqrt(max(d, 0)).';
end
function [y, t] = cfarall_(o, x)
    % For blocks: every cell, or 0 where the window of a 2-D detector does not fit.
    if isa(o, 'phased.CFARDetector'), [y, t] = step(o, x, 1:size(x, 1)); return; end
    e = [0 0] + o.GuardBandSize + o.TrainingBandSize; [y, t] = deal(zeros(size(x))); [i, j] = ndgrid(e(1) + 1:size(x, 1) - e(1), e(2) + 1:size(x, 2) - e(2));
    if isempty(i), error('phased:CFAR:Size', 'The window of the detector does not fit into the image.'); end
    [a, b] = step(o, x, [i(:) j(:)].'); k = sub2ind(size(x), i(:), j(:)); y(k) = a; t(k) = b;
end
function x = track_(f, z, dt), predict(f, dt); x = correct(f, z(:)); end
