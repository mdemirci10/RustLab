% Statistics and special functions.

% --- special functions ---
function [k, e] = ellipke(m, tol)
    if ~isreal(m) || any(m(:) > 1), error('MATLAB:ellipke:MOutOfRange', 'M must be in the range -Inf < M <= 1.'); end
    a = ones(size(m)); g = sqrt(1 - m); c2 = m; s = m; p = 1;
    for it = 1:60
        b = (a + g) / 2; c = (a - g) / 2; g = sqrt(a .* g); a = b;
        p = 2 * p; c2 = p * c .^ 2; s = s + c2;
        if all(c2(:) <= eps * abs(s(:)) | isnan(c2(:))), break, end
    end
    k = pi ./ (2 * a); e = k .* (1 - s / 2);
    k(m == 1) = Inf; e(m == 1) = 1;
end
function p = legendre(n, x, kind)
    % Associated Legendre functions of order 0 to n, one per row
    if nargin < 3, kind = 'unnorm'; end
    if ~isscalar(n) || ~(n >= 0) || n ~= round(n) || n > 1000 || ~isreal(x) || any(abs(x(:)) > 1), error('MATLAB:legendre:input', 'N must be a nonnegative integer and X must lie within -1 and 1.'); end
    shape = size(x); v = double(x(:).'); s = sqrt(1 - v .^ 2); q = zeros(n + 1, numel(v));
    % The fully normalized functions stay in range for every order.
    m0 = ones(size(v)) / sqrt(2);
    for m = 0:n
        if m > 0, m0 = m0 .* s * sqrt((2 * m - 1) / (2 * m)); end
        a = m0 * sqrt(2 * m + 1); b = zeros(size(v)); c = 0;
        for l = m+1:n
            r = sqrt((4 * l ^ 2 - 1) / (l ^ 2 - m ^ 2)); t = r * (v .* a - c * b); b = a; a = t; c = 1 / r;
        end
        q(m + 1, :) = a;
    end
    m = (0:n)';
    switch kind
        case 'norm', p = q;
        case 'sch', p = q * sqrt(2 / (2 * n + 1)) .* (sqrt(2) * (m > 0) + (m == 0));
        otherwise, p = (-1) .^ m .* q .* exp(0.5 * (gammaln(n + m + 1) - gammaln(n - m + 1)) - 0.5 * log((2 * n + 1) / 2));
    end
    if ~isvector(x) || isempty(x), p = reshape(p, [n + 1, shape]); end
end
function y = airy(k, x)
    % Airy functions of real arguments: Ai, Ai', Bi, Bi'
    if nargin < 2, x = k; k = 0; end
    if ~isreal(x), error('MATLAB:airy:complex', 'Only real arguments are supported.'); end
    y = zeros(size(x)); z = 2 / 3 * abs(x) .^ 1.5; p = x > 0; n = x < 0; o = x == 0; a = abs(x); t = 1 / 3;
    switch k
        case 0
            y(p) = sqrt(a(p) / 3) / pi .* besselk(t, z(p)); y(n) = sqrt(a(n)) / 3 .* (besselj(t, z(n)) + besselj(-t, z(n))); y(o) = 0.355028053887817239;
        case 1
            y(p) = -a(p) / (pi * sqrt(3)) .* besselk(2 * t, z(p)); y(n) = a(n) / 3 .* (besselj(2 * t, z(n)) - besselj(-2 * t, z(n))); y(o) = -0.258819403792806798;
        case 2
            y(p) = sqrt(a(p) / 3) .* (besseli(-t, z(p)) + besseli(t, z(p))); y(n) = sqrt(a(n) / 3) .* (besselj(-t, z(n)) - besselj(t, z(n))); y(o) = 0.614926627446000736;
        case 3
            y(p) = a(p) / sqrt(3) .* (besseli(-2 * t, z(p)) + besseli(2 * t, z(p))); y(n) = a(n) / sqrt(3) .* (besselj(-2 * t, z(n)) + besselj(2 * t, z(n))); y(o) = 0.448288357353826359;
        otherwise, error('MATLAB:airy:kind', 'K must be 0, 1, 2 or 3.');
    end
end

% --- distributions ---
function [name, np, def, params, title] = distinfo_(s)
    % Canonical name, number of parameters, defaults, parameter names and class title
    persistent t
    if isempty(t)
        t = {'norm', 'normal', {0, 1}, {'mu', 'sigma'}, 'Normal'; 'unif', 'uniform', {0, 1}, {'Lower', 'Upper'}, 'Uniform'; 'exp', 'exponential', {1}, {'mu'}, 'Exponential';
            't', 't', {[]}, {'nu'}, 'T'; 'chi2', 'chisquare', {[]}, {'nu'}, 'Chisquare'; 'f', 'f', {[], []}, {'nu1', 'nu2'}, 'F'; 'gam', 'gamma', {[], 1}, {'a', 'b'}, 'Gamma';
            'beta', 'beta', {[], []}, {'a', 'b'}, 'Beta'; 'bino', 'binomial', {[], []}, {'N', 'p'}, 'Binomial'; 'poiss', 'poisson', {[]}, {'lambda'}, 'Poisson'; 'geo', 'geometric', {[]}, {'p'}, 'Geometric';
            'logn', 'lognormal', {0, 1}, {'mu', 'sigma'}, 'Lognormal'; 'wbl', 'weibull', {1, 1}, {'A', 'B'}, 'Weibull'; 'rayl', 'rayleigh', {1}, {'B'}, 'Rayleigh'; 'nbin', 'negativebinomial', {[], []}, {'R', 'P'}, 'NegativeBinomial';
            'ev', 'extremevalue', {0, 1}, {'mu', 'sigma'}, 'ExtremeValue'; 'unid', 'discreteuniform', {[]}, {'N'}, 'DiscreteUniform'; 'hyge', 'hypergeometric', {[], [], []}, {'M', 'K', 'N'}, 'Hypergeometric'; 'logi', 'logistic', {0, 1}, {'mu', 'sigma'}, 'Logistic'};
    end
    if ~ischar(s) && ~isstring(s), error('stats:distribution', 'The name of a distribution is expected.'); end
    s = lower(strrep(char(s), ' ', '')); i = find(strcmp(s, t(:, 1)) | strcmp(s, t(:, 2)), 1);
    if isempty(i) && strcmp(s, 'tlocationscale'), i = []; end
    if isempty(i), i = find(strncmp(s, t(:, 2), max(numel(s), 3)), 1); end
    if isempty(i), error('stats:distribution', 'Unrecognized distribution name: ''%s''.', s); end
    name = t{i, 1}; def = t{i, 3}; np = numel(def); params = t{i, 4}; title = t{i, 5};
end
function p = distargs_(name, p)
    [~, n, def] = distinfo_(name);
    if numel(p) > n, error('MATLAB:TooManyInputs', 'Too many input arguments.'); end
    for k = 1:n
        if numel(p) < k, p{k} = def{k}; if isempty(def{k}), error('stats:distribution', 'Not enough input arguments: the distribution needs %d parameters.', n); end, end
        if ~isnumeric(p{k}) && ~islogical(p{k}) || ~isreal(p{k}), error('stats:distribution', 'The parameters must be real numbers.'); end
        p{k} = double(p{k});
    end
end
function ok = distvalid_(name, p)
    whole = @(v) v == round(v);
    switch name
        case {'norm', 'logn', 'ev', 'logi'}, ok = p{2} > 0 & isfinite(p{1});
        case 'unif', ok = p{1} < p{2};
        case {'gam', 'beta', 'f', 'wbl'}, ok = p{1} > 0 & p{2} > 0;
        case 'bino', ok = p{1} >= 0 & whole(p{1}) & p{2} >= 0 & p{2} <= 1;
        case 'nbin', ok = p{1} > 0 & p{2} > 0 & p{2} <= 1;
        case 'geo', ok = p{1} > 0 & p{1} <= 1;
        case 'poiss', ok = p{1} >= 0;
        case 'unid', ok = p{1} >= 1 & whole(p{1});
        case 'hyge', ok = p{1} >= 0 & p{2} >= 0 & p{2} <= p{1} & p{3} >= 0 & p{3} <= p{1} & whole(p{1}) & whole(p{2}) & whole(p{3});
        otherwise, ok = p{1} > 0;
    end
end
function y = distcall_(what, name, x, p, varargin)
    % Evaluate pdf, cdf or inverse, with NaN for parameters that make no sense.
    if ~isnumeric(x) && ~islogical(x) || ~isreal(x), error('stats:distribution', 'X must be a real array.'); end
    p = distargs_(name, p); x = double(x);
    y = what(name, x, p, varargin{:});
    ok = distvalid_(name, p) & ~isnan(x); if ~all(ok(:)), y = y + 0; ok = ok & true(size(y)); y(~ok) = NaN; end
end
function v = xlogy_(x, y), v = x .* log(y); v(x == 0 & ~isnan(y)) = 0; end
function b = lbinom_(n, k), b = gammaln(n + 1) - gammaln(k + 1) - gammaln(n - k + 1); end
function y = pdf_(name, x, p)
    in = x >= 0; whole = in & x == round(x) & isfinite(x);
    switch name
        case 'norm', y = exp(-0.5 * ((x - p{1}) ./ p{2}) .^ 2) ./ (p{2} * sqrt(2 * pi)); return
        case 'unif', y = (x >= p{1} & x <= p{2}) ./ (p{2} - p{1}); return
        case 't'
            v = p{1}; big = v > 1e8; w = min(v, 1e8);
            g = exp(gammaln((min(w, 200) + 1) / 2) - gammaln(min(w, 200) / 2)); z = w / 2; r = w > 200;
            z = sqrt(z) .* (1 - 1 ./ (8 * z) + 1 ./ (128 * z .^ 2) + 5 ./ (1024 * z .^ 3) - 21 ./ (32768 * z .^ 4)); g(r) = z(r);
            y = g .* exp(-(w + 1) / 2 .* log1p(x .^ 2 ./ w)) ./ sqrt(w * pi);
            z = exp(-x .^ 2 / 2) / sqrt(2 * pi) + 0 * y; big = big & true(size(y)); y(big) = z(big); return
        case 'ev', z = (x - p{1}) ./ p{2}; y = exp(z - exp(z)) ./ p{2}; y(isinf(z)) = 0; return
        case 'logi', z = exp(-abs((x - p{1}) ./ p{2})); y = z ./ (p{2} .* (1 + z) .^ 2); return
        case 'exp', y = exp(-x ./ p{1}) ./ p{1};
        case 'chi2', y = pdf_('gam', x, {p{1} / 2, 2}); return
        case 'gam', z = max(x, 0) ./ p{2}; y = exp(xlogy_(p{1} - 1, z) - z - gammaln(p{1})) ./ p{2}; y(isinf(z) & true(size(y))) = 0;
        case 'beta', in = in & x <= 1; z = min(max(x, 0), 1); y = exp(xlogy_(p{1} - 1, z) + xlogy_(p{2} - 1, 1 - z) - betaln(p{1}, p{2}));
        case 'f'
            z = max(x, 0); r = p{1} ./ p{2}; y = exp(p{1} / 2 .* log(r) + xlogy_(p{1} / 2 - 1, z) - (p{1} + p{2}) / 2 .* log1p(r .* z) - betaln(p{1} / 2, p{2} / 2)); y(isinf(z) & true(size(y))) = 0;
        case 'logn', in = x > 0; z = x; z(~in) = 1; y = exp(-0.5 * ((log(z) - p{1}) ./ p{2}) .^ 2) ./ (z .* p{2} * sqrt(2 * pi));
        case 'wbl', z = max(x, 0) ./ p{1}; y = p{2} ./ p{1} .* exp(xlogy_(p{2} - 1, z) - z .^ p{2});
        case 'rayl', y = x ./ p{1} .^ 2 .* exp(-0.5 * (x ./ p{1}) .^ 2);
        case 'poiss', in = whole; z = x; z(~in) = 0; y = exp(xlogy_(z, p{1}) - p{1} - gammaln(z + 1));
        case 'geo', in = whole; z = x; z(~in) = 0; y = p{1} .* (1 - p{1}) .^ z;
        case 'bino', in = whole & x <= p{1}; z = x .* in; z(isnan(z)) = 0; y = exp(lbinom_(max(p{1}, z), z) + xlogy_(z, p{2}) + xlogy_(p{1} - z, 1 - p{2}));
        case 'nbin', in = whole; z = x; z(~in) = 0; y = exp(gammaln(p{1} + z) - gammaln(z + 1) - gammaln(p{1}) + p{1} .* log(p{2}) + xlogy_(z, 1 - p{2}));
        case 'unid', in = whole & x >= 1 & x <= p{1}; y = in ./ p{1};
        case 'hyge', in = whole & x <= p{2} & x <= p{3} & x >= p{3} - (p{1} - p{2}); z = in .* x; z(isnan(z)) = 0; w = @(n, k) lbinom_(max(n, 0), min(max(k, 0), max(n, 0))); y = exp(w(p{2}, z) + w(p{1} - p{2}, p{3} - z) - w(p{1}, p{3}));
    end
    in = in & true(size(y)); y(~in) = 0;
end
function y = cdf_(name, x, p, up)
    if nargin < 4, up = false; end
    s = 1 - 2 * up; tail = 'lower'; if up, tail = 'upper'; end
    z = max(x, 0); k = floor(z);
    switch name
        case 'norm', y = 0.5 * erfc(-s * (x - p{1}) ./ (p{2} * sqrt(2)));
        case 'unif', y = min(max((x - p{1}) ./ (p{2} - p{1}), 0), 1); if up, y = 1 - y; end
        case 'logi', y = 1 ./ (1 + exp(-s * (x - p{1}) ./ p{2}));
        case 'ev', y = -expm1(-exp((x - p{1}) ./ p{2})); if up, y = exp(-exp((x - p{1}) ./ p{2})); end
        case 'exp', y = expcdf_(z ./ p{1}, up);
        case 'wbl', y = expcdf_((z ./ p{1}) .^ p{2}, up);
        case 'rayl', y = expcdf_((z ./ p{1}) .^ 2 / 2, up);
        case 'logn', y = 0.5 * erfc(-s * (log(z) - p{1}) ./ (p{2} * sqrt(2)));
        case 'gam', y = gammainc(z ./ p{2}, p{1}, tail);
        case 'chi2', y = gammainc(z / 2, p{1} / 2, tail);
        case 't'
            v = min(p{1}, 1e10); q = x .^ 2; r = v ./ (v + q); r(isinf(q) & true(size(r))) = 0;
            h = 0.5 * betainc(r, v / 2, 0.5); c = r > 0.5; w = q ./ (v + q); w(~c) = 0; g = 0.5 * betainc(w, 0.5, v / 2, 'upper'); h(c) = g(c);
            low = (x < 0) ~= up & true(size(h)); y = 1 - h; y(low) = h(low);
        case 'f', w = p{1} .* z; r = w ./ (w + p{2}); r(isinf(z) & true(size(r))) = 1; q = p{2} ./ (w + p{2}); y = betainc(r, p{1} / 2, p{2} / 2, tail); c = r > 0.5; other = 'upper'; if up, other = 'lower'; end, g = betainc(q, p{2} / 2, p{1} / 2, other); y(c) = g(c);
        case 'beta', y = betainc(min(z, 1), p{1}, p{2}, tail);
        case 'poiss', other = 'upper'; if up, other = 'lower'; end, y = gammainc(p{1}, k + 1, other); y = discrete_(y, x, Inf, up);
        case 'bino', other = 'upper'; if up, other = 'lower'; end, m = min(k, p{1} - 1); y = betainc(p{2}, max(m, 0) + 1, max(p{1} - m, 1), other); y = discrete_(y, x, p{1}, up);
        case 'nbin', y = betainc(p{2}, p{1}, k + 1, tail); y = discrete_(y, x, Inf, up);
        case 'geo', y = expcdf_(-(k + 1) .* log1p(-p{1}), up); y = discrete_(y, x, Inf, up);
        case 'unid', y = min(k ./ p{1}, 1); if up, y = 1 - y; end
        case 'hyge'
            if all(cellfun(@isscalar, p)) && distvalid_(name, p)
                c = cumsum(pdf_('hyge', 0:p{3}, p)); if up, c = [fliplr(cumsum(pdf_('hyge', p{3}:-1:1, p))), 0]; end
                y = min(reshape(c(min(floor(max(x, 0)), p{3}) + 1), size(x)), 1); y = discrete_(y, x, p{3}, up); return
            end
            y = zeros(size(x + p{1} + p{2} + p{3})); [M, K, N, k] = deal(p{1} + 0 * y, p{2} + 0 * y, p{3} + 0 * y, floor(x) + 0 * y);
            for i = 1:numel(y), if ~(N(i) >= 0) || isnan(k(i)), continue, end, if up, j = max(k(i) + 1, 0):N(i); else, j = 0:min(k(i), N(i)); end, y(i) = min(sum(pdf_('hyge', j, {M(i), K(i), N(i)})), 1); end
    end
end
function y = expcdf_(z, up), if up, y = exp(-z); else, y = -expm1(-z); end, end
function y = discrete_(y, x, top, up)
    a = x < 0 & true(size(y)); y(a) = up; a = x >= top & true(size(y)); y(a) = ~up;
end
function x = inv_(name, q, p)
    q0 = q; q(q < 0 | q > 1) = NaN;
    switch name
        case 'norm', x = p{1} - sqrt(2) * p{2} .* erfcinv(2 * q);
        case 'unif', x = p{1} + q .* (p{2} - p{1});
        case 'logi', x = p{1} + p{2} .* log(q ./ (1 - q));
        case 'ev', x = p{1} + p{2} .* log(-log1p(-q));
        case 'exp', x = -p{1} .* log1p(-q);
        case 'wbl', x = p{1} .* (-log1p(-q)) .^ (1 ./ p{2});
        case 'rayl', x = p{1} .* sqrt(-2 * log1p(-q));
        case 'logn', x = exp(p{1} - sqrt(2) * p{2} .* erfcinv(2 * q));
        case 'gam', x = p{2} .* gammaincinv(q, p{1});
        case 'chi2', x = 2 * gammaincinv(q, p{1} / 2);
        case 'beta', x = betaincinv(q, p{1}, p{2});
        case 't'
            v = min(p{1}, 1e10) + 0 * q; q = q + 0 * v; h = min(q, 1 - q); r = zeros(size(h));
            a = h < 0.25; w = betaincinv(2 * h(a), v(a) / 2, 0.5); r(a) = sqrt(v(a) .* (1 - w) ./ w);
            a = h >= 0.25; w = betaincinv(1 - 2 * h(a), 0.5, v(a) / 2); r(a) = sqrt(v(a) .* w ./ (1 - w));
            x = r .* sign(q - 0.5); x(isnan(q)) = NaN;
        case 'f', w = betaincinv(q, p{1} / 2, p{2} / 2); u = betaincinv(q, p{2} / 2, p{1} / 2, 'upper'); x = p{2} ./ p{1} .* w ./ u; x(q == 1 & true(size(x))) = Inf;
        case 'geo', x = max(ceil(log1p(-q) ./ log1p(-p{1}) - 1 - 1e-12), 0); x(q == 1 & true(size(x))) = Inf;
        case 'hyge'
            if all(cellfun(@isscalar, p)) && distvalid_(name, p)
                c = cumsum(pdf_('hyge', 0:p{3}, p)); x = 0 * q; for t = c(1:end-1), x = x + (q > t + 1e-14); end, x = min(x, min(p{2}, p{3}));
            else, x = search_(name, q, p); end
        case 'unid', x = max(ceil(q .* p{1} - 1e-12 * p{1}), 1);
        otherwise, x = search_(name, q, p);
    end
end
function x = search_(name, q, p)
    % Smallest integer whose probability reaches q, by bisection
    z = zeros(size(q)); for k = 1:numel(p), z = z + 0 * p{k}; end
    q = q + z; lo = z - 1; hi = z + 1; top = z + Inf;
    if strcmp(name, 'bino'), top = p{1} + z; elseif strcmp(name, 'hyge'), top = min(p{2}, p{3}) + z; end
    top = floor(top); slack = 1e-14; bad = isnan(q); q(bad) = 0; hi = min(hi, top);
    for it = 1:60
        k = cdf_(name, hi, p) < q - slack & hi < top; if ~any(k(:)), break, end
        lo(k) = hi(k); hi(k) = min(4 * hi(k), top(k)); if all(hi(k) > 1e15), break, end
    end
    while true
        k = hi - lo > max(1, eps(hi)) & isfinite(hi); if ~any(k(:)), break, end
        m = floor((lo + hi) / 2); c = cdf_(name, m, p) >= q - slack; hi(c & k) = m(c & k); lo(~c & k) = m(~c & k);
    end
    x = hi; x(q == 1) = top(q == 1); x(bad) = NaN;
end
function varargout = distfit_(varargin), varargout = varargin; end
function p = pdf(name, x, varargin), if isobject(name), p = name.pdf(x); return, end, p = distcall_(@pdf_, distinfo_(name), x, varargin); end
function p = cdf(name, x, varargin)
    if isobject(name), p = name.cdf(x, varargin{:}); return, end
    [varargin, up] = uptail_(varargin); p = distcall_(@cdf_, distinfo_(name), x, varargin, up);
end
function x = icdf(name, p, varargin), if isobject(name), x = name.icdf(p); return, end, x = distcall_(@inv_, distinfo_(name), p, varargin); end
function [a, up] = uptail_(a)
    up = ~isempty(a) && (ischar(a{end}) || isstring(a{end}));
    if up, if ~strcmp(a{end}, 'upper'), error('stats:cdf:tail', 'The tail must be ''upper''.'); end, a(end) = []; end
end
function y = normpdf(x, varargin), y = distcall_(@pdf_, 'norm', x, varargin); end
function y = normcdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'norm', x, a, u); end
function y = norminv(x, varargin), y = distcall_(@inv_, 'norm', x, varargin); end
function y = unifpdf(x, varargin), y = distcall_(@pdf_, 'unif', x, varargin); end
function y = unifcdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'unif', x, a, u); end
function y = unifinv(x, varargin), y = distcall_(@inv_, 'unif', x, varargin); end
function y = exppdf(x, varargin), y = distcall_(@pdf_, 'exp', x, varargin); end
function y = expcdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'exp', x, a, u); end
function y = expinv(x, varargin), y = distcall_(@inv_, 'exp', x, varargin); end
function y = tpdf(x, varargin), y = distcall_(@pdf_, 't', x, varargin); end
function y = tcdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 't', x, a, u); end
function y = tinv(x, varargin), y = distcall_(@inv_, 't', x, varargin); end
function y = chi2pdf(x, varargin), y = distcall_(@pdf_, 'chi2', x, varargin); end
function y = chi2cdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'chi2', x, a, u); end
function y = chi2inv(x, varargin), y = distcall_(@inv_, 'chi2', x, varargin); end
function y = fpdf(x, varargin), y = distcall_(@pdf_, 'f', x, varargin); end
function y = fcdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'f', x, a, u); end
function y = finv(x, varargin), y = distcall_(@inv_, 'f', x, varargin); end
function y = gampdf(x, varargin), y = distcall_(@pdf_, 'gam', x, varargin); end
function y = gamcdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'gam', x, a, u); end
function y = gaminv(x, varargin), y = distcall_(@inv_, 'gam', x, varargin); end
function y = betapdf(x, varargin), y = distcall_(@pdf_, 'beta', x, varargin); end
function y = betacdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'beta', x, a, u); end
function y = betainv(x, varargin), y = distcall_(@inv_, 'beta', x, varargin); end
function y = binopdf(x, varargin), y = distcall_(@pdf_, 'bino', x, varargin); end
function y = binocdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'bino', x, a, u); end
function y = binoinv(x, varargin), y = distcall_(@inv_, 'bino', x, varargin); end
function y = poisspdf(x, varargin), y = distcall_(@pdf_, 'poiss', x, varargin); end
function y = poisscdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'poiss', x, a, u); end
function y = poissinv(x, varargin), y = distcall_(@inv_, 'poiss', x, varargin); end
function y = geopdf(x, varargin), y = distcall_(@pdf_, 'geo', x, varargin); end
function y = geocdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'geo', x, a, u); end
function y = geoinv(x, varargin), y = distcall_(@inv_, 'geo', x, varargin); end
function y = lognpdf(x, varargin), y = distcall_(@pdf_, 'logn', x, varargin); end
function y = logncdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'logn', x, a, u); end
function y = logninv(x, varargin), y = distcall_(@inv_, 'logn', x, varargin); end
function y = wblpdf(x, varargin), y = distcall_(@pdf_, 'wbl', x, varargin); end
function y = wblcdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'wbl', x, a, u); end
function y = wblinv(x, varargin), y = distcall_(@inv_, 'wbl', x, varargin); end
function y = raylpdf(x, varargin), y = distcall_(@pdf_, 'rayl', x, varargin); end
function y = raylcdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'rayl', x, a, u); end
function y = raylinv(x, varargin), y = distcall_(@inv_, 'rayl', x, varargin); end
function y = nbinpdf(x, varargin), y = distcall_(@pdf_, 'nbin', x, varargin); end
function y = nbincdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'nbin', x, a, u); end
function y = nbininv(x, varargin), y = distcall_(@inv_, 'nbin', x, varargin); end
function y = evpdf(x, varargin), y = distcall_(@pdf_, 'ev', x, varargin); end
function y = evcdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'ev', x, a, u); end
function y = evinv(x, varargin), y = distcall_(@inv_, 'ev', x, varargin); end
function y = unidpdf(x, varargin), y = distcall_(@pdf_, 'unid', x, varargin); end
function y = unidcdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'unid', x, a, u); end
function y = unidinv(x, varargin), y = distcall_(@inv_, 'unid', x, varargin); end
function y = hygepdf(x, varargin), y = distcall_(@pdf_, 'hyge', x, varargin); end
function y = hygecdf(x, varargin), [a, u] = uptail_(varargin); y = distcall_(@cdf_, 'hyge', x, a, u); end
function y = hygeinv(x, varargin), y = distcall_(@inv_, 'hyge', x, varargin); end

