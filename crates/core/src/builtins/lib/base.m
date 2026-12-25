% Library functions written in the MATLAB language itself.
% Built-in functions and the user's own files take precedence.

% --- elementary ---
function y = sech(x), y = 1 ./ cosh(x); end
function y = csch(x), y = 1 ./ sinh(x); end
function y = coth(x), y = 1 ./ tanh(x); end
function y = asec(x), y = acos(1 ./ x); end
function y = acsc(x), y = asin(1 ./ x); end
function y = acot(x), y = atan(1 ./ x); end
function y = asech(x), y = acosh(1 ./ x); end
function y = acsch(x), y = asinh(1 ./ x); end
function y = acoth(x), y = atanh(1 ./ x); end
function y = secd(x), y = 1 ./ cosd(x); end
function y = cscd(x), y = 1 ./ sind(x); end
function y = cotd(x), y = 1 ./ tand(x); end
function y = sinpi(x), y = sind(180 * x); end
function y = cospi(x), y = cosd(180 * x); end
function y = betaln(a, b), y = gammaln(a) + gammaln(b) - gammaln(a + b); end
function p = nextpow2(x)
    p = zeros(size(x));
    k = x ~= 0;
    p(k) = ceil(log2(abs(x(k))));
end
function y = pow2(a, b)
    if nargin < 2, y = 2 .^ a; else, y = a .* 2 .^ b; end
end
function y = realsqrt(x)
    if any(x(:) < 0), error('MATLAB:realsqrt:complexResult', 'Realsqrt produced complex result.'); end
    y = sqrt(x);
end
function y = reallog(x)
    if any(x(:) < 0), error('MATLAB:reallog:complexResult', 'Reallog produced complex result.'); end
    y = log(x);
end
function y = realpow(a, b)
    y = a .^ b;
    if ~isreal(y), error('MATLAB:realpow:complexResult', 'Realpow produced complex result.'); end
end
function y = bitset(a, bit, v)
    if nargin < 3, v = 1; end
    m = 2 .^ (double(bit) - 1);
    d = double(a);
    y = cast(d + (double(v ~= 0) - (mod(floor(d ./ m), 2) == 1)) .* m, class(a));
end
function c = bsxfun(f, a, b), c = f(a, b); end

% --- coordinates ---
function [t, r, z] = cart2pol(x, y, z)
    t = atan2(y, x);
    r = hypot(x, y);
end
function [x, y, z] = pol2cart(t, r, z)
    x = r .* cos(t);
    y = r .* sin(t);
end
function [az, el, r] = cart2sph(x, y, z)
    h = hypot(x, y);
    r = hypot(h, z);
    el = atan2(z, h);
    az = atan2(y, x);
end
function [x, y, z] = sph2cart(az, el, r)
    z = r .* sin(el);
    x = r .* cos(el) .* cos(az);
    y = r .* cos(el) .* sin(az);
end

% --- matrices ---
function m = blkdiag(varargin)
    m = [];
    for k = 1:nargin
        a = varargin{k};
        [r, c] = size(m);
        m(r+1:r+size(a, 1), c+1:c+size(a, 2)) = a;
    end
end
function m = compan(p)
    p = p(:).';
    n = numel(p) - 1;
    m = diag(ones(1, n - 1), -1);
    m(1, 1:n) = -p(2:end) / p(1);
end
function h = hadamard(n)
    if ~isfinite(n) || n < 1 || 2 ^ round(log2(n)) ~= n, error('n must be a power of 2.'); end
    h = 1;
    while size(h, 1) < n, h = [h h; h -h]; end
end
function w = wilkinson(n)
    m = (n - 1) / 2;
    e = ones(1, n - 1);
    w = diag(abs(-m:m)) + diag(e, 1) + diag(e, -1);
end
function x = linsolve(a, b, varargin), x = a \ b; end
function n = normest(a, varargin), n = norm(a); end
function y = polyvalm(p, a)
    y = zeros(size(a));
    for k = 1:numel(p), y = y * a + p(k) * eye(size(a)); end
