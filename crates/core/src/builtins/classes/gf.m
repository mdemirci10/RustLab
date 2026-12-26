classdef gf
    % Arrays over the field with 2^m elements.
    properties
        x = uint32(0)
        m = 1
        prim_poly = 3
    end
    methods
        function g = gf(x, m, p)
            if nargin == 0, return, end, if isa(x, 'gf'), g = x; return, end, if nargin < 2, m = 1; end, g.prim_poly = gfprim_(m); g.m = m; if nargin > 2 && ~isempty(p), g.prim_poly = double(p); end
            x = double(x); if any(x(:) < 0 | x(:) >= 2 ^ m | x(:) ~= round(x(:))), error('comm:gf:range', 'The elements must be whole numbers from 0 to %d.', 2 ^ m - 1); end, g.x = uint32(x);
        end
        function varargout = subsref(g, s)
            if strcmp(s(1).type, '()'), r = g; r.x = g.x(s(1).subs{:}); elseif strcmp(s(1).type, '.'), switch s(1).subs, case 'x', r = g.x; case 'm', r = g.m; case 'prim_poly', r = g.prim_poly; otherwise, error('comm:gf:property', 'Unknown property ''%s''.', s(1).subs); end, else, error('comm:gf:index', 'Galois arrays are indexed with parentheses.'); end, if numel(s) > 1, r = subsref(r, s(2:end)); end, varargout{1} = r;
        end
        function g = subsasgn(g, s, v), if strcmp(s(1).type, '.'), g = builtin('subsasgn', g, s, v); return, end, if ~isa(g, 'gf'), g = gf(g, v.m, v.prim_poly); end, [~, v] = gfpair_(g, v); g.x(s(1).subs{:}) = uint32(v); end
        function varargout = size(g, varargin), [varargout{1:max(nargout, 1)}] = size(g.x, varargin{:}); end
        function n = numel(g, varargin), n = numel(g.x); end
        function n = length(g), n = length(g.x); end
        function r = isempty(g), r = isempty(g.x); end
        function n = end(g, k, m), if m == 1, n = numel(g.x); else, n = size(g.x, k); end, end
        function y = double(g), y = double(g.x); end
        function r = plus(a, b), [r, a, b] = gfpair_(a, b); r.x = uint32(bitxor(a + 0 * b, b + 0 * a)); end
        function r = minus(a, b), r = plus(a, b); end
        function r = uminus(a), r = a; end
        function r = times(a, b), [r, a, b] = gfpair_(a, b); r.x = uint32(gfmul_(a, b, r.m, r.prim_poly)); end
        function r = rdivide(a, b), [r, a, b] = gfpair_(a, b); r.x = uint32(gfmul_(a, gfinv_(b, r.m, r.prim_poly), r.m, r.prim_poly)); end
        function r = mtimes(a, b)
            [r, a, b] = gfpair_(a, b); if isscalar(a) || isscalar(b), r.x = uint32(gfmul_(a, b, r.m, r.prim_poly)); return, end, if size(a, 2) ~= size(b, 1), error('MATLAB:innerdim', 'Incorrect dimensions for matrix multiplication.'); end, y = zeros(size(a, 1), size(b, 2)); for k = 1:size(a, 2), y = bitxor(y, gfmul_(a(:, k), b(k, :), r.m, r.prim_poly)); end, r.x = uint32(y);
        end
        function r = power(a, n), r = a; [e, l] = gftab_(a.m, a.prim_poly); x = double(a.x); n = double(n) + 0 * x; x = x + 0 * n; if any(x(:) == 0 & n(:) < 0), error('comm:gf:zero', 'Division by zero.'); end, y = reshape(e(mod(reshape(l(x + 1), size(x)) .* n, 2 ^ a.m - 1) + 1), size(x)); y(x == 0) = 0; y(n == 0) = 1; r.x = uint32(y); end
        function r = mpower(a, n), if isscalar(a.x), r = power(a, n); return, end, if n < 0, a = inv(a); n = -n; end, r = a; r.x = uint32(eye(size(a.x, 1))); for k = 1:n, r = mtimes(r, a); end, end
        function r = mldivide(a, b), [r, a, b] = gfpair_(a, b); if isscalar(a), r.x = uint32(gfmul_(b, gfinv_(a, r.m, r.prim_poly), r.m, r.prim_poly)); return, end, r.x = uint32(gfsolve_(a, b, r.m, r.prim_poly)); end
        function r = mrdivide(a, b), if isscalar(b), r = rdivide(a, b); else, r = transpose(mldivide(transpose(b), transpose(a))); end, end
        function r = inv(a), r = a; r.x = uint32(gfsolve_(double(a.x), eye(size(a.x, 1)), a.m, a.prim_poly)); end
        function r = det(a), r = a; [~, d] = gfsolve_(double(a.x), zeros(size(a.x, 1), 0), a.m, a.prim_poly); r.x = uint32(d); end
        function r = transpose(a), r = a; r.x = a.x.'; end
        function r = ctranspose(a), r = a; r.x = a.x.'; end
        function r = reshape(a, varargin), r = a; r.x = reshape(a.x, varargin{:}); end
        function r = sum(a, varargin), r = a; x = double(a.x); y = 0; for k = 0:a.m - 1, y = y + 2 ^ k * mod(sum(mod(floor(x / 2 ^ k), 2), varargin{:}), 2); end, r.x = uint32(y); end
        function r = horzcat(varargin), [r, c] = gfall_(varargin); r.x = uint32([c{:}]); end
        function r = vertcat(varargin), [r, c] = gfall_(varargin); r.x = uint32(vertcat(c{:})); end
        function r = eq(a, b), [~, a, b] = gfpair_(a, b); r = a == b; end
        function r = ne(a, b), [~, a, b] = gfpair_(a, b); r = a ~= b; end
        function r = isequal(a, b), r = isequal(double(a), double(b)); end
        function r = log(a), if any(a.x(:) == 0), error('comm:gf:zero', 'The logarithm of zero does not exist.'); end, [~, l] = gftab_(a.m, a.prim_poly); r = reshape(l(double(a.x) + 1), size(a.x)); end
        function r = conv(a, b), [r, a, b] = gfpair_(a, b); y = zeros(1, numel(a) + numel(b) - 1); for k = 1:numel(a), i = k:k + numel(b) - 1; y(i) = bitxor(y(i), gfmul_(a(k), b(:).', r.m, r.prim_poly)); end, r.x = uint32(y); end
        function r = polyval(p, x), [r, p, x] = gfpair_(p, x); y = zeros(size(x)); for k = 1:numel(p), y = bitxor(gfmul_(y, x, r.m, r.prim_poly), p(k)); end, r.x = uint32(y); end
        function r = roots(p), r = p; c = double(p.x(:)).'; z = zeros(0, 1); c = c(find(c, 1):end); for v = 0:2 ^ p.m - 1, while numel(c) > 1, q = zeros(1, numel(c)); s = 0; for k = 1:numel(c), s = bitxor(gfmul_(s, v, p.m, p.prim_poly), c(k)); q(k) = s; end, if s, break, end, z(end+1, 1) = v; c = q(1:end-1); end, end, r.x = uint32(z); end
        function disp(g), if g.m == 1, fprintf('GF(2) array.\n\nArray elements = \n\n'); else, fprintf('GF(2^%d) array. Primitive polynomial = %s (%d decimal)\n\nArray elements = \n\n', g.m, gfpolytext_(g.prim_poly), g.prim_poly); end, disp(g.x); end
    end
end
function [r, a, b] = gfpair_(a, b)
    if isa(a, 'gf'), r = a; if isa(b, 'gf') && (b.m ~= a.m || b.prim_poly ~= a.prim_poly), error('comm:gf:fields', 'The arrays belong to different fields.'); elseif ~isa(b, 'gf'), b = gf(b, a.m, a.prim_poly); end, else, r = b; a = gf(a, b.m, b.prim_poly); end, a = double(a.x); b = double(b.x);
end
function [r, c] = gfall_(c), r = c{find(cellfun(@(q) isa(q, 'gf'), c), 1)}; for k = 1:numel(c), [~, ~, c{k}] = gfpair_(r, c{k}); end, end
function [b, d] = gfsolve_(a, b, m, p)
    n = size(a, 1); if size(a, 2) ~= n || size(b, 1) ~= n, error('comm:gf:square', 'The matrix must be square and fit the right side.'); end, d = 1;
    for k = 1:n, i = find(a(k:n, k), 1) + k - 1; if isempty(i), d = 0; if isempty(b), return, end, error('comm:gf:singular', 'The matrix is singular.'); end, a([k i], :) = a([i k], :); b([k i], :) = b([i k], :); d = gfmul_(d, a(k, k), m, p); v = gfinv_(a(k, k), m, p); a(k, :) = gfmul_(a(k, :), v, m, p); if ~isempty(b), b(k, :) = gfmul_(b(k, :), v, m, p); end, for i = [1:k-1, k+1:n], f = a(i, k); if f, a(i, :) = bitxor(a(i, :), gfmul_(a(k, :), f, m, p)); if ~isempty(b), b(i, :) = bitxor(b(i, :), gfmul_(b(k, :), f, m, p)); end, end, end, end
end
function t = gfpolytext_(p), b = dec2bin(p) - '0'; t = {}; for k = find(b), e = numel(b) - k; if e > 1, t{end+1} = sprintf('D^%d', e); elseif e, t{end+1} = 'D'; else, t{end+1} = '1'; end, end, t = strjoin(t, '+'); end
