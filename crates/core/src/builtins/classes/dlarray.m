classdef dlarray
    % An array whose operations are recorded inside dlfeval, so that dlgradient can find derivatives.
    properties (Hidden)
        V = []
        F = ''
        Id = 0
    end
    methods
        function x = dlarray(v, f)
            if nargin == 0, return, end, if isa(v, 'dlarray'), x = v; elseif isnumeric(v) || islogical(v), x.V = double(v); else, error('deep:dlarray:type', 'The data must be numeric or logical.'); end
            if nargin > 1 && ~isempty(f), f = upper(char(f)); if any(~ismember(f, 'SCBTU')) || any(sum(f == 'CBT'.', 2) > 1), error('deep:dlarray:format', 'The format may hold the letters S, C, B, T and U, with C, B and T at most once.'); end, if numel(f) < ndims(x.V) && any(size(x.V, numel(f) + 1:ndims(x.V)) > 1) && ~(iscolumn(x.V) && isscalar(f)), error('deep:dlarray:format', 'The format needs a letter for each dimension.'); end, [~, o] = ismember(f, 'SCBTU'); [~, i] = sort(o); if ~issorted(o), if numel(i) > 1, x = permute(x, i); end, f = f(i); end, x.F = f; end
        end
        function r = extractdata(x), r = x.V; end
        function r = gather(x), r = x; end
        function r = double(x), r = x; end
        function r = single(x), r = x; end
        function r = stripdims(x), r = x; r.F = ''; end
        function r = dims(x), r = x.F; end
        function r = finddim(x, l), r = find(ismember(x.F, l)); end
        function r = underlyingType(x), r = 'double'; end
        function varargout = size(x, d)
            if nargin < 2, [varargout{1:max(nargout, 1)}] = size(x.V); else, if ischar(d) || isstring(d), d = finddim(x, char(d)); end, varargout{1} = size(x.V, d); end
        end
        function n = numel(x, varargin), n = numel(x.V); end
        function n = ndims(x), n = ndims(x.V); end
        function n = length(x), n = length(x.V); end
        function r = isempty(x), r = isempty(x.V); end
        function r = isscalar(x), r = isscalar(x.V); end
        function r = isvector(x), r = isvector(x.V); end
        function n = end(x, k, m), if m == 1, n = numel(x.V); elseif k < m, n = size(x.V, k); else, s = size(x.V); n = prod(s(k:end)); end, end
        function x = trace_(x), t = dltop_(); t.N = t.N + 1; x.Id = t.Base + t.N; if t.N > numel(t.P), t.P{2 * t.N} = []; t.B{2 * t.N} = []; end, end
        function varargout = subsref(x, s)
            if ~strcmp(s(1).type, '()'), [varargout{1:max(nargout, 1)}] = builtin('subsref', x, s); return, end, i = s(1).subs; for k = 1:numel(i), if isa(i{k}, 'dlarray'), i{k} = i{k}.V; end, end, d = size(x.V); f = x.F; r = x.V(i{:}); if numel(i) < max(ndims(x.V), 2) || ndims(r) > numel(f), f = ''; end, r = node_(r, f, {x}, @(g) {putback_(g, d, i)}); if numel(s) > 1, r = subsref(r, s(2:end)); end, varargout{1} = r;
        end
        function x = subsasgn(x, s, v)
            if ~strcmp(s(1).type, '()'), x = builtin('subsasgn', x, s, v); return, end, if ~isa(x, 'dlarray'), x = dlarray(x); end, i = s(1).subs; y = x.V; d = size(y); y(i{:}) = val_(v); if ~isequal(size(y), d) && (idof_(x) || idof_(v)), error('deep:dlarray:grow', 'An array that is being traced cannot grow; create it in its full size.'); end, x = node_(y, x.F, {x, v}, @(g) {zeroat_(g, i), fit_(g(i{:}), size(val_(v)))});
        end
        function r = plus(a, b), x = val_(a); y = val_(b); r = node_(x + y, fmt_(a, b), {a, b}, @(g) {fit_(g, size(x)), fit_(g, size(y))}); end
        function r = minus(a, b), x = val_(a); y = val_(b); r = node_(x - y, fmt_(a, b), {a, b}, @(g) {fit_(g, size(x)), -fit_(g, size(y))}); end
        function r = times(a, b), x = val_(a); y = val_(b); r = node_(x .* y, fmt_(a, b), {a, b}, @(g) {fit_(g .* y, size(x)), fit_(g .* x, size(y))}); end
        function r = rdivide(a, b), x = val_(a); y = val_(b); z = x ./ y; r = node_(z, fmt_(a, b), {a, b}, @(g) {fit_(g ./ y, size(x)), fit_(-g .* z ./ y, size(y))}); end
        function r = mrdivide(a, b), if numel(b) ~= 1, error('deep:dlarray:divide', 'Division by a matrix is not supported for dlarray.'); end, r = rdivide(a, b); end
        function r = ldivide(a, b), r = rdivide(b, a); end
        function r = power(a, b), x = val_(a); y = val_(b); z = x .^ y; r = node_(z, fmt_(a, b), {a, b}, @(g) {fit_(powslope_(g, x, y), size(x)), fit_(g .* z .* log(x + (x == 0)), size(y))}); if ~isreal(z), error('deep:dlarray:complex', 'The power has complex values, which are not supported.'); end, end
        function r = mpower(a, b), if numel(a) ~= 1 || numel(b) ~= 1, error('deep:dlarray:power', 'Powers of matrices are not supported for dlarray.'); end, r = power(a, b); end
        function r = mtimes(a, b), if numel(a) == 1 || numel(b) == 1, r = times(a, b); return, end, x = val_(a); y = val_(b); r = node_(x * y, '', {a, b}, @(g) {g * y.', x.' * g}); end
        function r = uminus(a), r = node_(-a.V, a.F, {a}, @(g) {-g}); end
        function r = uplus(a), r = a; end
        function r = transpose(a), r = node_(a.V.', '', {a}, @(g) {g.'}); end
        function r = ctranspose(a), r = transpose(a); end
        function r = exp(a), y = exp(a.V); r = node_(y, a.F, {a}, @(g) {g .* y}); end
        function r = log(a), x = a.V; if any(x(:) < 0), error('deep:dlarray:complex', 'The logarithm of negative numbers is not supported.'); end, r = node_(log(x), a.F, {a}, @(g) {g ./ x}); end
        function r = sqrt(a), y = sqrt(a.V); if ~isreal(y), error('deep:dlarray:complex', 'The square root of negative numbers is not supported.'); end, r = node_(y, a.F, {a}, @(g) {g ./ (2 * y)}); end
        function r = sin(a), x = a.V; r = node_(sin(x), a.F, {a}, @(g) {g .* cos(x)}); end
        function r = cos(a), x = a.V; r = node_(cos(x), a.F, {a}, @(g) {-g .* sin(x)}); end
        function r = tan(a), y = tan(a.V); r = node_(y, a.F, {a}, @(g) {g .* (1 + y .^ 2)}); end
        function r = atan(a), x = a.V; r = node_(atan(x), a.F, {a}, @(g) {g ./ (1 + x .^ 2)}); end
        function r = sinh(a), x = a.V; r = node_(sinh(x), a.F, {a}, @(g) {g .* cosh(x)}); end
        function r = cosh(a), x = a.V; r = node_(cosh(x), a.F, {a}, @(g) {g .* sinh(x)}); end
        function r = tanh(a), y = tanh(a.V); r = node_(y, a.F, {a}, @(g) {g .* (1 - y .^ 2)}); end
        function r = abs(a), x = a.V; r = node_(abs(x), a.F, {a}, @(g) {g .* sign(x)}); end
        function r = relu(a), k = a.V > 0; r = node_(a.V .* k, a.F, {a}, @(g) {g .* k}); end
        function r = leakyrelu(a, s), if nargin < 2, s = 0.01; end, k = (a.V > 0) + s * (a.V <= 0); r = node_(a.V .* k, a.F, {a}, @(g) {g .* k}); end
        function r = sigmoid(a), y = 1 ./ (1 + exp(-a.V)); r = node_(y, a.F, {a}, @(g) {g .* y .* (1 - y)}); end
        function r = softplus(a), x = a.V; r = node_(max(x, 0) + log1p(exp(-abs(x))), a.F, {a}, @(g) {g ./ (1 + exp(-x))}); end
        function r = gelu(a), x = a.V; p = erfc(-x / sqrt(2)) / 2; r = node_(x .* p, a.F, {a}, @(g) {g .* (p + x .* exp(-x .^ 2 / 2) / sqrt(2 * pi))}); end
        function r = elu(a, s), if nargin < 2, s = 1; end, x = a.V; k = x > 0; y = s * expm1(min(x, 0)) .* ~k + x .* k; r = node_(y, a.F, {a}, @(g) {g .* (k + ~k .* (y + s))}); end
        function r = softmax(a, varargin)
            f = format_(a, varargin); d = find(f == 'C'); if isempty(d), error('deep:softmax:format', 'The data need a channel dimension; give a format with C.'); end, y = exp(a.V - max(a.V, [], d)); y = y ./ sum(y, d); r = node_(y, a.F, {a}, @(g) {y .* (g - sum(g .* y, d))});
        end
        function r = sum(a, d, varargin)
            x = a.V; s = size(x); f = a.F; if nargin < 2, d = find(s ~= 1, 1); if isempty(d), d = 1; end, elseif ischar(d), if ~strcmp(d, 'all'), error('deep:dlarray:option', 'Unknown option ''%s''.', d); end, d = 1:numel(s); f = ''; end, y = x; for k = d, y = sum(y, k); end, r = node_(y, f, {a}, @(g) {g + zeros(s)});
        end
        function r = mean(a, varargin), r = sum(a, varargin{:}); r = r * (numel(r.V) / numel(a.V)); end
        function [r, k] = max(a, b, d), if nargin < 2, b = []; end, if nargin < 3, d = []; end, [r, k] = extreme_(a, b, d, 1); end
        function [r, k] = min(a, b, d), if nargin < 2, b = []; end, if nargin < 3, d = []; end, [r, k] = extreme_(a, b, d, -1); end
        function r = reshape(a, varargin), s = size(a.V); r = node_(reshape(a.V, varargin{:}), '', {a}, @(g) {reshape(g, s)}); end
        function r = permute(a, o), r = node_(permute(a.V, o), '', {a}, @(g) {ipermute(g, o)}); end
        function r = squeeze(a), y = squeeze(a.V); r = reshape(a, size(y)); end
        function r = repmat(a, varargin), s = size(a.V); i = repmat(reshape(1:prod(s), s), varargin{:}); r = node_(reshape(a.V(i), size(i)), '', {a}, @(g) {reshape(accumarray(i(:), g(:), [prod(s) 1]), s)}); end
        function r = cat(d, varargin), v = cellfun(@val_, varargin, 'UniformOutput', false); n = cellfun(@(x) size(x, d), v); f = ''; for k = 1:numel(varargin), if isa(varargin{k}, 'dlarray') && ~isempty(varargin{k}.F), f = varargin{k}.F; end, end, if d > numel(f), f = ''; end, r = node_(cat(d, v{:}), f, varargin, @(g) split_(g, d, n)); end
        function r = horzcat(varargin), r = cat_(2, varargin); end
        function r = vertcat(varargin), r = cat_(1, varargin); end
        function r = lt(a, b), r = val_(a) < val_(b); end
        function r = gt(a, b), r = val_(a) > val_(b); end
        function r = le(a, b), r = val_(a) <= val_(b); end
        function r = ge(a, b), r = val_(a) >= val_(b); end
        function r = eq(a, b), r = val_(a) == val_(b); end
        function r = ne(a, b), r = val_(a) ~= val_(b); end
        function r = logical(a), r = logical(a.V); end
        function y = fullyconnect(x, W, b, varargin)
            f = format_(x, varargin); s = size(x.V); s(end+1:numel(f)) = 1; c = f == 'S' | f == 'C'; if ~any(c), error('deep:fullyconnect:format', 'The data need a channel dimension; give a format with C.'); end, rest = s(~c); X = reshape(x.V, prod(s(c)), []); w = val_(W); if size(w, 2) ~= size(X, 1), error('deep:fullyconnect:size', 'The weights need %d columns.', size(X, 1)); end, v = val_(b); if isempty(v), v = 0; end, z = w * X + v(:); q = size(x.V); m = size(z, 1); u = size(v);
            y = node_(reshape(z, [m, rest, 1]), ['C' f(~c)], {x, W, b}, @(g) fullback_(reshape(g, m, []), w, X, q, u));
        end
        function y = dlconv(x, W, b, varargin)
            [f, p] = spatial_(x, varargin, true); w = val_(W); v = val_(b); if isempty(v), v = 0; end, o = window_(p, size(x.V), [size(w, 1), size(w, 2)], [1 1]); X = x.V; z = netconv_(X, w, o); u = size(v); y = node_(z + reshape(v, 1, 1, []), f, {x, W, b}, @(g) convback_(X, w, o, g, u));
        end
        function y = maxpool(x, k, varargin), [f, p] = spatial_(x, varargin, false); s = size(x.V); if ischar(k) || isstring(k), k = s(1:2); end, k = k(:).' .* [1 1]; [z, i] = netpool_(x.V, k, window_(p, s, k, [1 1]), true); y = node_(z, f, {x}, @(g) {reshape(accumarray(i(:), g(:), [prod(s) 1]), s)}); end
        function y = avgpool(x, k, varargin), [f, p] = spatial_(x, varargin, false); s = size(x.V); if ischar(k) || isstring(k), k = s(1:2); end, k = k(:).' .* [1 1]; o = window_(p, s, k, [1 1]); z = netpool_(x.V, k, o, false); y = node_(z, f, {x}, @(g) {avgback_(g, s, k, o)}); end
        function [y, mu, v] = batchnorm(x, offset, scale, varargin)
            q = {}; if ~isempty(varargin) && ~ischar(varargin{1}) && ~isstring(varargin{1}), q = varargin(1:2); varargin(1:2) = []; end, o = struct('epsilon', 1e-5); [f, varargin] = format_(x, varargin); for k = 1:2:numel(varargin), if ~strcmpi(varargin{k}, 'Epsilon'), error('deep:batchnorm:option', 'Unknown option ''%s''.', char(varargin{k})); end, o.epsilon = varargin{k + 1}; end
            c = find(f == 'C'); if isempty(c), error('deep:batchnorm:format', 'The data need a channel dimension; give a format with C.'); end, X = x.V; d = [1:c-1, c+1:max(ndims(X), 2)]; s = ones(1, max(ndims(X), 2)); s(c) = size(X, c); n = numel(X) / s(c); a = reshape(val_(scale) + zeros(s(c), 1), s); b = reshape(val_(offset) + zeros(s(c), 1), s); u1 = size(val_(offset)); u2 = size(val_(scale));
            if isempty(q), m = sums_(X, d) / n; X = X - m; w = sums_(X .^ 2, d) / n; else, m = reshape(val_(q{1}) + zeros(s(c), 1), s); w = reshape(val_(q{2}) + zeros(s(c), 1), s); X = X - m; end, r = 1 ./ sqrt(w + o.epsilon); H = X .* r; y = node_(a .* H + b, x.F, {x, offset, scale}, @(g) normback_(g, X, H, r, a, d, n, isempty(q), u1, u2)); mu = dlarray(m(:)); v = dlarray(w(:));
        end
        function y = layernorm(x, offset, scale), f = x.F; c = find(f == 'C'); if isempty(c), error('deep:layernorm:format', 'The data need a channel dimension; give a format with C.'); end, e = find(f ~= 'B' & f ~= 'T'); y = x; n = prod(size(x.V, e)); m = sum(x, e) * (1 / n); z = x - m; v = sum(z .* z, e) * (1 / n); s = ones(1, max(numel(f), 2)); s(c) = size(x.V, c); y = z ./ sqrt(v + 1e-5) .* reshape(scale, s) + reshape(offset, s); y.F = f; end
        function [y, h, c] = lstm(x, H0, C0, W, R, b, varargin)
            % Gates in the order input, forget, candidate, output
            f = format_(x, varargin); X = x.V; if ~strcmp(f, 'CBT') && ~strcmp(f, 'CT') && ~strcmp(f, 'CB'), error('deep:lstm:format', 'The data must have the format CBT.'); end, if strcmp(f, 'CT'), X = reshape(X, size(X, 1), 1, []); end, w = val_(W); r = val_(R); v = val_(b); n = size(r, 2); [~, N, T] = size(X); if size(w, 1) ~= 4 * n || size(w, 2) ~= size(X, 1) || size(r, 1) ~= 4 * n || numel(v) ~= 4 * n, error('deep:lstm:size', 'The weights do not fit the data.'); end
            h = val_(H0) + zeros(n, N); c = val_(C0) + zeros(n, N); G = zeros(4 * n, N, T); H = zeros(n, N, T); K = H; h0 = h; c0 = c; i = 1:n;
            for t = 1:T, z = w * X(:, :, t) + r * h + v(:); g = 1 ./ (1 + exp(-z)); g(2 * n + i, :) = tanh(z(2 * n + i, :)); c = g(n + i, :) .* c + g(i, :) .* g(2 * n + i, :); h = g(3 * n + i, :) .* tanh(c); G(:, :, t) = g; H(:, :, t) = h; K(:, :, t) = c; end
            y = node_(H, 'CBT', {x, W, R, b, H0, C0}, @(g) lstmback_(g, X, w, r, G, H, K, h0, c0, size(x.V), size(v), size(val_(H0)), size(val_(C0)))); if strcmp(f, 'CT'), y = reshape(y, n, T); y.F = 'CT'; h = y(:, end); else, h = node_(h, 'CB', {y}, @(g) {cat(3, zeros(n, N, T - 1), g)}); end, c = dlarray(c, 'CB');
        end
        function l = crossentropy(y, t, varargin)
            kind = 'exclusive'; k = 1; while k < numel(varargin), if any(strcmpi(varargin{k}, {'TargetCategories', 'ClassificationMode'})), kind = lower(char(varargin{k + 1})); varargin(k:k + 1) = []; else, k = k + 2; end, end, f = format_(y, varargin); n = batch_(y.V, f); t = val_(t); p = max(y.V, realmin); if any(strcmp(kind, {'independent', 'multilabel'})), q = max(1 - y.V, realmin); l = node_(-sum(t(:) .* log(p(:)) + (1 - t(:)) .* log(q(:))) / n, '', {y}, @(g) {g * ((1 - t) ./ q - t ./ p) / n}); else, l = node_(-sum(t(:) .* log(p(:))) / n, '', {y}, @(g) {-g * t ./ p / n}); end
        end
        function l = mse(y, t, varargin), f = ''; if isa(y, 'dlarray'), f = format_(y, varargin); end, a = val_(y); d = a - val_(t); n = batch_(a, f); l = node_(sum(d(:) .^ 2) / (2 * n), '', {y, t}, @(g) {g * d / n, -g * d / n}); end
        function l = l2loss(y, t, varargin), l = mse(y, t, varargin{:}) * 2; end
        function l = l1loss(y, t, varargin), f = format_(y, varargin); a = val_(y); d = a - val_(t); n = batch_(a, f); l = node_(sum(abs(d(:))) / n, '', {y, t}, @(g) {g * sign(d) / n, -g * sign(d) / n}); end
        function l = huber(y, t, varargin), f = format_(y, varargin); a = val_(y); d = a - val_(t); n = batch_(a, f); k = abs(d) <= 1; l = node_(sum(0.5 * d(k) .^ 2) / n + sum(abs(d(~k)) - 0.5) / n, '', {y, t}, @(g) {g * max(min(d, 1), -1) / n, -g * max(min(d, 1), -1) / n}); end
        function varargout = dlgradient(y, varargin)
            % Derivatives of a scalar for arrays, structures, cells, tables and networks
            t = dltop_(); if isempty(t), error('deep:dlgradient:trace', 'dlgradient can only be called inside a function that dlfeval evaluates.'); end, k = find(cellfun(@(a) ischar(a) || isstring(a), varargin), 1); if ~isempty(k), for j = k:2:numel(varargin) - 1, if strcmpi(varargin{j}, 'EnableHigherDerivatives') && isequal(logical(varargin{j + 1}), true), error('deep:dlgradient:higher', 'Derivatives of higher order are not supported.'); end, end, varargin(k:end) = []; end
            if numel(y.V) ~= 1, error('deep:dlgradient:scalar', 'The first argument must be a scalar.'); end, n = idof_(y); if ~n, error('deep:dlgradient:trace', 'The first argument does not depend on traced variables.'); end, G = cell(1, max(n, 1)); G{n} = 1;
            for k = n:-1:1, g = G{k}; b = t.B{k}; if isempty(g) || isempty(b), continue, end, p = t.P{k}; q = b(g); for j = 1:numel(p), i = p(j); if i, if isempty(G{i}), G{i} = q{j}; else, G{i} = G{i} + q{j}; end, end, end, G{k} = []; end
            for k = 1:numel(varargin), varargout{k} = dlmap_(@(x) pickgrad_(x, G), varargin{k}); end
        end
        function disp(x), n = arrayfun(@num2str, size(x.V, 1:max(ndims(x.V), numel(x.F))), 'UniformOutput', false); for k = 1:numel(x.F), n{k} = [n{k} '(' x.F(k) ')']; end, fprintf('  %s dlarray\n\n', strjoin(n, [' ' char(215) ' '])); disp(x.V); end
    end
end
function v = val_(x), if isa(x, 'dlarray'), v = x.V; else, v = double(x); end, end
function k = idof_(x), k = 0; if isa(x, 'dlarray') && x.Id > 0, t = dltop_(); if ~isempty(t) && x.Id > t.Base && x.Id <= t.Base + t.N, k = x.Id - t.Base; end, end, end
function g = pickgrad_(x, G), k = idof_(x); if ~k, error('deep:dlgradient:trace', 'The gradient can only be found for variables that are traced.'); end, g = x; g.Id = 0; if k <= numel(G) && ~isempty(G{k}), g.V = reshape(G{k}, size(x.V)); else, g.V = zeros(size(x.V)); end, end
function r = node_(v, f, p, back)
    r = dlarray(); r.V = v; r.F = f; t = dltop_(); if isempty(t), return, end, id = zeros(1, numel(p)); for k = 1:numel(p), x = p{k}; if isa(x, 'dlarray') && x.Id > t.Base && x.Id <= t.Base + t.N, id(k) = x.Id - t.Base; end, end, if ~any(id), return, end
    n = t.N + 1; if n > numel(t.P), t.P{2 * n} = []; t.B{2 * n} = []; end, t.N = n; t.P{n} = id; t.B{n} = back; r.Id = t.Base + n;
end
function g = fit_(g, s), d = size(g); if isequal(d, s), return, end, s(end+1:numel(d)) = 1; if numel(s) > numel(d), d(end+1:numel(s)) = 1; end, for k = find(s == 1 & d > 1), g = sum(g, k); end, g = reshape(g + zeros(s), s); end
function f = fmt_(a, b), f = ''; if isa(a, 'dlarray'), f = a.F; end, if isempty(f) && isa(b, 'dlarray'), f = b.F; end, end
function [f, a] = format_(x, a), f = x.F; k = 1; while k < numel(a), if (ischar(a{k}) || isstring(a{k})) && strcmpi(a{k}, 'DataFormat'), f = upper(char(a{k + 1})); a(k:k + 1) = []; else, k = k + 1; end, end, end
function n = batch_(v, f), n = 1; k = find(f == 'B'); if ~isempty(k), n = size(v, k); end, end
function y = sums_(y, d), for k = d, y = sum(y, k); end, end
function r = cat_(d, c), r = cat(d, c{:}); if ~isa(r, 'dlarray'), r = dlarray(r); end, end
function r = putback_(g, d, i), r = zeros(d); if all(cellfun(@(k) islogical(k) || ischar(k) || numel(unique(k)) == numel(k), i)), r(i{:}) = reshape(g, size(r(i{:}))); else, j = reshape(1:prod(d), d); j = j(i{:}); r = reshape(accumarray(j(:), g(:), [prod(d) 1]), d); end, end
function g = zeroat_(g, i), g(i{:}) = 0; end
function g = powslope_(g, x, y), z = y .* x .^ (y - 1); z(y == 0 & true(size(z))) = 0; g = g .* z; end
function c = split_(g, d, n), c = cell(1, numel(n)); at = 0; i = repmat({':'}, 1, max(ndims(g), d)); for k = 1:numel(n), i{d} = at + (1:n(k)); c{k} = g(i{:}); at = at + n(k); end, end
function [r, k] = extreme_(a, b, d, s)
    k = []; if ~isempty(b), x = val_(a); y = val_(b); p = s * x >= s * y; q = p + zeros(size(p)); if s > 0, z = max(x, y); else, z = min(x, y); end, r = node_(z, fmt_(a, b), {a, b}, @(g) {fit_(g .* q, size(x)), fit_(g .* (1 - q), size(y))}); return, end
    x = a.V; if isempty(d), d = find(size(x) ~= 1, 1); if isempty(d), d = 1; end, end, if s > 0, [z, k] = max(x, [], d); else, [z, k] = min(x, [], d); end, n = size(x, d); o = ones(1, max(ndims(x), d)); o(d) = n; m = reshape(1:n, o) == k; r = node_(z, a.F, {a}, @(g) {g .* m});
end
function c = fullback_(g, w, X, q, u), b = sum(g, 2); if isequal(u, [1 1]) && numel(b) > 1, b = sum(b); end, c = {reshape(w.' * g, q), g * X.', reshape(b, u)}; end
function c = convback_(X, w, o, g, u), [dx, dw] = netconv_(X, w, o, g); b = sum(sum(sum(g, 1), 2), 4); if prod(u) == 1, b = sum(b); end, c = {dx, dw, reshape(b, u)}; end
function dx = avgback_(g, s, k, o)
    % Every element of a window gets the same share: a transposed correlation, one plane at a time
    s(end+1:4) = 1; q = size(g); q(end+1:4) = 1; n = s(3) * s(4); [dx, ~] = netconv_(zeros(s(1), s(2), 1, n), ones(k) / prod(k), o, reshape(g, q(1), q(2), 1, n)); dx = reshape(dx, s);
end
function c = normback_(g, X, H, r, a, d, n, moving, u1, u2)
    ds = sums_(g .* H, d); db = sums_(g, d); e = g .* a; dx = e .* r; if moving, dv = sums_(e .* X, d) .* (-0.5 * r .^ 3); dx = dx + 2 / n * dv .* X - sums_(e .* r, d) / n; end, if prod(u1) == 1, db = sum(db(:)); end, if prod(u2) == 1, ds = sum(ds(:)); end, c = {dx, reshape(db, u1), reshape(ds, u2)};
end
function c = lstmback_(gy, X, w, r, G, H, K, h0, c0, sx, sb, s1, s2)
    n = size(h0, 1); [~, N, T] = size(X); gy = reshape(gy, n, N, T); i = 1:n; dx = zeros(size(X, 1), N, T); dw = zeros(size(w)); dr = zeros(size(r)); db = zeros(4 * n, 1); gh = zeros(n, N); gc = gh;
    for t = T:-1:1
        g = G(:, :, t); c = K(:, :, t); if t > 1, p = K(:, :, t - 1); q = H(:, :, t - 1); else, p = c0; q = h0; end, gh = gh + gy(:, :, t); u = tanh(c); o = g(3 * n + i, :); gc = gc + gh .* o .* (1 - u .^ 2); a = g(i, :); f = g(n + i, :); z = g(2 * n + i, :); e = [gc .* z .* a .* (1 - a); gc .* p .* f .* (1 - f); gc .* a .* (1 - z .^ 2); gh .* u .* o .* (1 - o)]; dw = dw + e * X(:, :, t).'; dr = dr + e * q.'; db = db + sum(e, 2); dx(:, :, t) = w.' * e; gh = r.' * e; gc = gc .* f;
    end
    c = {reshape(dx, sx), dw, dr, reshape(db, sb), fit_(gh, s1), fit_(gc, s2)};
end
function [f, p] = spatial_(x, a, conv)
    [f, a] = format_(x, a); if ~strcmp(f, 'SSCB') && ~strcmp(f, 'SSC'), error('deep:dlarray:spatial', 'Only images with the format SSCB are supported here.'); end, p = struct('Stride', 1, 'Padding', 0, 'DilationFactor', 1); for k = 1:2:numel(a) - 1, n = char(a{k}); if ~isfield(p, n), error('deep:dlarray:option', 'The option ''%s'' is not supported.', n); end, p.(n) = a{k + 1}; end
end
function o = window_(p, s, k, d), o = netwindow_(p.Stride, p.Padding, p.DilationFactor, s, k); end
