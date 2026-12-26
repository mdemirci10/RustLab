% Image processing. The inner loops (filters, morphology, labels, resampling) are built in.

% --- classes and ranges ---
function b = im2uint8(a, opt)
    if nargin > 1, b = uint8(a); if isfloat(a), b = uint8(a - 1); end, return, end
    switch class(a), case 'uint8', b = a; case 'uint16', b = uint8(double(a) / 257); case 'int16', b = uint8((double(a) + 32768) / 257); case {'double', 'single', 'logical'}, b = uint8(double(a) * 255); otherwise, imclass_(a); end
end
function b = im2uint16(a, opt)
    if nargin > 1, b = uint16(a); if isfloat(a), b = uint16(a - 1); end, return, end
    switch class(a), case 'uint16', b = a; case 'uint8', b = uint16(double(a) * 257); case 'int16', b = uint16(double(a) + 32768); case {'double', 'single', 'logical'}, b = uint16(double(a) * 65535); otherwise, imclass_(a); end
end
function b = im2int16(a), b = int16(double(im2uint16(a)) - 32768); end
function b = im2single(a, varargin), if isa(a, 'single'), b = a; else, b = single(imunit_(a)); if nargin > 1 && ~isfloat(a), b = single(a) + 1; end, end, end
function imclass_(a), error('images:class', 'Images of class %s are not supported here.', class(a)); end
function x = imunit_(a)
    % Values as doubles, integer classes brought to the range 0 to 1
    x = double(a); switch class(a), case 'uint8', x = x / 255; case 'uint16', x = x / 65535; case 'int16', x = (x + 32768) / 65535; case {'double', 'single', 'logical'}, otherwise, imclass_(a); end
end
function b = imlike_(x, a)
    % The reverse of imunit_: back to the class of the image a
    switch class(a), case 'uint8', b = uint8(x * 255); case 'uint16', b = uint16(x * 65535); case 'int16', b = int16(x * 65535 - 32768); case 'single', b = single(x); otherwise, b = x; end
end
function r = getrangefromclass(a), if isfloat(a) || islogical(a), r = [0 1]; else, r = double([intmin(class(a)), intmax(class(a))]); end, end
function b = mat2gray(a, lim)
    a = double(a); if nargin < 2, lim = [min(a(:)), max(a(:))]; end
    if isempty(a), b = a; elseif lim(1) == lim(2), b = min(max(a, 0), 1); else, b = min(max((a - lim(1)) / (lim(2) - lim(1)), 0), 1); end
end
function g = imgray_(a), if ndims(a) == 3 && size(a, 3) == 3, g = rgb2gray(a); elseif ndims(a) > 2, error('images:gray', 'A grayscale or RGB image is expected.'); else, g = a; end, end

% --- colors ---
function [p, back] = colorin_(a)
    % Colors as an N x 3 list, and the function giving the shape back
    x = double(a); if ~isfloat(a), x = x / double(intmax(class(a))); end
    if ndims(a) == 3 && size(a, 3) == 3, s = size(a); p = reshape(x, [], 3); back = @(q) reshape(q, s); elseif ndims(a) == 2 && size(a, 2) == 3, p = x; back = @(q) q; else, error('images:color', 'An M x 3 list of colors or an M x N x 3 image is expected.'); end
end
function varargout = colorout_(q, back, n)
    if n <= 1, varargout{1} = back(q); else, for k = 1:3, t = back(repmat(q(:, k), 1, 3)); if ndims(t) == 3, varargout{k} = t(:, :, 1); else, varargout{k} = t(:, 1); end, end, end
end
function varargout = rgb2hsv(r, g, b)
    if nargin == 3, if isvector(r), r = [r(:), g(:), b(:)]; else, r = cat(3, r, g, b); end, end
    [p, back] = colorin_(r); v = max(p, [], 2); d = v - min(p, [], 2); s = d ./ v; s(v == 0) = 0; h = zeros(size(v)); q = d; q(d == 0) = 1;
    k = p(:, 3) == v; t = 4 + (p(:, 1) - p(:, 2)) ./ q; h(k) = t(k); k = p(:, 2) == v; t = 2 + (p(:, 3) - p(:, 1)) ./ q; h(k) = t(k); k = p(:, 1) == v; t = (p(:, 2) - p(:, 3)) ./ q; h(k) = t(k);
    h = h / 6; h(h < 0) = h(h < 0) + 1; h(d == 0) = 0; varargout = cell(1, max(nargout, 1)); [varargout{:}] = colorout_([h, s, v], back, nargout);
end
function varargout = hsv2rgb(h, s, v)
    if nargin == 3, if isvector(h), h = [h(:), s(:), v(:)]; else, h = cat(3, h, s, v); end, end
    [p, back] = colorin_(h); f = @(n) mod(n + 6 * p(:, 1), 6); w = @(k) p(:, 3) - p(:, 3) .* p(:, 2) .* max(min(min(k, 4 - k), 1), 0);
    varargout = cell(1, max(nargout, 1)); [varargout{:}] = colorout_([w(f(5)), w(f(3)), w(f(1))], back, nargout);
