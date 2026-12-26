classdef OptimizationExpression
    % An optimization variable or an expression in variables: C holds a row of coefficients for each
    % element and a column for each product of variables in M (rows [i j], 0 for none), or Fun is a function.
    properties
        V = {}
        M = zeros(0, 2)
        C = []
        Sz = [1 1]
        Fun = []
        Text = ''
        IsVar = false
    end
    methods
        function e = OptimizationExpression(V, M, C, sz)
            if nargin == 0, return, end
            e.V = V; e.M = M; e.C = C; e.Sz = sz;
        end
        function varargout = size(e, d)
            if nargin > 1, s = [e.Sz, ones(1, max(d) - numel(e.Sz))]; varargout{1} = s(d); elseif nargout < 2, varargout{1} = e.Sz; else, s = [e.Sz, ones(1, nargout)]; varargout = num2cell(s(1:nargout)); varargout{nargout} = prod(e.Sz(nargout:end)); end
        end
        function n = numel(e, varargin), n = prod(e.Sz); end
        function n = length(e), n = max(e.Sz) * (prod(e.Sz) > 0); end
        function r = isempty(e), r = prod(e.Sz) == 0; end
        function r = isscalar(e), r = prod(e.Sz) == 1; end
        function r = isvector(e), r = numel(e.Sz) == 2 && any(e.Sz == 1); end
        function n = end(e, k, m), if m == 1, n = prod(e.Sz); elseif k < m, n = size(e, k); else, n = prod(e.Sz(k:end)); end, end
        function varargout = subsref(e, s)
            if strcmp(s(1).type, '()'), r = oxindex_(e, s(1).subs);
            else
                n = s(1).subs; v = {}; if e.IsVar, v = e.V{1}; end
                switch n
                    case 'Name', if e.IsVar, r = v.Name; else, r = ''; end, case 'LowerBound', oxvar_(e); r = v.Lower; case 'UpperBound', oxvar_(e); r = v.Upper; case 'Type', oxvar_(e); r = v.Type; case 'IndexNames', if e.IsVar, r = v.Index; else, r = {{}, {}}; end
                    case 'Variables', r = struct(); for k = 1:numel(e.V), r.(e.V{k}.Name) = oxofvar_(e.V{k}); end
                    otherwise, r = builtin('subsref', e, s(1));
                end
            end
            if numel(s) > 1, r = subsref(r, s(2:end)); end, varargout{1} = r;
        end
        function e = subsasgn(e, s, v)
            if strcmp(s(1).type, '()'), e = oxassign_(e, s(1).subs, v); return, end
            n = s(1).subs; if ~e.IsVar || ~any(strcmp(n, {'LowerBound', 'UpperBound', 'Type'})), if e.IsVar && strcmp(n, 'Name'), error('optim:var:name', 'The name of a variable cannot be changed.'); end, e = builtin('subsasgn', e, s, v); return, end
            h = e.V{1}; if strcmp(n, 'Type'), h.Type = oxtype_(v); return, end
            if numel(s) > 1, q = h.Lower; if n(1) == 'U', q = h.Upper; end, v = subsasgn(q, s(2:end), v); end, v = oxbound_(v, h.Size); if n(1) == 'L', h.Lower = v; else, h.Upper = v; end
        end
        function r = plus(a, b), r = oxadd_(a, b, 1); end
        function r = minus(a, b), r = oxadd_(a, b, -1); end
        function r = uminus(a), r = oxscale_(a, -1); end
        function r = uplus(a), r = a; end
        function r = times(a, b), r = oxtimes_(a, b); end
        function r = mtimes(a, b), if prod(size(a)) == 1 || prod(size(b)) == 1, r = oxtimes_(a, b); else, r = oxmtimes_(a, b); end, end
        function r = rdivide(a, b), if isnumeric(b), r = oxtimes_(a, 1 ./ b); else, r = oxfun_(@(x, y) x ./ y, a, b); end, end
        function r = mrdivide(a, b), if prod(size(b)) ~= 1, error('optim:expr:divide', 'An expression can only be divided by a scalar.'); end, r = rdivide(a, b); end
        function r = power(a, n)
            if isnumeric(n) && isscalar(n) && n == 1, r = a; elseif isnumeric(n) && isscalar(n) && n == 2, r = oxtimes_(a, a); elseif isnumeric(n) && isscalar(n) && n == 0, r = oxconst_(ones(size(a))); else, r = oxfun_(@(x, y) x .^ y, a, n); end
        end
        function r = mpower(a, n), if prod(size(a)) == 1, r = power(a, n); elseif isequal(n, 2), r = mtimes(a, a); else, r = oxfun_(@(x) x ^ n, a); end, end
        function r = transpose(a), r = oxpick_(a, reshape(reshape(1:numel(a), a.Sz).', 1, []), a.Sz([2 1])); if ~isempty(a.Fun), r = oxfun_(@(x) x.', a); end, end
        function r = ctranspose(a), r = transpose(a); end
        function r = reshape(a, varargin), if isscalar(varargin), s = varargin{1}; else, s = varargin; i = cellfun(@isempty, s); if any(i), s{i} = prod(a.Sz) / prod([s{~i}]); end, s = [s{:}]; end, if prod(s) ~= prod(a.Sz), error('MATLAB:getReshapeDims:notSameNumel', 'Number of elements must not change.'); end, r = a; r.IsVar = false; r.Sz = s; if ~isempty(a.Fun), f = a.Fun; r.Fun = @(v) reshape(f(v), s); end, end
        function r = sum(a, d)
            s = a.Sz; if nargin < 2, d = find(s ~= 1, 1); if isempty(d), d = 1; end, elseif ischar(d) || isstring(d), a = reshape(a, [prod(s) 1]); s = a.Sz; d = 1; end
            if ~isempty(a.Fun), r = oxfun_(@(x) sum(x, d), a); return, end, s = [s, ones(1, d - numel(s))]; n = prod(s); t = s; t(d) = 1; i = reshape(repmat(reshape(1:prod(t), t), [ones(1, d - 1), s(d), 1]), 1, []); r = OptimizationExpression(a.V, a.M, sparse(i, 1:n, 1, prod(t), n) * a.C, t); r = oxclean_(r);
        end
        function r = mean(a, varargin), n = size(sum(a, varargin{:})); r = sum(a, varargin{:}) * (prod(n) / prod(a.Sz)); end
        function r = dot(a, b), r = sum(oxtimes_(reshape(a, [numel(a) 1]), reshape(b, [numel(b) 1]))); end
        function r = prod(a, varargin), r = oxfun_(@(x) prod(x, varargin{:}), a); end
        function r = norm(a, varargin), r = oxfun_(@(x) norm(x, varargin{:}), a); end
        function r = sumsqr(a), r = sum(reshape(oxtimes_(a, a), [numel(a) 1])); end
        function r = horzcat(varargin), r = oxcat_(2, varargin); end
        function r = vertcat(varargin), r = oxcat_(1, varargin); end
        function r = exp(a), r = oxfun_(@exp, a); end
        function r = log(a), r = oxfun_(@log, a); end
        function r = sin(a), r = oxfun_(@sin, a); end
        function r = cos(a), r = oxfun_(@cos, a); end
        function r = tan(a), r = oxfun_(@tan, a); end
        function r = asin(a), r = oxfun_(@asin, a); end
        function r = acos(a), r = oxfun_(@acos, a); end
        function r = atan(a), r = oxfun_(@atan, a); end
        function r = sinh(a), r = oxfun_(@sinh, a); end
        function r = cosh(a), r = oxfun_(@cosh, a); end
        function r = tanh(a), r = oxfun_(@tanh, a); end
        function r = sqrt(a), r = oxfun_(@sqrt, a); end
        function r = abs(a), r = oxfun_(@abs, a); end
        function r = le(a, b), r = oxrel_(a, b, '<='); end
        function r = ge(a, b), r = oxrel_(a, b, '>='); end
        function r = eq(a, b), r = oxrel_(a, b, '=='); end
        function r = lt(a, b), r = oxstrict_(); end
        function r = gt(a, b), r = oxstrict_(); end
        function r = ne(a, b), r = oxstrict_(); end
        function y = evaluate(e, s), y = oxeval_(e, s); end
        function show(e), fprintf('\n%s\n', oxtext_(e)); end
        function write(e, varargin), show(e); end
        function disp(e)
            s = strjoin(arrayfun(@num2str, e.Sz, 'UniformOutput', false), 'x'); if e.IsVar, h = e.V{1}; fprintf('  %s OptimizationVariable ''%s'' (%s)\n', s, h.Name, h.Type); else, fprintf('  %s OptimizationExpression (%s)\n', s, oxkind_(e)); if prod(e.Sz) <= 10, fprintf('\n%s', oxtext_(e)); end, end
        end
    end
end
function oxvar_(e), if ~e.IsVar, error('optim:expr:property', 'Expressions have no bounds and no type; only variables have.'); end, end
function r = oxstrict_(), error('optim:expr:relation', 'Constraints are written with <=, >= or ==.'); end
