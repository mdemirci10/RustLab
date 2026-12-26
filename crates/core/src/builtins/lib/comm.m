% Digital communications, and helpers of the add-on blocks.
function y = qammod(x, m, varargin)
    [order, isbit, unit, ~] = modopts_(varargin);
    c = qampoints_(m, order);
    if unit, c = c / sqrt(mean(abs(c) .^ 2)); end
    y = modmap_(x, m, c, isbit);
end
function z = qamdemod(y, m, varargin)
    [order, isbit, unit, ~] = modopts_(varargin);
    c = qampoints_(m, order);
    if unit, c = c / sqrt(mean(abs(c) .^ 2)); end
    z = modnear_(y, m, c, isbit);
end
function y = pskmod(x, m, varargin)
    [order, isbit, ~, ph] = modopts_(varargin);
    y = modmap_(x, m, pskpoints_(m, ph, order), isbit);
end
function z = pskdemod(y, m, varargin)
    [order, isbit, ~, ph] = modopts_(varargin);
    z = modnear_(y, m, pskpoints_(m, ph, order), isbit);
end
function y = pammod(x, m, varargin)
    [order, isbit, ~, ph] = modopts_(varargin);
    y = modmap_(x, m, pampoints_(m, ph, order), isbit);
end
function z = pamdemod(y, m, varargin)
    [order, isbit, ~, ph] = modopts_(varargin);
    z = modnear_(y, m, pampoints_(m, ph, order), isbit);
end
function [order, isbit, unit, ph] = modopts_(a)
    order = 'gray'; isbit = false; unit = false; ph = 0; k = 1;
    while k <= numel(a)
        v = a{k};
        if isnumeric(v) && isscalar(v), ph = v;
        elseif isnumeric(v), order = v;
        elseif any(strcmpi(v, {'gray', 'bin', 'binary'})), order = lower(char(v)); if order(1) == 'b', order = 'bin'; end
        elseif strcmpi(v, 'InputType') || strcmpi(v, 'OutputType')
            k = k + 1;
            if strcmpi(a{k}, 'bit'), isbit = true; elseif ~strcmpi(a{k}, 'integer'), error('comm:mod:Type', 'The type must be ''integer'' or ''bit''.'); end
        elseif strcmpi(v, 'UnitAveragePower'), k = k + 1; unit = logical(a{k});
        else, error('comm:mod:Option', 'Unknown option ''%s''.', char(string(v)));
        end
        k = k + 1;
    end
end
function g = ungray_(x)
    x = double(x); g = x; s = floor(x / 2);
    while any(s(:)), g = bitxor(g, s); s = floor(s / 2); end
end
function k = modbits_(m)
    if ~isscalar(m) || ~(m >= 2) || m ~= round(m) || m > 2 ^ 20, error('comm:mod:Order', 'The modulation order must be a whole number from 2 to 2^20.'); end
    k = log2(m);