end
function t = subspace(a, b)
    a = orth(a); b = orth(b);
    t = acos(min(1, min(svd(a' * b))));
end
function [y, n] = shiftdim(x, n)
    if nargin < 2
        n = find(size(x) ~= 1, 1) - 1;
        if isempty(n), n = 0; end
    end
    d = ndims(x);
    if n > 0
        y = permute(x, [n+1:d, 1:n]);
    elseif n < 0
        y = reshape(x, [ones(1, -n), size(x)]);
    else
        y = x;
    end
end

% --- data ---
function [v, i] = maxk(x, k)
    [v, i] = sort(x, 'descend');
    if isvector(x)
        k = min(k, numel(x)); v = v(1:k); i = i(1:k);
    else
        k = min(k, size(x, 1)); v = v(1:k, :); i = i(1:k, :);
    end
end
function [v, i] = mink(x, k)
    [v, i] = sort(x);
    if isvector(x)
        k = min(k, numel(x)); v = v(1:k); i = i(1:k);
    else
        k = min(k, size(x, 1)); v = v(1:k, :); i = i(1:k, :);
    end
end
function y = rescale(x, lo, hi)
    if nargin < 3, lo = 0; hi = 1; end
    a = min(x(:)); b = max(x(:));
    if a == b, y = lo * ones(size(x)); else, y = lo + (x - a) ./ (b - a) .* (hi - lo); end
end
function y = rmmissing(x)
    if isvector(x), y = x(~ismissing(x)); else, y = x(~any(ismissing(x), 2), :); end
end
function y = unwrap(p)
    y = p;
    d = diff(p(:));
    s = mod(d + pi, 2 * pi) - pi;
    s(s == -pi & d > 0) = pi;
    c = s - d;
    c(abs(d) < pi) = 0;
    y(2:end) = reshape(p(2:end), [], 1) + cumsum(c);
end
function y = detrend(x, n)
    if nargin < 2, n = 1; elseif ischar(n), n = double(strcmp(n, 'linear')); end
    c = x(:);
    if ~isvector(x), c = x; end
    t = (0:size(c, 1) - 1)' / max(size(c, 1) - 1, 1);
    a = t .^ (0:n);
    y = c - a * (a \ c);
    if isrow(x), y = y.'; end
end
function y = movsum(x, k)
    y = movmean(x, k);
    n = numel(x);
    if isscalar(k), b = floor(k / 2); f = k - 1 - b; else, b = k(1); f = k(2); end
    c = min((1:n) + f, n) - max((1:n) - b, 1) + 1;
    y = y .* reshape(c, size(y));
end
function y = medfilt1(x, n)
    if nargin < 2, n = 3; end
    b = floor(n / 2); f = n - 1 - b;
    p = [zeros(1, b), x(:).', zeros(1, f)];
    y = x;
    for k = 1:numel(x), y(k) = median(p(k:k+n-1)); end
end
function s = skewness(x)
    if isvector(x), x = x(:); end
    d = x - mean(x);
    s = mean(d .^ 3) ./ mean(d .^ 2) .^ 1.5;
end
function s = kurtosis(x)
    if isvector(x), x = x(:); end
    d = x - mean(x);
    s = mean(d .^ 4) ./ mean(d .^ 2) .^ 2;
end
function r = iqr(x), r = quantile(x, 0.75) - quantile(x, 0.25); end
function y = nanmax(varargin), y = max(varargin{:}); end
function y = nanmin(varargin), y = min(varargin{:}); end
function y = nansum(x, varargin), x(isnan(x)) = 0; y = sum(x, varargin{:}); end
function y = nanmean(x, varargin)
    k = isnan(x);
    x(k) = 0;
    y = sum(x, varargin{:}) ./ sum(~k, varargin{:});
end
function p = normpdf(x, m, s)
    if nargin < 2, m = 0; end
    if nargin < 3, s = 1; end
    p = exp(-0.5 * ((x - m) ./ s) .^ 2) ./ (s * sqrt(2 * pi));
end
function p = normcdf(x, m, s)
    if nargin < 2, m = 0; end
    if nargin < 3, s = 1; end
    p = 0.5 * erfc(-(x - m) ./ (s * sqrt(2)));
end
function x = norminv(p, m, s)
    if nargin < 2, m = 0; end
    if nargin < 3, s = 1; end
    x = m + s * sqrt(2) * erfinv(2 * p - 1);
end
function x = erfcinv(y), x = erfinv(1 - y); end
function [p, l] = findpeaks(x)
    v = x(:);
    l = find(v(2:end-1) > v(1:end-2) & v(2:end-1) >= v(3:end)) + 1;
    p = v(l);
    if isrow(x), p = p.'; l = l.'; end
end

% --- signals ---
function y = sinc(x)
    y = ones(size(x));
    k = x ~= 0;
    y(k) = sin(pi * x(k)) ./ (pi * x(k));
end
function y = square(t, duty)
    if nargin < 2, duty = 50; end
    y = 2 * (mod(t, 2 * pi) < 2 * pi * duty / 100) - 1;
end
function y = sawtooth(t, w)
    if nargin < 2, w = 1; end
    u = mod(t, 2 * pi) / (2 * pi);
    y = zeros(size(t));
    k = u < w;
    y(k) = 2 * u(k) / w - 1;
    y(~k) = 1 - 2 * (u(~k) - w) / max(1 - w, eps);
end
function w = hamming(n), w = 0.54 - 0.46 * cos(2 * pi * (0:n-1)' / (n - 1)); end
function w = hann(n), w = 0.5 - 0.5 * cos(2 * pi * (0:n-1)' / (n - 1)); end
function w = hanning(n), w = 0.5 - 0.5 * cos(2 * pi * (1:n)' / (n + 1)); end
function w = blackman(n)
    t = 2 * pi * (0:n-1)' / (n - 1);
    w = 0.42 - 0.5 * cos(t) + 0.08 * cos(2 * t);
end
function [c, lags] = xcorr(x, y)
    if nargin < 2, y = x; end
    n = max(numel(x), numel(y));
    a = zeros(n, 1); b = a;
    a(1:numel(x)) = x; b(1:numel(y)) = y;
    c = conv(a, conj(flipud(b)));
    lags = -(n - 1):(n - 1);
    if isrow(x), c = c.'; end
end
function y = filter2(h, x, shape)
    if nargin < 3, shape = 'same'; end
    y = conv2(x, rot90(h, 2), shape);
end

% --- solvers ---
function [x, f, flag] = fsolve(fun, x0, varargin)
    % Newton's method with a numerical Jacobian and step halving.
    x = x0;
    f = fun(x);
    flag = 0;
    for it = 1:200
        r = norm(f(:));
        if r < 1e-10, flag = 1; break; end
        n = numel(x);
        J = zeros(numel(f), n);
        for k = 1:n
            h = sqrt(eps) * max(1, abs(x(k)));
            y = x; y(k) = y(k) + h;
            g = fun(y);
            J(:, k) = (g(:) - f(:)) / h;
        end
        if rank(J) < min(size(J)), d = -pinv(J) * f(:); else, d = -J \ f(:); end
        s = 1;
        while true
            y = x; y(:) = x(:) + s * d;
            g = fun(y);
            if norm(g(:)) < r || s < 1e-8, break; end
            s = s / 2;
        end
        done = norm(s * d) <= 1e-12 * max(1, norm(x(:)));
        x = y; f = g;
        if done, flag = double(norm(f(:)) < 1e-6); break; end
    end
    if flag == 0, warning('MATLAB:fsolve:noConvergence', 'fsolve did not converge.'); end
end
function varargout = fminunc(varargin), [varargout{1:max(nargout, 1)}] = fminsearch(varargin{:}); end
function varargout = ode23(varargin), [varargout{1:max(nargout, 1)}] = ode45(varargin{:}); end
function v = triplequad(f, a, b, c, d, e, g)
    v = integral(@(z) arrayfun(@(w) integral2(@(x, y) f(x, y, w), a, b, c, d), z), e, g);
end

% --- text and dates ---
function r = insertAfter(s, p, t), r = strrep(s, p, strcat(string(p), string(t))); if ischar(s), r = char(r); end, end
function r = insertBefore(s, p, t), r = strrep(s, p, strcat(string(t), string(p))); if ischar(s), r = char(r); end, end
function d = weekday(t)
    if ~isnumeric(t), t = datenum(t); end
    d = mod(floor(t) - 2, 7) + 1;
end
function s = etime(a, b)
    s = (datenum(b(1), b(2), b(3)) - datenum(a(1), a(2), a(3))) * 86400 + (b(4:6) - a(4:6)) * [3600; 60; 1];
end

% --- images and shapes ---
function y = im2double(x)
    switch class(x)
        case 'uint8', y = double(x) / 255;
        case 'uint16', y = double(x) / 65535;
        otherwise, y = double(x);
    end
end
function y = rgb2gray(x)
    d = double(x);
    y = cast(0.298936021293775 * d(:, :, 1) + 0.587043074451121 * d(:, :, 2) + 0.114020904255103 * d(:, :, 3), class(x));
end
function [xx, yy, zz] = peaks(x, y)
    if nargin == 0, x = 49; end
    if nargin < 2
        if isscalar(x), x = linspace(-3, 3, x); end
        [x, y] = meshgrid(x);
    end
    z = 3 * (1 - x) .^ 2 .* exp(-x .^ 2 - (y + 1) .^ 2) - 10 * (x / 5 - x .^ 3 - y .^ 5) .* exp(-x .^ 2 - y .^ 2) - 1 / 3 * exp(-(x + 1) .^ 2 - y .^ 2);
    if nargout == 0, surf(x, y, z); elseif nargout == 1, xx = z; else, xx = x; yy = y; zz = z; end
end
function [x, y, z] = sphere(n)
    if nargin < 1, n = 20; end
    t = (-n:2:n) / n * pi;
    p = (-n:2:n)' / n * pi / 2;
    x = cos(p) * cos(t); y = cos(p) * sin(t); z = sin(p) * ones(1, n + 1);
    if nargout == 0, surf(x, y, z); clear x y z; end
end
function [x, y, z] = ellipsoid(xc, yc, zc, xr, yr, zr, n)
    if nargin < 7, n = 20; end
    [x, y, z] = sphere(n);
    x = xc + xr * x; y = yc + yr * y; z = zc + zr * z;
    if nargout == 0, surf(x, y, z); clear x y z; end
end
function [x, y, z] = cylinder(r, n)
    if nargin < 1, r = [1 1]; end
    if nargin < 2, n = 20; end
    if isscalar(r), r = [r r]; end
    r = r(:); m = numel(r);
    t = (0:n) / n * 2 * pi;
    x = r * cos(t); y = r * sin(t); z = (0:m-1)' / (m - 1) * ones(1, n + 1);
    if nargout == 0, surf(x, y, z); clear x y z; end
end
function comet(varargin), plot(varargin{:}); end
function fsurf(f, r, varargin), if nargin < 2, r = [-5 5]; end, [x, y] = fgrid(r); surf(x, y, f(x, y)); end
function fmesh(f, r, varargin), if nargin < 2, r = [-5 5]; end, [x, y] = fgrid(r); mesh(x, y, f(x, y)); end
function fcontour(f, r, varargin), if nargin < 2, r = [-5 5]; end, [x, y] = fgrid(r); contour(x, y, f(x, y)); end
function fimplicit(f, r, varargin), if isnumeric(f), error('The first argument must be a function such as @(x, y) x.^2 + y.^2 - 1.'); end, if nargin < 2, r = [-5 5]; end, [x, y] = fgrid(r, 150); contour(x, y, f(x, y), [0 0], 'b'); end
function [x, y] = fgrid(r, n)
    if nargin < 2, n = 40; end
    if numel(r) == 2, r = [r r]; end
    [x, y] = meshgrid(linspace(r(1), r(2), n), linspace(r(3), r(4), n));
end
function d = eomday(y, m), d = datenum(y, m + 1, 1) - datenum(y, m, 1); end

% --- validation functions for `arguments` and `properties` blocks ---
function mustBeNumeric(x), if ~isnumeric(x), error('MATLAB:validators:mustBeNumeric', 'Value must be numeric.'); end, end
function mustBeNumericOrLogical(x), if ~(isnumeric(x) || islogical(x)), error('MATLAB:validators:mustBeNumericOrLogical', 'Value must be numeric or logical.'); end, end
function mustBeReal(x), if ~isreal(x), error('MATLAB:validators:mustBeReal', 'Value must be real.'); end, end
function mustBeFinite(x), if ~all(isfinite(x(:))), error('MATLAB:validators:mustBeFinite', 'Value must be finite.'); end, end
function mustBeNonNan(x), if any(isnan(x(:))), error('MATLAB:validators:mustBeNonNan', 'Value must not be NaN.'); end, end
function mustBeInteger(x), if ~(isreal(x) && all(isfinite(x(:))) && all(x(:) == floor(x(:)))), error('MATLAB:validators:mustBeInteger', 'Value must be integer.'); end, end
function mustBePositive(x), if ~all(x(:) > 0), error('MATLAB:validators:mustBePositive', 'Value must be positive.'); end, end
function mustBeNonpositive(x), if ~all(x(:) <= 0), error('MATLAB:validators:mustBeNonpositive', 'Value must be nonpositive.'); end, end
function mustBeNegative(x), if ~all(x(:) < 0), error('MATLAB:validators:mustBeNegative', 'Value must be negative.'); end, end
function mustBeNonnegative(x), if ~all(x(:) >= 0), error('MATLAB:validators:mustBeNonnegative', 'Value must be nonnegative.'); end, end
function mustBeNonzero(x), if ~all(x(:) ~= 0), error('MATLAB:validators:mustBeNonzero', 'Value must not be zero.'); end, end
function mustBeGreaterThan(x, c), if ~all(x(:) > c), error('MATLAB:validators:mustBeGreaterThan', 'Value must be greater than %g.', c); end, end
function mustBeGreaterThanOrEqual(x, c), if ~all(x(:) >= c), error('MATLAB:validators:mustBeGreaterThanOrEqual', 'Value must be greater than or equal to %g.', c); end, end
function mustBeLessThan(x, c), if ~all(x(:) < c), error('MATLAB:validators:mustBeLessThan', 'Value must be less than %g.', c); end, end
function mustBeLessThanOrEqual(x, c), if ~all(x(:) <= c), error('MATLAB:validators:mustBeLessThanOrEqual', 'Value must be less than or equal to %g.', c); end, end
function mustBeInRange(x, a, b, varargin)
    low = ~any(strcmp(varargin, 'exclusive') | strcmp(varargin, 'exclude-lower'));
    high = ~any(strcmp(varargin, 'exclusive') | strcmp(varargin, 'exclude-upper'));
    x = x(:);
    if ~all((x > a | (low & x == a)) & (x < b | (high & x == b)))
        error('MATLAB:validators:mustBeInRange', 'Value must be greater than or equal to %g, and less than or equal to %g.', a, b);
    end
end
function mustBeNonempty(x), if isempty(x), error('MATLAB:validators:mustBeNonempty', 'Value must not be empty.'); end, end
function mustBeNonsparse(x), if issparse(x), error('MATLAB:validators:mustBeNonsparse', 'Value must not be sparse.'); end, end
function mustBeVector(x, flag)
    if ~(isvector(x) || (nargin > 1 && isempty(x))), error('MATLAB:validators:mustBeVector', 'Value must be a vector.'); end
end
function mustBeRow(x), if ~isrow(x), error('MATLAB:validators:mustBeRow', 'Value must be a row vector.'); end, end
function mustBeColumn(x), if ~iscolumn(x), error('MATLAB:validators:mustBeColumn', 'Value must be a column vector.'); end, end
function mustBeMatrix(x), if ~ismatrix(x), error('MATLAB:validators:mustBeMatrix', 'Value must be a matrix.'); end, end
function mustBeText(x), if ~(ischar(x) || isstring(x) || iscellstr(x)), error('MATLAB:validators:mustBeText', 'Value must be a character vector, string array or cell array of character vectors.'); end, end
function mustBeTextScalar(x), if ~((ischar(x) && size(x, 1) <= 1) || (isstring(x) && isscalar(x))), error('MATLAB:validators:mustBeTextScalar', 'Value must be a character vector or string scalar.'); end, end
function mustBeNonzeroLengthText(x)
    mustBeText(x);
    if any(strlength(string(x)) == 0), error('MATLAB:validators:mustBeNonzeroLengthText', 'Value must be text with one or more characters.'); end
end
function mustBeFile(x), if ~isfile(x), error('MATLAB:validators:mustBeFile', 'The following files do not exist: ''%s''.', char(x)); end, end
function mustBeFolder(x), if ~isfolder(x), error('MATLAB:validators:mustBeFolder', 'The following folders do not exist: ''%s''.', char(x)); end, end
function mustBeValidVariableName(x), if ~isvarname(x), error('MATLAB:validators:mustBeValidVariableName', 'Value must be a valid variable name.'); end, end
function mustBeA(x, c)
    if ~any(cellfun(@(k) isa(x, k), cellstr(c))), error('MATLAB:validators:mustBeA', 'Value must be one of the following types: ''%s''.', strjoin(cellstr(c), ''', ''')); end
end
function mustBeUnderlyingType(x, c), if ~any(strcmp(class(x), c)), error('MATLAB:validators:mustBeUnderlyingType', 'Value must be of the underlying type ''%s''.', char(c)); end, end
function mustBeMember(x, set)
    if ~all(ismember(x, set))
        if isnumeric(set) || islogical(set)
            t = sprintf('''%g'', ', set);
        else
            t = sprintf('''%s'', ', string(set));
        end
        error('MATLAB:validators:mustBeMember', 'Value must be a member of this set: %s.', t(1:end-2));
    end
end
