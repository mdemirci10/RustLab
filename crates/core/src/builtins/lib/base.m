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
function y = filter2(h, x, shape)
    if nargin < 3, shape = 'same'; end
    y = conv2(x, rot90(h, 2), shape);
end

% --- solvers ---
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
function fimplicit(f, r, varargin), if ~isa(f, 'function_handle'), error('The first argument must be a function handle.'); end, if nargin < 2, r = [-5 5]; end, [x, y] = fgrid(r, 150); contour(x, y, f(x, y), [0 0], 'b'); end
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
function c = pagemtimes(a, ta, b, tb)
    % Products of the matrices in the first two dimensions; single pages stand for all.
    if nargin == 2, b = ta; [ta, tb] = deal('none'); elseif nargin ~= 4, error('MATLAB:minrhs', 'pagemtimes takes two arrays, or each with ''none'', ''transpose'' or ''ctranspose''.'); end
    a = pageturn_(a, ta); b = pageturn_(b, tb);
    if ndims(a) == 2 && ndims(b) == 2, c = a * b; return; end
    if size(a, 2) ~= size(b, 1), error('MATLAB:innerdim', 'Incorrect dimensions for matrix multiplication.'); end
    n = max(ndims(a), ndims(b)); sa = size(a, 3:n); sb = size(b, 3:n);
    if any(sa ~= sb & sa ~= 1 & sb ~= 1), error('MATLAB:sizeDimensionsMustMatch', 'The pages must have compatible sizes.'); end
    s = max(sa, sb) .* (sa > 0 & sb > 0); m = size(a, 1); k = size(b, 2); q = size(a, 2);
    c = reshape(sum(reshape(a, [m q 1 sa]) .* reshape(b, [1 q k sb]), 2), [m k s]);
end
function a = pageturn_(a, how)
    if ~isnumeric(a) && ~islogical(a), error('MATLAB:pagemtimes:Type', 'The arrays must be numeric.'); end
    p = [2 1 3:ndims(a)];
    switch how
        case 'none'
        case 'transpose', a = permute(a, p);
        case 'ctranspose', a = conj(permute(a, p));
        otherwise, error('MATLAB:pagemtimes:Option', 'The option must be ''none'', ''transpose'' or ''ctranspose''.');
    end
end
function [y, m, d, h, mi, s] = datevec(varargin)
    % Year, month, day, hour, minute and second of day numbers, texts or datetimes.
    x = varargin{1};
    if isnumeric(x) && size(x, 2) == 6 && nargin == 1 && all(x(:, 2) <= 12 & x(:, 1) < 1e4), v = double(x);
    else
        t = datenum(varargin{:}); t = t(:); n = floor(t); s = round((t - n) * 864e6) / 1e4; n = n + (s >= 86400); s(s >= 86400) = 0;
        % Days are counted from 1 March of the year 0, in cycles of 400 years.
        z = n - 61; e = floor(z / 146097); r = z - e * 146097; q = floor((r - floor(r / 1460) + floor(r / 36524) - floor(r / 146096)) / 365);
        r = r - (365 * q + floor(q / 4) - floor(q / 100)); p = floor((5 * r + 2) / 153); mo = p + 3 - 12 * (p >= 10);
        v = [q + 400 * e + (mo <= 2), mo, r - floor((153 * p + 2) / 5) + 1, floor(s / 3600), mod(floor(s / 60), 60), mod(s, 60)];
    end
    if nargout < 2, y = v; else, y = v(:, 1); m = v(:, 2); d = v(:, 3); h = v(:, 4); mi = v(:, 5); s = v(:, 6); end
end
function n = datenum(varargin)
    x = varargin{1};
    if ischar(x) || isstring(x) || iscell(x)
        if nargin > 1, n = datenum(datetime(x, 'InputFormat', varargin{2})); else, n = datenum(datetime(x)); end
        return
    end
    if nargin == 1
        if ~any(size(x, 2) == [3 6]), n = double(x); return; end
        x = num2cell(double(x), 1);
    else, x = cellfun(@double, varargin, 'UniformOutput', false);
    end
    if numel(x) ~= 3 && numel(x) ~= 6, error('MATLAB:datenum:Arguments', 'Give year, month and day, and perhaps hour, minute and second.'); end
    y = x{1}; m = x{2}; y = y + floor((m - 1) / 12); m = mod(m - 1, 12) + 1;
    if any(m(:) ~= floor(m(:))), error('MATLAB:datenum:Month', 'The month must be a whole number.'); end
    before = [0 31 59 90 120 151 181 212 243 273 304 334]; b = reshape(before(m), size(m));
    n = 365 * y + ceil(y / 4) - ceil(y / 100) + ceil(y / 400) + b + (m > 2 & mod(y, 4) == 0 & (mod(y, 100) ~= 0 | mod(y, 400) == 0)) + x{3};
    if numel(x) == 6, n = n + (x{4} * 3600 + x{5} * 60 + x{6}) / 86400; end
end