end
function c = reorder_(c, order)
    % A vector gives the symbols in the order of the points.
    if ~ischar(order)
        if ~isequal(sort(order(:)).', 0:numel(c) - 1), error('comm:mod:Order', 'The symbol order must hold each symbol once.'); end
        d = c; d(order(:) + 1) = c; c = d;
    end
end
function c = qampoints_(m, order)
    m = double(m); k = modbits_(m); x = 0:m - 1;
    if k ~= round(k), error('comm:mod:Order', 'The modulation order must be a power of 2.'); end
    nq = floor(k / 2); ni = k - nq; hi = floor(x / 2 ^ nq); lo = mod(x, 2 ^ nq);
    if strcmp(order, 'gray'), hi = ungray_(hi); lo = ungray_(lo); end
    if mod(k, 2) && k > 3
        % A cross: the outer columns of the rectangle move above and below it.
        w = 2 ^ ni; h = 2 ^ nq; re = 2 * hi - w + 1; im = h - 1 - 2 * lo; s = 2 ^ ((k - 3) / 2) * 1;
        far = abs(re) > 3 * s; a = abs(re); b = abs(im); high = b > s;
        re2 = re; im2 = im;
        q = far & high; re2(q) = sign(re(q)) .* (a(q) - 2 * s); im2(q) = sign(im(q)) .* (4 * s - b(q));
        q = far & ~high; re2(q) = sign(re(q)) .* (4 * s - a(q)); im2(q) = sign(im(q)) .* (b(q) + 2 * s);
        c = re2 + 1i * im2;
    else
        c = (2 * hi - 2 ^ ni + 1) + 1i * (2 ^ nq - 1 - 2 * lo);
    end
    c = reorder_(c, order);
end
function c = pskpoints_(m, ph, order)
    m = double(m); modbits_(m); x = 0:m - 1;
    if strcmp(order, 'gray')
        if log2(m) ~= round(log2(m)), error('comm:mod:Order', 'Gray coding needs an order that is a power of 2.'); end
        x = ungray_(x);
    end
    c = exp(1i * (2 * pi * x / m + ph));
    c(abs(real(c)) < 1e-15) = 1i * imag(c(abs(real(c)) < 1e-15)); q = abs(imag(c)) < 1e-15; c(q) = real(c(q));
    c = reorder_(complex(c), order);
end
function c = pampoints_(m, ph, order)
    m = double(m); modbits_(m); x = 0:m - 1;
    if strcmp(order, 'gray'), x = ungray_(x); end
    c = reorder_(complex((2 * x - m + 1) * exp(1i * ph)), order);
end
function y = modmap_(x, m, c, isbit)
    if isbit, x = bit2int(x, log2(m)); end
    x = double(x);
    if any(x(:) < 0 | x(:) >= m | x(:) ~= round(x(:))), error('comm:mod:Input', 'The symbols must be whole numbers from 0 to %d.', m - 1); end
    y = reshape(c(x + 1), size(x));
end
function z = modnear_(y, m, c, isbit)
    [~, k] = min(abs(y(:) - c(:).'), [], 2);
    z = reshape(k - 1, size(y));
    if isbit, z = int2bit(z, log2(m)); end
end
function y = bit2int(x, n, msb)
    if nargin < 3, msb = true; end
    if isrow(x) && n > 1, x = x.'; end
    if mod(size(x, 1), n), error('comm:bit2int:Size', 'The number of bits must be a multiple of %d.', n); end
    w = 2 .^ (n - 1:-1:0); if ~msb, w = fliplr(w); end
    y = reshape(w * reshape(double(x), n, []), size(x, 1) / n, []);
end
function y = int2bit(x, n, msb)
    if nargin < 3, msb = true; end
    s = n - 1:-1:0; if ~msb, s = 0:n - 1; end
    y = reshape(mod(floor(double(x(:)).' ./ 2 .^ s.'), 2), n * size(x, 1), []);
end
function b = de2bi(d, varargin)
    d = double(d(:)); n = max(1, floor(log2(max([d; 1]))) + 1); p = 2; msb = false;
    q = varargin(cellfun(@isnumeric, varargin)); s = varargin(~cellfun(@isnumeric, varargin));
    if numel(q) > 1 && ~isempty(q{2}), p = q{2}; n = max(1, floor(log(max([d; 1])) / log(p) + 1e-9) + 1); end
    if ~isempty(q) && ~isempty(q{1}), n = q{1}; end
    if ~isempty(s), msb = strcmpi(s{1}, 'left-msb'); end
    b = mod(floor(d ./ p .^ (0:n - 1)), p); if msb, b = fliplr(b); end
end
function d = bi2de(b, varargin)
    q = varargin(cellfun(@isnumeric, varargin)); s = varargin(~cellfun(@isnumeric, varargin)); p = 2;
    if ~isempty(q), p = q{1}; end
    if ~isempty(s) && strcmpi(s{1}, 'left-msb'), b = fliplr(b); end
    d = double(b) * (p .^ (0:size(b, 2) - 1)).';
end
function [y, v] = awgn(x, snr, varargin)
    p = 1; lin = false;
    for k = 1:numel(varargin)
        a = varargin{k};
        if isnumeric(a) && isscalar(a), if k == 1, p = 10 ^ (a / 10); end
        elseif strcmpi(a, 'measured'), p = mean(abs(x(:)) .^ 2);
        elseif strcmpi(a, 'linear'), lin = true; if ~isempty(varargin) && isnumeric(varargin{1}), p = varargin{1}; end
        end
    end
    if ~lin, snr = 10 ^ (snr / 10); end
    v = p / snr;
    if isreal(x), y = x + sqrt(v) * randn(size(x)); else, y = x + sqrt(v / 2) * (randn(size(x)) + 1i * randn(size(x))); end
end
function [n, r] = biterr(a, b, k)
    a = double(a); b = double(b);
    if any([a(:); b(:)] < 0) || any([a(:); b(:)] ~= round([a(:); b(:)])), error('comm:biterr:Input', 'The inputs must be whole numbers that are not negative.'); end
    if nargin < 3, k = max(1, floor(log2(max([a(:); b(:); 1]))) + 1); end
    d = bitxor(a, b); n = 0;
    while any(d(:)), n = n + sum(mod(d(:), 2)); d = floor(d / 2); end
    r = n / (max(numel(a), numel(b)) * k);
end
function [n, r] = symerr(a, b)
    d = a ~= b; n = sum(d(:)); r = n / numel(d);
end
function b = berawgn(ebno, kind, m, varargin)
    g = 10 .^ (ebno / 10); k = log2(m); q = @(x) erfc(x / sqrt(2)) / 2;
    switch lower(char(kind))
        case 'psk'
            if m <= 4, b = q(sqrt(2 * g)); else, b = 2 / k * q(sqrt(2 * k * g) * sin(pi / m)); end
        case 'pam', b = 2 * (m - 1) / (m * k) * q(sqrt(6 * k * g / (m ^ 2 - 1)));
        case 'qam'
            if k ~= round(k) || mod(k, 2), error('comm:berawgn:Order', 'The order must be a square power of 2.'); end
            % Exact rate of square constellations with Gray coding.
            s = sqrt(m); b = zeros(size(g)); h = log2(s);
            for i = 1:h
                for j = 0:(1 - 2 ^ -i) * s - 1
                    w = (-1) ^ floor(j * 2 ^ (i - 1) / s) * (2 ^ (i - 1) - floor(j * 2 ^ (i - 1) / s + 1 / 2));
                    b = b + w * erfc((2 * j + 1) * sqrt(3 * k * g / (2 * (m - 1))));
                end
            end
            b = b / (s * h);
        otherwise, error('comm:berawgn:Type', 'Unknown modulation ''%s''.', char(kind));
    end
end
% --- helpers of the blocks ---
function c = ltiparts_(g)
    if isnumeric(g), g = ss([], [], [], g); end
    g = ltineed_(g);
    if hasdelay(g), error('Models with delays are not supported here. Use a Transport Delay block.'); end
    [a, b, c, d, ts] = ssdata(g);
    c = {a, b, c, d, ts};
end
function c = analogparts_(method, type, n, rp, rs, lo, hi)
    w = lo; f = {'s'};
    switch type
        case 'Highpass', f = {'high', 's'};
        case 'Bandpass', w = [lo hi];
        case 'Bandstop', w = [lo hi]; f = {'stop', 's'};
    end
    switch method
        case 'Butterworth', [a, b, c, d] = butter(n, w, f{:});
        case 'Chebyshev I', [a, b, c, d] = cheby1(n, rp, w, f{:});
        case 'Chebyshev II', [a, b, c, d] = cheby2(n, rs, w, f{:});
        otherwise, [a, b, c, d] = ellip(n, rp, rs, w, f{:});
    end
    c = {a, b, c, d, 0};
end
function y = window_(u, kind, beta, rs)
    n = numel(u);
    switch kind
        case 'Bartlett', w = bartlett(n);
        case 'Blackman', w = blackman(n);
        case 'Boxcar', w = ones(n, 1);
        case 'Chebyshev', w = chebwin(n, rs);
        case 'Hann', w = hann(n);
        case 'Kaiser', w = kaiser(n, beta);
        case 'Triang', w = triang(n);
        otherwise, w = hamming(n);
    end
    y = u .* reshape(w, size(u));
end
function spectrumview_(x, fs, name)
    h = findobj('Type', 'figure', 'Name', name);
    if isempty(h), figure('Name', name, 'NumberTitle', 'off'); else, figure(h(1)); clf; end
    n = min(size(x, 1), 1024); p = [];
    for k = 1:size(x, 2), [p(:, k), f] = pwelch(x(:, k), hann(n), floor(n / 2), max(n, 512), fs); end
    plot(f, 10 * log10(max(p * fs / max(n, 512), 1e-30)));
    grid on; xlabel('Frequency (Hz)'); ylabel('Power (dBW)'); title(name);
end
function arrayview_(x, name)
    h = findobj('Type', 'figure', 'Name', name);
    if isempty(h), figure('Name', name, 'NumberTitle', 'off'); else, figure(h(1)); clf; end
    plot(0:size(x, 1) - 1, x); grid on; title(name);
end
function r = acorr_(u, n)
    % Correlation of a signal with itself at lags 0 to n.
    u = u(:); m = numel(u); if n < 0, n = m - 1; end
    if n >= m, error('The largest lag must be smaller than the length of the input.'); end
    r = zeros(n + 1, 1);
    for k = 0:n, for i = 1:m - k, r(k + 1) = r(k + 1) + conj(u(i)) * u(i + k); end, end
end
function h = blockhist_(u, lo, hi, n)
    k = min(max(floor((double(u(:)) - lo) / (hi - lo) * n), 0), n - 1) + 1;
    h = accumarray(k, 1, [n 1]);
end