end
function b = rgb2ycbcr(a)
    [p, back] = colorin_(a); M = [65.481 128.553 24.966; -37.797 -74.203 112; 112 -93.786 -18.214]; q = back(p * M.' / 255 + [16 128 128] / 255); b = imlike_(q, a);
end
function b = ycbcr2rgb(a)
    [p, back] = colorin_(a); M = [65.481 128.553 24.966; -37.797 -74.203 112; 112 -93.786 -18.214]; b = imlike_(back(min(max((p * 255 - [16 128 128]) / M.', 0), 1)), a);
end
function M = xyzmatrix_(), M = [0.4124564 0.3575761 0.1804375; 0.2126729 0.7151522 0.0721750; 0.0193339 0.1191920 0.9503041]; end
function b = rgb2xyz(a)
    [p, back] = colorin_(a); k = p > 0.04045; q = p / 12.92; q(k) = ((p(k) + 0.055) / 1.055) .^ 2.4; b = back(q * xyzmatrix_().');
end
function b = xyz2rgb(a)
    [p, back] = colorin_(a); q = p / xyzmatrix_().'; k = q > 0.0031308; r = 12.92 * q; r(k) = 1.055 * q(k) .^ (1 / 2.4) - 0.055; b = back(r);
end
function b = rgb2lab(a)
    [p, back] = colorin_(rgb2xyz(a)); p = p ./ sum(xyzmatrix_(), 2).'; k = p > (6 / 29) ^ 3; f = p * (29 / 6) ^ 2 / 3 + 4 / 29; f(k) = p(k) .^ (1 / 3);
    b = back([116 * f(:, 2) - 16, 500 * (f(:, 1) - f(:, 2)), 200 * (f(:, 2) - f(:, 3))]);
end
function b = lab2rgb(a)
    [p, back] = colorin_(a); y = (p(:, 1) + 16) / 116; f = [y + p(:, 2) / 500, y, y - p(:, 3) / 200]; k = f > 6 / 29; q = 3 * (6 / 29) ^ 2 * (f - 4 / 29); q(k) = f(k) .^ 3; b = xyz2rgb(back(q .* sum(xyzmatrix_(), 2).'));
end
function varargout = ind2rgb(x, map)
    k = double(x) + ~isfloat(x); k = min(max(k, 1), size(map, 1)); q = zeros([size(x), 3]); for j = 1:3, q(:, :, j) = reshape(map(k(:), j), size(x)); end
    if nargout > 1, varargout = {q(:, :, 1), q(:, :, 2), q(:, :, 3)}; else, varargout = {q}; end
end
function g = ind2gray(x, map), g = rgb2gray(ind2rgb(x, map)); g = imlike_(g(:, :, 1), x); end
function [x, map] = gray2ind(a, n)
    if nargin < 2, n = 64; if islogical(a), n = 2; end, end
    x = imunit_(a) * (n - 1); if n <= 256, x = uint8(x); else, x = uint16(x); end, map = gray(n);
end
function b = label2rgb(L, map, zero, order)
    n = double(max(L(:))); if nargin < 2 || isempty(map), map = 'jet'; end, if nargin < 3 || isempty(zero), zero = [1 1 1]; end
    if ischar(map) || isstring(map) || isa(map, 'function_handle'), map = feval(map, max(n, 1)); end
    if ischar(zero) || isstring(zero), zero = rgbname_(zero); end
    if nargin > 3 && strcmpi(order, 'shuffle'), s = rng; rng(0); map = map(randperm(size(map, 1)), :); rng(s); end
    b = im2uint8(ind2rgb(double(L) + 1, [zero; map(1:max(n, 1), :)]));
end
function c = rgbname_(c)
    if isnumeric(c), return, end
    k = find(strncmpi(char(c), {'y', 'm', 'c', 'red', 'green', 'blue', 'w', 'k'}, 1), 1); t = [1 1 0; 1 0 1; 0 1 1; 1 0 0; 0 1 0; 0 0 1; 1 1 1; 0 0 0]; if strcmpi(c, 'black'), k = 8; end
    if isempty(k), error('images:color', 'Unknown color ''%s''.', char(c)); end, c = t(k, :);
end
function b = imoverlay(a, mask, color)
    if nargin < 3, color = [1 1 0]; end, color = rgbname_(color); b = im2uint8(a); if size(b, 3) == 1, b = repmat(b, 1, 1, 3); end
    for k = 1:3, p = b(:, :, k); p(logical(mask)) = uint8(255 * color(k)); b(:, :, k) = p; end
end

% --- arithmetic ---
function c = imcomplement(a), if islogical(a), c = ~a; elseif isfloat(a), c = 1 - a; elseif strncmp(class(a), 'int', 3), c = cast(-1 - double(a), class(a)); else, c = intmax(class(a)) - a; end, end
function c = imadd(a, b, varargin), c = imarith_(@plus, a, b, varargin); end
function c = imsubtract(a, b), c = imarith_(@minus, a, b, {}); end
function c = immultiply(a, b), if islogical(a) && ~isscalar(b), c = b; c(~a) = 0; else, c = imarith_(@times, a, b, {}); end, end
function c = imdivide(a, b), c = imarith_(@rdivide, a, b, {}); end
function c = imabsdiff(a, b), c = imarith_(@(x, y) abs(x - y), a, b, {}); if islogical(a), c = logical(c); end, end
function c = imarith_(f, a, b, cls)
    if ~isscalar(b) && ~isequal(size(a), size(b)), error('images:sizes', 'The images must have the same size.'); end
    c = f(double(a), double(b)); if ~isempty(cls), k = cls{1}; else, k = class(a); if islogical(a), k = 'double'; end, end, c = cast(c, k);
end
function c = imlincomb(varargin)
    c = 0; for k = 1:2:nargin - 1, c = c + varargin{k} * double(varargin{k+1}); end, if mod(nargin, 2), c = c + varargin{end}; end, k = class(varargin{2}); if strcmp(k, 'logical'), k = 'double'; end, c = cast(c, k);
end
function e = immse(a, b)
    if ~isequal(size(a), size(b)), error('images:sizes', 'The images must have the same size.'); end, d = double(a) - double(b); e = mean(d(:) .^ 2);
end
function [p, s] = psnr(a, ref, peak)
    if nargin < 3, peak = diff(getrangefromclass(ref)); end, e = immse(a, ref); p = 10 * log10(peak ^ 2 / e); s = 10 * log10(mean(double(ref(:)) .^ 2) / e);
end
function [s, map] = ssim(a, ref, varargin)
    if ~isequal(size(a), size(ref)), error('images:sizes', 'The images must have the same size.'); end
    o = imoptions_(struct('radius', 1.5, 'dynamicrange', diff(getrangefromclass(ref)), 'exponents', [1 1 1], 'regularizationconstants', []), varargin);
    C = o.regularizationconstants; if isempty(C), C = ([.01 .03] * o.dynamicrange) .^ 2; C(3) = C(2) / 2; end
    r = ceil(3 * o.radius); g = exp(-(-r:r) .^ 2 / (2 * o.radius ^ 2)); g = g / sum(g); f = @(x) imfilter(imfilter(x, g', 'replicate'), g, 'replicate');
    x = double(a); y = double(ref); u = f(x); v = f(y); p = max(f(x .^ 2) - u .^ 2, 0); q = max(f(y .^ 2) - v .^ 2, 0); c = f(x .* y) - u .* v;
    if isequal(o.exponents, [1 1 1]) && C(3) == C(2) / 2, map = (2 * u .* v + C(1)) .* (2 * c + C(2)) ./ ((u .^ 2 + v .^ 2 + C(1)) .* (p + q + C(2)));
    else, e = o.exponents; d = sqrt(p .* q); map = ((2 * u .* v + C(1)) ./ (u .^ 2 + v .^ 2 + C(1))) .^ e(1) .* ((2 * d + C(2)) ./ (p + q + C(2))) .^ e(2) .* ((c + C(3)) ./ (d + C(3))) .^ e(3); end
    s = mean(map(:));
end
function o = imoptions_(o, a)
    n = fieldnames(o); if mod(numel(a), 2), error('images:options', 'Options come in pairs of a name and a value.'); end
    for k = 1:2:numel(a), i = find(strcmpi(a{k}, n)); if isempty(i), i = find(strncmpi(a{k}, n, numel(char(a{k})))); end, if ~isscalar(i), error('images:options', 'Unknown option ''%s''.', char(string(a{k}))); end, o.(n{i}) = a{k+1}; end
end
function m = mean2(a), m = mean(double(a(:))); end
function s = std2(a), s = std(double(a(:))); end
function r = corr2(a, b), a = double(a) - mean2(a); b = double(b) - mean2(b); r = sum(a(:) .* b(:)) / sqrt(sum(a(:) .^ 2) * sum(b(:) .^ 2)); end
function e = entropy(a), if ~islogical(a), a = im2uint8(a); end, p = imhist(a) / numel(a); p = p(p > 0); e = -sum(p .* log2(p)); end

% --- histograms, contrast and thresholds ---
function [n, x] = imhist(a, bins)
    if nargin < 2, bins = 256; if islogical(a), bins = 2; end, end
    u = min(max(imunit_(a(:)), 0), 1); u(isnan(u)) = 0; c = accumarray(round(u * (bins - 1)) + 1, 1, [bins, 1]); r = getrangefromclass(a); p = linspace(r(1), r(2), bins).';
    if nargout == 0, bar(p, c, 1); xlim([r(1), r(2)]); else, n = c; x = p; end
end
function lim = stretchlim(a, tol)
    if nargin < 2, tol = [.01 .99]; end, if isscalar(tol), tol = [tol, 1 - tol]; end
    b = 256; if isa(a, 'uint16') || isa(a, 'int16'), b = 65536; end, lim = zeros(2, size(a, 3));
    for k = 1:size(a, 3), c = cumsum(imhist(a(:, :, k), b)) / numel(a(:, :, k)); i = find(c > tol(1), 1); j = find(c >= tol(2), 1); if isempty(i) || isempty(j) || i == j, lim(:, k) = [0; 1]; else, lim(:, k) = ([i; j] - 1) / (b - 1); end, end
end
function b = imadjust(a, in, out, g)
    if nargin < 2, in = stretchlim(a); elseif isempty(in), in = [0; 1]; end, if nargin < 3 || isempty(out), out = [0; 1]; end, if nargin < 4, g = 1; end
    map = ndims(a) == 2 && size(a, 2) == 3 && isfloat(a) && size(a, 1) <= 256 && nargin > 1; if map, a = reshape(a, [], 1, 3); end
    n = size(a, 3); if numel(in) == 2, in = repmat(in(:), 1, n); end, if numel(out) == 2, out = repmat(out(:), 1, n); end, g = g .* ones(1, n); u = imunit_(a);
    for k = 1:n
        if in(1, k) >= in(2, k), error('images:imadjust:range', 'LOW_IN must be less than HIGH_IN.'); end
        t = min(max((u(:, :, k) - in(1, k)) / (in(2, k) - in(1, k)), 0), 1); if g(k) ~= 1, t = t .^ g(k); end, u(:, :, k) = out(1, k) + t * (out(2, k) - out(1, k));
    end
    b = imlike_(u, a); if map, b = reshape(b, [], 3); end
end
function [b, T] = histeq(a, h)
    % Each gray level goes to the output level whose wanted cumulative count is nearest, at most half a bin above
    if nargin < 2, h = 64; end, if isscalar(h), h = ones(1, h); end, h = double(h(:)); m = numel(h); a = imgray_(a);
    n = imhist(a); c = cumsum(n); w = cumsum(h) * c(end) / sum(h); T = zeros(1, 256);
    for k = 1:256, d = w - c(k); d(d < -n(k) / 2 - 1e-9 * c(end)) = Inf; [~, j] = min(abs(d)); T(k) = (j - 1) / max(m - 1, 1); end
    k = round(min(max(imunit_(a), 0), 1) * 255) + 1; b = imlike_(reshape(T(k(:)), size(a)), a); if islogical(a), b = b > .5; end
end
function [t, em] = graythresh(a), if isempty(a), t = 0; em = 0; return, end, [t, em] = otsuthresh(imhist(im2uint8(a(:)))); end
function [t, em] = otsuthresh(n)
    n = double(n(:)); p = n / sum(n); k = (1:numel(p)).'; w = cumsum(p); m = cumsum(p .* k); s = (m(end) * w - m) .^ 2 ./ (w .* (1 - w)); s(~isfinite(s)) = 0; s(w > 1 - 1e-12) = 0; b = max(s);
    if ~(b > 0), t = 0; em = 0; return, end, t = (mean(find(s >= b * (1 - 1e-12))) - 1) / (numel(p) - 1); em = b / sum(p .* (k - m(end)) .^ 2);
end
function [t, em] = multithresh(a, N)
    % Best split of the histogram into N + 1 classes, by dynamic programming over the 256 levels
    if nargin < 2, N = 1; end, x = double(a(:)); x = x(isfinite(x)); lo = min(x); hi = max(x); if isempty(x) || lo == hi, error('images:multithresh', 'The image has a single level.'); end
    B = 256; n = accumarray(round((x - lo) / (hi - lo) * (B - 1)) + 1, 1, [B, 1]); p = [0; cumsum(n)] / numel(x); m = [0; cumsum(n .* (1:B).')] / numel(x);
    P = p(2:end).' - p(1:end-1); M = m(2:end).' - m(1:end-1); S = M .^ 2 ./ P; S(P <= 1e-15) = 0; S(tril(true(B), -1)) = -Inf; best = S(1, :); from = zeros(N, B);
    for k = 1:N, T = [-Inf, best(1:end-1)].' + S; [best, from(k, :)] = max(T, [], 1); end
    j = B; c = zeros(1, N); for k = N:-1:1, c(k) = from(k, j) - 1; j = c(k); end
    t = lo + (c - .5) / (B - 1) * (hi - lo); if isinteger(a), t = cast(floor(t), class(a)); end, v = sum(n / numel(x) .* ((1:B).' - m(end)) .^ 2); em = (best(end) - m(end) ^ 2) / v;
end
function q = imquantize(a, levels, values)
    k = ones(size(a)); for v = double(levels(:).'), k = k + (double(a) > v); end, if nargin > 2, q = reshape(values(k(:)), size(a)); else, q = k; end
end
function b = im2bw(a, map, level)
    if nargin == 3, a = ind2rgb(a, map); elseif nargin == 2, level = map; else, level = .5; end, b = imunit_(imgray_(a)) > level;
end
function b = imbinarize(a, method, varargin)
    if nargin < 2, method = 'global'; end, if ndims(a) > 2, error('images:imbinarize:gray', 'A grayscale image is expected; use rgb2gray first.'); end
    if isnumeric(method), t = method; elseif strncmpi(method, 'a', 1), t = adaptthresh(a, varargin{:}); elseif strncmpi(method, 'g', 1), t = graythresh(a); else, error('images:imbinarize:method', 'Unknown method ''%s''.', char(method)); end
    b = imunit_(a) > t;
end
function t = adaptthresh(a, varargin)
    s = .5; if ~isempty(varargin) && isnumeric(varargin{1}), s = varargin{1}; varargin(1) = []; end
    o = imoptions_(struct('sensitivity', s, 'neighborhoodsize', 2 * floor(size(a) / 16) + 1, 'foregroundpolarity', 'bright', 'statistic', 'mean'), varargin);
    if o.sensitivity < 0 || o.sensitivity > 1, error('images:adaptthresh', 'The sensitivity must lie between 0 and 1.'); end
    n = o.neighborhoodsize .* [1 1]; u = imunit_(a);
    switch lower(o.statistic(1:3)), case 'mea', m = imboxfilt(u, n); case 'med', m = medfilt2(u, n, 'symmetric'); case 'gau', m = imgaussfilt(u, (n - 1) / 6, 'FilterSize', n); otherwise, error('images:adaptthresh', 'Unknown statistic.'); end
    if strncmpi(o.foregroundpolarity, 'b', 1), k = 1.6 - o.sensitivity; else, k = .4 + o.sensitivity; end, t = min(max(m * k, 0), 1);
end

% --- geometry ---
function b = padarray(a, n, varargin)
    v = 0; mode = ''; side = 'both'; for k = 1:numel(varargin), x = varargin{k}; if ~(ischar(x) || isstring(x)), v = x; elseif any(strcmpi(x, {'pre', 'post', 'both'})), side = lower(char(x)); elseif any(strcmpi(x, {'symmetric', 'replicate', 'circular'})), mode = lower(char(x)); else, error('images:padarray', 'Unknown option ''%s''.', char(x)); end, end
    n = double(n(:).'); if any(n < 0 | n ~= round(n)), error('images:padarray', 'The padding must hold nonnegative integers.'); end
    n(end+1:ndims(a)) = 0; s = size(a); s(end+1:numel(n)) = 1; i = cell(1, numel(n));
    for d = 1:numel(n)
        L = s(d); k = 1 - n(d) * ~strcmp(side, 'post'):L + n(d) * ~strcmp(side, 'pre'); if L == 0, k = zeros(size(k)); end
        switch mode, case 'replicate', k = min(max(k, 1), L); case 'circular', k = mod(k - 1, L) + 1; case 'symmetric', k = mod(k - 1, 2 * L); k = min(k, 2 * L - 1 - k) + 1; end, i{d} = k;
    end
    if ~isempty(mode), if isempty(a), b = a; else, b = a(i{:}); end, return, end
    b = repmat(cast(v, class(a)), cellfun(@numel, i)); for d = 1:numel(n), i{d} = find(i{d} >= 1 & i{d} <= s(d)); end, b(i{:}) = a;
end
function b = imresize(a, varargin)
    map = 0; to = []; if ~isempty(varargin) && isnumeric(varargin{1}), to = varargin{1}; varargin(1) = []; end
    m = 'bicubic'; if mod(numel(varargin), 2), m = varargin{1}; varargin(1) = []; end
    o = imoptions_(struct('antialiasing', [], 'method', m, 'outputsize', [], 'scale', [], 'colormap', '', 'dither', []), varargin); if ~isempty(o.scale), to = o.scale; elseif ~isempty(o.outputsize), to = double(o.outputsize(:).'); if isscalar(to), to = to([1 1]); end, end
    if isempty(to), error('images:imresize:size', 'A scale or an output size is needed.'); end
    names = {'nearest', 'box', 'bilinear', 'triangle', 'bicubic', 'cubic', 'lanczos2', 'lanczos3'}; use = {'nearest', 'box', 'bilinear', 'bilinear', 'bicubic', 'bicubic', 'lanczos2', 'lanczos3'};
    k = find(strcmpi(o.method, names)); if isempty(k), error('images:imresize:method', 'Unknown interpolation method ''%s''.', char(string(o.method))); end
    s = double([size(a, 1), size(a, 2)]); to = double(to(:).');
    if isscalar(to), f = [to to]; d = ceil(s * to - 1e-9 * s * to); elseif numel(to) == 2 && isempty(o.scale), d = to; if isnan(d(1)), d(1) = ceil(d(2) * s(1) / s(2)); elseif isnan(d(2)), d(2) = ceil(d(1) * s(2) / s(1)); end, d = ceil(d); f = d ./ s; else, f = to(1:2); d = ceil(s .* f); end
    anti = o.antialiasing; if isempty(anti), anti = ~strcmp(use{k}, 'nearest'); end, b = resize_(a, d, f, use{k}, logical(anti)); if islogical(a), b = b > .5; end
end
function b = imrotate(a, angle, varargin)
    m = 'nearest'; crop = false; for k = 1:numel(varargin), switch lower(char(varargin{k})), case {'crop', 'loose'}, crop = strcmpi(varargin{k}, 'crop'); case {'nearest', 'bilinear', 'bicubic'}, m = lower(char(varargin{k})); otherwise, error('images:imrotate', 'Unknown option ''%s''.', char(varargin{k})); end, end
    angle = mod(double(angle), 360); s = [size(a, 1), size(a, 2)]; if isempty(a), b = a; return, end
    if mod(angle, 90) == 0 && (~crop || s(1) == s(2) || mod(angle, 180) == 0), b = rot90(a, angle / 90); return, end
    c = cosd(angle); t = sind(angle); d = s; if ~crop, d = max(ceil([s(1) * abs(c) + s(2) * abs(t), s(2) * abs(c) + s(1) * abs(t)] - 1e-6), 1); end
    [x, y] = meshgrid((1:d(2)) - (d(2) + 1) / 2, (1:d(1)) - (d(1) + 1) / 2); b = sample_(a, c * x - t * y + (s(2) + 1) / 2, t * x + c * y + (s(1) + 1) / 2, m, 0);
end
function b = imtranslate(a, d, varargin)
    m = 'bilinear'; if mod(numel(varargin), 2), m = varargin{1}; varargin(1) = []; end, o = imoptions_(struct('fillvalues', 0, 'outputview', 'same'), varargin); s = [size(a, 1), size(a, 2)];
    x = 1:s(2); y = 1:s(1); if strcmpi(o.outputview, 'full'), x = 1 + min(0, floor(d(1))):s(2) + max(0, ceil(d(1))); y = 1 + min(0, floor(d(2))):s(1) + max(0, ceil(d(2))); end, [x, y] = meshgrid(x - d(1), y - d(2)); b = sample_(a, x, y, lower(m), o.fillvalues);
end
function [b, rect] = imcrop(a, varargin)
    if nargin == 3, b = imcrop(a, varargin{2}); rect = varargin{2}; return, end
    if nargin < 2, error('images:imcrop:rect', 'Give the rectangle [xmin ymin width height]; choosing it with the mouse is not supported.'); end
    rect = double(varargin{1}); if numel(rect) ~= 4 || any(rect(3:4) < 0), error('images:imcrop:rect', 'The rectangle must be [xmin ymin width height].'); end
    r = max(round(rect(2)), 1):min(round(rect(2) + rect(4)), size(a, 1)); c = max(round(rect(1)), 1):min(round(rect(1) + rect(3)), size(a, 2)); b = a(r, c, :);
end
function b = im2col(a, n, kind)
    if nargin < 3, kind = 'sliding'; end, [r, c] = size(a); m = n(1); n = n(2);
    if strncmpi(kind, 'd', 1), a = padarray(a, [mod(-r, m), mod(-c, n)], 0, 'post'); [r, c] = size(a); b = reshape(permute(reshape(a, m, r / m, n, c / n), [1 3 2 4]), m * n, []);
    else, if r < m || c < n, b = zeros(m * n, 0); return, end, i = (1:m).' + (0:n-1) * r; j = (0:r-m).' + (0:c-n) * r; k = i(:) + j(:).'; b = reshape(a(k(:)), size(k)); end
end
function a = col2im(b, n, s, kind)
    if nargin < 4, kind = 'sliding'; end, if strncmpi(kind, 'd', 1), r = ceil(s(1) / n(1)); c = ceil(s(2) / n(2)); a = reshape(permute(reshape(b, n(1), n(2), r, c), [1 3 2 4]), r * n(1), []); a = a(1:s(1), 1:s(2)); else, a = reshape(b, s - n + 1); end
end
function b = blockproc(a, n, fun, varargin)
    o = imoptions_(struct('bordersize', [0 0], 'trimborder', true, 'padpartialblocks', false, 'padmethod', 0, 'useparallel', false), varargin); [r, c, ~] = size(a); v = o.bordersize .* [1 1]; n = n .* [1 1];
    if o.padpartialblocks, a = padarray(a, [mod(-r, n(1)), mod(-c, n(2))], o.padmethod, 'post'); [r, c, ~] = size(a); end, p = padarray(a, v, o.padmethod); I = 1:n(1):r; J = 1:n(2):c; out = cell(numel(I), numel(J));
    for j = 1:numel(J), for i = 1:numel(I)
        h = [min(n(1), r - I(i) + 1), min(n(2), c - J(j) + 1)]; t = fun(struct('border', v, 'blockSize', h, 'data', p(I(i):I(i)+h(1)+2*v(1)-1, J(j):J(j)+h(2)+2*v(2)-1, :), 'imageSize', [r c], 'location', [I(i) J(j)]));
        if any(v) && o.trimborder, t = t(v(1)+1:end-v(1), v(2)+1:end-v(2), :); end, out{i, j} = t;
    end, end
    b = cell2mat(out);
end
function b = nlfilter(a, n, fun)
    [r, c] = size(a); p = padarray(a, floor(n / 2)); b = zeros(r, c); o = floor(n / 2) - floor((n - 1) / 2); for j = 1:c, for i = 1:r, b(i, j) = fun(p(i+o(1):i+o(1)+n(1)-1, j+o(2):j+o(2)+n(2)-1)); end, end
end

% --- filters ---
function h = fspecial(kind, a, b)
    k = lower(char(kind)); has = nargin > 1;
    switch k
        case 'average', if ~has, a = 3; end, a = a .* [1 1]; h = ones(a) / prod(a);
        case 'gaussian', if ~has, a = 3; end, if nargin < 3, b = .5; end, a = a .* [1 1]; [x, y] = meshgrid((1:a(2)) - (a(2) + 1) / 2, (1:a(1)) - (a(1) + 1) / 2); h = exp(-(x .^ 2 + y .^ 2) / (2 * b ^ 2)); h(h < eps * max(h(:))) = 0; h = h / sum(h(:));
        case 'log', if ~has, a = 5; end, if nargin < 3, b = .5; end, a = a .* [1 1]; [x, y] = meshgrid((1:a(2)) - (a(2) + 1) / 2, (1:a(1)) - (a(1) + 1) / 2); r = x .^ 2 + y .^ 2; g = exp(-r / (2 * b ^ 2)); g(g < eps * max(g(:))) = 0; h = g / sum(g(:)) .* (r - 2 * b ^ 2) / b ^ 4; h = h - mean(h(:));
        case 'laplacian', if ~has, a = .2; end, a = min(max(a, 0), 1); h = [a, 1 - a, a; 1 - a, -4, 1 - a; a, 1 - a, a] / (a + 1);
        case 'unsharp', if ~has, a = .2; end, h = [0 0 0; 0 1 0; 0 0 0] - fspecial('laplacian', a);
        case 'sobel', h = [1 2 1; 0 0 0; -1 -2 -1];
        case 'prewitt', h = [1 1 1; 0 0 0; -1 -1 -1];
        case 'disk'
            % The share of every pixel lying inside the circle
            if ~has, a = 5; end, m = ceil(a - .5); [x, y] = meshgrid(-m:m); h = zeros(2 * m + 1); for i = 1:numel(x), h(i) = diskpart_(abs(x(i)), abs(y(i)), a); end, h = h / sum(h(:));
        case 'motion'
            if ~has, a = 9; end, if nargin < 3, b = 0; end, L = max(a, 1) - 1; u = [cosd(b), -sind(b)]; m = ceil(L / 2 * abs(u) - 1e-9); [x, y] = meshgrid(-m(1)-1:m(1)+1, -m(2)-1:m(2)+1);
            t = min(max(x * u(1) + y * u(2), -L / 2), L / 2); h = max(1 - sqrt((x - t * u(1)) .^ 2 + (y - t * u(2)) .^ 2), 0); h(h < 1e-10) = 0; h = h(any(h, 2), any(h, 1)); h = h / sum(h(:));
        otherwise, error('images:fspecial', 'Unknown filter ''%s''.', k);
    end
end
function s = diskpart_(x, y, r)
    % Area of the unit pixel at (x, y) inside a circle; pixels on an axis are folded over it
    s = 1; if x == 0, x0 = 0; x1 = .5; s = 2; else, x0 = x - .5; x1 = x + .5; end, if y == 0, y0 = 0; y1 = .5; s = 2 * s; else, y0 = y - .5; y1 = y + .5; end
    F = @(t) (t .* sqrt(max(r ^ 2 - t .^ 2, 0)) + r ^ 2 * asin(min(t / r, 1))) / 2; p = sqrt(max(r ^ 2 - y1 ^ 2, 0)); q = sqrt(max(r ^ 2 - y0 ^ 2, 0)); if y0 >= r, s = 0; return, end, p = min(max(p, x0), x1); q = min(max(q, x0), x1);
    s = s * ((p - x0) * (y1 - y0) + F(q) - F(p) - (q - p) * y0);
end
function b = imgaussfilt(a, sigma, varargin)
    if nargin < 2, sigma = .5; end, sigma = double(sigma) .* [1 1]; if any(sigma <= 0), error('images:imgaussfilt', 'SIGMA must be positive.'); end
    o = imoptions_(struct('filtersize', 2 * ceil(2 * sigma) + 1, 'padding', 'replicate', 'filterdomain', 'auto'), varargin); n = o.filtersize .* [1 1]; if any(mod(n, 2) == 0), error('images:imgaussfilt', 'The filter size must be odd.'); end
    g = cell(1, 2); for k = 1:2, x = (1:n(k)) - (n(k) + 1) / 2; t = exp(-x .^ 2 / (2 * sigma(k) ^ 2)); g{k} = t / sum(t); end, b = cast(imfilter(imfilter(double(a), g{1}.', o.padding), g{2}, o.padding), class(a));
end
function b = imboxfilt(a, n, varargin)
    if nargin < 2, n = 3; end, n = n .* [1 1]; o = imoptions_(struct('padding', 'replicate', 'normalizationfactor', 1 / prod(n)), varargin); b = cast(imfilter(imfilter(double(a), ones(n(1), 1), o.padding), ones(1, n(2)), o.padding) * o.normalizationfactor, class(a));
end
function b = imsharpen(a, varargin)
    o = imoptions_(struct('radius', 1, 'amount', .8, 'threshold', 0), varargin); x = imunit_(a); d = x - imgaussfilt(x, o.radius); if o.threshold > 0, d(abs(d) < o.threshold * max(abs(d(:)))) = 0; end, x = x + o.amount * d; if ~isfloat(a), x = min(max(x, 0), 1); end, b = imlike_(x, a);
end
function s = stdfilt(a, h)
    if nargin < 2, h = ones(3); end, h = double(h ~= 0); n = sum(h(:)); a = double(a); s = sqrt(max((imfilter(a .^ 2, h, 'symmetric') - imfilter(a, h, 'symmetric') .^ 2 / n) / (n - 1), 0));
end
function r = rangefilt(a, h), if nargin < 2, h = ones(3); end, r = imdilate(a, h) - imerode(a, h); end
function [b, noise] = wiener2(a, n, noise)
    if nargin < 2, n = [3 3]; end, x = double(a); if isinteger(a), x = imunit_(a); end, h = ones(n); m = imfilter(x, h) / prod(n); v = max(imfilter(x .^ 2, h) / prod(n) - m .^ 2, 0); if nargin < 3, noise = mean(v(:)); end
    g = max(v - noise, 0) ./ max(v, noise); g(~isfinite(g)) = 0; b = imlike_(m + g .* (x - m), a);
end
function b = imnoise(a, kind, p, q)
    x = imunit_(a); s = size(x);
    switch lower(char(kind))
        case 'gaussian', if nargin < 3, p = 0; end, if nargin < 4, q = .01; end, x = x + p + sqrt(q) * randn(s);
        case 'localvar', x = x + sqrt(p) .* randn(s);
        case 'speckle', if nargin < 3, p = .05; end, x = x + sqrt(12 * p) * x .* (rand(s) - .5);
        case {'salt & pepper', 'salt and pepper'}, if nargin < 3, p = .05; end, r = rand(s); x(r < p / 2) = 0; x(r >= p / 2 & r < p) = 1;
        case 'poisson', k = 1e12; if ~isfloat(a), k = double(intmax(class(a))); end, x = poissrnd(x * k) / k;
        otherwise, error('images:imnoise', 'Unknown noise ''%s''.', char(kind));
    end
    b = imlike_(min(max(x, 0), 1), a);
end
function c = normxcorr2(t, a)
    t = double(t); a = double(a); if any(size(t) > size(a)), error('images:normxcorr2', 'The template must not be larger than the image.'); end
    t = t - mean(t(:)); w = sqrt(sum(t(:) .^ 2)); if w == 0, error('images:normxcorr2', 'The values of the template must not all be the same.'); end
    n = numel(t); [p, q] = size(t); o = @(x) conv2(conv2(x, ones(p, 1)), ones(1, q)); s = o(a); v = max(o(a .^ 2) - s .^ 2 / n, 0); z = size(a) + size(t) - 1; m = 2 .^ nextpow2(z); u = real(ifft2(fft2(a, m(1), m(2)) .* fft2(rot90(t, 2), m(1), m(2)))); u = u(1:z(1), 1:z(2));
    c = zeros(z); k = v > 1e-10 * max(v(:)); c(k) = u(k) ./ (sqrt(v(k)) * w); c = min(max(c, -1), 1);
end
function s = integralImage(a), s = zeros(size(a) + 1); s(2:end, 2:end) = cumsum(cumsum(double(a), 1), 2); end

% --- edges ---
function [gx, gy] = imgradientxy(a, method)
    if nargin < 2, method = 'sobel'; end, a = double(imgray_(a));
    switch lower(char(method)), case {'sobel', 'prewitt'}, h = -fspecial(method); gx = imfilter(a, h.', 'replicate'); gy = imfilter(a, h, 'replicate');
        case 'central', [gx, gy] = gradient(a); case {'intermediate', 'intermediatedifference'}, gx = [diff(a, 1, 2), zeros(size(a, 1), 1)]; gy = [diff(a, 1, 1); zeros(1, size(a, 2))]; otherwise, error('images:imgradient', 'Unknown method ''%s''.', char(method)); end
end
function [m, d] = imgradient(a, b)
    if nargin > 1 && isnumeric(b), gx = double(a); gy = double(b);
    elseif nargin > 1 && strcmpi(b, 'roberts'), a = double(a); gx = imfilter(a, [1 0; 0 -1], 'replicate'); gy = imfilter(a, [0 1; -1 0], 'replicate'); m = hypot(gx, gy); d = atan2(gy, gx) * 180 / pi - 45; d(d < -180) = d(d < -180) + 360; d(m == 0) = 0; return
    elseif nargin > 1, [gx, gy] = imgradientxy(a, b); else, [gx, gy] = imgradientxy(a); end
    m = hypot(gx, gy); d = atan2(-gy, gx) * 180 / pi; d(m == 0) = 0;
end
function [e, t, gx, gy] = edge(a, method, varargin)
    if nargin < 2, method = 'sobel'; end, if ndims(a) > 2, error('images:edge:gray', 'A grayscale image is expected; use rgb2gray first.'); end
    m = lower(char(method)); thin = true; dir = 'both'; num = {}; for k = 1:numel(varargin), v = varargin{k}; if ischar(v) || isstring(v), switch lower(char(v)), case 'nothinning', thin = false; case 'thinning', case {'both', 'horizontal', 'vertical'}, dir = lower(char(v)); otherwise, error('images:edge:option', 'Unknown option ''%s''.', char(v)); end, else, num{end+1} = double(v); end, end
    t = []; if ~isempty(num), t = num{1}; end, x = imunit_(a); [r, c] = size(x); e = false(r, c); gx = zeros(r, c); gy = gx; if isempty(x), return, end
    switch m
        case {'sobel', 'prewitt', 'roberts'}
            if strcmp(m, 'roberts'), gx = imfilter(x, [1 0; 0 -1] / 2, 'replicate'); gy = imfilter(x, [0 1; -1 0] / 2, 'replicate'); u = 1; w = 1; k = 6;
            else, h = fspecial(m); h = h / sum(abs(h(:))); gx = imfilter(x, -h.', 'replicate'); gy = imfilter(x, h, 'replicate'); u = ~strcmp(dir, 'horizontal'); w = ~strcmp(dir, 'vertical'); k = 4; end
            b = u * gx .^ 2 + w * gy .^ 2; if isempty(t), t = sqrt(k * mean(b(:))); end, e = b > t ^ 2; if thin, if strcmp(m, 'roberts'), e = e & ridge_(b, gx, gy, true); else, e = e & ridge_(b, u * gx, w * gy, false); end, end
        case 'canny'
            s = sqrt(2); if numel(num) > 1, s = num{2}; end, n = ceil(4 * s); q = -n:n; g = exp(-q .^ 2 / (2 * s ^ 2)); g = g / sum(g); d = -q .* g; d = d / sum(d(d > 0));
            f = @(h) imfilter(imfilter(x, h{1}.', 'replicate'), h{2}, 'replicate'); gx = -f({g, d}); gy = -f({d, g}); b = hypot(gx, gy); top = max(b(:)); if top > 0, b = b / top; end
            if isempty(t), k = accumarray(min(floor(b(:) * 63 + .5), 63) + 1, 1, [64, 1]); hi = find(cumsum(k) > .7 * r * c, 1) / 64; t = [.4 * hi, hi]; elseif isscalar(t), t = [.4 * t, t]; end
            if t(1) >= t(2) || t(2) >= 1, error('images:edge:threshold', 'The thresholds must satisfy LOW < HIGH < 1.'); end
            p = crest_(b, gx, gy); weak = p & b > t(1); L = bwlabel(weak, 8); keep = unique(L(p & b > t(2))); keep = keep(keep > 0); z = false(max([L(:); 0]) + 1, 1); z(keep + 1) = true; e = reshape(z(L(:) + 1), r, c);
        case {'log', 'zerocross'}
            if strcmp(m, 'log'), s = 2; if numel(num) > 1, s = num{2}; end, h = fspecial('log', 2 * ceil(3 * s) + 1, s); else, h = num{2}; end
            b = imfilter(x, h, 'replicate'); if isempty(t), t = .75 * mean(abs(b(:))); end
            z = b(1:end-1, :) .* b(2:end, :) < 0 & abs(diff(b, 1, 1)) > t; e(1:end-1, :) = z & b(1:end-1, :) < 0; e(2:end, :) = e(2:end, :) | (z & b(2:end, :) < 0);
            z = b(:, 1:end-1) .* b(:, 2:end) < 0 & abs(diff(b, 1, 2)) > t; e(:, 1:end-1) = e(:, 1:end-1) | (z & b(:, 1:end-1) < 0); e(:, 2:end) = e(:, 2:end) | (z & b(:, 2:end) < 0);
        otherwise, error('images:edge:method', 'Unknown method ''%s''.', m);
    end
end
function k = ridge_(b, gx, gy, diagonal)
    % Local maxima along the row where the gradient is mostly horizontal, along the column elsewhere
    [r, c] = size(b); p = zeros(r + 2, c + 2); p(2:end-1, 2:end-1) = b; i = 2:r+1; j = 2:c+1; near = 100 * eps;
    if diagonal, k = (abs(gx) >= abs(gy) - near & p(i-1, j-1) <= b & b > p(i+1, j+1)) | (abs(gy) >= abs(gx) - near & p(i-1, j+1) <= b & b > p(i+1, j-1));
    else, k = (abs(gx) >= abs(gy) - near & p(i, j-1) <= b & b > p(i, j+1)) | (abs(gy) >= abs(gx) - near & p(i-1, j) <= b & b > p(i+1, j)); end
end
function k = crest_(b, gx, gy)
    % Maxima across the edge, with the neighbours interpolated on the line of the gradient
    [r, c] = size(b); p = padarray(b, [1 1], 'replicate'); i = 2:r+1; j = 2:c+1; x = abs(gx); y = abs(gy); w = min(x, y) ./ max(max(x, y), realmin); s = gx .* gy >= 0; flat = x >= y;
    E = p(i, j+1); W = p(i, j-1); N = p(i-1, j); S = p(i+1, j); SE = p(i+1, j+1); NW = p(i-1, j-1); NE = p(i-1, j+1); SW = p(i+1, j-1); d1 = SE; d2 = NW; d1(~s & flat) = NE(~s & flat); d2(~s & flat) = SW(~s & flat); d1(~s & ~flat) = SW(~s & ~flat); d2(~s & ~flat) = NE(~s & ~flat);
    a = S; q = N; a(flat) = E(flat); q(flat) = W(flat); k = b > 0 & b >= (1 - w) .* a + w .* d1 & b > (1 - w) .* q + w .* d2; k([1 end], :) = false; k(:, [1 end]) = false;
end

% --- morphology ---
function h = strelshape_(shape, a)
    if isempty(a) && ~strcmp(shape, 'arbitrary'), error('images:strel', 'The size of the element is needed.'); end
    switch shape
        case 'square', h = true(a{1}); case 'rectangle', h = true(a{1}); case 'arbitrary', h = logical(a{1}); case 'pair', o = a{1}; h = false(2 * abs(o) + 1); h(abs(o(1)) + 1, abs(o(2)) + 1) = true; h(abs(o(1)) + 1 + o(1), abs(o(2)) + 1 + o(2)) = true;
        case 'diamond', r = a{1}; [x, y] = meshgrid(-r:r); h = abs(x) + abs(y) <= r; case 'octagon', r = a{1}; if mod(r, 3), error('images:strel', 'The size of an octagon must be a multiple of 3.'); end, [x, y] = meshgrid(-r:r); h = abs(x) + abs(y) <= r + r / 3;
        case 'line', L = a{1}; t = a{2}; if L < 1, h = false(0); return, end, c = round((L - 1) / 2 * cosd(t)); r = -round((L - 1) / 2 * sind(t)); n = max(abs([c r])); k = -n:n; if n == 0, h = true; return, end, x = round(k * c / n); y = round(k * r / n); h = false(2 * abs(r) + 1, 2 * abs(c) + 1); h(y + abs(r) + 1 + (x + abs(c)) * size(h, 1)) = true;
        case 'disk'
            r = a{1}; n = 4; if numel(a) > 1, n = a{2}; end, [x, y] = meshgrid(-floor(r):floor(r)); h = x .^ 2 + y .^ 2 <= r ^ 2; if r < 3 || n == 0, return, end
            % The polygon that N short lines make by repeated dilation
            switch n, case 4, v = [1 0; 1 1; 0 1; -1 1]; case 6, v = [1 0; 2 1; 1 2; 0 1; -1 2; -2 1]; case 8, v = [1 0; 2 1; 1 1; 1 2; 0 1; -1 2; -1 1; -2 1]; otherwise, error('images:strel', 'N must be 0, 4, 6 or 8.'); end
            t = pi / (2 * n); k = 2 * r / (cot(t) + 1 / sin(t)); m = 2 * r + 2; h = false(2 * m + 1); h(m+1, m+1) = true;
            for i = 1:n, q = floor(k / norm(v(i, :))); z = false(size(h)); for j = -q:q, z = z | circshift(h, j * v(i, :)); end, h = z; end
            w = (nnz(any(h, 1)) - 1) / 2; if w < r - 1, h = imdilate(h, true(2 * (r - w) - 1, 1)); h = imdilate(h, true(1, 2 * (r - w) - 1)); end, h = h(any(h, 2), any(h, 1));
        otherwise, error('images:strel', 'Unknown shape ''%s''.', shape);
    end
end
function h = nhood_(se)
    if isa(se, 'strel'), h = se.Neighborhood; elseif isnumeric(se) || islogical(se), h = se ~= 0; else, error('images:strel', 'A structuring element made by strel, or a matrix of zeros and ones, is expected.'); end
end
function b = imdilate(a, se, varargin), b = morph_(a, nhood_(se), false); end
function b = imerode(a, se, varargin), b = morph_(a, nhood_(se), true); end
function b = imopen(a, se), h = nhood_(se); b = morph_(morph_(a, h, true), h, false); end
function b = imclose(a, se), h = nhood_(se); b = morph_(morph_(a, h, false), h, true); end
function b = imtophat(a, se), o = imopen(a, se); if islogical(a), b = a & ~o; else, b = a - o; end, end
function b = imbothat(a, se), o = imclose(a, se); if islogical(a), b = o & ~a; else, b = o - a; end, end
function b = bwhitmiss(a, p, q)
    a = a ~= 0; if nargin < 3, h = double(p); p = h == 1; q = h == -1; end, b = imerode(a, p) & imerode(~a, q);
end
function b = imfill(a, varargin)
    holes = false; at = []; conn = 4; for k = 1:numel(varargin), v = varargin{k}; if ischar(v) || isstring(v), if ~strcmpi(v, 'holes'), error('images:imfill', 'Unknown option ''%s''.', char(v)); end, holes = true; elseif isscalar(v) && any(v == [4 8]) && (holes || ~isempty(at)), conn = v; else, at = double(v); end, end
    if ndims(a) == 3, b = a; for k = 1:size(a, 3), b(:, :, k) = imfill(a(:, :, k), varargin{:}); end, return, end
    if holes || (~islogical(a) && isempty(at)), b = fill_(a, conn); return, end, if isempty(at), error('images:imfill', 'Choosing points with the mouse is not supported; give their positions.'); end
    a = a ~= 0; if size(at, 2) == 2, at = at(:, 1) + (at(:, 2) - 1) * size(a, 1); end, L = bwlabel(~a, conn); k = unique(L(at(:))); b = a | ismember(L, k(k > 0));
end
function b = imclearborder(a, conn)
    if nargin < 2, conn = 8; end, m = a; m(2:end-1, 2:end-1) = 0; b = imreconstruct(m, a, conn); if islogical(a), b = a & ~b; else, b = a - b; end
end
function b = imhmax(a, h, varargin), b = imreconstruct(cast(double(a) - h, class(a)), a, varargin{:}); end
function b = imhmin(a, h, varargin), b = imcomplement(imhmax(imcomplement(a), h, varargin{:})); end
function b = imextendedmax(a, h, varargin), b = imregionalmax(imhmax(a, h, varargin{:}), varargin{:}); end
function [d, i] = bwdist(a, method)
    if nargin < 2, method = 'euclidean'; end, a = a ~= 0; [d, i] = edt_(a); i = uint32(i);
    switch lower(method(1:2)), case 'eu', d = single(sqrt(d)); case {'ci', 'ch', 'qu'}, [r, c] = size(a); if ~any(a(:)), d = single(d); return, end
            f = Inf(r, c); f(a) = 0; [X, Y] = meshgrid(1:c, 1:r); g = max(r, c); d = f; q = lower(method(1:2)); w = [1 1]; if strcmp(q, 'ci'), w = [1 2]; elseif strcmp(q, 'qu'), w = [1 sqrt(2)]; end
            while true, p = padarray(d, [1 1], Inf); I = 2:r+1; J = 2:c+1; n = min(d, min(min(p(I-1, J), p(I+1, J)), min(p(I, J-1), p(I, J+1))) + w(1)); n = min(n, min(min(p(I-1, J-1), p(I+1, J+1)), min(p(I-1, J+1), p(I+1, J-1))) + w(2)); if isequal(n, d), break, end, d = n; end, d = single(d);
        otherwise, error('images:bwdist', 'Unknown metric ''%s''.', method); end
end
function b = imregionalmax(a, conn)
    % A plateau is a maximum when no neighbour of it is higher
    if nargin < 2, conn = 8; end, x = double(a); h = nhoodconn_(conn); up = imdilate(x, h) > x; [r, c] = size(x); b = ~up; if ~any(b(:)), return, end
    while true, y = x; y(~b) = -Inf; z = x; z(b) = -Inf; k = b & imdilate(z, h) == x; if ~any(k(:)), break, end, b(k) = false; end
end
function b = imregionalmin(a, varargin), b = imregionalmax(-double(a), varargin{:}); end
function h = nhoodconn_(conn), if conn == 4, h = [0 1 0; 1 1 1; 0 1 0]; elseif conn == 8, h = ones(3); else, error('images:conn', 'Connectivity must be 4 or 8.'); end, end

% --- regions ---
function c = bwconncomp(a, conn)
    if nargin < 2, conn = 8; end, [L, n] = bwlabel(a, conn); c = struct('Connectivity', conn, 'ImageSize', size(a), 'NumObjects', n, 'PixelIdxList', {labelpixels_(L, n)});
end
function p = labelpixels_(L, n)
    i = find(L > 0); [v, k] = sort(double(L(i))); i = i(k); i = i(:); m = accumarray(v(:), 1, [n, 1]); e = cumsum(m); p = cell(1, n); for k = 1:n, p{k} = i(e(k) - m(k) + 1:e(k), 1); end
end
function L = labelmatrix(c), L = zeros(c.ImageSize); for k = 1:c.NumObjects, L(c.PixelIdxList{k}) = k; end, if c.NumObjects < 256, L = uint8(L); elseif c.NumObjects < 65536, L = uint16(L); end, end
function b = bwareaopen(a, p, conn), if nargin < 3, conn = 8; end, [L, n] = bwlabel(a, conn); b = keeplabels_(L, n, @(m) m >= p); end
function b = keeplabels_(L, n, f), if n == 0, b = L > 0; return, end, v = L(:); m = accumarray(v(v > 0), 1, [n, 1]); k = [false; f(m)]; b = reshape(k(L(:) + 1), size(L)); end
function b = bwareafilt(a, r, varargin)
    keep = 'largest'; conn = 8; for k = 1:numel(varargin), if isnumeric(varargin{k}), conn = varargin{k}; else, keep = lower(char(varargin{k})); end, end, [L, n] = bwlabel(a, conn);
    if numel(r) == 2, b = keeplabels_(L, n, @(m) m >= r(1) & m <= r(2)); else, d = 'descend'; if strcmp(keep, 'smallest'), d = 'ascend'; end, b = keeplabels_(L, n, @(m) rankfirst_(m, r, d)); end
end
function k = rankfirst_(m, r, d), [~, i] = sort(m, d); k = false(size(m)); k(i(1:min(r, numel(m)))) = true; end
function [b, i] = bwselect(a, c, r, conn), if nargin < 4, conn = 8; end, L = bwlabel(a, conn); k = L(round(r(:)) + (round(c(:)) - 1) * size(a, 1)); b = ismember(L, k(k > 0)); i = find(b); end
function p = bwperim(a, conn), if nargin < 2, conn = 4; end, a = a ~= 0; q = padarray(a, [1 1]); q = imerode(q, nhoodconn_(conn)); p = a & ~q(2:end-1, 2:end-1); end
function e = bweuler(a, conn)
    if nargin < 2, conn = 8; end, q = padarray(double(a ~= 0), [1 1]); s = q(1:end-1, 1:end-1) + q(2:end, 1:end-1) + q(1:end-1, 2:end) + q(2:end, 2:end); d = s == 2 & q(1:end-1, 1:end-1) == q(2:end, 2:end); k = 1; if conn == 8, k = -1; end, e = (sum(s(:) == 1) - sum(s(:) == 3) + 2 * k * sum(d(:))) / 4;
end
function t = bwarea(a)
    q = padarray(double(a ~= 0), [1 1]); s = q(1:end-1, 1:end-1) + q(2:end, 1:end-1) + q(1:end-1, 2:end) + q(2:end, 2:end); d = s == 2 & q(1:end-1, 1:end-1) == q(2:end, 2:end); t = sum(s(:) == 1) / 4 + sum(s(:) == 2 & ~d(:)) / 2 + sum(d(:)) * 3 / 4 + sum(s(:) == 3) * 7 / 8 + sum(s(:) == 4);
end
function [B, L, n, A] = bwboundaries(a, varargin)
    conn = 8; holes = true; for k = 1:numel(varargin), if isnumeric(varargin{k}), conn = varargin{k}; else, holes = ~strcmpi(varargin{k}, 'noholes'); end, end
    a = a ~= 0; [B, L] = boundaries_(a, conn); n = numel(B); A = [];
    if holes, h = fill_(a, 12 - conn) & ~a; [C, M] = boundaries_(h, 12 - conn); B = [B(:); C(:)]; L(M > 0) = M(M > 0) + n; m = numel(B); A = sparse(m, m); for k = n + 1:m, q = C{k - n}(1, :); A(k, L(q(1), q(2) - 1)) = 1; end, end
end
function s = regionprops(a, varargin)
    if ischar(a) || isstring(a), k = a; a = varargin{1}; varargin{1} = k; end
    out = 'struct'; if ~isempty(varargin) && any(strcmpi(varargin{1}, {'table', 'struct'})), out = lower(varargin{1}); varargin(1) = []; end
    I = []; if ~isempty(varargin) && isnumeric(varargin{1}), I = varargin{1}; varargin(1) = []; end, if isscalar(varargin) && iscell(varargin{1}), varargin = varargin{1}; end
    basic = {'Area', 'Centroid', 'BoundingBox'}; shape = [basic, {'SubarrayIdx', 'MajorAxisLength', 'MinorAxisLength', 'Eccentricity', 'Orientation', 'ConvexHull', 'ConvexImage', 'ConvexArea', 'Circularity', 'Image', 'FilledImage', 'FilledArea', 'EulerNumber', 'Extrema', 'EquivDiameter', 'Solidity', 'Extent', 'PixelIdxList', 'PixelList', 'Perimeter'}]; gray = {'WeightedCentroid', 'PixelValues', 'MeanIntensity', 'MinIntensity', 'MaxIntensity'}; want = {};
    if isempty(varargin), varargin = {'basic'}; end
    for k = 1:numel(varargin), p = char(varargin{k}); if strcmpi(p, 'basic'), want = [want, basic]; elseif strcmpi(p, 'all'), want = [want, shape]; if ~isempty(I), want = [want, gray]; end, else, i = find(strncmpi(p, [shape, gray], numel(p))); if isempty(i), error('images:regionprops:property', 'Unknown property ''%s''.', p); end, c = [shape, gray]; want{end+1} = c{i(1)}; end, end
    want = unique(want, 'stable'); if isempty(I) && any(ismember(want, gray)), error('images:regionprops:image', 'This property needs the grayscale image as second input.'); end
    if isstruct(a), P = a.PixelIdxList; d = a.ImageSize; elseif islogical(a), c = bwconncomp(a); P = c.PixelIdxList; d = c.ImageSize; else, d = size(a); P = labelpixels_(a, double(max([a(:); 0]))); end
    n = numel(P); V = cell(numel(want), n);
    for k = 1:n, q = struct(); for j = 1:numel(want), [V{j, k}, q] = regionprop_(want{j}, P{k}, d, I, q); end, end
    if n == 0, V = cell(numel(want), 0); end, s = cell2struct(V, want(:), 1); s = s(:); if strcmp(out, 'table'), s = struct2table(s, 'AsArray', true); end
end
function [v, q] = regionprop_(name, p, d, I, q)
    % q keeps what several properties share
    if ~isfield(q, 'r'), q.r = mod(p - 1, d(1)) + 1; q.c = floor((p - 1) / d(1)) + 1; q.n = numel(p); q.box = [min(q.c), min(q.r), max(q.c), max(q.r)]; end
    if q.n == 0, v = regionnone_(name); return, end
    if any(strcmp(name, {'MajorAxisLength', 'MinorAxisLength', 'Eccentricity', 'Orientation'})) && ~isfield(q, 'axes')
        x = q.c - mean(q.c); y = mean(q.r) - q.r; u = mean(x .^ 2) + 1 / 12; w = mean(y .^ 2) + 1 / 12; z = mean(x .* y); g = sqrt((u - w) ^ 2 + 4 * z ^ 2); q.axes = 2 * sqrt(2) * sqrt([u + w + g, max(u + w - g, 0)]);
        if w > u, a = w - u + g; b = 2 * z; else, a = 2 * z; b = u - w + g; end, q.angle = 0; if a ~= 0 || b ~= 0, q.angle = atan2(a, b) * 180 / pi; end, if q.angle > 90, q.angle = q.angle - 180; elseif q.angle <= -90, q.angle = q.angle + 180; end
    end
    if any(strcmp(name, {'Image', 'FilledImage', 'FilledArea', 'EulerNumber', 'Perimeter', 'Circularity', 'ConvexHull', 'ConvexImage', 'ConvexArea', 'Solidity'})) && ~isfield(q, 'im'), q.im = false(q.box(4) - q.box(2) + 1, q.box(3) - q.box(1) + 1); q.im(q.r - q.box(2) + 1 + (q.c - q.box(1)) * size(q.im, 1)) = true; end
    if any(strcmp(name, {'Perimeter', 'Circularity'})) && ~isfield(q, 'per')
        % Weights for straight and slanted steps and for corners that make the length unbiased for smooth shapes
        b = boundaries_(q.im, 8); q.per = 0; for k = 1:numel(b), s = diff(b{k}); if isempty(s), continue, end, e = any(s == 0, 2); t = any(diff([s; s(1, :)]) ~= 0, 2); q.per = q.per + .98 * sum(e) + 1.406 * sum(~e) - .091 * sum(t); end
    end
    if any(strcmp(name, {'ConvexHull', 'ConvexImage', 'ConvexArea', 'Solidity'})) && ~isfield(q, 'hull')
        [~, a] = max(q.im, [], 2); [~, b] = max(fliplr(q.im), [], 2); [~, t] = max(q.im, [], 1); [~, u] = max(flipud(q.im), [], 1); [h, w] = size(q.im); r = (1:h).'; c = (1:w).'; X = [a - .5; w + 1.5 - b; c; c]; Y = [r; r; t(:) - .5; h + 1.5 - u(:)]; k = convhull(X, Y); X = X(k); Y = Y(k); q.hull = [X + q.box(1) - 1, Y + q.box(2) - 1]; [x, y] = meshgrid(1:size(q.im, 2), 1:size(q.im, 1)); in = true(size(q.im)); s = sign(sum(X(1:end-1) .* Y(2:end) - X(2:end) .* Y(1:end-1)));
        for k = 1:numel(X) - 1, in = in & s * ((X(k+1) - X(k)) * (y - Y(k)) - (Y(k+1) - Y(k)) * (x - X(k))) >= -1e-9; end, q.cim = in;
    end
    switch name
        case 'Area', v = q.n; case 'Centroid', v = [mean(q.c), mean(q.r)]; case 'BoundingBox', v = [q.box(1:2) - .5, q.box(3) - q.box(1) + 1, q.box(4) - q.box(2) + 1]; case 'SubarrayIdx', v = {q.box(2):q.box(4), q.box(1):q.box(3)};
        case 'MajorAxisLength', v = q.axes(1); case 'MinorAxisLength', v = q.axes(2); case 'Eccentricity', v = sqrt(max(1 - (q.axes(2) / q.axes(1)) ^ 2, 0)); case 'Orientation', v = q.angle;
        case 'ConvexHull', v = q.hull; case 'ConvexImage', v = q.cim; case 'ConvexArea', v = sum(q.cim(:)); case 'Solidity', v = q.n / sum(q.cim(:)); case 'Image', v = q.im; case 'FilledImage', v = fill_(q.im, 4); case 'FilledArea', v = sum(sum(fill_(q.im, 4))); case 'EulerNumber', v = bweuler(q.im, 8);
        case 'EquivDiameter', v = sqrt(4 * q.n / pi); case 'Extent', v = q.n / ((q.box(3) - q.box(1) + 1) * (q.box(4) - q.box(2) + 1)); case 'PixelIdxList', v = p; case 'PixelList', v = [q.c, q.r]; case 'Perimeter', v = q.per; case 'Circularity', v = Inf; if q.per > 0, h = q.per / (2 * pi) + .5; v = 4 * pi * q.n / q.per ^ 2 * (1 - .5 / h) ^ 2; end
        case 'Extrema', f = @(s, t, g) g(t(s)); r = q.r; c = q.c; b = q.box; v = [f(r == b(2), c, @min) - .5, b(2) - .5; f(r == b(2), c, @max) + .5, b(2) - .5; b(3) + .5, f(c == b(3), r, @min) - .5; b(3) + .5, f(c == b(3), r, @max) + .5; f(r == b(4), c, @max) + .5, b(4) + .5; f(r == b(4), c, @min) - .5, b(4) + .5; b(1) - .5, f(c == b(1), r, @max) + .5; b(1) - .5, f(c == b(1), r, @min) - .5];
        case 'PixelValues', v = I(p); case 'MeanIntensity', v = mean(double(I(p))); case 'MinIntensity', v = min(I(p)); case 'MaxIntensity', v = max(I(p)); case 'WeightedCentroid', w = double(I(p)); w = w(:); v = [sum(w .* q.c), sum(w .* q.r)] / sum(w);
    end
end
function v = regionnone_(name)
    switch name, case {'Area', 'MajorAxisLength', 'MinorAxisLength', 'Eccentricity', 'Orientation', 'ConvexArea', 'FilledArea', 'EulerNumber', 'EquivDiameter', 'Perimeter'}, v = 0; case {'Centroid', 'WeightedCentroid'}, v = [NaN NaN]; case 'BoundingBox', v = [.5 .5 0 0]; case {'Solidity', 'Extent', 'Circularity', 'MeanIntensity'}, v = NaN; otherwise, v = []; end
end
function t = makelut(f, n), if ischar(f), f = str2func(f); end, t = zeros(2 ^ (n * n), 1); for k = 0:numel(t) - 1, t(k+1) = f(reshape(bitget(k, 1:n*n), n, n)); end, end
function b = bwmorph(a, op, n)
    if nargin < 3, n = 1; end, b = a ~= 0; if ndims(b) > 2, error('images:bwmorph', 'A binary matrix is expected.'); end, op = lower(char(op)); H = ones(3); x = 5; k = 0;
    switch op
        case {'dilate', 'thicken'}, f = @(b) imdilate(b, H); case 'erode', f = @(b) imerode(b, H); case 'open', f = @(b) imopen(b, H); case 'close', f = @(b) imclose(b, H); case 'tophat', f = @(b) imtophat(b, H); case 'bothat', f = @(b) imbothat(b, H);
        case {'thin', 'skel', 'shrink'}
            persistent T; if isempty(T), T = {makelut(@(w) thinrule_(w, 1), 3) > 0, makelut(@(w) thinrule_(w, 2), 3) > 0}; end
            f = @(b) thinstep_(thinstep_(b, T{1}), T{2}); if strcmp(op, 'shrink'), f = @(b) bwmorph(f(b), 'spur'); end
        case 'spur', L = makelut(@(w) w(5) && ~(sum(w(:)) == 2) , 3) > 0; f = @(b) applylut(b, L) > 0; case 'clean', L = makelut(@(w) w(5) && sum(w(:)) > 1, 3) > 0; f = @(b) applylut(b, L) > 0;
        case 'fill', L = makelut(@(w) w(5) || all(w([2 4 6 8])), 3) > 0; f = @(b) applylut(b, L) > 0; case 'majority', L = makelut(@(w) sum(w(:)) >= 5, 3) > 0; f = @(b) applylut(b, L) > 0; case 'remove', L = makelut(@(w) w(5) && ~all(w([2 4 6 8])), 3) > 0; f = @(b) applylut(b, L) > 0;
        case 'hbreak', L = makelut(@(w) w(5) && ~(isequal(w, [1 1 1; 0 1 0; 1 1 1]) || isequal(w, [1 0 1; 1 1 1; 1 0 1])), 3) > 0; f = @(b) applylut(b, L) > 0; case 'bridge', L = makelut(@(w) w(5) || ringparts_(w) > 1, 3) > 0; f = @(b) applylut(b, L) > 0;
        case 'diag', L = makelut(@(w) w(5) || (w(4) && w(2) && ~w(1)) || (w(2) && w(6) && ~w(3)) || (w(4) && w(8) && ~w(7)) || (w(8) && w(6) && ~w(9)), 3) > 0; f = @(b) applylut(b, L) > 0;
        case 'endpoints', L = makelut(@(w) w(5) && (sum(w(:)) <= 2 || (sum(w(:)) == 3 && ringparts_(w) == 1 && sum(w([2 4 6 8])) == 1)), 3) > 0; f = @(b) applylut(b, L) > 0; case 'branchpoints', L = makelut(@(w) w(5) && crossings_(w) >= 3, 3) > 0; f = @(b) applylut(b, L) > 0;
        otherwise, error('images:bwmorph', 'Unknown operation ''%s''.', op);
    end
    while k < n, c = f(b); k = k + 1; if isequal(c, b), break, end, b = c; end
end
function b = bwskel(a, varargin), b = bwmorph(a, 'thin', Inf); end
function b = thinstep_(b, L), b = b & ~(applylut(b, L) > 0); end
function x = ring_(w), x = w([8 7 4 1 2 3 6 9]); end
function n = crossings_(w), x = ring_(w); n = sum(x == 0 & x([2:8 1]) == 1); end
function n = ringparts_(w)
    % Groups of neighbours that are not connected without the centre
    w(5) = 0; [~, n] = bwlabel(w, 8);
end
function r = thinrule_(w, pass)
    % Guo and Hall: remove a border point that is simple, not an end, and lies on the side of this pass
    r = 0; if ~w(5), return, end, x = ring_(w) ~= 0; y = x([2:8 1]); o = [1 3 5 7]; c = sum(~x(o) & (y(o) | x([3 5 7 1]))); n = min(sum(x(o) | x(o + 1)), sum(x(o + 1) | x([3 5 7 1])));
    if pass == 1, e = (x(2) || x(3) || ~x(8)) && x(1); else, e = (x(6) || x(7) || ~x(4)) && x(5); end, r = c == 1 && n >= 2 && n <= 3 && ~e;
end

% --- lines ---
function [H, theta, rho] = hough(b, varargin)
    o = imoptions_(struct('rhoresolution', 1, 'theta', -90:89, 'thetaresolution', []), varargin); theta = o.theta; if ~isempty(o.thetaresolution), theta = -90:o.thetaresolution:90 - 1e-9; end
    [r, c] = size(b); q = ceil(hypot(r - 1, c - 1) / o.rhoresolution); rho = (-q:q) * o.rhoresolution; [y, x] = find(b); H = zeros(numel(rho), numel(theta)); x = x(:) - 1; y = y(:) - 1; if isempty(x), return, end
    for k = 1:numel(theta), H(:, k) = accumarray(round((x * cosd(theta(k)) + y * sind(theta(k))) / o.rhoresolution) + q + 1, 1, [numel(rho), 1]); end
end
function p = houghpeaks(H, n, varargin)
    if nargin < 2, n = 1; elseif ~isnumeric(n), varargin = [{n}, varargin]; n = 1; end, s = size(H); m = s / 50; m = max(2 * ceil(m / 2) + 1, 1); o = imoptions_(struct('threshold', .5 * max(H(:)), 'nhoodsize', m, 'theta', []), varargin); h = (o.nhoodsize - 1) / 2; p = zeros(0, 2);
    while size(p, 1) < n
        [v, k] = max(H(:)); if v <= 0 || v < o.threshold, break, end, [i, j] = ind2sub(s, k); p(end+1, :) = [i j];
        for c = j-h(2):j+h(2), r = i-h(1):i+h(1); q = c; if c < 1, q = c + s(2); r = s(1) + 1 - r; elseif c > s(2), q = c - s(2); r = s(1) + 1 - r; end, r = r(r >= 1 & r <= s(1)); H(r, q) = 0; end
    end
end
function L = houghlines(b, theta, rho, peaks, varargin)
    o = imoptions_(struct('fillgap', 20, 'minlength', 40), varargin); [y, x] = find(b); x = x(:); y = y(:); L = struct('point1', {}, 'point2', {}, 'theta', {}, 'rho', {}); step = rho(2) - rho(1);
    for k = 1:size(peaks, 1)
        t = theta(peaks(k, 2)); r = rho(peaks(k, 1)); on = abs(round(((x - 1) * cosd(t) + (y - 1) * sind(t)) / step) - round(r / step)) < .5; u = x(on); v = y(on); if isempty(u), continue, end
        [s, i] = sort(-u * sind(t) + v * cosd(t)); u = u(i); v = v(i); e = [0; find(diff(s) > o.fillgap); numel(s)]; for j = 1:numel(e) - 1, a = e(j) + 1; z = e(j+1); if hypot(u(z) - u(a), v(z) - v(a)) >= o.minlength, L(end+1) = struct('point1', [u(a) v(a)], 'point2', [u(z) v(z)], 'theta', t, 'rho', r); end, end
    end
end

% --- test images and masks ---
function b = checkerboard(n, p, q)
    if nargin < 1, n = 10; end, if nargin < 2, p = 4; end, if nargin < 3, q = p; end, [x, y] = meshgrid(0:2*n*q-1, 0:2*n*p-1); b = double(mod(floor(x / n) + floor(y / n), 2)); b(x >= n * q & b == 1) = .7;
end
function [b, E] = phantom(varargin)
    n = 256; E = []; kind = 'modified shepp-logan'; for k = 1:nargin, v = varargin{k}; if ischar(v) || isstring(v), kind = lower(char(v)); elseif isscalar(v), n = v; else, E = v; end, end
    if isempty(E), E = [1 .69 .92 0 0 0; -.8 .6624 .874 0 -.0184 0; -.2 .11 .31 .22 0 -18; -.2 .16 .41 -.22 0 18; .1 .21 .25 0 .35 0; .1 .046 .046 0 .1 0; .1 .046 .046 0 -.1 0; .1 .046 .023 -.08 -.605 0; .1 .023 .023 0 -.606 0; .1 .023 .046 .06 -.605 0]; if strncmp(kind, 'shepp', 5), E(:, 1) = [1; -.98; -.02; -.02; .01 * ones(6, 1)]; end, end
    [x, y] = meshgrid(((0:n-1) - (n - 1) / 2) / ((n - 1) / 2)); y = -y; b = zeros(n); for k = 1:size(E, 1), u = x - E(k, 4); v = y - E(k, 5); c = cosd(E(k, 6)); s = sind(E(k, 6)); b = b + E(k, 1) * (((u * c + v * s) / E(k, 2)) .^ 2 + ((v * c - u * s) / E(k, 3)) .^ 2 <= 1); end
end
function b = poly2mask(x, y, m, n), [u, v] = meshgrid(1:n, 1:m); b = reshape(inpolygon(u(:), v(:), x(:), y(:)), m, n); end
function [in, on] = inpolygon(x, y, u, v)
    % Crossings of a ray to the right; NaN separates the loops of the polygon
    s = size(x); x = double(x(:)); y = double(y(:)); u = double(u(:)); v = double(v(:)); in = false(numel(x), 1); on = in; e = [0; find(isnan(u)); numel(u) + 1];
    for p = 1:numel(e) - 1
        k = e(p)+1:e(p+1)-1; n = numel(k);
        for i = 1:n
            a = k(i); b = k(mod(i, n) + 1); dx = u(b) - u(a); dy = v(b) - v(a); c = dx * (y - v(a)) - dy * (x - u(a)); t = 1e-12 * max([abs(dx), abs(dy), abs(u(a)), abs(v(a))]) * max(abs(dx) + abs(dy), realmin);
            on = on | (abs(c) <= t & x >= min(u(a), u(b)) & x <= max(u(a), u(b)) & y >= min(v(a), v(b)) & y <= max(v(a), v(b))); up = (v(a) > y) ~= (v(b) > y); in(up) = xor(in(up), (c(up) < 0) == (dy < 0));
        end
    end
    in = reshape(in | on, s); on = reshape(on, s);
end
function [k, area] = convhull(x, y, varargin)
    % Counterclockwise corners of the hull, by the monotone chain
    if nargin < 2 || ischar(y), y = x(:, 2); x = x(:, 1); end, x = double(x(:)); y = double(y(:)); [~, i] = sortrows([x, y]); n = numel(x); h = zeros(2 * n, 1); m = 0;
    if n < 3, error('MATLAB:convhull:NotEnoughPts', 'At least three points are needed.'); end
    for pass = 1:2, b = m + 1; if pass == 2, i = flipud(i); m = m - 1; b = m + 1; end
        for q = i.', while m > b && (x(h(m)) - x(h(m-1))) * (y(q) - y(h(m-1))) - (y(h(m)) - y(h(m-1))) * (x(q) - x(h(m-1))) <= 0, m = m - 1; end, m = m + 1; h(m) = q; end, end
    k = h(1:m); area = abs(sum(x(k(1:end-1)) .* y(k(2:end)) - x(k(2:end)) .* y(k(1:end-1)))) / 2; if area == 0, error('MATLAB:convhull:Collinear', 'The points lie on a line.'); end
end