% --- moments of the distributions ---
function [m, v] = diststat_(name, p)
    p = distargs_(name, p); a = p{1}; if numel(p) > 1, b = p{2}; else, b = 0; end
    m = a + 0 * b; w = m; e = 0 * m; bad = ~distvalid_(name, p) & true(size(m));
    switch name
        case 'norm', v = b .^ 2 + e;
        case 'unif', m = (a + b) / 2; v = (b - a) .^ 2 / 12;
        case 'logi', v = b .^ 2 * pi ^ 2 / 3 + e;
        case 'ev', m = a - 0.577215664901532861 * b; v = b .^ 2 * pi ^ 2 / 6 + e;
        case 'exp', v = a .^ 2;
        case 't', m = e; m(a <= 1) = NaN; v = a ./ (a - 2); v(a <= 2 & a > 1) = Inf; v(a <= 1) = NaN; v(a == Inf) = 1;
        case 'chi2', v = 2 * a;
        case 'f', m = b ./ (b - 2); v = 2 * b .^ 2 .* (a + b - 2) ./ (a .* (b - 2) .^ 2 .* (b - 4)); m((b <= 2) & true(size(m))) = NaN; v((b <= 4) & true(size(v))) = NaN;
        case 'gam', m = a .* b; v = a .* b .^ 2;
        case 'beta', m = a ./ (a + b); v = a .* b ./ ((a + b) .^ 2 .* (a + b + 1));
        case 'bino', m = a .* b; v = m .* (1 - b);
        case 'poiss', v = a;
        case 'geo', m = (1 - a) ./ a; v = m ./ a;
        case 'logn', m = exp(a + b .^ 2 / 2); v = expm1(b .^ 2) .* exp(2 * a + b .^ 2);
        case 'wbl', m = a .* gamma(1 + 1 ./ b); v = a .^ 2 .* gamma(1 + 2 ./ b) - m .^ 2;
        case 'rayl', m = a * sqrt(pi / 2); v = (2 - pi / 2) * a .^ 2;
        case 'nbin', m = a .* (1 - b) ./ b; v = m ./ b;
        case 'unid', m = (a + 1) / 2; v = (a .^ 2 - 1) / 12;
        case 'hyge', n = p{3}; m = n .* b ./ a; v = m .* (1 - b ./ a) .* (a - n) ./ (a - 1);
    end
    if any(bad(:)), m(bad) = NaN; v(bad) = NaN; end
end
function [m, v] = normstat(varargin), [m, v] = diststat_('norm', varargin); end
function [m, v] = unifstat(varargin), [m, v] = diststat_('unif', varargin); end
function [m, v] = expstat(varargin), [m, v] = diststat_('exp', varargin); end
function [m, v] = tstat(varargin), [m, v] = diststat_('t', varargin); end
function [m, v] = chi2stat(varargin), [m, v] = diststat_('chi2', varargin); end
function [m, v] = fstat(varargin), [m, v] = diststat_('f', varargin); end
function [m, v] = gamstat(varargin), [m, v] = diststat_('gam', varargin); end
function [m, v] = betastat(varargin), [m, v] = diststat_('beta', varargin); end
function [m, v] = binostat(varargin), [m, v] = diststat_('bino', varargin); end
function [m, v] = poisstat(varargin), [m, v] = diststat_('poiss', varargin); end
function [m, v] = geostat(varargin), [m, v] = diststat_('geo', varargin); end
function [m, v] = lognstat(varargin), [m, v] = diststat_('logn', varargin); end
function [m, v] = wblstat(varargin), [m, v] = diststat_('wbl', varargin); end
function [m, v] = raylstat(varargin), [m, v] = diststat_('rayl', varargin); end
function [m, v] = nbinstat(varargin), [m, v] = diststat_('nbin', varargin); end
function [m, v] = evstat(varargin), [m, v] = diststat_('ev', varargin); end
function [m, v] = unidstat(varargin), [m, v] = diststat_('unid', varargin); end
function [m, v] = hygestat(varargin), [m, v] = diststat_('hyge', varargin); end

% --- random numbers ---
function r = distrnd_(name, a)
    [~, n] = distinfo_(name);
    p = distargs_(name, a(1:min(n, numel(a)))); dims = a(n+1:end);
    s = 0; for k = 1:n, s = s + p{k}; end
    if isempty(dims), dims = size(s); else
        for k = 1:numel(dims), if ~isnumeric(dims{k}) || any(dims{k}(:) < 0 & dims{k}(:) ~= round(dims{k}(:))), error('stats:rnd:size', 'The size must be given by nonnegative integers.'); end, end
        if isscalar(dims), dims = double(dims{1}); if isscalar(dims), dims = [dims dims]; end, else, dims = double([dims{:}]); end
        if ~isscalar(s) && ~isequal(size(s), dims), error('stats:rnd:size', 'The size information is inconsistent with the parameters.'); end
    end
    if prod(max(dims, 0)) > 1e9, error('MATLAB:array:SizeLimitExceeded', 'The requested array is too large.'); end
    ok = distvalid_(name, p);
    switch name
        case 'norm', r = p{1} + p{2} .* randn(dims);
        case 'logn', r = exp(p{1} + p{2} .* randn(dims));
        case 'gam', r = p{2} .* gamrnd_(p{1}, dims);
        case 'chi2', r = 2 * gamrnd_(p{1} / 2, dims);
        case 'beta', u = gamrnd_(p{1}, dims); r = u ./ (u + gamrnd_(p{2}, dims));
        case 't', r = randn(dims) ./ sqrt(2 * gamrnd_(p{1} / 2, dims) ./ p{1});
        case 'f', r = gamrnd_(p{1} / 2, dims) ./ p{1} ./ (gamrnd_(p{2} / 2, dims) ./ p{2});
        otherwise, q = p; if ~all(ok(:)), for k = 1:n, q{k}(~ok & true(size(q{k}))) = 1; end, end, r = inv_(name, rand(dims), q);
    end
    if ~all(ok(:)), ok = ok & true(size(r)); r(~ok) = NaN; end
end
function r = gamrnd_(a, dims)
    % Marsaglia and Tsang's squeeze method; shapes below one are raised by one and corrected.
    a = a + zeros(dims); big = a > 1e300; a(~(a > 0) | big) = NaN; low = a < 1; b = a + low; d = b - 1 / 3; c = 1 ./ sqrt(9 * d); r = zeros(dims); r(isnan(a)) = NaN; r(big) = Inf;
    k = find(~isnan(a)); k = k(:);
    while ~isempty(k)
        x = randn(size(k)); v = (1 + reshape(c(k), [], 1) .* x) .^ 3; u = rand(size(k)); e = reshape(d(k), [], 1);
        ok = v > 0; w = v; w(~ok) = 1; ok = ok & log(u) < 0.5 * x .^ 2 + e - e .* v + e .* log(w);
        r(k(ok)) = e(ok) .* v(ok); k = k(~ok);
    end
    if any(low(:)), r(low) = r(low) .* rand(sum(low(:)), 1) .^ (1 ./ reshape(a(low), [], 1)); end
end
function r = random(name, varargin)
    if isobject(name), r = name.random(varargin{:}); return, end
    r = distrnd_(distinfo_(name), varargin);
end
function r = normrnd(varargin), r = distrnd_('norm', varargin); end
function r = unifrnd(varargin), r = distrnd_('unif', varargin); end
function r = exprnd(varargin), r = distrnd_('exp', varargin); end
function r = trnd(varargin), r = distrnd_('t', varargin); end
function r = chi2rnd(varargin), r = distrnd_('chi2', varargin); end
function r = frnd(varargin), r = distrnd_('f', varargin); end
function r = gamrnd(varargin), r = distrnd_('gam', varargin); end
function r = randg(a, varargin), if nargin < 1, a = 1; end, r = distrnd_('gam', [{a, 1}, varargin]); end
function r = betarnd(varargin), r = distrnd_('beta', varargin); end
function r = binornd(varargin), r = distrnd_('bino', varargin); end
function r = poissrnd(varargin), r = distrnd_('poiss', varargin); end
function r = geornd(varargin), r = distrnd_('geo', varargin); end
function r = lognrnd(varargin), r = distrnd_('logn', varargin); end
function r = wblrnd(varargin), r = distrnd_('wbl', varargin); end
function r = raylrnd(varargin), r = distrnd_('rayl', varargin); end
function r = nbinrnd(varargin), r = distrnd_('nbin', varargin); end
function r = evrnd(varargin), r = distrnd_('ev', varargin); end
function r = unidrnd(varargin), r = distrnd_('unid', varargin); end
function r = hygernd(varargin), r = distrnd_('hyge', varargin); end
function r = mvnrnd(mu, S, n)
    if isvector(S) && ~isscalar(S) && size(S, 1) == 1 && size(S, 2) == size(mu, 2), S = diag(S); end
    if size(mu, 2) ~= size(S, 1) && size(mu, 1) == size(S, 1), mu = mu.'; end
    d = size(S, 1); if size(S, 2) ~= d || size(mu, 2) ~= d, error('stats:mvnrnd:size', 'MU and SIGMA must have matching sizes.'); end
    if nargin > 2, mu = repmat(mu(1, :), n, 1); end
    [R, p] = chol(S);
    if p > 0
        [V, D] = eig((S + S') / 2); D = diag(D); if min(D) < -1e-10 * max(abs(D)), error('stats:mvnrnd:BadCovariance', 'SIGMA must be a symmetric positive semi-definite matrix.'); end
        R = sqrt(max(D, 0)) .* V';
    end
    r = randn(size(mu, 1), d) * R + mu;
end
function y = mvnpdf(x, mu, S)
    d = size(x, 2);
    if nargin < 2 || isempty(mu), mu = zeros(1, d); end
    if nargin < 3, S = eye(d); end
    if isvector(S) && numel(S) == d && d > 1, S = diag(S); end
    if isvector(x) && size(S, 1) == numel(x) && d == 1 && numel(x) > 1, x = x.'; d = numel(x); mu = mu(:)'; end
    [R, p] = chol(S); if p > 0 || size(S, 1) ~= d, error('stats:mvnpdf:BadMatrixSigma', 'SIGMA must be a square, symmetric, positive definite matrix of matching size.'); end
    y = exp(-0.5 * sum(((x - mu) / R) .^ 2, 2) - sum(log(diag(R))) - d * log(2 * pi) / 2);
end
function y = randsample(p, k, replace, w)
    % randsample(n, k) or randsample(population, k), with optional replacement and weights
    if nargin < 3, replace = false; end
    if isscalar(p) && isnumeric(p) && p > 0, pop = []; n = p; else, pop = p; n = numel(p); end
    if nargin > 3 && ~isempty(w)
        w = double(w(:)); if numel(w) ~= n || any(w < 0) || sum(w) <= 0, error('stats:randsample:weights', 'The weights must be nonnegative, one for each element.'); end
        if replace, i = weighted_(w, k); else
            % Largest keys of exponential races
            if k > sum(w > 0), error('stats:randsample:SampleTooLarge', 'K must be less than or equal to the population size.'); end
            [~, i] = sort(-log(rand(n, 1)) ./ w); i = i(1:k);
        end
    elseif replace, i = randi(n, k, 1);
    else
        if k > n, error('stats:randsample:SampleTooLarge', 'K must be less than or equal to the population size for sampling without replacement.'); end
        i = randperm(n, k)';
    end
    if isempty(pop), y = i; else, y = pop(i); if isrow(pop), y = reshape(y, 1, []); else, y = reshape(y, [], 1); end, end
end
function i = weighted_(w, k)
    c = cumsum(w(:)) / sum(w); c(end) = 1; u = rand(k, 1); i = zeros(k, 1);
    [s, o] = sort(u); j = 1; for m = 1:k, while s(m) > c(j), j = j + 1; end, i(o(m)) = j; end
end
function [y, i] = datasample(x, k, varargin)
    dim = []; replace = true; w = [];
    if ~isempty(varargin) && isnumeric(varargin{1}), dim = varargin{1}; varargin(1) = []; end
    for j = 1:2:numel(varargin) - 1, if strcmpi(varargin{j}, 'Replace'), replace = varargin{j+1}; elseif strcmpi(varargin{j}, 'Weights'), w = varargin{j+1}; end, end
    if isempty(dim), dim = find(size(x) ~= 1, 1); if isempty(dim), dim = 1; end, end
    i = randsample(size(x, dim), k, replace, w); i = reshape(i, 1, []);
    if dim == 1, y = x(i, :); else, y = x(:, i); end
end

% --- fitting distributions ---
function x = sample_col_(x)
    if ~isnumeric(x) && ~islogical(x) || ~isreal(x) || isempty(x), error('stats:data', 'The data must be a nonempty real array.'); end
    x = double(x(:)); x = x(~isnan(x));
    if isempty(x), error('stats:data', 'The data have no values that are not NaN.'); end
end
function [p, ci] = fitparams_(name, x, alpha, nbin)
    % Maximum likelihood estimates with confidence intervals
    n = numel(x); q = [alpha / 2; 1 - alpha / 2]; m = mean(x); ci = [];
    need = @(ok, t) assert(ok, 'stats:fit:data', 'The data must be %s for this distribution.', t);
    switch name
        case 'norm', s = std(x); p = [m, s]; ci = [m + tinv(q, n - 1) * s / sqrt(n), s * sqrt((n - 1) ./ chi2inv(flipud(q), n - 1))]; return
        case 'logn', need(all(x > 0), 'positive'); [p, ci] = fitparams_('norm', log(x), alpha); return
        case 'exp', need(all(x >= 0), 'nonnegative'); p = m; ci = 2 * n * m ./ chi2inv(flipud(q), 2 * n); return
        case 'unif', p = [min(x), max(x)]; w = (p(2) - p(1)) * (alpha ^ (-1 / n) - 1); ci = [p(1) - w, p(2); p(1), p(2) + w]; return
        case 'poiss', need(all(x >= 0 & x == round(x)), 'nonnegative integers'); p = m; s = sum(x); lo = 0; if s > 0, lo = chi2inv(alpha / 2, 2 * s) / 2; end, ci = [lo; chi2inv(1 - alpha / 2, 2 * s + 2) / 2] / n; return
        case 'rayl', p = sqrt(mean(x .^ 2) / 2); ci = p * sqrt(2 * n ./ chi2inv(flipud(q), 2 * n)); return
        case 'geo', p = 1 / (1 + m); s = p * sqrt((1 - p) / n); ci = p + [-1; 1] * norminv(1 - alpha / 2) * s; return
        case 'bino', p = [nbin, sum(x) / (nbin * n)]; [~, c] = binofit(sum(x), nbin * n, alpha); ci = [[nbin; nbin], c(:)]; return
        case 'gam'
            need(all(x > 0), 'positive'); s = log(m) - mean(log(x)); a = (3 - s + sqrt((s - 3) ^ 2 + 24 * s)) / (12 * s);
            for k = 1:50, d = (log(a) - psi(a) - s) / (1 / a - psi(1, a)); a = a - d; if abs(d) < 1e-14 * a, break, end, end
            p = [a, m / a]; pos = [1 1];
        case 'wbl'
            need(all(x > 0), 'positive'); l = log(x); l0 = max(l); w = @(b) exp(b * (l - l0)); g = @(b) sum(w(b) .* l) / sum(w(b)) - 1 / b - mean(l);
            b = 1.2825 / max(std(l), 1e-10); lo = b; while g(lo) > 0, lo = lo / 2; end, hi = b; while g(hi) < 0, hi = hi * 2; end
            if lo < hi, b = fzero(g, [lo hi]); end
            p = [exp(l0) * mean(w(b)) ^ (1 / b), b]; pos = [1 1];
        case 'ev'
            [q2, c2] = fitparams_('wbl', exp(x - max(x)), alpha); p = [log(q2(1)) + max(x), 1 / q2(2)]; ci = [log(c2(:, 1)) + max(x), 1 ./ flipud(c2(:, 2))]; return
        case 'beta'
            need(all(x > 0 & x < 1), 'between 0 and 1'); v = var(x, 1); t = m * (1 - m) / v - 1; p = [m, 1 - m] * t; u = [mean(log(x)), mean(log(1 - x))];
            for k = 1:200
                r = psi(p) - psi(sum(p)) - u; J = diag(psi(1, p)) - psi(1, sum(p)); d = (J \ r')'; h = 1; while any(p - h * d <= 0), h = h / 2; end, p = p - h * d; if max(abs(d) ./ p) < 1e-13, break, end
            end
            pos = [1 1];
        case 'logi', f = @(u) -sum(log(pdf_('logi', x, {u(1), exp(u(2))}))); u = fminsearch(f, [m, log(std(x) * sqrt(3) / pi)], struct('TolX', 1e-9, 'TolFun', 1e-9, 'MaxIter', 2000, 'MaxFunEvals', 4000)); p = [u(1), exp(u(2))]; pos = [0 1];
        case 'nbin'
            need(all(x >= 0 & x == round(x)), 'nonnegative integers'); if var(x) <= m, error('stats:nbinfit:MeanExceedsVariance', 'The sample mean exceeds the sample variance -- use POISSFIT instead.'); end
            f = @(r) sum(psi(r + x)) - n * psi(r) + n * log(r / (r + m)); r = m ^ 2 / (var(x) - m); lo = r; while f(lo) < 0, lo = lo / 2; end, hi = r; while f(hi) > 0 && hi < 1e8, hi = hi * 2; end
            r = fzero(f, [lo hi]); p = [r, r / (r + m)]; pos = [1 1];
        otherwise, error('stats:fitdist', 'Fitting this distribution is not supported.');
    end
    % Intervals from the curvature of the likelihood, on a logarithmic scale for positive parameters
    f = @(p) -sum(log(pdf_(name, x, num2cell(p)))); k = numel(p); H = zeros(k); h = 1e-4 * max(abs(p), 1e-3); I = eye(k);
    for i = 1:k, for j = 1:k, a = I(i, :) .* h; b = I(j, :) .* h; H(i, j) = (f(p + a + b) - f(p + a - b) - f(p - a + b) + f(p - a - b)) / (4 * h(i) * h(j)); end, end
    s = sqrt(diag(inv(H)))'; z = norminv(1 - alpha / 2); ci = zeros(2, k);
    for i = 1:k, if pos(i), ci(:, i) = p(i) * exp([-1; 1] * z * s(i) / p(i)); else, ci(:, i) = p(i) + [-1; 1] * z * s(i); end, end
end
function a = alpha_(a), if isempty(a), a = 0.05; else, a = a{1}; if isempty(a), a = 0.05; end, end, if ~isnumeric(a) || ~isscalar(a) || ~(a > 0 && a < 1), error('stats:alpha', 'ALPHA must be a scalar between 0 and 1.'); end, end
function [m, s, mci, sci] = normfit(x, varargin)
    if ~isvector(x) && ismatrix(x)
        n = size(x, 2); m = zeros(1, n); s = m; mci = zeros(2, n); sci = mci; for k = 1:n, [m(k), s(k), mci(:, k), sci(:, k)] = normfit(x(:, k), varargin{:}); end, return
    end
    [p, ci] = fitparams_('norm', sample_col_(x), alpha_(varargin)); m = p(1); s = p(2); mci = ci(:, 1); sci = ci(:, 2);
end
function [p, ci] = expfit(x, varargin), [p, ci] = fitparams_('exp', sample_col_(x), alpha_(varargin)); end
function [p, ci] = gamfit(x, varargin), [p, ci] = fitparams_('gam', sample_col_(x), alpha_(varargin)); end
function [p, ci] = wblfit(x, varargin), [p, ci] = fitparams_('wbl', sample_col_(x), alpha_(varargin)); end
function [p, ci] = betafit(x, varargin), [p, ci] = fitparams_('beta', sample_col_(x), alpha_(varargin)); end
function [p, ci] = lognfit(x, varargin), [p, ci] = fitparams_('logn', sample_col_(x), alpha_(varargin)); end
function [p, ci] = poissfit(x, varargin), [p, ci] = fitparams_('poiss', sample_col_(x), alpha_(varargin)); end
function [p, ci] = raylfit(x, varargin), [p, ci] = fitparams_('rayl', sample_col_(x), alpha_(varargin)); end
function [p, ci] = evfit(x, varargin), [p, ci] = fitparams_('ev', sample_col_(x), alpha_(varargin)); end
function [p, ci] = nbinfit(x, varargin), [p, ci] = fitparams_('nbin', sample_col_(x), alpha_(varargin)); end
function [a, b, aci, bci] = unifit(x, varargin), [p, ci] = fitparams_('unif', sample_col_(x), alpha_(varargin)); a = p(1); b = p(2); aci = ci(:, 1); bci = ci(:, 2); end
function [p, ci] = binofit(x, n, varargin)
    a = alpha_(varargin); x = double(x(:)); n = double(n(:)); p = x ./ n; n = n + 0 * x; lo = zeros(size(x)); hi = ones(size(x));
    k = x > 0; lo(k) = betainv(a / 2, x(k), n(k) - x(k) + 1); k = x < n; hi(k) = betainv(1 - a / 2, x(k) + 1, n(k) - x(k)); ci = [lo, hi];
end
function [p, ci] = mle(x, varargin)
    x = sample_col_(x); o = struct('distribution', 'normal', 'pdf', [], 'logpdf', [], 'nloglf', [], 'start', [], 'alpha', 0.05, 'ntrials', 1, 'lowerbound', -Inf, 'upperbound', Inf, 'options', []);
    if mod(numel(varargin), 2), o.distribution = varargin{1}; varargin(1) = []; end
    o = testopts_(o, varargin);
    if isempty(o.pdf) && isempty(o.logpdf) && isempty(o.nloglf)
        name = distinfo_(o.distribution); [p, ci] = fitparams_(name, x, o.alpha, o.ntrials);
        if strcmp(name, 'norm') || strcmp(name, 'logn'), y = x; if strcmp(name, 'logn'), y = log(x); end, p(2) = std(y, 1); end
        return
    end
    if isempty(o.start), error('stats:mle:StartRequired', 'The ''Start'' parameter is needed for a custom distribution.'); end
    if ~isempty(o.pdf), f = @(q) -sum(log(max(call_(o.pdf, x, q), realmin))); elseif ~isempty(o.logpdf), f = @(q) -sum(call_(o.logpdf, x, q)); else, f = @(q) call3_(o.nloglf, x, q); end
    in = @(q) all(q(:)' >= o.lowerbound(:)' & q(:)' <= o.upperbound(:)'); g = @(q) guard_(f, in, q); s = struct('TolX', 1e-9, 'TolFun', 1e-9, 'MaxIter', 5000, 'MaxFunEvals', 10000, 'Display', 'off');
    p = reshape(double(o.start), 1, []); for k = 1:3, p = fminsearch(g, p, s); end
    if nargout > 1
        k = numel(p); H = zeros(k); h = 1e-4 * max(abs(p), 1e-3); I = eye(k);
        for i = 1:k, for j = 1:k, a = I(i, :) .* h; b = I(j, :) .* h; H(i, j) = (f(p + a + b) - f(p + a - b) - f(p - a + b) + f(p - a - b)) / (4 * h(i) * h(j)); end, end
        ci = p + [-1; 1] * norminv(1 - o.alpha / 2) * sqrt(diag(inv(H)))';
    end
end
function y = call_(f, x, p), p = num2cell(p); y = f(x, p{:}); end
function y = call3_(f, x, p), y = f(p, x, false(size(x)), ones(size(x))); end
function y = guard_(f, in, q), if in(q), y = f(q); if ~isreal(y) || isnan(y), y = Inf; end, else, y = Inf; end, end
function d = makedist(name, varargin)
    if nargin < 1, d = {'Beta'; 'Binomial'; 'Exponential'; 'ExtremeValue'; 'Gamma'; 'Logistic'; 'Lognormal'; 'NegativeBinomial'; 'Normal'; 'Poisson'; 'Rayleigh'; 'Uniform'; 'Weibull'}; return, end
    [kind, n, ~, names, title] = distinfo_(name);
    start = struct('norm', {{0, 1}}, 'unif', {{0, 1}}, 'exp', {{1}}, 't', {{5}}, 'chi2', {{1}}, 'f', {{1, 1}}, 'gam', {{1, 1}}, 'beta', {{1, 1}}, 'bino', {{1, 0.5}}, 'poiss', {{1}}, 'geo', {{0.5}}, 'logn', {{0, 1}}, 'wbl', {{1, 1}}, 'rayl', {{1}}, 'nbin', {{1, 0.5}}, 'ev', {{0, 1}}, 'unid', {{1}}, 'hyge', {{1, 1, 1}}, 'logi', {{0, 1}});
    v = start.(kind);
    if ~isempty(varargin) && isnumeric(varargin{1}), v(1:numel(varargin)) = varargin; varargin = {}; end
    for k = 1:2:numel(varargin) - 1
        i = find(strcmpi(names, varargin{k}) | strncmpi(names, varargin{k}, numel(varargin{k})), 1); if isempty(i), error('stats:makedist:parameter', 'Unknown parameter ''%s''.', char(varargin{k})); end
        v{i} = double(varargin{k+1});
    end
    if numel(v) ~= n || ~all(cellfun(@isscalar, v)) || ~distvalid_(kind, v), error('stats:makedist:parameter', 'The parameters are not valid for this distribution.'); end
    d = ProbDist(kind, title, names, v);
end
function [d, varargout] = fitdist(x, name, varargin)
    x = sample_col_(x); [kind, ~, ~, names, title] = distinfo_(name); o = testopts_(struct('alpha', 0.05, 'ntrials', max(1, max(x))), varargin);
    [p, ci] = fitparams_(kind, x, o.alpha, o.ntrials); d = ProbDist(kind, title, names, num2cell(p)); d.InputData = struct('data', x); d.ci = ci;
end

% --- descriptive statistics ---
function [x, d] = dim_(x, d)
    if ~isnumeric(x) && ~islogical(x), error('stats:data', 'The data must be numeric.'); end
    x = double(x); if nargin < 2 || isempty(d), d = find(size(x) ~= 1, 1); if isempty(d), d = 1; end, end
end
function s = skewness(x, flag, dim)
    if nargin < 2 || isempty(flag), flag = 1; end
    if nargin < 3, dim = []; end
    [x, dim] = dim_(x, dim); n = sum(~isnan(x), dim); d = x - mean(x, dim, 'omitnan');
    s = mean(d .^ 3, dim, 'omitnan') ./ mean(d .^ 2, dim, 'omitnan') .^ 1.5;
    if flag == 0, s = s .* sqrt((n - 1) ./ n) .* n ./ (n - 2); end
end
function k = kurtosis(x, flag, dim)
    if nargin < 2 || isempty(flag), flag = 1; end
    if nargin < 3, dim = []; end
    [x, dim] = dim_(x, dim); n = sum(~isnan(x), dim); d = x - mean(x, dim, 'omitnan');
    k = mean(d .^ 4, dim, 'omitnan') ./ mean(d .^ 2, dim, 'omitnan') .^ 2;
    if flag == 0, k = ((n + 1) .* k - 3 * (n - 1)) .* (n - 1) ./ ((n - 2) .* (n - 3)) + 3; end
end
function m = moment(x, k, dim)
    if nargin < 3, dim = []; end
    [x, dim] = dim_(x, dim); m = mean((x - mean(x, dim)) .^ k, dim);
end
function r = iqr(x, dim)
    if nargin < 2, dim = []; end
    [x, dim] = dim_(x, dim); r = quantile(x, 0.75, dim) - quantile(x, 0.25, dim);
end
function y = mad(x, flag, dim)
    if nargin < 2 || isempty(flag), flag = 0; end
    if nargin < 3, dim = []; end
    [x, dim] = dim_(x, dim);
    if flag, y = median(abs(x - median(x, dim, 'omitnan')), dim, 'omitnan'); else, y = mean(abs(x - mean(x, dim, 'omitnan')), dim, 'omitnan'); end
end
function m = geomean(x, dim)
    if nargin < 2, dim = []; end
    [x, dim] = dim_(x, dim); if any(x(:) < 0), error('stats:geomean:BadData', 'The data must all be non-negative numbers.'); end
    m = exp(mean(log(x), dim));
end
function m = harmmean(x, dim)
    if nargin < 2, dim = []; end
    [x, dim] = dim_(x, dim); m = 1 ./ mean(1 ./ x, dim);
end
function m = trimmean(x, p, flag, dim)
    if nargin < 3 || isempty(flag), flag = 'round'; end
    if nargin < 4, dim = []; end
    if ~isscalar(p) || ~(p >= 0 && p < 100), error('stats:trimmean:InvalidPercent', 'PERCENT must be a scalar between 0 and 100.'); end
    [x, dim] = dim_(x, dim); if dim == 2 && ismatrix(x), m = trimmean(x.', p, flag, 1).'; return, elseif dim > 2, error('stats:trimmean:dim', 'DIM must be 1 or 2.'); end
    m = zeros(1, size(x, 2));
    for j = 1:size(x, 2)
        v = sort(x(~isnan(x(:, j)), j)); n = numel(v); k = n * p / 200;
        if strcmp(flag, 'floor'), k = floor(k); elseif ~strcmp(flag, 'weighted'), k = round(k - eps(k + 1)); end
        if strcmp(flag, 'weighted') && n > 0, w = ones(n, 1); f = floor(k); w([1:f, n-f+1:n]) = 0; if n - 2 * f > 0, w([f+1, n-f]) = 1 - (k - f); end, m(j) = sum(w .* v) / sum(w); else, m(j) = mean(v(k+1:n-k)); end
    end
end
function y = nanmax(varargin), y = max(varargin{:}); end
function y = nanmin(varargin), y = min(varargin{:}); end
function y = nansum(x, varargin), y = sum(x, varargin{:}, 'omitnan'); end
function y = nanmean(x, varargin), y = mean(x, varargin{:}, 'omitnan'); end
function y = nanmedian(x, varargin), y = median(x, varargin{:}, 'omitnan'); end
function y = nanstd(x, varargin), y = std(x, varargin{:}, 'omitnan'); end
function y = nanvar(x, varargin), y = var(x, varargin{:}, 'omitnan'); end
function [z, m, s] = zscore(x, flag, dim)
    if nargin < 2 || isempty(flag), flag = 0; end
    if nargin < 3, dim = []; end
    [x, dim] = dim_(x, dim); m = mean(x, dim); s = std(x, flag, dim); t = s; t(t == 0) = 1; z = (x - m) ./ t;
end
function [y, c, s] = normalize(x, varargin)
    dim = []; if ~isempty(varargin) && isnumeric(varargin{1}), dim = varargin{1}; varargin(1) = []; end
    [x, dim] = dim_(x, dim); way = 'zscore'; kind = []; c = []; s = [];
    if ~isempty(varargin), way = lower(char(varargin{1})); if numel(varargin) > 1, kind = varargin{2}; end, end
    switch way
        case 'zscore', if strcmp(kind, 'robust'), c = median(x, dim); s = median(abs(x - c), dim); else, c = mean(x, dim, 'omitnan'); s = std(x, 0, dim, 'omitnan'); end
        case 'range', if isempty(kind), kind = [0 1]; end, a = min(x, [], dim); w = (max(x, [], dim) - a) / (kind(2) - kind(1)); c = a - kind(1) * w; s = w;
        case 'norm', if isempty(kind), kind = 2; end, c = 0; if isinf(kind), s = max(abs(x), [], dim); else, s = sum(abs(x) .^ kind, dim) .^ (1 / kind); end
        case 'scale', c = 0; if isempty(kind) || strcmp(kind, 'std'), s = std(x, 0, dim, 'omitnan'); elseif isnumeric(kind), s = kind; elseif strcmp(kind, 'mad'), s = median(abs(x - median(x, dim)), dim); elseif strcmp(kind, 'iqr'), s = iqr(x, dim); else, s = x(1, :); end
        case 'center', s = 1; if isempty(kind) || strcmp(kind, 'mean'), c = mean(x, dim, 'omitnan'); elseif isnumeric(kind), c = kind; else, c = median(x, dim); end
        case 'medianiqr', c = median(x, dim); s = iqr(x, dim);
        otherwise, error('MATLAB:normalize:method', 'Unknown method ''%s''.', way);
    end
    t = s; t(t == 0) = 1; y = (x - c) ./ t;
end
function r = tiedrank(x)
    if ~isvector(x), r = x; for k = 1:size(x, 2), r(:, k) = tiedrank(x(:, k)); end, return, end
    [s, i] = sort(x(:)); n = sum(~isnan(s)); r = nan(size(x)); a = 1;
    while a <= n, b = a; while b < n && s(b + 1) == s(a), b = b + 1; end, r(i(a:b)) = (a + b) / 2; a = b + 1; end
end
function [R, P] = corrcoef(x, y, varargin)
    if nargin > 1 && isnumeric(y), x = [x(:), y(:)]; end
    R = corrcoef_(double(x)); if isvector(x), R = 1; end
    if nargout > 1, P = corrp_(R, size(x, 1)); P(1:size(P, 1)+1:end) = 1; end
end
function p = corrp_(r, n), t = r .* sqrt((n - 2) ./ max(1 - r .^ 2, 0)); p = 2 * tcdf(-abs(t), max(n - 2, 1)); if n < 3, p(:) = NaN; end, end
function [r, p] = corr(x, y, varargin)
    if nargin < 2, y = x; elseif ischar(y) || isstring(y), varargin = [{y}, varargin]; y = x; end
    o = testopts_(struct('type', 'Pearson', 'rows', 'all', 'tail', 'both'), varargin); x = double(x); y = double(y);
    if isrow(x) && isrow(y) && ~isscalar(x), error('stats:corr:rows', 'X and Y must be columns of observations.'); end
    if size(x, 1) ~= size(y, 1), error('stats:corr:InputSizeMismatch', 'X and Y must have the same number of rows.'); end
    if ~strcmp(o.rows, 'all'), k = ~any(isnan([x, y]), 2); x = x(k, :); y = y(k, :); end
    n = size(x, 1);
    if strncmpi(o.type, 'k', 1)
        r = zeros(size(x, 2), size(y, 2)); p = r;
        for i = 1:size(x, 2), for j = 1:size(y, 2), [r(i, j), p(i, j)] = kendall_(x(:, i), y(:, j)); end, end
        return
    end
    if strncmpi(o.type, 's', 1), x = tiedrank(x); y = tiedrank(y); end
    x = x - mean(x, 1); y = y - mean(y, 1); r = (x' * y) ./ (sqrt(sum(x .^ 2, 1))' * sqrt(sum(y .^ 2, 1))); r = min(max(r, -1), 1);
    p = corrp_(r, n);
end
function [t, p] = kendall_(x, y)
    n = numel(x); s = 0; for k = 1:n-1, s = s + sum(sign(x(k+1:n) - x(k)) .* sign(y(k+1:n) - y(k))); end
    a = tiecount_(x); b = tiecount_(y); n0 = n * (n - 1) / 2; f = @(t) sum(t .* (t - 1)) / 2; t = s / sqrt((n0 - f(a)) * (n0 - f(b)));
    if n < 50 && f(a) == 0 && f(b) == 0
        % Exact: the number of permutations with a given number of inversions
        c = 1; for k = 2:n, c = conv(c, ones(1, k)) / k; end
        m = (n0 - abs(s)) / 2; p = min(1, 2 * sum(c(1:floor(m) + 1)));
    else
        v = (n * (n - 1) * (2 * n + 5) - sum(a .* (a - 1) .* (2 * a + 5)) - sum(b .* (b - 1) .* (2 * b + 5))) / 18 + sum(a .* (a - 1)) * sum(b .* (b - 1)) / (2 * n * (n - 1)) + sum(a .* (a - 1) .* (a - 2)) * sum(b .* (b - 1) .* (b - 2)) / (9 * n * (n - 1) * (n - 2));
        p = min(1, erfc(max(abs(s) - 1, 0) / sqrt(2 * v)));
    end
end
function c = tiecount_(x), x = sort(x(:)); c = diff([0; find(diff(x) ~= 0); numel(x)]); end
function [f, x, lo, up] = ecdf(y, varargin)
    o = testopts_(struct('function', 'cdf', 'alpha', 0.05, 'bounds', 'off'), varargin); y = sample_col_(y); n = numel(y);
    s = sort(y); k = [find(diff(s) ~= 0); n]; x = [s(1); s(k)]; f = [0; k / n]; h = norminv(1 - o.alpha / 2) * sqrt(f .* (1 - f) / n); lo = max(f - h, 0); up = min(f + h, 1); lo([1 end]) = NaN; up([1 end]) = NaN;
    if strcmp(o.function, 'survivor'), f = 1 - f; [lo, up] = deal(1 - up, 1 - lo); elseif strncmp(o.function, 'cumulative', 3), f = -log(1 - f); end
    if nargout == 0, stairs(x, f); xlabel('x'); ylabel('F(x)'); clear f x lo up, end
end
function varargout = cdfplot(x)
    [f, v] = ecdf(x); h = stairs(v, f); grid on; xlabel('x'); ylabel('F(x)'); title('Empirical CDF');
    if nargout > 0, varargout = {h, struct('min', min(x(:)), 'max', max(x(:)), 'mean', mean(x(:)), 'median', median(x(:)), 'std', std(x(:)))}; end
end
function [f, xi, bw] = ksdensity(x, varargin)
    x = sample_col_(x); n = numel(x); xi = []; if ~isempty(varargin) && isnumeric(varargin{1}), xi = varargin{1}; varargin(1) = []; end
    o = testopts_(struct('bandwidth', [], 'width', [], 'npoints', 100, 'numpoints', [], 'function', 'pdf', 'kernel', 'normal', 'support', 'unbounded', 'weights', []), varargin);
    w = ones(n, 1) / n; if ~isempty(o.weights), w = o.weights(:) / sum(o.weights); end
    lo = -Inf; hi = Inf; if isnumeric(o.support), lo = o.support(1); hi = o.support(2); elseif strcmp(o.support, 'positive'), lo = 0; end
    if any(x <= lo | x >= hi), error('stats:ksdensity:support', 'The data must lie inside the support.'); end
    go = @(v) v; back = @(v) v; slope = @(v) ones(size(v));
    if isfinite(lo) && isfinite(hi), go = @(v) log((v - lo) ./ (hi - v)); back = @(u) (lo + hi * exp(u)) ./ (1 + exp(u)); slope = @(v) (hi - lo) ./ ((v - lo) .* (hi - v)); elseif isfinite(lo), go = @(v) log(v - lo); back = @(u) lo + exp(u); slope = @(v) 1 ./ (v - lo); end
    y = go(x); bw = o.bandwidth; if isempty(bw), bw = o.width; end
    if isempty(bw)
        s = median(abs(y - median(y))) / 0.6745; if s <= 0, s = max(y) - min(y); end
        if s > 0, bw = s * (4 / (3 * n)) ^ 0.2; else, bw = 1; end
    end
    m = o.npoints; if ~isempty(o.numpoints), m = o.numpoints; end
    r = 3; if isempty(xi), xi = back(linspace(min(y) - r * bw, max(y) + r * bw, m)); if strcmp(o.function, 'icdf'), xi = linspace(0.01, 0.99, m); end, end
    [K, C] = kernel_(o.kernel); f = zeros(size(xi));
    dens = @(v) arrayfun(@(q) sum(w .* K((go(q) - y) / bw)) / bw * slope(q), v); cum = @(v) arrayfun(@(q) sum(w .* C((go(q) - y) / bw)), v);
    in = xi > lo & xi < hi;
    switch o.function
        case 'pdf', f(in) = dens(xi(in));
        case 'cdf', f(in) = cum(xi(in)); f(xi >= hi) = 1;
        case 'survivor', f(in) = 1 - cum(xi(in)); f(xi <= lo) = 1;
        case 'icdf', a = min(y) - 10 * bw; b = max(y) + 10 * bw; for k = 1:numel(xi), f(k) = back(fzero(@(u) cum(back(u)) - xi(k), [a b])); end
        otherwise, error('stats:ksdensity:function', 'Unknown function ''%s''.', o.function);
    end
    if nargout == 0, plot(xi, f); clear f xi bw, end
end
function [K, C] = kernel_(name)
    switch lower(char(name))
        case {'normal', 'gaussian'}, K = @(z) exp(-z .^ 2 / 2) / sqrt(2 * pi); C = @(z) 0.5 * erfc(-z / sqrt(2));
        case 'box', s = sqrt(3); K = @(z) (abs(z) <= s) / (2 * s); C = @(z) min(max((z + s) / (2 * s), 0), 1);
        case 'triangle', s = sqrt(6); K = @(z) max(1 - abs(z / s), 0) / s; C = @(z) 0.5 + sign(z) .* (min(abs(z / s), 1) - min(abs(z / s), 1) .^ 2 / 2);
        case 'epanechnikov', s = sqrt(5); K = @(z) 0.75 / s * max(1 - (z / s) .^ 2, 0); C = @(z) 0.5 + 0.25 * (3 * min(max(z / s, -1), 1) - min(max(z / s, -1), 1) .^ 3);
        otherwise, error('stats:ksdensity:kernel', 'Unknown kernel ''%s''.', char(name));
    end
end
function [g, names, levels] = grp2idx(s)
    if iscell(s) || isstring(s), [u, ~, g] = unique(cellstr(s(:)), 'stable'); names = u(:); levels = names; g = g(:); g(strcmp(cellstr(s(:)), '')) = NaN;
    elseif ischar(s), [g, names, levels] = grp2idx(cellstr(s));
    elseif isobject(s), [g, names, levels] = grp2idx(cellstr(s));
    else, v = double(s(:)); u = unique(v(~isnan(v))); g = nan(size(v)); for k = 1:numel(u), g(v == u(k)) = k; end, names = arrayfun(@(q) num2str(q), u(:), 'UniformOutput', false); levels = u(:); end
end
function [g, names] = groups_(s, n)
    % Group numbers and names of one grouping variable or of a cell array of several
    if iscell(s) && ~iscellstr(s)
        g = zeros(n, 1); k = numel(s); P = zeros(n, k); L = cell(1, k); for j = 1:k, [P(:, j), L{j}] = grp2idx(s{j}); end
        [u, ~, g] = unique(P, 'rows'); names = cell(size(u, 1), k); for i = 1:size(u, 1), for j = 1:k, names{i, j} = L{j}{u(i, j)}; end, end
    else, [g, names] = grp2idx(s); end
    if numel(g) ~= n, error('stats:groups:InputSizeMismatch', 'The grouping variable must have one element for each observation.'); end
end
function t = tabulate(x)
    if iscell(x) || isstring(x) || ischar(x)
        [g, names] = grp2idx(x); n = accumarray(g(~isnan(g)), 1); t = [names, num2cell(n), num2cell(100 * n / sum(n))];
        if nargout == 0, fprintf('  Value    Count   Percent\n'); for k = 1:numel(n), fprintf('%7s  %7d  %7.2f%%\n', names{k}, n(k), 100 * n(k) / sum(n)); end, clear t, end
        return
    end
    x = sample_col_(x); u = unique(x); if all(x > 0 & x == round(x)) && max(x) < 1e6, u = (1:max(x))'; end
    n = zeros(size(u)); for k = 1:numel(u), n(k) = sum(x == u(k)); end, t = [u, n, 100 * n / sum(n)];
    if nargout == 0, fprintf('  Value    Count   Percent\n'); fprintf('%7g  %7d  %7.2f%%\n', t'); clear t, end
end
function [t, chi2, p, labels] = crosstab(a, b)
    if nargin < 2, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    [i, la] = grp2idx(a); [j, lb] = grp2idx(b); if numel(i) ~= numel(j), error('stats:crosstab:InputSizeMismatch', 'The variables must have the same number of elements.'); end
    k = ~isnan(i) & ~isnan(j); t = accumarray([i(k), j(k)], 1, [numel(la), numel(lb)]);
    e = sum(t, 2) * sum(t, 1) / sum(t(:)); d = (t - e) .^ 2 ./ e; chi2 = sum(d(e > 0)); p = chi2cdf(chi2, max((numel(la) - 1) * (numel(lb) - 1), 1), 'upper');
    labels = cell(max(numel(la), numel(lb)), 2); labels(1:numel(la), 1) = la; labels(1:numel(lb), 2) = lb;
end
function varargout = grpstats(x, g, what)
    if isrow(x), x = x.'; end
    if nargin < 2 || isempty(g), g = ones(size(x, 1), 1); end
    if nargin < 3, what = 'mean'; if nargout > 1, what = {'mean', 'sem', 'numel'}; end, end
    if ~iscell(what), what = {what}; end
    [i, names] = groups_(g, size(x, 1)); m = size(names, 1);
    for k = 1:numel(what)
        r = []; f = what{k};
        for j = 1:m
            v = x(i == j, :); 
            if isa(f, 'function_handle'), q = f(v); else
                switch f
                    case 'mean', q = mean(v, 1, 'omitnan'); case 'median', q = median(v, 1, 'omitnan'); case 'std', q = std(v, 0, 1, 'omitnan'); case 'var', q = var(v, 0, 1, 'omitnan'); case 'min', q = min(v, [], 1); case 'max', q = max(v, [], 1); case 'range', q = max(v, [], 1) - min(v, [], 1);
                    case 'sem', q = std(v, 0, 1, 'omitnan') ./ sqrt(sum(~isnan(v), 1)); case {'numel', 'count'}, q = sum(~isnan(v), 1); case 'gname', q = []; case 'sum', q = sum(v, 1, 'omitnan');
                    otherwise, error('stats:grpstats:statistic', 'Unknown statistic ''%s''.', f);
                end
            end
            r(j, :) = q;
        end
        if ischar(f) && strcmp(f, 'gname'), r = names; end
        varargout{k} = r;
    end
end
function [d, names] = dummyvar(g), [i, names] = grp2idx(g); d = double(i == 1:numel(names)); end

% --- moving windows, outliers and smoothing ---
function y = smooth(y, varargin)
    % Moving average (default), lowess, loess, sgolay and their robust forms over a span
    x = []; if numel(varargin) > 0 && isnumeric(varargin{1}) && numel(varargin{1}) == numel(y) && numel(y) > 1, x = y(:); y = varargin{1}; varargin(1) = []; end
    span = 5; way = 'moving'; deg = 2; for k = 1:numel(varargin), v = varargin{k}; if ischar(v) || isstring(v), way = lower(char(v)); elseif k > 1 && ~isempty(varargin{k-1}) && strcmp(way, 'sgolay'), deg = v; elseif ~isempty(v), span = v; end, end
    y = double(y(:)); n = numel(y); if isempty(x), x = (1:n)'; end
    if span < 1, span = ceil(span * n); end
    span = min(floor(span), n);
    switch way
        case 'moving'
            span = span - 1 + mod(span, 2); h = (span - 1) / 2; z = y; c = [0; cumsum(y)]; for k = 1:n, m = min([h, k - 1, n - k]); z(k) = (c(k + m + 1) - c(k - m)) / (2 * m + 1); end, y = z;
        case {'lowess', 'loess', 'rlowess', 'rloess'}, y = loess_(x, y, span, 1 + any(way == 'e' & 0) + any(strcmp(way, {'loess', 'rloess'})), way(1) == 'r');
        case 'sgolay', span = span - 1 + mod(span, 2); y = sgolayfilt(y, min(deg, span - 1), span);
        otherwise, error('curvefit:smooth:method', 'Unknown method ''%s''.', way);
    end
end
function z = loess_(x, y, span, deg, robust)
    n = numel(y); z = y; w = ones(n, 1); span = max(min(span, n), deg + 1);
    for pass = 1:1 + 5 * robust
        for k = 1:n
            d = abs(x - x(k)); s = sort(d); h = s(span); if h == 0, h = 1; end
            v = max(1 - (d / h) .^ 3, 0) .^ 3; if span == n, v = max(1 - (d / (h * (1 + 1e-9))) .^ 3, 0) .^ 3; end
            v = v .* w; i = v > 0; if sum(i) < 1, continue, end
            A = ((x(i) - x(k)) / h) .^ (0:min(deg, sum(i) - 1)); q = sqrt(v(i)); b = (q .* A) \ (q .* y(i)); z(k) = b(1);
        end
        if robust, r = abs(y - z); m = 6 * median(r); if m <= eps(max(abs(y))), break, end, w = max(1 - (r / m) .^ 2, 0) .^ 2; end
    end
end
function [y, win] = smoothdata(x, varargin)
    dim = []; if ~isempty(varargin) && isnumeric(varargin{1}), dim = varargin{1}; varargin(1) = []; end
    way = 'movmean'; win = []; if ~isempty(varargin), way = lower(char(varargin{1})); varargin(1) = []; end
    if ~isempty(varargin) && isnumeric(varargin{1}), win = double(varargin{1}); varargin(1) = []; end
    deg = 2; factor = 0.25; t = []; for k = 1:2:numel(varargin) - 1, switch lower(char(varargin{k})), case 'degree', deg = varargin{k+1}; case 'smoothingfactor', factor = varargin{k+1}; case 'samplepoints', t = varargin{k+1}; end, end
    [x, dim] = dim_(x, dim); if dim == 2, y = smoothdata_(x.', way, win, deg, factor, t).'; else, y = smoothdata_(x, way, win, deg, factor, t); end
end
function y = smoothdata_(x, way, win, deg, factor, t)
    n = size(x, 1); y = x; if n < 2, return, end
    if isempty(win), win = max(min(n, 2 * round((4 * factor + 0) * n / 8) + 1), 3); win = min(win, max(n, 1)); if any(strcmp(way, {'gaussian', 'movmean', 'movmedian'})), win = autowindow_(x, factor); end, end
    for j = 1:size(x, 2)
        v = x(:, j);
        switch way
            case 'movmean', v = movmean(v, win, 'omitnan'); case 'movmedian', v = movmedian(v, win, 'omitnan');
            case 'gaussian'
                % The window spans five standard deviations.
                if isscalar(win), h = (win - 1) / 2; b = floor(win / 2); f = b; if mod(win, 2) == 0, f = b - 1; end, else, b = win(1); f = win(2); h = (b + f) / 2; end
                s = (2 * h + 1) / 5; k = (-b:f)'; g = exp(-k .^ 2 / (2 * s ^ 2)); ok = ~isnan(v); u = v; u(~ok) = 0; m = @(q) sub_(conv(q, flipud(g)), f + (1:n)); v = m(u) ./ m(double(ok));
            case {'lowess', 'loess', 'rlowess', 'rloess'}, s = win; if ~isscalar(s), s = sum(s) + 1; end, if isempty(t), q = (1:n)'; else, q = double(t(:)); end, v = loess_(q, v, s, 1 + ~isempty(strfind(way, 'loess')), way(1) == 'r');
            case 'sgolay', s = win; if ~isscalar(s), s = sum(s) + 1; end, s = min(s - 1 + mod(s, 2), n - 1 + mod(n, 2)); v = sgolayfilt(v, min(deg, s - 1), s);
            otherwise, error('MATLAB:smoothdata:method', 'Unknown smoothing method ''%s''.', way);
        end
        y(:, j) = v;
    end
end
function v = sub_(v, i), v = v(i); end
function w = autowindow_(x, factor)
    % Choose the window that keeps a given share of the energy, as a spread of the spectrum.
    n = size(x, 1); d = x - mean(x, 1, 'omitnan'); d(isnan(d)) = 0; w = 3; best = max(round(n / 10), 3);
    e = sum(d(:) .^ 2); if e == 0, w = best; return, end
    c = [zeros(1, size(d, 2)); cumsum(d, 1)];
    for w = unique(round(logspace(log10(min(3, n)), log10(max(n / 2, 3)), 25)))
        h = floor(w / 2); a = max((1:n)' - h, 1); b = min((1:n)' + h, n); m = (c(b + 1, :) - c(a, :)) ./ (b - a + 1); if sum((d(:) - m(:)) .^ 2) > factor * e, break, end
    end
    w = max(w, 2);
end
function [t, lo, hi, c] = isoutlier(x, varargin)
    dim = []; way = 'median'; win = []; factor = []; k = 1;
    if ~isempty(varargin) && (ischar(varargin{1}) || isstring(varargin{1})) && any(strcmpi(varargin{1}, {'median', 'mean', 'quartiles', 'grubbs', 'gesd', 'movmedian', 'movmean', 'percentiles'}))
        way = lower(char(varargin{1})); k = 2; if any(strcmp(way, {'movmedian', 'movmean', 'percentiles'})), win = varargin{2}; k = 3; end
    end
    varargin = varargin(k:end); if ~isempty(varargin) && isnumeric(varargin{1}), dim = varargin{1}; varargin(1) = []; end
    for k = 1:2:numel(varargin) - 1, if strcmpi(varargin{k}, 'ThresholdFactor'), factor = varargin{k+1}; end, end
    [x, dim] = dim_(x, dim); K = 1 / (sqrt(2) * erfcinv(0.5));
    if isempty(factor), if strcmp(way, 'quartiles'), factor = 1.5; elseif strcmp(way, 'grubbs'), factor = 0.05; else, factor = 3; end, end
    switch way
        case 'median', c = median(x, dim, 'omitnan'); s = K * median(abs(x - c), dim, 'omitnan') * factor; lo = c - s; hi = c + s;
        case 'mean', c = mean(x, dim, 'omitnan'); s = std(x, 0, dim, 'omitnan') * factor; lo = c - s; hi = c + s;
        case 'quartiles', a = quantile(x, 0.25, dim); b = quantile(x, 0.75, dim); c = (a + b) / 2; lo = a - factor * (b - a); hi = b + factor * (b - a);
        case 'percentiles', lo = prctile(x, win(1), dim); hi = prctile(x, win(2), dim); c = (lo + hi) / 2;
        case 'movmedian', c = movmedian(x, win, dim, 'omitnan'); s = K * movmad(x, win, dim, 'omitnan') * factor; lo = c - s; hi = c + s;
        case 'movmean', c = movmean(x, win, dim, 'omitnan'); s = movstd(x, win, 0, dim, 'omitnan') * factor; lo = c - s; hi = c + s;
        otherwise
            % Grubbs' test, one point at a time
            if dim == 2 && ismatrix(x), [t, lo, hi, c] = isoutlier(x.', way, 'ThresholdFactor', factor); t = t.'; lo = lo.'; hi = hi.'; c = c.'; return, end
            t = false(size(x)); lo = zeros(1, size(x, 2)); hi = lo; c = lo;
            for j = 1:size(x, 2)
                while true
                    v = x(:, j); v(t(:, j)) = NaN; n = sum(~isnan(v)); m = mean(v, 'omitnan'); s = std(v, 'omitnan'); g = 0; if n > 2, q = tinv(factor / (2 * n), n - 2) ^ 2; g = (n - 1) / sqrt(n) * sqrt(q / (n - 2 + q)); end
                    c(j) = m; lo(j) = m - g * s; hi(j) = m + g * s; [d, i] = max(abs(v - m)); if n > 2 && d > g * s && s > 0, t(i, j) = true; else, break, end
                end
            end
            return
    end
    t = x < lo | x > hi;
end
function [y, t, lo, hi, c] = filloutliers(x, fill, varargin)
    [t, lo, hi, c] = isoutlier(x, varargin{:}); y = double(x);
    if isnumeric(fill), y(t) = fill; return, end
    back = isrow(y); if back, y = y.'; m = t.'; else, m = t; end
    L = (lo + 0 * x); H = (hi + 0 * x); C = c + 0 * x; if back, L = L.'; H = H.'; C = C.'; end
    switch lower(char(fill))
        case 'clip', y = max(min(y, H), L); case 'center', y(m) = C(m);
        otherwise, y(m) = NaN; y = fillmissing(y, char(fill), 'only', m);
    end
    if back, y = y.'; end
end
function [y, t] = rmoutliers(x, varargin)
    t = isoutlier(x, varargin{:}); if isvector(x), y = x(~t); else, t = any(t, 2); y = x(~t, :); end
end
function [y, t] = fillmissing(x, way, varargin)
    only = []; val = []; k = 1; if strcmp(way, 'constant'), val = varargin{1}; k = 2; elseif any(strcmp(way, {'movmean', 'movmedian'})), val = varargin{1}; k = 2; end
    rest = varargin(k:end); i = find(cellfun(@(a) ischar(a) && strcmp(a, 'only'), rest), 1); if ~isempty(i), only = rest{i+1}; end
    if ~isnumeric(x), t = ismissing(x); y = x; if ~strcmp(way, 'constant'), error('MATLAB:fillmissing:type', 'Only constants can fill this type of data.'); end, if iscell(x), y(t) = {val}; else, y(t) = val; end, return, end
    back = isrow(x); y = x; if back, y = y.'; end, y = y(:, :); t = isnan(y);
    if strcmp(way, 'constant'), if isscalar(val), y(t) = val; else, for j = 1:size(y, 2), y(t(:, j), j) = val(j); end, end
    else
        n = size(y, 1); s = (1:n)';
        for j = 1:size(y, 2)
            ok = ~t(:, j); g = ~ok; if sum(ok) == 0 || ~any(g), continue, end
            v = y(:, j);
            switch way
                case 'previous', p = cummax(s .* ok); q = p > 0 & g; v(q) = v(p(q));
                case 'next', p = flipud(cummin_(flipud(s + (n + 1) * ~ok))); q = p <= n & g; v(q) = v(p(q));
                case 'nearest', v(g) = interp1(s(ok), v(ok), s(g), 'nearest', 'extrap'); if sum(ok) == 1, v(g) = v(ok); end
                case {'linear', 'spline', 'pchip', 'makima'}, if sum(ok) > 1, w = way; if strcmp(w, 'makima'), w = 'pchip'; end, v(g) = interp1(s(ok), v(ok), s(g), w, 'extrap'); end
                case {'movmean', 'movmedian'}, f = str2func(way); m = f(v, val, 'omitnan'); v(g) = m(g);
                otherwise, error('MATLAB:fillmissing:method', 'Unknown fill method ''%s''.', way);
            end
            y(:, j) = v;
        end
    end
    y = reshape(y, size(ternary_(back, x.', x))); t = reshape(t, size(y)); if back, y = y.'; t = t.'; end
end
function v = ternary_(c, a, b), if c, v = a; else, v = b; end, end
function y = cummin_(x), y = -cummax(-x); end

% --- hypothesis tests ---
function o = testopts_(o, args)
    % Fill a structure of defaults from pairs of names and values.
    if mod(numel(args), 2), error('stats:options', 'Options must be given as pairs of names and values.'); end
    f = fieldnames(o);
    for k = 1:2:numel(args)
        if ~ischar(args{k}) && ~isstring(args{k}), error('stats:options', 'Options must be given as pairs of names and values.'); end
        n = lower(char(args{k})); i = find(strcmp(f, n), 1); if isempty(i), i = find(strncmp(f, n, numel(n)), 1); end
        if isempty(i), error('stats:options', 'Unknown option ''%s''.', char(args{k})); end
        o.(f{i}) = args{k+1};
    end
    if isfield(o, 'tail'), o.tail = lower(char(o.tail)); if ~any(strcmp(o.tail, {'both', 'left', 'right', 'unequal', 'larger', 'smaller'})), error('stats:options', 'TAIL must be ''both'', ''left'' or ''right''.'); end, end
    if isfield(o, 'alpha') && (~isscalar(o.alpha) || ~isnumeric(o.alpha) || ~(o.alpha > 0 && o.alpha < 1)), error('stats:options', 'ALPHA must be between 0 and 1.'); end
end
function a = old_(a, names)
    % Positional arguments of older versions become pairs.
    if ~isempty(a) && (isnumeric(a{1}) || isempty(a{1}) || any(strcmpi(a{1}, {'left', 'right', 'both', 'equal', 'unequal'}))), b = {}; for k = 1:min(numel(a), numel(names)), if ~isempty(a{k}), b = [b, names(k), a(k)]; end, end, a = b; end
end
function [h, p, ci, st] = ttest(x, m, varargin)
    if nargin < 2 || isempty(m), m = 0; end
    if ischar(m) || isstring(m), varargin = [{m}, varargin]; m = 0; end
    o = testopts_(struct('alpha', 0.05, 'tail', 'both', 'dim', []), old_(varargin, {'alpha', 'tail', 'dim'}));
    if ~isscalar(m), if ~isequal(size(m), size(x)), error('stats:ttest:XYSizeMismatch', 'The data in a paired t-test must be the same size.'); end, x = x - m; m = 0; end
    [x, d] = dim_(x, o.dim); n = sum(~isnan(x), d); a = mean(x, d, 'omitnan'); s = std(x, 0, d, 'omitnan'); e = s ./ sqrt(n);
    st = struct('tstat', (a - m) ./ e, 'df', max(n - 1, 0), 'sd', s); [h, p, ci] = ttail_(st.tstat, st.df, a, e, o, d);
end
function [h, p, ci] = ttail_(t, v, a, e, o, d)
    v = max(v, 0); v(v == 0) = NaN; h = @(q) tinv(q, v);
    switch o.tail
        case 'both', p = 2 * tcdf(-abs(t), v); w = h(1 - o.alpha / 2) .* e; ci = cat(d, a - w, a + w);
        case 'right', p = tcdf(-t, v); ci = cat(d, a - h(1 - o.alpha) .* e, Inf(size(p)));
        otherwise, p = tcdf(t, v); ci = cat(d, -Inf(size(p)), a + h(1 - o.alpha) .* e);
    end
    h = double(p <= o.alpha); h(isnan(p)) = NaN;
end
function [h, p, ci, st] = ttest2(x, y, varargin)
    o = testopts_(struct('alpha', 0.05, 'tail', 'both', 'vartype', 'equal', 'dim', []), old_(varargin, {'alpha', 'tail', 'vartype', 'dim'}));
    if isvector(x) && isvector(y), x = x(:); y = y(:); end
    [x, d] = dim_(x, o.dim); y = double(y); n = sum(~isnan(x), d); m = sum(~isnan(y), d); vx = var(x, 0, d, 'omitnan'); vy = var(y, 0, d, 'omitnan'); a = mean(x, d, 'omitnan') - mean(y, d, 'omitnan');
    if strcmp(o.vartype, 'unequal'), q = vx ./ n; r = vy ./ m; e = sqrt(q + r); v = (q + r) .^ 2 ./ (q .^ 2 ./ (n - 1) + r .^ 2 ./ (m - 1)); s = cat(d, sqrt(vx), sqrt(vy));
    else, v = n + m - 2; s = sqrt(((n - 1) .* vx + (m - 1) .* vy) ./ v); e = s .* sqrt(1 ./ n + 1 ./ m); end
    st = struct('tstat', a ./ e, 'df', v, 'sd', s); [h, p, ci] = ttail_(st.tstat, v, a, e, o, d);
end
function [h, p, ci, z] = ztest(x, m, s, varargin)
    if nargin < 3, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    o = testopts_(struct('alpha', 0.05, 'tail', 'both', 'dim', []), old_(varargin, {'alpha', 'tail', 'dim'})); [x, d] = dim_(x, o.dim);
    n = sum(~isnan(x), d); a = mean(x, d, 'omitnan'); e = s ./ sqrt(n); z = (a - m) ./ e; c = @(q) norminv(q);
    switch o.tail
        case 'both', p = 2 * normcdf(-abs(z)); w = c(1 - o.alpha / 2) * e; ci = cat(d, a - w, a + w); case 'right', p = normcdf(-z); ci = cat(d, a - c(1 - o.alpha) * e, Inf(size(p))); otherwise, p = normcdf(z); ci = cat(d, -Inf(size(p)), a + c(1 - o.alpha) * e);
    end
    h = double(p <= o.alpha);
end
function p = twoside_(lo, hi, tail), switch tail, case 'both', p = min(2 * min(lo, hi), 1); case 'right', p = hi; otherwise, p = lo; end, end
function [h, p, ci, st] = vartest(x, v, varargin)
    o = testopts_(struct('alpha', 0.05, 'tail', 'both', 'dim', []), old_(varargin, {'alpha', 'tail', 'dim'})); [x, d] = dim_(x, o.dim); n = sum(~isnan(x), d) - 1; s = var(x, 0, d, 'omitnan'); c = n .* s / v;
    p = twoside_(chi2cdf(c, n), chi2cdf(c, n, 'upper'), o.tail); a = o.alpha; ci = cat(d, n .* s ./ chi2inv(1 - a / 2, n), n .* s ./ chi2inv(a / 2, n));
    if strcmp(o.tail, 'right'), ci = cat(d, n .* s ./ chi2inv(1 - a, n), Inf(size(p))); elseif strcmp(o.tail, 'left'), ci = cat(d, zeros(size(p)), n .* s ./ chi2inv(a, n)); end
    h = double(p <= a); st = struct('chisqstat', c, 'df', n);
end
function [h, p, ci, st] = vartest2(x, y, varargin)
    o = testopts_(struct('alpha', 0.05, 'tail', 'both', 'dim', []), old_(varargin, {'alpha', 'tail', 'dim'})); if isvector(x) && isvector(y), x = x(:); y = y(:); end
    [x, d] = dim_(x, o.dim); y = double(y); n = sum(~isnan(x), d) - 1; m = sum(~isnan(y), d) - 1; f = var(x, 0, d, 'omitnan') ./ var(y, 0, d, 'omitnan');
    p = twoside_(fcdf(f, n, m), fcdf(f, n, m, 'upper'), o.tail); a = o.alpha;
    switch o.tail, case 'both', ci = cat(d, f ./ finv(1 - a / 2, n, m), f .* finv(1 - a / 2, m, n)); case 'right', ci = cat(d, f ./ finv(1 - a, n, m), Inf(size(p))); otherwise, ci = cat(d, zeros(size(p)), f .* finv(1 - a, m, n)); end
    h = double(p <= a); st = struct('fstat', f, 'df1', n, 'df2', m);
end
function [h, p, st] = chi2gof(x, varargin)
    o = testopts_(struct('alpha', 0.05, 'nbins', 10, 'ctrs', [], 'edges', [], 'cdf', [], 'expected', [], 'nparams', [], 'emin', 5, 'frequency', []), varargin); x = double(x(:)); w = ones(size(x)); if ~isempty(o.frequency), w = double(o.frequency(:)); end
    ok = ~isnan(x) & ~isnan(w); x = x(ok); w = w(ok); if isempty(x), error('stats:chi2gof:data', 'There are no data.'); end
    if ~isempty(o.edges), e = double(o.edges(:))'; elseif ~isempty(o.ctrs), c = double(o.ctrs(:))'; e = [-Inf, (c(1:end-1) + c(2:end)) / 2, Inf]; else, e = linspace(min(x), max(x), o.nbins + 1); if min(x) == max(x), e = [x(1) - 0.5, x(1) + 0.5]; end, end
    k = numel(e) - 1; O = zeros(1, k); for i = 1:k, O(i) = sum(w(x >= e(i) & (x < e(i+1) | i == k & x == e(i+1)))); end
    n = sum(O); np = 0;
    if ~isempty(o.expected), E = double(o.expected(:))';
    else
        f = o.cdf; if isempty(f), m = sum(w .* x) / sum(w); s = sqrt(sum(w .* (x - m) .^ 2) / (sum(w) - 1)); f = @(v) normcdf(v, m, s); np = 2; elseif iscell(f), a = f(2:end); g = f{1}; if ischar(g), g = str2func(g); end, f = @(v) g(v, a{:}); elseif isobject(f), d = f; np = 0; if ~isempty(d.InputData), np = numel(d.values); end, f = @(v) cdf(d, v); end
        q = f(e); q(1) = 0; q(end) = 1; E = n * diff(q);
    end
    if ~isempty(o.nparams), np = o.nparams; end
    % Pool bins from the ends while their expected counts are too low.
    while numel(E) > 1 && any(E < o.emin)
        if E(1) < o.emin, i = 1; elseif E(end) < o.emin, i = numel(E) - 1; else, i = find(E < o.emin, 1); if E(i - 1) < E(i + 1), i = i - 1; end, end
        E(i) = E(i) + E(i+1); O(i) = O(i) + O(i+1); E(i+1) = []; O(i+1) = []; e(i+1) = [];
    end
    c = sum((O - E) .^ 2 ./ E); v = numel(E) - 1 - np; if v > 0, p = chi2cdf(c, v, 'upper'); else, p = NaN; v = 0; end
    h = double(p <= o.alpha); st = struct('chi2stat', c, 'df', v, 'edges', e, 'O', O, 'E', E);
end
function p = kolmogorov_(l)
    % Limit distribution of the scaled statistic, upper tail
    if l < 0.2, p = 1; elseif l < 1.18, y = exp(-pi ^ 2 / (8 * l ^ 2)); p = 1 - sqrt(2 * pi) / l * (y + y ^ 9 + y ^ 25 + y ^ 49); else, x = exp(-2 * l ^ 2); p = 2 * (x - x ^ 4 + x ^ 9); end
    p = min(max(p, 0), 1);
end
function p = ksexact_(n, d)
    % Marsaglia, Tsang and Wang's matrix power for the exact two-sided probability
    s = d * d * n; if s > 7.24 || (s > 3.76 && n > 99) || n > 2000, p = 2 * exp(-(2.000071 + 0.331 / sqrt(n) + 1.409 / n) * s); p = min(p, 1); return, end
    k = floor(n * d) + 1; m = 2 * k - 1; h = k - n * d; [j, i] = meshgrid(1:m, 1:m); H = double(i - j + 1 >= 0);
    H(:, 1) = H(:, 1) - h .^ (1:m)'; H(m, :) = H(m, :) - h .^ (m:-1:1); if 2 * h - 1 > 0, H(m, 1) = H(m, 1) + (2 * h - 1) ^ m; end
    q = i - j + 1; g = q > 0; H(g) = H(g) ./ gamma(q(g) + 1);
    r = eye(m); e = n; b = H; sc = 0; bs = 0;
    while e > 0, if mod(e, 2), r = r * b; sc = sc + bs; t = max(r(:)); if t > 1e100, r = r / 1e100; sc = sc + 100; end, end, b = b * b; bs = 2 * bs; if max(b(:)) > 1e100, b = b / 1e100; bs = bs + 100; end, e = floor(e / 2); end
    p = 1 - exp(log(r(k, k)) + sc * log(10) + gammaln(n + 1) - n * log(n)); p = min(max(p, 0), 1);
end
function [h, p, d, cv] = kstest(x, varargin)
    if ~isempty(varargin) && (isnumeric(varargin{1}) || isobject(varargin{1})), varargin = [{'cdf'}, varargin]; end
    o = testopts_(struct('cdf', [], 'alpha', 0.05, 'tail', 'unequal'), varargin); x = sort(sample_col_(x)); n = numel(x); [u, ~, j] = unique(x); last = accumarray(j(:), 1); hi = cumsum(last) / n; lo = [0; hi(1:end-1)];
    if isempty(o.cdf), F = normcdf(u); elseif isobject(o.cdf), F = cdf(o.cdf, u); else, F = interp1(o.cdf(:, 1), o.cdf(:, 2), u, 'linear', NaN); if any(isnan(F)), error('stats:kstest:cdf', 'The distribution must cover the data.'); end, end
    a = max([hi - F; 0]); b = max([F - lo; 0]);
    switch o.tail
        case 'larger', d = a; f = @(d) ksone_(n, d); case 'smaller', d = b; f = @(d) ksone_(n, d); otherwise, d = max(a, b); f = @(d) ksexact_(n, d);
    end
    p = f(d); h = p <= o.alpha; cv = []; if nargout > 3, cv = fzero(@(q) f(q) - o.alpha, [0.5 / n + 1e-9, 1 - 1e-9]); end
end
function p = ksone_(n, d)
    if d <= 0, p = 1; return, elseif n > 1000, p = exp(-2 * n * (d + 1 / (6 * n)) ^ 2); return, end
    j = 0:floor(n * (1 - d)); p = min(1, d * sum(exp(lbinom_(n, j) + xlogy_(n - j, 1 - d - j / n) + (j - 1) .* log(d + j / n))));
end
function [h, p, d] = kstest2(x, y, varargin)
    o = testopts_(struct('alpha', 0.05, 'tail', 'unequal'), old_(varargin, {'alpha', 'tail'})); x = sort(sample_col_(x)); y = sort(sample_col_(y)); n = numel(x); m = numel(y); u = unique([x; y]);
    c = @(v) reshape(histc(v, [-Inf; u; Inf]), [], 1); a = cumsum(c(x)) / n; b = cumsum(c(y)) / m;
    switch o.tail, case 'larger', d = max(a - b); case 'smaller', d = max(b - a); otherwise, d = max(abs(a - b)); end
    e = n * m / (n + m); l = max((sqrt(e) + 0.12 + 0.11 / sqrt(e)) * d, 0); if any(strcmp(o.tail, {'larger', 'smaller'})), p = exp(-2 * l ^ 2); else, p = kolmogorov_(l); end
    h = p <= o.alpha;
end
function [p, h, st] = ranksum(x, y, varargin)
    o = testopts_(struct('alpha', 0.05, 'tail', 'both', 'method', ''), old_(varargin, {'alpha'})); x = sample_col_(x); y = sample_col_(y); n = numel(x); m = numel(y); swap = m < n; if swap, t = x; x = y; y = t; end
    ns = numel(x); nl = numel(y); r = tiedrank([x; y]); w = sum(r(1:ns)); N = ns + nl; st = struct();
    if isempty(o.method), o.method = 'approximate'; if ns < 10 && N < 20, o.method = 'exact'; end, end
    tail = o.tail; if swap && ~strcmp(tail, 'both'), tail = ternary_(strcmp(tail, 'left'), 'right', 'left'); end
    if strcmp(o.method, 'exact')
        [c, s] = subsetsums_(round(2 * r), ns); s = s / 2; p = twoside_(sum(c(s <= w + 1e-9)), sum(c(s >= w - 1e-9)), tail);
    else
        t = tiecount_([x; y]); v = ns * nl / 12 * (N + 1 - sum(t .^ 3 - t) / (N * (N - 1))); d = w - ns * (N + 1) / 2;
        switch tail, case 'both', z = (d - 0.5 * sign(d)) / sqrt(v); p = 2 * normcdf(-abs(z)); case 'right', z = (d - 0.5) / sqrt(v); p = normcdf(-z); otherwise, z = (d + 0.5) / sqrt(v); p = normcdf(z); end
        if v == 0, p = 1; z = 0; end
        if swap, z = -z; end, st.zval = z;
    end
    if swap, w = N * (N + 1) / 2 - w; end, st.ranksum = w; h = p <= o.alpha;
end
function [c, s] = subsetsums_(r, k)
    % Probabilities of the sums of k of the given integers
    top = sum(r); C = zeros(k + 1, top + 1); C(1, 1) = 1;
    for v = reshape(r, 1, []), C(2:end, v+1:end) = C(2:end, v+1:end) + C(1:end-1, 1:end-v); end
    c = C(k + 1, :) / sum(C(k + 1, :)); s = 0:top;
end
function [p, h, st] = signrank(x, y, varargin)
    if nargin < 2 || isempty(y), y = 0; elseif ischar(y), varargin = [{y}, varargin]; y = 0; end
    o = testopts_(struct('alpha', 0.05, 'tail', 'both', 'method', ''), old_(varargin, {'alpha'})); d = sample_col_(x(:) - y(:)); d = d(abs(d) > eps(max([1; abs(x(:))]))); n = numel(d); st = struct('signedrank', 0);
    if n == 0, p = 1; h = false; return, end
    r = tiedrank(abs(d)); w = sum(r(d > 0)); if isempty(o.method), o.method = ternary_(n <= 15, 'exact', 'approximate'); end
    if strcmp(o.method, 'exact')
        q = round(2 * r); c = zeros(1, sum(q) + 1); c(1) = 1; for v = q', c = (c + [zeros(1, v), c(1:end-v)]) / 2; end
        s = (0:numel(c) - 1) / 2; p = twoside_(sum(c(s <= w + 1e-9)), sum(c(s >= w - 1e-9)), o.tail);
    else
        t = tiecount_(r); v = (n * (n + 1) * (2 * n + 1) - sum(t .^ 3 - t) / 2) / 24; e = w - n * (n + 1) / 4;
        switch o.tail, case 'both', z = e / sqrt(v); p = 2 * normcdf(-abs(z)); case 'right', z = (e - 0.5) / sqrt(v); p = normcdf(-z); otherwise, z = (e + 0.5) / sqrt(v); p = normcdf(z); end
        st.zval = z;
    end
    st.signedrank = w; h = p <= o.alpha;
end
function [p, h, st] = signtest(x, y, varargin)
    if nargin < 2 || isempty(y), y = 0; end
    o = testopts_(struct('alpha', 0.05, 'tail', 'both', 'method', ''), old_(varargin, {'alpha'})); d = sample_col_(x(:) - y(:)); d = d(d ~= 0); n = numel(d); k = sum(d > 0);
    p = twoside_(binocdf(k, n, 0.5), binocdf(k - 1, n, 0.5, 'upper'), o.tail); h = p <= o.alpha; st = struct('zval', NaN, 'sign', k);
end
function [h, p, st, cv] = jbtest(x, alpha)
    if nargin < 2, alpha = 0.05; end
    x = sample_col_(x); n = numel(x); st = n / 6 * (skewness(x) ^ 2 + (kurtosis(x) - 3) ^ 2 / 4); p = chi2cdf(st, 2, 'upper'); cv = chi2inv(1 - alpha, 2); h = double(p <= alpha);
end
function [p, tbl, st] = anova1(y, g, show)
    if nargin < 2, g = []; end
    if nargin < 3, show = 'on'; end
    if ~isvector(y) , [r, c] = size(y); if isempty(g), g = 1:c; end, if ischar(g), g = cellstr(g); end, i = repmat(1:c, r, 1); [k, names] = grp2idx(g); y = y(:); g = i(:); if numel(k) ~= c, error('stats:anova1:InputSizeMismatch', 'There must be one group name for each column.'); end
    else, if isempty(g), error('stats:anova1:group', 'A grouping variable is needed for a vector of data.'); end, y = y(:); [g, names] = groups_(g, numel(y)); end
    y = double(y); ok = ~isnan(y) & ~isnan(g); y = y(ok); g = g(ok); [u, ~, g] = unique(g); names = names(u); k = numel(u); N = numel(y); n = accumarray(g(:), 1); m = accumarray(g(:), y) ./ n;
    sb = sum(n .* (m - mean(y)) .^ 2); sw = sum((y - m(g)) .^ 2); db = k - 1; dw = N - k; F = sb / db / (sw / dw); p = fcdf(F, db, dw, 'upper');
    tbl = {'Source', 'SS', 'df', 'MS', 'F', 'Prob>F'; 'Groups', sb, db, sb / db, F, p; 'Error', sw, dw, sw / dw, [], []; 'Total', sb + sw, N - 1, [], [], []};
    st = struct('gnames', {names}, 'n', n', 'source', 'anova1', 'means', m', 'df', dw, 's', sqrt(sw / dw)); if ~strcmp(show, 'off'), anovatable_(tbl); figure; boxplot(y, g, 'Labels', names); end
end
function anovatable_(t)
    fprintf('%-12s %12s %6s %12s %10s %10s\n', t{1, :});
    for i = 2:size(t, 1), fprintf('%-12s', t{i, 1}); w = [12 6 12 10 10]; for j = 2:size(t, 2), if isempty(t{i, j}), s = ''; else, s = sprintf('%.5g', t{i, j}); end, fprintf(' %*s', w(j-1), s); end, fprintf('\n'); end
end
function [p, tbl, st] = anova2(y, reps, show)
    if nargin < 2, reps = 1; end
    if nargin < 3, show = 'on'; end
    y = double(y); [R, c] = size(y); r = R / reps; if r ~= round(r) || r < 2 || c < 2, error('stats:anova2:BadSize', 'The number of rows must be a multiple of the number of replicates.'); end
    m = mean(y(:)); cell_ = zeros(r, c); for i = 1:r, cell_(i, :) = mean(y((i-1)*reps+(1:reps), :), 1); end
    sc = R * sum((mean(y, 1) - m) .^ 2); sr = c * reps * sum((mean(cell_, 2) - m) .^ 2); si = reps * sum(sum((cell_ - mean(cell_, 1) - mean(cell_, 2) + m) .^ 2)); st_ = sum((y(:) - m) .^ 2); se = st_ - sc - sr - si; di = (r - 1) * (c - 1); de = r * c * (reps - 1);
    if reps == 1, se = si; de = di; end
    ms = se / de; F = [sc / (c - 1), sr / (r - 1)] / ms; p = [fcdf(F(1), c - 1, de, 'upper'), fcdf(F(2), r - 1, de, 'upper')];
    tbl = {'Source', 'SS', 'df', 'MS', 'F', 'Prob>F'; 'Columns', sc, c - 1, sc / (c - 1), F(1), p(1); 'Rows', sr, r - 1, sr / (r - 1), F(2), p(2)};
    if reps > 1, F(3) = si / di / ms; p(3) = fcdf(F(3), di, de, 'upper'); tbl(end+1, :) = {'Interaction', si, di, si / di, F(3), p(3)}; end
    tbl(end+1, :) = {'Error', se, de, ms, [], []}; tbl(end+1, :) = {'Total', st_, R * c - 1, [], [], []}; st = struct('source', 'anova2', 'sigmasq', ms, 'colmeans', mean(y, 1), 'rowmeans', mean(cell_, 2)', 'df', de); if ~strcmp(show, 'off'), anovatable_(tbl); end
end
function [p, tbl, st] = kruskalwallis(y, g, show)
    if nargin < 2, g = []; end
    if nargin < 3, show = 'on'; end
    if ~isvector(y), i = repmat(1:size(y, 2), size(y, 1), 1); y = y(:); g = i(:); names = arrayfun(@(k) num2str(k), (1:max(g))', 'UniformOutput', false); else, y = y(:); [g, names] = groups_(g, numel(y)); end
    ok = ~isnan(y) & ~isnan(g); y = double(y(ok)); g = g(ok); N = numel(y); r = tiedrank(y); n = accumarray(g(:), 1); m = accumarray(g(:), r) ./ n; t = tiecount_(y); sb = sum(n .* (m - (N + 1) / 2) .^ 2); s2 = (N * (N + 1) / 12) * (1 - sum(t .^ 3 - t) / (N ^ 3 - N));
    H = sb / s2; p = chi2cdf(H, numel(n) - 1, 'upper'); tot = sum((r - (N + 1) / 2) .^ 2); d = numel(n) - 1;
    tbl = {'Source', 'SS', 'df', 'MS', 'Chi-sq', 'Prob>Chi-sq'; 'Groups', sb, d, sb / d, H, p; 'Error', tot - sb, N - 1 - d, (tot - sb) / (N - 1 - d), [], []; 'Total', tot, N - 1, [], [], []};
    st = struct('gnames', {names}, 'n', n', 'source', 'kruskalwallis', 'meanranks', m'); if ~strcmp(show, 'off'), anovatable_(tbl); figure; boxplot(y, g, 'Labels', names); end
end

% --- regression ---
function [b, bint, r, rint, st] = regress(y, X, alpha)
    if nargin < 3, alpha = 0.05; end
    y = double(y(:)); X = double(X); if size(X, 1) ~= numel(y), error('stats:regress:InvalidData', 'The number of rows in Y must equal the number of rows in X.'); end
    ok = ~any(isnan([X, y]), 2); N = numel(y); Y = y(ok); A = X(ok, :); [n, p] = size(A); [Q, R, P] = qr(A, 0);
    k = rank(A); if k < p, warning('stats:regress:RankDefDesignMat', 'X is rank deficient to within machine precision.'); b = zeros(p, 1); b(P(1:k)) = R(1:k, 1:k) \ (Q(:, 1:k)' * Y); else, b = zeros(p, 1); b(P) = R \ (Q' * Y); end
    f = A * b; e = Y - f; r = nan(N, 1); r(ok) = e; v = max(n - k, 0); s2 = e' * e / max(v, 1); Ri = zeros(p); Ri(P(1:k), 1:k) = inv(R(1:k, 1:k)); se = sqrt(s2 * sum(Ri .^ 2, 2)); t = NaN; if v > 0, t = tinv(1 - alpha / 2, v); end, bint = [b - t * se, b + t * se];
    if nargout > 3, h = min(sum(Q(:, 1:k) .^ 2, 2), 0.9999); si = sqrt(max(v * s2 - e .^ 2 ./ (1 - h), 0) / max(v - 1, 1)); t = NaN; if v > 1, t = tinv(1 - alpha / 2, v - 1); end, c = t * si .* sqrt(1 - h); rint = nan(N, 2); rint(ok, :) = [e - c, e + c]; end
    if nargout > 4
        T = sum((Y - mean(Y)) .^ 2); E = e' * e; if ~any(all(A == A(1, :), 1) & A(1, :) ~= 0), warning('stats:regress:NoConst', 'R-square and the F statistic are not well-defined unless X has a column of ones.'); end
        F = (T - E) / (k - 1) / s2; st = [1 - E / T, F, fcdf(F, max(k - 1, 1), max(v, 1), 'upper'), s2];
    end
end
function b = ridge(y, X, k, scaled)
    if nargin < 4, scaled = 1; end
    m = mean(X, 1); s = std(X, 0, 1); Z = (X - m) ./ s; p = size(X, 2); b = zeros(p, numel(k)); for j = 1:numel(k), b(:, j) = (Z' * Z + k(j) * eye(p)) \ (Z' * (y(:) - mean(y))); end
    if ~scaled, b = b ./ s'; b = [mean(y) - m * b; b]; end
end
function [b, st] = robustfit(X, y, wfun, tune, const)
    if nargin < 3 || isempty(wfun), wfun = 'bisquare'; end
    c = struct('bisquare', 4.685, 'huber', 1.345, 'cauchy', 2.385, 'fair', 1.4, 'welsch', 2.985, 'andrews', 1.339, 'logistic', 1.205, 'talwar', 2.795, 'ols', 1); if ~isfield(c, wfun), error('stats:robustfit:weight', 'Unknown weight function ''%s''.', wfun); end
    if nargin < 4 || isempty(tune), tune = c.(wfun); end
    y = double(y(:)); if isrow(X), X = X.'; end, if nargin < 5 || ~strcmp(const, 'off'), X = [ones(size(X, 1), 1), X]; end
    [n, p] = size(X); b = X \ y; [Q, ~] = qr(X, 0); h = min(0.9999, sum(Q .^ 2, 2)); adj = 1 ./ sqrt(1 - h); w = ones(n, 1); tiny = 1e-6 * max(std(y), eps);
    for it = 1:100
        r = (y - X * b) .* adj; q = sort(abs(r)); s = max(median(q(max(1, p):end)) / 0.6745, tiny); u = r / (s * tune); a = abs(u);
        switch wfun
            case 'bisquare', w = (a < 1) .* (1 - u .^ 2) .^ 2; case 'huber', w = 1 ./ max(1, a); case 'cauchy', w = 1 ./ (1 + u .^ 2); case 'fair', w = 1 ./ (1 + a); case 'welsch', w = exp(-u .^ 2); case 'andrews', w = (a < pi) .* sinc(u / pi); case 'logistic', w = tanh(max(a, 1e-8)) ./ max(a, 1e-8); case 'talwar', w = double(a < 1); otherwise, w = ones(n, 1);
        end
        b0 = b; q = sqrt(w); b = (q .* X) \ (q .* y); if all(abs(b - b0) <= sqrt(eps) * max(abs(b), abs(b0))), break, end
    end
    st = struct('robust_s', s, 'dfe', n - p, 'w', w, 'resid', y - X * b);
end
function [b, dev, st] = glmfit(X, y, dist, varargin)
    if nargin < 3, dist = 'normal'; end
    o = testopts_(struct('link', '', 'constant', 'on'), varargin); if isrow(X) && size(y, 1) > 1, X = X.'; end, X = double(X); y = double(y); N = ones(size(X, 1), 1);
    if size(y, 2) == 2, N = y(:, 2); y = y(:, 1) ./ N; end, y = y(:); if size(X, 1) ~= numel(y), error('stats:glmfit:InputSizeMismatch', 'X and Y must have the same number of rows.'); end
    if strcmp(o.constant, 'on'), X = [ones(size(X, 1), 1), X]; end
    [link, dl, il] = glmlink_(o.link, dist);
    switch dist, case 'normal', V = @(m) ones(size(m)); m = y; case 'binomial', V = @(m) m .* (1 - m); m = (N .* y + 0.5) ./ (N + 1); case 'poisson', V = @(m) m; m = y + 0.25; case 'gamma', V = @(m) m .^ 2; m = max(y, eps); otherwise, error('stats:glmfit:distribution', 'Unknown distribution ''%s''.', dist); end
    e = link(m); b = zeros(size(X, 2), 1); [n, p] = size(X);
    for it = 1:100
        g = dl(m); z = e + (y - m) .* g; w = sqrt(N ./ (V(m) .* g .^ 2)); b0 = b; [Q, R] = qr(w .* X, 0); b = R \ (Q' * (w .* z)); e = X * b; m = il(e); if strcmp(dist, 'binomial'), m = min(max(m, eps), 1 - eps); elseif strcmp(dist, 'poisson'), m = max(m, realmin); end
        if norm(b - b0) <= 1e-10 * max(1, norm(b)), break, end
    end
    if it == 100, warning('stats:glmfit:IterationLimit', 'Iteration limit reached.'); end
    switch dist, case 'normal', d = (y - m) .^ 2; case 'binomial', d = 2 * N .* (xlogy_(y, y ./ m) + xlogy_(1 - y, (1 - y) ./ (1 - m))); case 'poisson', d = 2 * (xlogy_(y, y ./ m) - (y - m)); otherwise, d = 2 * (-log(y ./ m) + (y - m) ./ m); end
    dev = sum(d); v = n - p; s = 1; if any(strcmp(dist, {'normal', 'gamma'})), s = sqrt(sum(N .* (y - m) .^ 2 ./ V(m)) / v); end
    Ri = inv(R); C = s ^ 2 * (Ri * Ri'); se = sqrt(diag(C)); t = b ./ se; q = 2 * normcdf(-abs(t)); if s ~= 1, q = 2 * tcdf(-abs(t), v); end
    st = struct('beta', b, 'dfe', v, 's', s, 'se', se, 'covb', C, 't', t, 'p', q, 'resid', N .* (y - m));
end
function [f, d, g] = glmlink_(name, dist)
    if isempty(name), name = struct('normal', 'identity', 'binomial', 'logit', 'poisson', 'log', 'gamma', 'reciprocal'); if ~isfield(name, dist), name = 'identity'; else, name = name.(dist); end, end
    switch name
        case 'identity', f = @(m) m; d = @(m) ones(size(m)); g = @(e) e; case 'log', f = @(m) log(m); d = @(m) 1 ./ m; g = @(e) exp(e);
        case 'logit', f = @(m) log(m ./ (1 - m)); d = @(m) 1 ./ (m .* (1 - m)); g = @(e) 1 ./ (1 + exp(-e)); case 'probit', f = @(m) norminv(m); d = @(m) 1 ./ normpdf(norminv(m)); g = @(e) normcdf(e);
        case 'reciprocal', f = @(m) 1 ./ m; d = @(m) -1 ./ m .^ 2; g = @(e) 1 ./ e; case 'comploglog', f = @(m) log(-log1p(-m)); d = @(m) 1 ./ -((1 - m) .* log1p(-m)); g = @(e) -expm1(-exp(e));
        otherwise, error('stats:glmfit:link', 'Unknown link ''%s''.', char(name));
    end
end
function y = glmval(b, X, link, varargin)
    if isrow(X) && numel(b) == 2, X = X.'; end
    [~, ~, g] = glmlink_(link, 'normal'); if size(X, 2) == numel(b) - 1, X = [ones(size(X, 1), 1), X]; end, y = g(X * b(:));
end
function m = fitlm(X, varargin)
    % fitlm(X, y, model), fitlm(table) or fitlm(table, formula)
    [X, y, names, yname, model, varargin] = lminput_(X, varargin{:});
    o = testopts_(struct('varnames', {{}}, 'intercept', true, 'weights', [], 'exclude', [], 'robustopts', 'off'), varargin); if ~isempty(o.varnames), names = cellstr(o.varnames(1:end-1)); yname = char(o.varnames{end}); end
    y = double(y(:)); if size(X, 1) ~= numel(y), error('stats:fitlm:InputSizeMismatch', 'The predictors and the response must have the same number of observations.'); end
    m = LinearModel(X, y, lmterms_(model, names, o.intercept), names, yname, o);
end
function [X, y, names, yname, model, rest] = lminput_(X, varargin)
    % (X, y, model), (table) or (table, formula), then options
    names = {}; model = 'linear'; y = []; cat_ = {}; formula = '';
    if isnumeric(X) || islogical(X)
        if isempty(varargin), error('MATLAB:minrhs', 'Not enough input arguments.'); end
        y = varargin{1}; varargin(1) = []; if isrow(X) && ~isscalar(X), X = X.'; end, yname = 'y'; names = arrayfun(@(k) sprintf('x%d', k), 1:size(X, 2), 'UniformOutput', false); X = double(X);
        if ~isempty(varargin) && ~any(strcmpi(varargin{1}, {'VarNames', 'Intercept', 'Weights', 'Exclude', 'RobustOpts', 'Distribution', 'Link', 'BinomialSize', 'Offset', 'DispersionFlag'})), model = varargin{1}; varargin(1) = []; end
    elseif isobject(X) || isstruct(X)
        t = X; if isstruct(t), v = fieldnames(t)'; else, p = t.Properties; v = p.VariableNames; end
        if ~isempty(varargin) && (ischar(varargin{1}) || isstring(varargin{1})) && any(char(varargin{1}) == '~'), formula = char(varargin{1}); varargin(1) = []; elseif ~isempty(varargin) && any(strcmpi(varargin{1}, {'linear', 'quadratic', 'interactions', 'purequadratic', 'constant'})), model = varargin{1}; varargin(1) = []; end
        yname = v{end}; if ~isempty(formula), i = find(formula == '~', 1); yname = strtrim(formula(1:i-1)); model = formula; end
        y = t.(yname); names = v(~strcmp(v, yname)); X = zeros(numel(y), 0); keep = false(size(names)); for k = 1:numel(names), c = t.(names{k}); if (isnumeric(c) || islogical(c)) && iscolumn(c), X(:, end+1) = double(c); keep(k) = true; end, end, names = names(keep);
    else, error('stats:fitlm:input', 'The predictors must be a matrix or a table.');
    end
    rest = varargin;
end
function T = lmterms_(model, names, const)
    % Exponents of the predictors, one row per term
    p = numel(names); I = eye(p); Z = zeros(1, p);
    if isnumeric(model), T = model(:, 1:p); return, end
    model = char(model); pairs = zeros(0, p); for i = 1:p, for j = i+1:p, pairs(end+1, :) = I(i, :) + I(j, :); end, end
    if any(model == '~')
        s = model(find(model == '~', 1) + 1:end); s = strrep(s, ' ', ''); T = Z; s = strrep(s, '-1', '+-1');
        for t = strsplit(s, '+')
            q = t{1}; if isempty(q) || strcmp(q, '1'), continue, elseif strcmp(q, '-1') || strcmp(q, '0'), T(~any(T, 2), :) = []; continue, end
            f = strsplit(q, '*'); r = lmfactor_(f{1}, names); for k = 2:numel(f), u = lmfactor_(f{k}, names); a = r; for i = 1:size(r, 1), for j = 1:size(u, 1), a(end+1, :) = r(i, :) + u(j, :); end, end, r = [r; u; a(size(r, 1)+1:end, :)]; end
            T = [T; r];
        end
        [~, k] = unique(T, 'rows', 'stable'); T = T(sort(k), :); [~, k] = sort(sum(T, 2)); T = T(k, :); return
    end
    switch lower(model), case 'constant', T = Z; case 'linear', T = [Z; I]; case 'interactions', T = [Z; I; pairs]; case 'purequadratic', T = [Z; I; 2 * I]; case 'quadratic', T = [Z; I; pairs; 2 * I];
        otherwise, d = regexp(lower(model), '^poly(\d+)$', 'tokens'); if isempty(d) || p < 1, error('stats:fitlm:model', 'Unknown model ''%s''.', model); end, d = str2double(d{1}{1}); if p == 1, T = (0:d)'; else, error('stats:fitlm:model', 'Unknown model ''%s''.', model); end
    end
    if ~const, T(~any(T, 2), :) = []; end
end
function r = lmfactor_(q, names)
    r = zeros(1, numel(names)); for t = strsplit(q, ':'), e = 1; v = t{1}; k = find(v == '^', 1); if ~isempty(k), e = str2double(v(k+1:end)); v = v(1:k-1); end, i = find(strcmp(names, v), 1); if isempty(i) || isnan(e), error('stats:fitlm:formula', 'Unknown variable ''%s'' in the formula.', v); end, r(i) = r(i) + e; end
    k = find(r > 1, 1); if ~isempty(k) && sum(r > 0) == 1, e = r(k); r = zeros(e, numel(names)); r(:, k) = 1:e; end
end
function A = lmdesign_(X, T)
    A = ones(size(X, 1), size(T, 1)); for k = 1:size(T, 1), for j = find(T(k, :)), A(:, k) = A(:, k) .* X(:, j) .^ T(k, j); end, end
end
function varargout = lsline(varargin)
    % Least-squares line through each series of points in the axes
    h = get(gca, 'Children'); held = ishold; hold on; out = [];
    for k = 1:numel(h), try, get(h(k), 'XData'); catch, continue, end, x = double(get(h(k), 'XData')); y = double(get(h(k), 'YData')); if numel(x) < 2, continue, end, p = polyfit(x(:), y(:), 1); v = [min(x), max(x)]; g = plot(v, polyval(p, v)); out = [out, g]; end
    if ~held, hold off, end, if nargout > 0, varargout{1} = out; end
end
function varargout = refline(m, b)
    if nargin < 1, h = lsline(); if nargout > 0, varargout{1} = h; end, return, end
    if nargin < 2, b = 0; if numel(m) > 1, b = m(2); m = m(1); end, end
    held = ishold; hold on; x = xlim; h = plot(x, m * x + b); if ~held, hold off, end, if nargout > 0, varargout{1} = h; end
end

% --- multivariate analysis ---
function m = metric_(m), if strncmpi(m, 'seu', 3), m = 'seuclidean'; elseif strncmpi(m, 'squared', 3) && ~strcmpi(m, 'spearman'), m = 'squaredeuclidean'; end, m = lower(char(m)); end
function [D, x, y] = distance_(x, y, m, p)
    if ~isnumeric(x) || ~isnumeric(y) || ~isreal(x) || ~isreal(y), error('stats:pdist:data', 'The data must be real matrices.'); end
    x = double(x); y = double(y); if size(x, 2) ~= size(y, 2), error('stats:pdist2:SizeMismatch', 'X and Y must have the same number of columns.'); end
    if isa(m, 'function_handle'), D = zeros(size(x, 1), size(y, 1)); for i = 1:size(x, 1), D(i, :) = m(x(i, :), y); end, return, end
    m = metric_(m);
    if strcmp(m, 'seuclidean'), if isempty(p), p = std(x, 0, 1); end, x = x ./ p; y = y ./ p; m = 'euclidean'; p = [];
    elseif strcmp(m, 'mahalanobis'), if isempty(p), p = cov(x); end, R = chol(p); x = x / R; y = y / R; m = 'euclidean'; p = [];
    elseif strcmp(m, 'spearman'), x = tiedrank(x')'; y = tiedrank(y')'; m = 'correlation'; end
    if isempty(p), p = 2; end, D = dist_(x, y, m, p);
end
function d = pdist(x, m, p)
    if nargin < 2, m = 'euclidean'; end
    if nargin < 3, p = []; end
    D = distance_(x, x, m, p); n = size(D, 1); d = D(tril(true(n), -1)).';  if n < 2, d = zeros(1, 0); end
end
function y = squareform(d, way)
    if nargin < 2, way = ''; end
    if ~isempty(way) && strcmp(way, 'tovector') || isempty(way) && ~isvector(d) || isempty(way) && isscalar(d) && d == 0
        if size(d, 1) ~= size(d, 2) || any(diag(d) ~= 0), error('stats:squareform:BadInput', 'The distance matrix must be square with zeros on its diagonal.'); end, y = d(tril(true(size(d)), -1)).'; return
    end
    n = (1 + sqrt(1 + 8 * numel(d))) / 2; if n ~= round(n), error('stats:squareform:BadVectorSize', 'The size of the input vector is not correct.'); end
    y = zeros(n); y(tril(true(n), -1)) = d; y = y + y.';
end
function [D, I] = pdist2(x, y, m, varargin)
    if nargin < 3, m = 'euclidean'; end
    p = []; if ~isempty(varargin) && isnumeric(varargin{1}), p = varargin{1}; varargin(1) = []; end
    D = distance_(x, y, m, p); I = [];
    if ~isempty(varargin), k = min(varargin{2}, size(D, 1)); [D, I] = sort(D, 1, ternary_(strcmpi(varargin{1}, 'Largest'), 'descend', 'ascend')); D = D(1:k, :); I = I(1:k, :); end
end
function [i, d] = knnsearch(x, y, varargin)
    o = testopts_(struct('k', 1, 'distance', 'euclidean', 'p', [], 'nsmethod', '', 'includeties', false, 'cov', [], 'scale', []), varargin); p = o.p; if ~isempty(o.cov), p = o.cov; elseif ~isempty(o.scale), p = o.scale; end
    k = min(o.k, size(x, 1)); m = size(y, 1); i = zeros(m, k); d = i; step = max(1, floor(4e6 / max(size(x, 1), 1)));
    for a = 1:step:m, b = min(a + step - 1, m); D = distance_(x, y(a:b, :), o.distance, p); if k == 1, [v, j] = min(D, [], 1); else, [v, j] = sort(D, 1); v = v(1:k, :); j = j(1:k, :); end, i(a:b, :) = j.'; d(a:b, :) = v.'; end
end
function [i, d] = rangesearch(x, y, r, varargin)
    o = testopts_(struct('distance', 'euclidean', 'p', []), varargin); D = distance_(x, y, o.distance, o.p); m = size(y, 1); i = cell(m, 1); d = i; for k = 1:m, j = find(D(:, k) <= r); [v, s] = sort(D(j, k)); i{k} = j(s).'; d{k} = v.'; end
end
function [id, C, sumd, D] = kmeans(x, k, varargin)
    % Lloyd's iterations from k-means++ seeds, improved by moving single points
    o = testopts_(struct('distance', 'sqeuclidean', 'replicates', 1, 'start', 'plus', 'maxiter', 100, 'emptyaction', 'singleton', 'display', 'off', 'onlinephase', 'off', 'options', []), varargin);
    x = double(x); if isrow(x) && ~isscalar(x), x = x.'; end, n = size(x, 1); keep = ~any(isnan(x), 2); X = x(keep, :); m = size(X, 1);
    if ~isscalar(k) || k ~= round(k) || k < 1 || k > m, error('stats:kmeans:TooManyClusters', 'The number of clusters must be a positive integer not above the number of points.'); end
    way = lower(char(o.distance)); if ~any(strcmp(way, {'sqeuclidean', 'cityblock', 'cosine', 'correlation'})), error('stats:kmeans:distance', 'Unknown distance ''%s''.', way); end
    if strcmp(way, 'correlation'), X = X - mean(X, 2); end, if any(strcmp(way, {'cosine', 'correlation'})), X = X ./ sqrt(sum(X .^ 2, 2)); end
    city = strcmp(way, 'cityblock'); round_ = strncmp(way, 'co', 2); if city, f = @(a, b) dist_(a, b, 'cityblock', 2); elseif round_, f = @(a, b) max(1 - a * b.', 0); else, f = @(a, b) dist_(a, b, 'squaredeuclidean', 2); end
    best = Inf; reps = o.replicates; if isnumeric(o.start), reps = size(o.start, 3); end
    for rep = 1:reps
        if isnumeric(o.start), c = double(o.start(:, :, rep)); if size(c, 1) ~= k || size(c, 2) ~= size(X, 2), error('stats:kmeans:start', 'The starting centroids have the wrong size.'); end
        elseif strcmp(o.start, 'sample'), c = X(randperm(m, k), :);
        else, c = X(randi(m), :); d = f(X, c); for j = 2:k, if sum(d) > 0, q = weighted_(d, 1); else, q = randi(m); end, c(j, :) = X(q, :); d = min(d, f(X, c(j, :))); end, end
        old = zeros(m, 1);
        for it = 1:o.maxiter
            d = f(X, c); [v, g] = min(d, [], 2);
            for j = 1:k, if ~any(g == j), [~, q] = max(v); g(q) = j; v(q) = 0; end, end
            if isequal(g, old), break, end
            old = g; for j = 1:k, if city, c(j, :) = median(X(g == j, :), 1); else, c(j, :) = mean(X(g == j, :), 1); end, end
            if round_, c = c ./ max(sqrt(sum(c .^ 2, 2)), realmin); end
        end
        d = f(X, c); s = sum(d((1:m)' + (g - 1) * m)); if s < best, best = s; G = g; Cb = c; Db = d; end
    end
    id = nan(n, 1); id(keep) = G; C = Cb; sumd = accumarray(G, Db((1:m)' + (G - 1) * m), [k 1]); D = nan(n, k); D(keep, :) = Db;
end
function [coeff, score, latent, tsq, explained, mu] = pca(x, varargin)
    o = testopts_(struct('centered', true, 'numcomponents', [], 'economy', true, 'algorithm', 'svd', 'variableweights', [], 'rows', 'complete'), varargin); x = double(x); if ischar(o.centered), o.centered = strcmp(o.centered, 'on'); end
    ok = ~any(isnan(x), 2); X = x(ok, :); [n, p] = size(X); mu = mean(X, 1); if ~o.centered, mu = zeros(1, p); end, X = X - mu; v = n - o.centered;
    s = ones(1, p); if ~isempty(o.variableweights), if ischar(o.variableweights), s = std(X, 0, 1); else, s = 1 ./ sqrt(o.variableweights(:)'); end, X = X ./ s; end
    [U, S, V] = svd(X, 'econ'); if isvector(S), S = S(1); end, d = diag(S); if isvector(S), d = S(1); end, k = min(v, p); k = min(k, numel(d)); V = V(:, 1:k); d = d(1:k); latent = d .^ 2 / v; sc = U(:, 1:k) .* d';
    % The largest element of each column is positive.
    [~, i] = max(abs(V), [], 1); g = sign(V(i + (0:k-1) * p)); coeff = V .* g; sc = sc .* g; explained = 100 * latent / sum(latent);
    t = d > max(n, p) * eps(max([d; 0])); tsq = nan(size(x, 1), 1); tsq(ok) = sum((U(:, t) .^ 2) * v, 2); if ~isempty(o.variableweights), coeff = coeff .* s'; end
    score = nan(size(x, 1), k); score(ok, :) = sc; if ~isempty(o.numcomponents), k = min(k, o.numcomponents); coeff = coeff(:, 1:k); score = score(:, 1:k); end
end
function [y, e] = cmdscale(D, p)
    if isvector(D) && ~isscalar(D), D = squareform(D); end
    n = size(D, 1); J = eye(n) - 1 / n; [V, L] = eig(-(J * D .^ 2 * J + (J * D .^ 2 * J)') / 4); [e, i] = sort(diag(L), 'descend'); k = e > max(abs(e)) * eps ^ 0.75; y = V(:, i(k)) .* sqrt(e(k))'; if nargin > 1, y = y(:, 1:min(p, end)); end
    [~, i] = max(abs(y), [], 1); y = y .* sign(y(i + (0:size(y, 2) - 1) * n));
end
function d = mahal(y, x)
    if size(y, 2) ~= size(x, 2), error('stats:mahal:InputSizeMismatch', 'Both arrays must have the same number of columns.'); end
    m = mean(x, 1); [~, R] = qr(x - m, 0); d = sum((R' \ (y - m)') .^ 2, 1)' * (size(x, 1) - 1);
end
function Z = linkage(y, way, m, varargin)
    if nargin < 2, way = 'single'; end
    if nargin < 3, m = 'euclidean'; end
    if iscell(m), varargin = m(2:end); m = m{1}; end
    if ~isvector(y) || iscolumn(y) && ~isscalar(y), y = pdist(y, m, varargin{:}); end
    n = (1 + sqrt(1 + 8 * numel(y))) / 2; if n ~= round(n) || n < 2, error('stats:linkage:BadSize', 'The size of the distance vector is not correct.'); end
    Z = linkage_(double(y), lower(char(way)));
end
function t = cluster(Z, varargin)
    o = testopts_(struct('maxclust', [], 'cutoff', [], 'criterion', 'inconsistent', 'depth', 2), varargin); n = size(Z, 1) + 1;
    if ~isempty(o.maxclust), k = min(max(round(o.maxclust), 1), n); join = (1:n-1)' <= n - k;
    elseif ~isempty(o.cutoff), if strcmp(o.criterion, 'distance'), v = Z(:, 3); else, Y = inconsistent(Z, o.depth); v = Y(:, 4); end, join = v < o.cutoff; for i = 1:n-1, for c = Z(i, 1:2), if c > n, join(i) = join(i) && join(c - n); end, end, end
    else, error('stats:cluster:criterion', 'Give ''MaxClust'' or ''Cutoff''.'); end
    p = 1:2 * n - 1; for i = n-1:-1:1, for c = Z(i, 1:2), if join(i), p(c) = p(n + i); end, end, end, t = p(1:n)'; [~, ~, t] = unique(t); t = t(:);
end
function Y = inconsistent(Z, depth)
    if nargin < 2, depth = 2; end
    n = size(Z, 1) + 1; Y = zeros(n - 1, 4);
    for i = 1:n-1, v = links_(Z, i, depth, n); s = 0; if numel(v) > 1, s = std(v); end, Y(i, :) = [mean(v), s, numel(v), 0]; if s > 0, Y(i, 4) = (Z(i, 3) - Y(i, 1)) / s; end, end
end
function v = links_(Z, i, depth, n), v = Z(i, 3); if depth > 1, for c = Z(i, 1:2), if c > n, v = [v; links_(Z, c - n, depth - 1, n)]; end, end, end, end
function t = clusterdata(x, varargin)
    if isscalar(varargin), c = varargin{1}; Z = linkage(pdist(x)); if c < 2, t = cluster(Z, 'cutoff', c); else, t = cluster(Z, 'maxclust', c); end, return, end
    o = testopts_(struct('maxclust', [], 'cutoff', [], 'linkage', 'single', 'distance', 'euclidean', 'criterion', 'inconsistent'), varargin); Z = linkage(pdist(x, o.distance), o.linkage); if ~isempty(o.maxclust), t = cluster(Z, 'maxclust', o.maxclust); else, t = cluster(Z, 'cutoff', o.cutoff, 'criterion', o.criterion); end
end
function [c, d] = cophenet(Z, y)
    n = size(Z, 1) + 1; m = cell(1, 2 * n - 1); for i = 1:n, m{i} = i; end, D = zeros(n); for i = 1:n-1, a = m{Z(i, 1)}; b = m{Z(i, 2)}; D(a, b) = Z(i, 3); D(b, a) = Z(i, 3); m{n + i} = [a, b]; end
    d = squareform(D); if n == 2, d = D(2, 1); end, if nargin < 2, c = d; else, c = corr(d(:), y(:)); end
end
function [h, t, order] = dendrogram(Z, varargin)
    p = 30; if ~isempty(varargin) && isnumeric(varargin{1}), p = varargin{1}; varargin(1) = []; end, n = size(Z, 1) + 1; if p == 0 || p > n, p = n; end
    t = (1:n)'; if p < n, t = cluster(Z, 'maxclust', p); Z = Z(n-p+1:end, :); names = zeros(1, 0); q = Z(:, 1:2); u = sort(q(q <= 2 * n - p)); w = zeros(1, 2 * n); w(u) = 1:p; w(2*n-p+1:2*n) = p+1:2*p; Z(:, 1:2) = w(q); n = p; end
    order = leaves_(Z, 2 * n - 1, n); x = zeros(1, 2 * n - 1); y = x; x(order) = 1:n; X = []; Y = [];
    for i = 1:n-1, a = Z(i, 1); b = Z(i, 2); g = Z(i, 3); X = [X, x(a), x(a), x(b), x(b), NaN]; Y = [Y, y(a), g, g, y(b), NaN]; x(n + i) = (x(a) + x(b)) / 2; y(n + i) = g; end
    h = plot(X, Y, 'b'); xlim([0.5, n + 0.5]); xticks(1:n); xticklabels(arrayfun(@(k) num2str(k), order, 'UniformOutput', false)); if nargout == 0, clear h t order, end
end
function v = leaves_(Z, k, n)
    v = []; s = k; while ~isempty(s), c = s(end); s(end) = []; if c <= n, v(end+1) = c; else, s = [s, Z(c - n, 2), Z(c - n, 1)]; end, end
end
function s = silhouette(x, id, m)
    if nargin < 3, m = 'sqeuclidean'; end
    if strcmpi(m, 'sqeuclidean'), m = 'squaredeuclidean'; end
    D = distance_(x, x, m, []); [g, names] = grp2idx(id); k = numel(names); n = numel(g); S = D * double(g == 1:k); c = accumarray(g, 1)'; own = S((1:n)' + (g - 1) * n) ./ max(c(g)' - 1, 1); M = S ./ c; M((1:n)' + (g - 1) * n) = Inf; b = min(M, [], 2); s = (b - own) ./ max(own, b); s(c(g) == 1) = 0;
end
function [st, idx] = bootstrp(n, f, varargin)
    k = find(cellfun(@(a) ischar(a), varargin), 1); if ~isempty(k), varargin = varargin(1:k-1); end, if ischar(f), f = str2func(f); end
    m = 1; for j = 1:numel(varargin), v = varargin{j}; if isrow(v) && ~isscalar(v), varargin{j} = v.'; end, m = max(m, size(varargin{j}, 1)); end
    st = []; idx = zeros(m, n);
    for r = 1:n, i = randi(m, m, 1); idx(:, r) = i; a = varargin; for j = 1:numel(a), if size(a{j}, 1) == m, a{j} = a{j}(i, :); end, end, v = f(a{:}); if r == 1, st = zeros(n, numel(v)); end, st(r, :) = v(:).'; end
end
function ci = bootci(n, f, varargin)
    a = 0.05; if iscell(f), d = f(2:end); f = f{1}; for k = 1:2:numel(varargin) - 1, if strcmpi(varargin{k}, 'alpha'), a = varargin{k+1}; end, end, else, d = varargin; end
    % Bias corrected and accelerated percentiles
    for j = 1:numel(d), if isrow(d{j}), d{j} = d{j}.'; end, end
    s = bootstrp(n, f, d{:}); t = f(d{:}); jk = jackknife(f, d{:}); ci = zeros(2, size(s, 2));
    for k = 1:size(s, 2), z = norminv(min(max(mean(s(:, k) < t(k)) + mean(s(:, k) == t(k)) / 2, 0.5 / n), 1 - 0.5 / n)); q = mean(jk(:, k)) - jk(:, k); w = sum(q .^ 3) / (6 * max(sum(q .^ 2), realmin) ^ 1.5); u = z + norminv([a / 2; 1 - a / 2]); ci(:, k) = quantile(s(:, k), normcdf(z + u ./ (1 - w * u))); end
end
function s = jackknife(f, varargin)
    if ischar(f), f = str2func(f); end, for j = 1:numel(varargin), if isrow(varargin{j}), varargin{j} = varargin{j}.'; end, end
    m = size(varargin{1}, 1); s = []; for r = 1:m, a = varargin; for j = 1:numel(a), if size(a{j}, 1) == m, a{j}(r, :) = []; end, end, v = f(a{:}); s(r, :) = v(:).'; end
end

% --- plots ---
function varargout = boxplot(x, varargin)
    g = []; if ~isempty(varargin) && ~(ischar(varargin{1}) && any(strcmpi(varargin{1}, {'Labels', 'Whisker', 'Notch', 'Orientation', 'Symbol', 'Colors', 'Widths', 'Positions', 'OutlierSize'}))), g = varargin{1}; varargin(1) = []; end
    o = testopts_(struct('labels', {{}}, 'whisker', 1.5, 'notch', 'off', 'orientation', 'vertical', 'symbol', 'r+', 'colors', 'b', 'widths', 0.5, 'positions', [], 'outliersize', 6), varargin);
    x = double(x); if isvector(x), x = x(:); if isempty(g), names = {'1'}; g = ones(size(x)); else, [g, names] = groups_(g, numel(x)); names = join_(names); end
    else, names = arrayfun(@(k) num2str(k), 1:size(x, 2), 'UniformOutput', false); if ~isempty(g), names = cellstr(string(g)); end, i = repmat(1:size(x, 2), size(x, 1), 1); g = i(:); x = x(:); end
    if ~isempty(o.labels), names = cellstr(o.labels); end, k = numel(names); pos = 1:k; if ~isempty(o.positions), pos = o.positions; end
    B = []; W = []; M = []; O = []; w = o.widths(1) / 2;
    for j = 1:k
        v = sort(x(g == j & ~isnan(x))); if isempty(v), continue, end, q = quantile(v, [0.25 0.5 0.75]); r = o.whisker * (q(3) - q(1)); in = v(v >= q(1) - r & v <= q(3) + r); a = min([in(:); q(1)]); b = max([in(:); q(3)]); p = pos(j); u = v(v < q(1) - r | v > q(3) + r);
        if strcmp(o.notch, 'on'), h = 1.57 * (q(3) - q(1)) / sqrt(numel(v)); B = [B, [p-w p+w p+w p+w/2 p+w p+w p-w p-w p-w/2 p-w p-w NaN; q(1) q(1) q(2)-h q(2) q(2)+h q(3) q(3) q(2)+h q(2) q(2)-h q(1) NaN]]; M = [M, [p-w/2 p+w/2 NaN; q(2) q(2) NaN]];
        else, B = [B, [p-w p+w p+w p-w p-w NaN; q(1) q(1) q(3) q(3) q(1) NaN]]; M = [M, [p-w p+w NaN; q(2) q(2) NaN]]; end
        W = [W, [p p NaN p p NaN p-w/2 p+w/2 NaN p-w/2 p+w/2 NaN; a q(1) NaN q(3) b NaN a a NaN b b NaN]]; O = [O, [p * ones(1, numel(u)); reshape(u, 1, [])]];
    end
    if isempty(B), error('stats:boxplot:data', 'There are no data to plot.'); end
    flat = strncmpi(o.orientation, 'h', 1); if flat, [B, W, M] = deal(flipud(B), flipud(W), flipud(M)); if ~isempty(O), O = flipud(O); end, end
    held = ishold; h = plot(B(1, :), B(2, :), o.colors(1)); hold on; plot(W(1, :), W(2, :), 'k--'); plot(M(1, :), M(2, :), 'r'); if ~isempty(O) && ~isempty(o.symbol), plot(O(1, :), O(2, :), o.symbol); end, if ~held, hold off, end
    if flat, ylim([min(pos) - 0.5, max(pos) + 0.5]); yticks(pos); yticklabels(names); else, xlim([min(pos) - 0.5, max(pos) + 0.5]); xticks(pos); xticklabels(names); end, if nargout > 0, varargout{1} = h; end
end
function n = join_(c), n = c(:, 1); for j = 2:size(c, 2), n = strcat(n, ',', c(:, j)); end, end
function varargout = histfit(x, n, name)
    if nargin < 2 || isempty(n), n = ceil(sqrt(numel(x))); end
    if nargin < 3, name = 'normal'; end
    x = sample_col_(x); d = fitdist(x, name); e = linspace(min(x), max(x), n + 1); w = e(2) - e(1); if w == 0, w = 1; end, c = histcounts(x, e); held = ishold; h = bar(e(1:end-1) + w / 2, c, 1); hold on; r = max(x) - min(x);
    t = linspace(max(min(x) - 0.1 * r, icdf(d, 1e-4)), min(max(x) + 0.1 * r, icdf(d, 1 - 1e-4)), 100); q = plot(t, pdf(d, t) * numel(x) * w, 'r', 'LineWidth', 2); if ~held, hold off, end, if nargout > 0, varargout{1} = [h; q]; end
end
function varargout = normplot(x)
    if isvector(x), x = x(:); end, held = ishold; h = [];
    for j = 1:size(x, 2), v = sort(sample_col_(x(:, j))); n = numel(v); z = norminv(((1:n)' - 0.5) / n); h = [h, plot(v, z, 'b+')]; hold on; q = quantile(v, [0.25 0.75]); u = norminv([0.25 0.75]); s = (u(2) - u(1)) / (q(2) - q(1)); t = [v(1), v(n)]; plot(t, u(1) + s * (t - q(1)), 'r-.'); end
    if ~held, hold off, end, p = [0.001 0.003 0.01 0.02 0.05 0.10 0.25 0.5 0.75 0.90 0.95 0.98 0.99 0.997 0.999]; m = norminv(min(0.25, 0.4 / n)); ylim([m, -m]); p = p(abs(norminv(p)) <= -m); yticks(norminv(p)); yticklabels(arrayfun(@(a) num2str(a), p, 'UniformOutput', false)); grid on; xlabel('Data'); ylabel('Probability'); title('Normal Probability Plot'); if nargout > 0, varargout{1} = h; end
end
function varargout = qqplot(x, y)
    x = sort(sample_col_(x)); n = numel(x);
    if nargin < 2 || isobject(y), p = ((1:n)' - 0.5) / n; if nargin < 2, q = norminv(p); l = 'Standard Normal Quantiles'; else, q = icdf(y, p); l = 'Quantiles of the Distribution'; end, v = x; t = 'QQ Plot of Sample Data versus Distribution'; yl = 'Quantiles of Input Sample';
    else, y = sort(sample_col_(y)); m = min(n, numel(y)); p = ((1:m)' - 0.5) / m; q = quantile(x, p); v = quantile(y, p); q = q(:); v = v(:); l = 'X Quantiles'; yl = 'Y Quantiles'; t = 'QQ Plot of Two Samples'; end
    a = quantile(q, [0.25 0.75]); b = quantile(v, [0.25 0.75]); s = (b(2) - b(1)) / (a(2) - a(1)); held = ishold; h = plot(q, v, 'b+'); hold on; e = [min(q), max(q)]; plot(e, b(1) + s * (e - a(1)), 'r-.'); if ~held, hold off, end, xlabel(l); ylabel(yl); title(t); if nargout > 0, varargout{1} = h; end
end
function varargout = gscatter(x, y, g, clr, sym, siz)
    if nargin < 3, g = ones(numel(x), 1); end
    if nargin < 4 || isempty(clr), clr = 'rgbcmyk'; end
    if nargin < 5 || isempty(sym), sym = '.'; end
    if nargin < 6 || isempty(siz), siz = 12; end
    [i, names] = groups_(g, numel(x)); names = join_(names); held = ishold; h = [];
    for k = 1:numel(names), h = [h, plot(x(i == k), y(i == k), [clr(mod(k - 1, numel(clr)) + 1), sym(mod(k - 1, numel(sym)) + 1)], 'MarkerSize', siz)]; hold on; end
    if ~held, hold off, end, legend(names{:}); if nargout > 0, varargout{1} = h; end
end
