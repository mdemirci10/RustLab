% Optimization, second part: problems written with variables, several objectives, global search and delay equations.

% --- variables and expressions ---
function e = optimvar(name, varargin)
    if nargin < 1 || ~(ischar(name) || isstring(name)) || ~isvarname(char(name)), error('optim:var:name', 'The name of a variable must be a valid name.'); end
    sz = []; index = {}; names = {'Type', 'LowerBound', 'UpperBound'}; k = 1;
    while k <= numel(varargin)
        a = varargin{k}; if (ischar(a) || (isstring(a) && isscalar(a))) && any(strcmpi(char(a), names)), break, end
        if isnumeric(a), sz = [sz, double(a(:).')]; for j = 1:numel(a), index{end+1} = {}; end, else, a = cellstr(a); sz(end+1) = numel(a); index{end+1} = a(:).'; end, k = k + 1;
    end
    if isempty(sz), sz = [1 1]; index = {{}, {}}; elseif isscalar(sz), if isempty(index{1}), sz = [sz 1]; index{2} = {}; else, sz = [1 sz]; index = [{{}}, index]; end, end, if any(sz < 0 | sz ~= round(sz)), error('optim:var:size', 'The sizes must be nonnegative whole numbers.'); end
    h = optimvarinfo_(); h.Name = char(name); h.Size = sz; h.Index = index; h.Lower = -Inf(sz); h.Upper = Inf(sz); lo = []; up = [];
    if mod(numel(varargin) - k, 2) ~= 1, error('optim:var:options', 'Options must be given as pairs of names and values.'); end
    for k = k:2:numel(varargin), v = varargin{k+1}; switch lower(char(varargin{k})), case 'type', h.Type = oxtype_(v); case 'lowerbound', lo = v; case 'upperbound', up = v; otherwise, error('optim:var:options', 'Unknown option ''%s''.', char(varargin{k})); end, end
    if ~isempty(lo), h.Lower = oxbound_(lo, sz); end, if ~isempty(up), h.Upper = oxbound_(up, sz); end, e = oxofvar_(h);
end
function t = oxtype_(t), t = lower(char(t)); if ~any(strcmp(t, {'continuous', 'integer'})), error('optim:var:type', 'The type must be ''continuous'' or ''integer''.'); end, end
function v = oxbound_(v, sz), if ~isnumeric(v) && ~islogical(v) || any(isnan(v(:))), error('optim:var:bounds', 'The bounds must be numbers.'); end, v = double(v); if isempty(v), v = -Inf; end, if isscalar(v), v = repmat(v, sz); elseif numel(v) == prod(sz), v = reshape(v, sz); else, error('optim:var:bounds', 'The bounds must be scalars or have the size of the variable.'); end, end
function e = oxofvar_(h), n = prod(h.Size); e = OptimizationExpression({h}, [(1:n).', zeros(n, 1)], speye(n), h.Size); e.IsVar = true; end
function e = optimexpr(varargin), sz = [varargin{cellfun(@isnumeric, varargin)}]; if isempty(sz), sz = [1 1]; elseif isscalar(sz), sz = [sz 1]; end, e = oxconst_(zeros(sz)); end
function c = optimconstr(varargin), sz = [varargin{cellfun(@isnumeric, varargin)}]; if isempty(sz), sz = [0 0]; elseif isscalar(sz), sz = [sz 1]; end, c = OptimizationConstraint([], '', sz); end
function c = optimeq(varargin), c = optimconstr(varargin{:}); end
function c = optimineq(varargin), c = optimconstr(varargin{:}); end
function e = oxconst_(x), x = double(x); e = OptimizationExpression({}, [0 0], sparse(x(:)), size(x)); end
function e = oxof_(x), if isa(x, 'OptimizationExpression'), e = x; e.IsVar = false; elseif isnumeric(x) || islogical(x), e = oxconst_(x); else, error('optim:expr:operand', 'Expressions can only be combined with expressions and numbers.'); end, end
function k = oxkind_(e), if ~isempty(e.Fun), k = 'nonlinear'; elseif any(e.M(:, 2)), k = 'quadratic'; elseif any(e.M(:, 1)), k = 'linear'; else, k = 'constant'; end, end
function [a, b] = oxsame_(a, b)
    % Number the variables of both in the same way
    a = oxof_(a); b = oxof_(b); V = a.V; na = numel(V); m = zeros(1, numel(b.V));
    for k = 1:numel(b.V)
        for j = 1:na, if strcmp(V{j}.Name, b.V{k}.Name), if ~(V{j} == b.V{k}), error('optim:expr:names', 'Two different variables have the name ''%s''.', V{j}.Name); end, m(k) = j; end, end
        if ~m(k), V{end+1} = b.V{k}; m(k) = numel(V); end
    end
    at = [0, cumsum(cellfun(@(v) prod(v.Size), V))]; map = 0; for k = 1:numel(b.V), map = [map, at(m(k)) + (1:prod(b.V{k}.Size))]; end
    if ~isempty(b.M), b.M = sort(reshape(map(b.M + 1), [], 2), 2, 'descend'); end, a.V = V; b.V = V;
end
function e = oxclean_(e)
    % Join equal products, drop those without a coefficient
    [u, ~, k] = unique(e.M, 'rows'); if size(u, 1) < size(e.M, 1), e.C = e.C * sparse(1:numel(k), k(:).', 1, numel(k), size(u, 1)); e.M = u; end
    z = full(any(e.C ~= 0, 1)); if ~all(z) && ~isempty(z), e.C = e.C(:, z); e.M = e.M(z, :); end, if isempty(e.M), e.M = [0 0]; e.C = sparse(prod(e.Sz), 1); end
end
function e = oxpick_(e, i, sz), e.IsVar = false; e.Sz = sz; if isempty(e.Fun), e.C = e.C(i, :); e = oxclean_(e); end, end
function e = oxindex_(e, s)
    n = {}; if e.IsVar, n = e.V{1}.Index; end
    for k = 1:numel(s), if ischar(s{k}) && ~strcmp(s{k}, ':') || isstring(s{k}) || iscell(s{k}), q = {}; if numel(s) == numel(n), q = n{k}; elseif isscalar(s), q = [n{:}]; end, [ok, j] = ismember(cellstr(s{k}), q); if ~all(ok), error('optim:expr:index', 'The variable has no element named ''%s''.', strjoin(cellstr(s{k})(~ok), ', ')); end, s{k} = j; end, end
    if ~isempty(e.Fun), f = e.Fun; r = ones(e.Sz); e = e; e.IsVar = false; e.Sz = size(r(s{:})); e.Fun = @(v) oxsub_(f(v), s); return, end
    i = reshape(1:prod(e.Sz), e.Sz); i = i(s{:}); e = oxpick_(e, i(:), size(i));
end
function y = oxsub_(x, s), y = x(s{:}); end
function e = oxassign_(e, s, v)
    if e.IsVar, error('optim:var:assign', 'The elements of a variable cannot be assigned; set its bounds instead.'); end
    [e, v] = oxsame_(e, v); i = reshape(1:prod(e.Sz), e.Sz); n = numel(i); q = i; q(s{:}) = 0; if numel(q) > n, z = zeros(size(q)); z(i) = 0; o = oxconst_(z); p = zeros(size(q)); if isvector(q), p(1:n) = 1:n; else, p(1:e.Sz(1), 1:e.Sz(2)) = i; end, if ~isempty(e.Fun), error('optim:expr:grow', 'Create the expression in its full size with optimexpr.'); end, C = sparse(numel(q), size(e.C, 2)); C(find(p), :) = e.C(p(p > 0), :); e.C = C; e.Sz = size(q); i = reshape(1:numel(q), size(q)); end, j = i(s{:}); j = j(:);
    if ~isempty(e.Fun) || ~isempty(v.Fun), f = oxhandle_(e); g = oxhandle_(v); e.Fun = @(x) oxput_(f(x), s, g(x)); e.C = []; return, end
    C = v.C; if size(C, 1) == 1 && numel(j) > 1, C = repmat(C, numel(j), 1); elseif size(C, 1) ~= numel(j), error('MATLAB:subsassigndimmismatch', 'Unable to perform assignment because the sizes of the left and right sides do not agree.'); end
    D = e.C; D(j, :) = 0; E = sparse(size(D, 1), size(C, 2)); E(j, :) = C; e.C = [D, E]; e.M = [e.M; v.M]; e = oxclean_(e);
end
function y = oxput_(y, s, v), y(s{:}) = v; end
function r = oxadd_(a, b, s)
    [a, b] = oxsame_(a, b); [ia, ib, sz] = oxspread_(a.Sz, b.Sz); if ~isempty(a.Fun) || ~isempty(b.Fun), f = oxhandle_(a); g = oxhandle_(b); r = OptimizationExpression(a.V, [], [], sz); r.Fun = @(v) f(v) + s * g(v); return, end
    A = a.C; B = b.C; if ~isempty(ia), A = A(ia, :); end, if ~isempty(ib), B = B(ib, :); end, r = oxclean_(OptimizationExpression(a.V, [a.M; b.M], [A, s * B], sz));
end
function [i, j, sz] = oxspread_(a, b)
    % Rows of the operands for every element of the result; [] when they stay as they are
    i = []; j = []; if isequal(a, b), sz = a; return, end, n = max(numel(a), numel(b)); a(end+1:n) = 1; b(end+1:n) = 1; if any(a ~= b & a ~= 1 & b ~= 1), error('MATLAB:sizeDimensionsMustMatch', 'Arrays have incompatible sizes for this operation.'); end
    sz = max(a, b); sz(a == 0 | b == 0) = 0; i = reshape(reshape(1:prod(a), a) + zeros(sz), [], 1); j = reshape(reshape(1:prod(b), b) + zeros(sz), [], 1);
end
function r = oxscale_(a, s), r = a; r.IsVar = false; if ~isempty(a.Fun), f = a.Fun; r.Fun = @(v) s * f(v); else, r.C = s * a.C; end, end
function d = oxdegree_(e), d = 0; if ~isempty(e.Fun), d = 3; elseif any(e.M(:, 2)), d = 2; elseif any(e.M(:, 1)), d = 1; end, end
function r = oxtimes_(a, b)
    [a, b] = oxsame_(a, b); if oxdegree_(a) + oxdegree_(b) > 2, r = oxfun_(@(x, y) x .* y, a, b); return, end, [ia, ib, sz] = oxspread_(a.Sz, b.Sz); A = a.C; B = b.C; if ~isempty(ia), A = A(ia, :); end, if ~isempty(ib), B = B(ib, :); end
    if oxdegree_(b) == 0, r = oxclean_(OptimizationExpression(a.V, a.M, full(sum(B, 2)) .* A, sz)); return, elseif oxdegree_(a) == 0, r = oxclean_(OptimizationExpression(a.V, b.M, full(sum(A, 2)) .* B, sz)); return, end
    r = oxsumprod_(a, b, A, B, 1:prod(sz), sz);
end
function r = oxsumprod_(a, b, A, B, to, sz)
    % Element to(k) gets the product of the rows k of A and B
    [i, p, x] = find(A); [j, q, y] = find(B); n = size(A, 1); if isrow(i), i = i(:); p = p(:); x = x(:); end, if isrow(j), j = j(:); q = q(:); y = y(:); end
    [i, o] = sort(i); p = p(o); x = x(o); [j, o] = sort(j); q = q(o); y = y(o); na = accumarray(i, 1, [n 1]); nb = accumarray(j, 1, [n 1]); s = cumsum([0; nb]); c = nb(i); u = repelem((1:numel(i)).', c); at = cumsum([0; c]); w = (1:numel(u)).' - at(u) + s(i(u));
    M = sort([a.M(p(u), 1), b.M(q(w), 1)], 2, 'descend'); [M, ~, k] = unique(M, 'rows'); if isempty(M), r = oxconst_(zeros(sz)); r.V = a.V; return, end, to = to(:); r = oxclean_(OptimizationExpression(a.V, M, sparse(to(i(u)), k(:), x(u) .* y(w), prod(sz), size(M, 1)), sz));
end
function r = oxmtimes_(a, b)
    [a, b] = oxsame_(a, b); [n, m] = deal(a.Sz(1), a.Sz(2)); q = b.Sz(2); if m ~= b.Sz(1) || numel(a.Sz) > 2 || numel(b.Sz) > 2, error('MATLAB:innerdim', 'Incorrect dimensions for matrix multiplication.'); end, if oxdegree_(a) + oxdegree_(b) > 2, r = oxfun_(@(x, y) x * y, a, b); return, end
    if oxdegree_(a) == 0, A = reshape(full(sum(a.C, 2)), n, m); r = oxclean_(OptimizationExpression(a.V, b.M, kron(speye(q), sparse(A)) * b.C, [n q])); return, elseif oxdegree_(b) == 0, B = reshape(full(sum(b.C, 2)), m, q); r = oxclean_(OptimizationExpression(a.V, a.M, kron(sparse(B.'), speye(n)) * a.C, [n q])); return, end
    [i, k, j] = ndgrid(1:n, 1:m, 1:q); r = oxsumprod_(a, b, a.C(i(:) + (k(:) - 1) * n, :), b.C(k(:) + (j(:) - 1) * m, :), i(:) + (j(:) - 1) * n, [n q]);
end
function r = oxcat_(d, c)
    c = c(~cellfun(@isempty, c)); r = oxof_(c{1}); for k = 2:numel(c), [r, b] = oxsame_(r, c{k}); if any(r.Sz([1:d-1, d+1:end]) ~= b.Sz([1:d-1, d+1:end])), error('MATLAB:catenate:dimensionMismatch', 'Dimensions of arrays being concatenated are not consistent.'); end
        if ~isempty(r.Fun) || ~isempty(b.Fun), f = oxhandle_(r); g = oxhandle_(b); r.Fun = @(v) cat(d, f(v), g(v)); r.Sz(d) = r.Sz(d) + b.Sz(d); r.C = []; continue, end
        na = prod(r.Sz); i = cat(d, reshape(1:na, r.Sz), na + reshape(1:prod(b.Sz), b.Sz)); C = [r.C, sparse(na, size(b.C, 2)); sparse(size(b.C, 1), size(r.C, 2)), b.C]; r = oxclean_(OptimizationExpression(r.V, [r.M; b.M], C(i(:), :), size(i))); end
end
function f = oxhandle_(e)
    % The expression as a function of a structure with the values of the variables
    if ~isempty(e.Fun), f = e.Fun; return, end, n = cellfun(@(v) v.Name, e.V, 'UniformOutput', false); M = e.M; C = e.C; sz = e.Sz; f = @(v) oxvalue_(v, n, M, C, sz);
end
function y = oxvalue_(v, n, M, C, sz), x = 1; for k = 1:numel(n), q = v.(n{k}); x = [x; q(:)]; end, y = reshape(full(C * (x(M(:, 1) + 1) .* x(M(:, 2) + 1))), sz); end
function r = oxfun_(f, varargin)
    V = {}; g = {}; for k = 1:numel(varargin), a = oxof_(varargin{k}); [t, ~] = oxsame_(OptimizationExpression(V, zeros(0, 2), [], [0 0]), a); V = t.V; g{k} = oxhandle_(a); end
    if isscalar(g), a = g{1}; h = @(v) f(a(v)); elseif numel(g) == 2, a = g{1}; b = g{2}; h = @(v) f(a(v), b(v)); else, h = @(v) oxapply_(f, g, v); end, r = OptimizationExpression(V, [], [], [1 1]); r.Fun = h; r.Sz = size(h(oxtrial_(V))); r.Text = func2str(f);
end
function y = oxapply_(f, g, v), a = cellfun(@(q) q(v), g, 'UniformOutput', false); y = f(a{:}); end
function s = oxtrial_(V)
    % Values within the bounds, to learn the size of a result
    s = struct(); for k = 1:numel(V), h = V{k}; x = 0.5 + zeros(h.Size); lo = h.Lower; up = h.Upper; i = x < lo; x(i) = lo(i); i = x > up; x(i) = up(i); s.(h.Name) = x; end
end
function y = oxeval_(e, s)
    if isnumeric(e), y = e; return, end, for k = 1:numel(e.V), h = e.V{k}; if ~isstruct(s) || ~isfield(s, h.Name), error('optim:evaluate:values', 'The structure has no value for the variable ''%s''.', h.Name); elseif numel(s.(h.Name)) ~= prod(h.Size), error('optim:evaluate:size', 'The value of ''%s'' has the wrong size.', h.Name); end, end, f = oxhandle_(e); y = f(s);
end
function c = oxrel_(a, b, rel)
    if strcmp(rel, '>='), e = oxadd_(b, a, -1); else, e = oxadd_(a, b, -1); end, c = OptimizationConstraint(e, rel, []);
end
function t = oxtext_(e)
    if isnumeric(e), t = sprintf('  %s\n', num2str(e)); return, end, if ~isempty(e.Fun), t = sprintf('  nonlinear expression %s of %s\n', e.Text, strjoin(cellfun(@(v) v.Name, e.V, 'UniformOutput', false), ', ')); return, end
    n = {}; for k = 1:numel(e.V), h = e.V{k}; q = prod(h.Size); if q == 1, n{end+1} = h.Name; else, for i = 1:q, if any(h.Size(1:2) == 1) && numel(h.Size) == 2, n{end+1} = sprintf('%s(%d)', h.Name, i); else, s = cell(1, numel(h.Size)); [s{:}] = ind2sub(h.Size, i); n{end+1} = sprintf('%s(%s)', h.Name, strjoin(cellfun(@num2str, s, 'UniformOutput', false), ',')); end, end, end, end
    t = ''; for r = 1:min(size(e.C, 1), 50)
        l = ''; [~, o] = sortrows([e.M(:, 1) == 0, e.M(:, 2) == 0, e.M]); for k = o(:).', c = full(e.C(r, k)); if c == 0, continue, end, m = e.M(k, :); if ~any(m), w = num2str(abs(c)); else, w = n{m(1)}; if m(2) == m(1), w = [w '^2']; elseif m(2), w = [w '*' n{m(2)}]; end, if abs(c) ~= 1, w = [num2str(abs(c)) '*' w]; end, end, if isempty(l), if c < 0, w = ['-' w]; end, l = w; elseif c < 0, l = [l ' - ' w]; else, l = [l ' + ' w]; end, end
        if isempty(l), l = '0'; end, t = [t sprintf('  %s\n', l)]; end
end
function varargout = fcn2optimexpr(f, varargin)
    k = 1; while k <= numel(varargin) && ~((ischar(varargin{k}) || isstring(varargin{k})) && any(strcmpi(varargin{k}, {'OutputSize', 'ReuseEvaluation', 'Analysis', 'Display'}))), k = k + 1; end, a = varargin(1:k-1); u = cellfun(@(x) isa(x, 'OptimizationExpression'), a); if ~any(u), error('optim:fcn2optimexpr:input', 'At least one argument must be an optimization expression.'); end
    for j = 1:max(nargout, 1), varargout{j} = oxfun_(@(varargin) oxout_(f, j, a, u, varargin), a{u}); end
end
function y = oxout_(f, j, a, u, v), a(u) = v; r = cell(1, j); [r{:}] = f(a{:}); y = r{j}; end

% --- problems ---
function p = optimproblem(varargin), p = opnew_(varargin); end
function p = eqnproblem(varargin), p = opnew_(varargin); if isempty(p.Equations), p.Equations = struct(); end, end
function p = opnew_(a), p = OptimizationProblem(); if mod(numel(a), 2), error('optim:problem:options', 'Options must be given as pairs of names and values.'); end, for k = 1:2:numel(a), n = {'Description', 'ObjectiveSense', 'Objective', 'Constraints', 'Equations'}; i = find(strcmpi(a{k}, n)); if isempty(i), error('optim:problem:options', 'Unknown option ''%s''.', char(a{k})); end, p = subsasgn(p, substruct('.', n{i}), a{k+1}); end, end
function c = oplist_(p), c = {}; for q = {p.Constraints, p.Equations}, x = q{1}; if isa(x, 'OptimizationConstraint'), c{end+1} = x; elseif isstruct(x), for f = fieldnames(x).', v = x.(f{1}); if ~isa(v, 'OptimizationConstraint'), error('optim:problem:constraints', 'The constraint ''%s'' must be a relation between expressions.', f{1}); end, if ~isempty(v.Items), c{end+1} = v; end, end, elseif ~isempty(x), error('optim:problem:constraints', 'Constraints must be relations between expressions.'); end, end, end
function V = opvars_(p)
    t = OptimizationExpression({}, zeros(0, 2), [], [0 0]); L = {}; if ~isempty(p.Objective), L = {p.Objective}; end, for c = oplist_(p), L = [L, c{1}.Items]; end, for e = L, [t, ~] = oxsame_(t, e{1}); end, V = t.V; [~, i] = sort(cellfun(@(v) v.Name, V, 'UniformOutput', false)); V = V(i);
end
function s = opstruct_(p, varargin)
    % The problem as a structure for a solver
    x0 = []; if ~isempty(varargin) && isstruct(varargin{1}), x0 = varargin{1}; varargin(1) = []; end, o = []; solver = ''; for k = 1:2:numel(varargin) - 1, switch lower(char(varargin{k})), case 'options', o = varargin{k+1}; case 'solver', solver = char(varargin{k+1}); case {'objectivefunctionname', 'constraintfunctionname', 'filelocation'}, otherwise, error('optim:problem:options', 'Unknown option ''%s''.', char(varargin{k})); end, end
    V = opvars_(p); if isempty(V), error('optim:problem:empty', 'The problem has no variables.'); end, every = OptimizationExpression(V, zeros(0, 2), [], [0 0]); n = sum(cellfun(@(v) prod(v.Size), V)); lb = []; ub = []; int = []; for k = 1:numel(V), if strcmp(V{k}.Type, 'integer'), int = [int, numel(lb) + (1:prod(V{k}.Size))]; end, lb = [lb; V{k}.Lower(:)]; ub = [ub; V{k}.Upper(:)]; end
    A = sparse(0, n); b = zeros(0, 1); E = A; d = b; ci = {}; ce = {};
    for c = oplist_(p), eq_ = strcmp(c{1}.Relation, '=='); for q = c{1}.Items
        [~, e] = oxsame_(every, q{1}); if oxdegree_(e) > 1, if eq_, ce{end+1} = oxhandle_(e); else, ci{end+1} = oxhandle_(e); end, continue, end, [R, r] = opmatrix_(e, n); if eq_, E = [E; R]; d = [d; -r]; else, A = [A; R]; b = [b; -r]; end, end, end
    A = full(A); E = full(E); s = struct(); f = p.Objective; sg = 1; if strcmp(p.ObjectiveSense, 'maximize'), sg = -1; end, g = 0; H = []; h = zeros(n, 1);
    if ~isempty(p.Equations), if isempty(ce) , kind = 'lsqlin'; else, kind = 'fsolve'; end
    else, if isempty(f), f = 0; end, [~, f] = oxsame_(every, f); g = oxdegree_(f); if g < 3, u = f.M(:, 2) > 0; [R, h0] = opmatrix_(OptimizationExpression(f.V, f.M(~u, :), f.C(:, ~u), [1 1]), n); h = full(R).'; H = zeros(n); if g == 2, m = f.M(u, :); H = accumarray(m, full(f.C(1, u)).', [n n]); H = H + H.'; end, end
        nl = ~isempty(ci) || ~isempty(ce); if g == 2 && ~nl && isempty(int) && min(eig(sg * H)) < -1e-9 * max(1, norm(H)), nl = true; end
        if g < 2 && ~nl, if isempty(int), kind = 'linprog'; else, kind = 'intlinprog'; end, elseif ~isempty(int), kind = 'ga'; elseif g == 2 && ~nl, kind = 'quadprog'; elseif ~nl && isempty(b) && isempty(d) && all(isinf([lb; ub])), kind = 'fminunc'; else, kind = 'fmincon'; end
    end
    if ~isempty(solver), if ~any(strcmp(solver, {'fmincon', 'ga', 'patternsearch', 'particleswarm', 'simulannealbnd', kind})) && ~(strcmp(solver, 'fminunc') && isempty(ci) && isempty(ce)), error('optim:problem:solver', 'The solver ''%s'' does not fit this problem; use %s.', solver, kind); end, kind = solver; end
    x = []; if ~isempty(x0), for k = 1:numel(V), if ~isfield(x0, V{k}.Name) || numel(x0.(V{k}.Name)) ~= prod(V{k}.Size), error('optim:problem:x0', 'The starting point must hold a value of the right size for ''%s''.', V{k}.Name); end, x = [x; double(x0.(V{k}.Name)(:))]; end, end
    if any(strcmp(kind, {'fmincon', 'fminunc', 'fsolve'})) && isempty(x), error('optim:problem:needsX0', 'This problem is nonlinear and needs a starting point: solve(prob, x0) with a structure of values.'); end
    if isempty(o), o = struct('Display', 'off'); end, F = @(x) 0; if ~isempty(f) && isempty(p.Equations), q = oxhandle_(f); F = @(x) sg * q(opvalues_(x, V)); end, N = []; if ~isempty(ci) || ~isempty(ce), N = @(x) opnonlin_(x, V, ci, ce); end, w = {'Aineq', A, 'bineq', b, 'Aeq', E, 'beq', d, 'lb', lb, 'ub', ub};
    switch kind
        case 'linprog', s = struct('f', sg * h, w{:}, 'x0', x); case 'intlinprog', s = struct('f', sg * h, 'intcon', int, w{:}); case 'quadprog', s = struct('H', sg * H, 'f', sg * h, w{:}, 'x0', x);
        case 'fmincon', s = struct('objective', F, 'x0', x, w{:}, 'nonlcon', N); case 'fminunc', s = struct('objective', F, 'x0', x); case 'fsolve', s = struct('objective', @(x) opequations_(x, V, ce, E, d), 'x0', x); case 'lsqlin', s = struct('C', E, 'd', d, 'lb', lb, 'ub', ub); case 'ga', s = struct('fitnessfcn', @(x) F(x(:)), 'nvars', n, w{:}, 'nonlcon', [], 'intcon', int); if ~isempty(N), s.nonlcon = @(x) N(x(:)); end
        otherwise, if ~isempty(int) || ~isempty(d) || (~isempty(b) || ~isempty(N)) && ~strcmp(kind, 'patternsearch'), error('optim:problem:solver', 'The solver ''%s'' does not support these constraints.', kind); end, s = struct('objective', F, 'x0', x, w{:}, 'nonlcon', N, 'nvars', n);
    end
    s.solver = kind; s.options = o; if g < 3 && isempty(p.Equations), s.f0 = h0; else, s.f0 = 0; end
end
function [R, r] = opmatrix_(e, n), k = e.M(:, 1) > 0; R = sparse(size(e.C, 1), n); R(:, e.M(k, 1)) = e.C(:, k); r = full(sum(e.C(:, ~k), 2)); end
function v = opvalues_(x, V), v = struct(); at = 0; for k = 1:numel(V), m = prod(V{k}.Size); v.(V{k}.Name) = reshape(x(at+1:at+m), V{k}.Size); at = at + m; end, end
function [c, q] = opnonlin_(x, V, ci, ce), v = opvalues_(x, V); c = []; q = []; for f = ci, y = f{1}(v); c = [c; y(:)]; end, for f = ce, y = f{1}(v); q = [q; y(:)]; end, end
function y = opequations_(x, V, ce, E, d), [~, y] = opnonlin_(x, V, {}, ce); y = [y; E * x(:) - d]; end
function k = opsolver_(p), V = opvars_(p); s = opstruct_(p, oxtrial_(V)); k = s.solver; end
function [sol, f, flag, out, lam] = opsolve_(p, varargin)
    s = opstruct_(p, varargin{:}); V = opvars_(p); k = s.solver; o = s.options; if ~isfield(o, 'Display'), o.Display = 'off'; end, lam = []; f = []; out = struct(); w = {}; if isfield(s, 'Aineq'), w = {s.Aineq, s.bineq, s.Aeq, s.beq, s.lb, s.ub}; end
    switch k
        case 'linprog', [x, f, flag, out, lam] = linprog(s.f, w{:}, o); case 'intlinprog', [x, f, flag, out] = intlinprog(s.f, s.intcon, w{:}, o); case 'quadprog', [x, f, flag, out, lam] = quadprog(s.H, s.f, w{:}, s.x0, o);
        case 'fmincon', [x, f, flag, out, lam] = fmincon(s.objective, s.x0, w{:}, s.nonlcon, o); case 'fminunc', [x, f, flag, out] = fminunc(s.objective, s.x0, o); case 'fsolve', [x, f, flag, out] = fsolve(s.objective, s.x0, o);
        case 'lsqlin', if all(isinf([s.lb; s.ub])), x = pinv(s.C) * s.d; flag = 1; else, [x, ~, ~, flag, out] = lsqlin(s.C, s.d, [], [], [], [], s.lb, s.ub, [], o); end, if isempty(x), f = []; else, f = s.C * x - s.d; if norm(f) > 1e-6 * max(1, norm(s.d)), flag = -2; end, end
        case 'ga', [x, f, flag, out] = ga(s.fitnessfcn, s.nvars, w{:}, s.nonlcon, s.intcon, o); case 'patternsearch', if isempty(s.x0), error('optim:problem:needsX0', 'This solver needs a starting point.'); end, [x, f, flag, out] = patternsearch(s.objective, s.x0, w{:}, s.nonlcon, o);
        case 'particleswarm', [x, f, flag, out] = particleswarm(@(x) s.objective(x(:)), s.nvars, s.lb, s.ub, o); otherwise, if isempty(s.x0), error('optim:problem:needsX0', 'This solver needs a starting point.'); end, [x, f, flag, out] = simulannealbnd(s.objective, s.x0, s.lb, s.ub, o);
    end
    out.solver = k; if isempty(x), sol = struct(); for j = 1:numel(V), sol.(V{j}.Name) = []; end, return, end, sol = opvalues_(x, V); if any(strcmp(k, {'linprog', 'intlinprog', 'quadprog'})), if strcmp(p.ObjectiveSense, 'maximize'), f = -f; end, f = f + s.f0; elseif ~any(strcmp(k, {'fsolve', 'lsqlin'})) && strcmp(p.ObjectiveSense, 'maximize'), f = -f; end
end

% --- minimax and goals ---
function [x, f, m, flag, out, lam] = fminimax(fun, x0, varargin)
    [args, o] = optlast_(varargin); args = optpad_(args, 7); fun = optfun_(fun); x0 = optstart_(x0); s = size(x0); n = numel(x0); f = fun(x0); k = round(optget_(o, 'AbsoluteMaxObjectiveCount', 0)); [x, flag, out, lam] = goalsolve_(@(x) minimaxrows_(fun(x), k), x0, max(minimaxrows_(f, k)), args, o); f = fun(x); m = max(minimaxrows_(f, k));
end
function r = minimaxrows_(f, k), f = f(:); r = [f; -f(1:k)]; end
function [x, f, a, flag, out, lam] = fgoalattain(fun, x0, goal, w, varargin)
    [args, o] = optlast_(varargin); args = optpad_(args, 7); fun = optfun_(fun); x0 = optstart_(x0); f = fun(x0); goal = double(goal(:)); w = double(w(:)); if isscalar(w), w = w * ones(numel(f), 1); end, if numel(goal) ~= numel(f) || numel(w) ~= numel(f), error('optim:fgoalattain:size', 'There must be a goal and a weight for each objective.'); end
    e = round(optget_(o, 'EqualityGoalCount', 0)); u = w; u(w == 0) = 1; r = @(f) (reshape(f, [], 1) - goal); a0 = max(r(f) ./ abs(u)); h = r; if e, h = @(f) goalrows_(r(f), e); w = [w; w(1:e)]; end
    [x, flag, out, lam] = goalsolve_(@(x) h(fun(x)), x0, a0, args, o, w); f = fun(x); q = r(f); k = w(1:numel(q)) ~= 0; a = max(q(k) ./ w(k)); if isempty(a), a = 0; end
end
function r = goalrows_(r, e), r = [r; -r(1:e)]; end
function [x, flag, out, lam] = goalsolve_(rows, x0, a0, args, o, w)
    % min a with rows(x) <= a w
    s = size(x0); n = numel(x0); if nargin < 6, w = 1; end, [A, b, E, e, lb, ub] = optlin_(n, args{1:6}); con = args{7}; q = o; if isempty(q), q = struct('Display', 'off'); else, q.Display = 'off'; end
    [z, ~, flag, out, lam] = fmincon(@(z) z(end), [x0(:); a0], [A, zeros(size(A, 1), 1)], b, [E, zeros(size(E, 1), 1)], e, [lb; -Inf], [ub; Inf], @(z) goalcon_(rows, z, s, w, con), q); x = reshape(z(1:n), s); optsay_(o, 'Local minimum possible. Constraints satisfied.');
end
function [c, q] = goalcon_(rows, z, s, w, con), x = reshape(z(1:end-1), s); c = rows(x) - z(end) * w; q = []; if ~isempty(con), [c1, q] = con(x); c = [c; c1(:)]; q = q(:); end, end

% --- several starting points, several objectives, surrogates ---
function p = createOptimProblem(solver, varargin)
    if ~any(strcmp(solver, {'fmincon', 'fminunc', 'lsqnonlin', 'lsqcurvefit'})), error('globaloptim:problem:solver', 'The solver must be fmincon, fminunc, lsqnonlin or lsqcurvefit.'); end
    p = struct('objective', [], 'x0', [], 'Aineq', [], 'bineq', [], 'Aeq', [], 'beq', [], 'lb', [], 'ub', [], 'nonlcon', [], 'xdata', [], 'ydata', [], 'solver', solver, 'options', struct('Display', 'off')); f = fieldnames(p); for k = 1:2:numel(varargin) - 1, i = find(strcmpi(varargin{k}, f)); if isempty(i), error('globaloptim:problem:field', 'Unknown field ''%s''.', char(varargin{k})); end, p.(f{i}) = varargin{k+1}; end
end
function p = CustomStartPointSet(x), p = struct('StartPoints', double(x)); end
function p = RandomStartPointSet(varargin), o = testopts_(struct('numstartpoints', 10, 'artificialbound', 1000), varargin); p = struct('NumStartPoints', o.numstartpoints, 'ArtificialBound', o.artificialbound); end
function x = list(p, q), if isfield(p, 'StartPoints'), x = p.StartPoints; else, x = startpoints_(q, p.NumStartPoints, p.ArtificialBound); end, end
function x = startpoints_(p, n, big), d = numel(p.x0); lo = -big * ones(d, 1); hi = -lo; if ~isempty(p.lb), k = isfinite(p.lb(:)); lo(k) = p.lb(k); end, if ~isempty(p.ub), k = isfinite(p.ub(:)); hi(k) = p.ub(k); end, k = hi <= lo; if ~isempty(p.lb), hi(k & isfinite(p.lb(:))) = lo(k & isfinite(p.lb(:))) + 2 * big; end, k = hi <= lo; lo(k) = hi(k) - 2 * big; x = lo.' + rand(n, d) .* (hi - lo).'; end
function [x, f, flag, out, sols] = multistart_(m, p, n, search)
    if ~isstruct(p) || ~isfield(p, 'solver') || isempty(p.x0), error('globaloptim:run:problem', 'The problem must come from createOptimProblem and have a starting point.'); end, t0 = tic; s = size(p.x0); q = p.options; q.Display = 'off'; R = {}; cnt = 0; good = 0;
    if search
        if ~strcmp(p.solver, 'fmincon'), error('globaloptim:run:solver', 'GlobalSearch works with fmincon only.'); end, X = startpoints_(p, n, 1000); g = arrayfun(@(k) startmerit_(p, reshape(X(k, :), s)), (1:n).'); cnt = n; [~, i] = sort(g(1:min(m.NumStageOnePoints, n))); [~, j] = sort(g); X = [p.x0(:).'; X(i(1), :); X(j(1:min(end, max(10, ceil(n / 25)))), :)];
    elseif isstruct(n), X = list(n, p); if size(X, 2) ~= numel(p.x0), error('globaloptim:run:points', 'The starting points must have %d columns.', numel(p.x0)); end
    else, if ~isscalar(n) || n < 1 || n ~= round(n), error('globaloptim:run:points', 'The number of starting points must be a positive whole number.'); end, X = [p.x0(:).'; startpoints_(p, n - 1, 1000)]; end
    if strncmp(m.StartPointsToRun, 'bounds', 6), k = true(size(X, 1), 1); if ~isempty(p.lb), k = k & all(X >= p.lb(:).', 2); end, if ~isempty(p.ub), k = k & all(X <= p.ub(:).', 2); end, X = X(k, :); end
    for k = 1:size(X, 1)
        x0 = reshape(X(k, :), s); try, switch p.solver, case 'fmincon', [x, f, e, o] = fmincon(p.objective, x0, p.Aineq, p.bineq, p.Aeq, p.beq, p.lb, p.ub, p.nonlcon, q); case 'fminunc', [x, f, e, o] = fminunc(p.objective, x0, q); case 'lsqnonlin', [x, f, ~, e, o] = lsqnonlin(p.objective, x0, p.lb, p.ub, q); otherwise, [x, f, ~, e, o] = lsqcurvefit(p.objective, x0, p.xdata, p.ydata, p.lb, p.ub, q); end, catch err, if k == 1, rethrow(err); end, continue, end
        cnt = cnt + o.funcCount; if e > 0, good = good + 1; end, if e > 0 || isempty(R), R{end+1} = struct('X', x, 'Fval', f, 'Exitflag', e, 'X0', {{x0}}); end, if toc(t0) > m.MaxTime, break, end
    end
    F = cellfun(@(r) r.Fval, R); b = cellfun(@(r) r.Exitflag <= 0, R); [~, i] = sortrows([b(:), F(:)]); R = R(i); sols = R{1}; for k = 2:numel(R), u = sols(end); r = R{k}; if abs(r.Fval - u.Fval) <= m.FunctionTolerance * max(1, abs(u.Fval)) && norm(r.X(:) - u.X(:)) <= max(m.XTolerance, 1e-4) * max(1, norm(u.X(:))), sols(end).X0 = [u.X0, r.X0]; else, sols(end+1) = r; end, end
    x = sols(1).X; f = sols(1).Fval; flag = 2 - (good == size(X, 1)); if sols(1).Exitflag <= 0, flag = min(sols(1).Exitflag, 0); end, out = struct('funcCount', cnt, 'localSolverTotal', size(X, 1), 'localSolverSuccess', good, 'message', sprintf('%d out of %d local solver runs converged with a positive local solver exit flag.', good, size(X, 1))); if ~any(strcmpi(m.Display, {'off', 'none'})), fprintf('\n%s\n\n', out.message); end
end
function v = startmerit_(p, x)
    v = p.objective(x); if ~isfinite(v) || ~isreal(v), v = realmax / 1e10; end, c = 0; if ~isempty(p.nonlcon), [a, b] = p.nonlcon(x); c = sum(max(a(:), 0)) + sum(abs(b(:))); end, if ~isempty(p.Aineq), c = c + sum(max(p.Aineq * x(:) - p.bineq(:), 0)); end, if ~isempty(p.Aeq), c = c + sum(abs(p.Aeq * x(:) - p.beq(:))); end, v = v + 1000 * c;
end
function [x, F, flag, out, pop, scores] = gamultiobj(fun, n, varargin)
    % Sorting by dominance with crowding distances (Deb's NSGA-II)
    [args, o] = optlast_(varargin); args = optpad_(args, 8); fun = optfun_(fun); n = globalsize_(n); [A, b, E, e, lb, ub] = optlin_(n, args{1:6}); con = args{7}; ints = double(args{8}(:)).'; if any(lb > ub), error('optim:bounds', 'The lower bounds exceed the upper bounds.'); end
    N = optget_(o, 'PopulationSize', 50 + 150 * (n > 5)); gens = optget_(o, 'MaxGenerations', 200 * n); part = optget_(o, 'ParetoFraction', 0.35); stall = optget_(o, 'MaxStallGenerations', 100); tol = optget_(o, 'FunctionTolerance', 1e-4); vec = opton_(o, 'UseVectorized');
    lo = max(lb.', -10); hi = min(ub.', 10); k = hi < lo; hi(k) = lo(k) + 20; k = isinf(lb.') & hi < lo; lo(k) = hi(k) - 20; pop = lo + rand(N, n) .* (hi - lo); Z = []; if ~isempty(e), Z = null(E); end, pop = gafix_(pop, lb, ub, ints, E, e, Z); [S, v] = paretoscore_(fun, pop, A, b, E, e, con, vec); cnt = N; [r, d] = paretorank_(S, v); w = hi - lo; w(w == 0) = 1; old = Inf; idle = 0; flag = 0;
    for g = 1:gens
        a = randi(N, 2 * N, 2); i = a(:, 1); j = a(:, 2); q = r(j) < r(i) | (r(j) == r(i) & d(j) > d(i)); i(q) = j(q); p = pop(i(1:N), :); q = pop(i(N+1:end), :);
        % Simulated binary crossover and polynomial mutation
        u = rand(N, n); c = (2 * u) .^ (1 / 16); h = u > 0.5; c(h) = (1 ./ (2 * (1 - u(h)))) .^ (1 / 16); h = rand(N, n) < 0.5; c(h) = 1; s = 2 * (rand(N, n) < 0.5) - 1; kids = ((p + q) + s .* c .* (p - q)) / 2; m = rand(N, n) < 1 / n; u = rand(N, n); t = (2 * u) .^ (1 / 21) - 1; h = u > 0.5; t(h) = 1 - (2 * (1 - u(h))) .^ (1 / 21); kids = kids + m .* t .* w; if ~isempty(ints), kids(:, ints) = kids(:, ints) + (rand(N, numel(ints)) < 0.2) .* randi([-1 1], N, numel(ints)); end
        kids = gafix_(kids, lb, ub, ints, E, e, Z); [S1, v1] = paretoscore_(fun, kids, A, b, E, e, con, vec); cnt = cnt + N; pop = [pop; kids]; S = [S; S1]; v = [v; v1]; [r, d] = paretorank_(S, v); [~, i] = sortrows([r, -d]); i = i(1:N); pop = pop(i, :); S = S(i, :); v = v(i); r = r(i); d = d(i);
        f = S(r == 1, :); z = [min(f, [], 1), max(f, [], 1), mean(f, 1)]; if max(abs(z - old)) < tol * max(1, max(abs(z))), idle = idle + 1; else, idle = 0; old = z; end, if idle >= stall, flag = 1; break, end
    end
    k = find(r == 1 & v <= 1e-3); [~, i] = sort(d(k), 'descend'); k = k(i(1:min(end, max(ceil(part * N), 1)))); x = pop(k, :); F = S(k, :); [F, i] = sortrows(F); x = x(i, :); if isempty(k), flag = -2; end, pop = pop; scores = S; text = 'Optimization terminated: maximum number of generations exceeded.'; if flag == 1, text = 'Optimization terminated: average change in the spread of Pareto solutions less than options.FunctionTolerance.'; end, out = struct('generations', g, 'funccount', cnt, 'message', text); optsay_(o, text);
end
function [S, v] = paretoscore_(fun, p, A, b, E, e, con, vec), if vec, S = fun(p); else, S = []; for k = 1:size(p, 1), S(k, :) = reshape(fun(p(k, :)), 1, []); end, end, S(isnan(S)) = Inf; [~, v] = gascore_(@(x) zeros(size(x, 1), 1), p, A, b, E, e, con, true); end
function [r, d] = paretorank_(S, v)
    n = size(S, 1); D = true(n); T = false(n); for k = 1:size(S, 2), D = D & S(:, k) <= S(:, k).'; T = T | S(:, k) < S(:, k).'; end, D = D & T; b = v > 1e-9; u = v(:) < v(:).'; D = (~b & ~b.' & D) | (~b & b.') | (b & b.' & u); r = zeros(n, 1); d = zeros(n, 1); c = sum(D, 1).'; l = 0;
    while any(r == 0), l = l + 1; f = find(r == 0 & c == 0); if isempty(f), f = find(r == 0); end, r(f) = l; c = c - sum(D(f, :), 1).'; for k = 1:size(S, 2), [s, i] = sort(S(f, k)); w = s(end) - s(1); if ~(w > 0) || ~isfinite(w), w = 1; end, q = zeros(numel(f), 1); q([1 end]) = Inf; q(2:end-1) = (s(3:end) - s(1:end-2)) / w; d(f(i)) = d(f(i)) + q; end, end
end
function [x, f, flag, out, trials] = surrogateopt(fun, lb, ub, varargin)
    % A cubic radial basis function through the results, searched near the best point and all over
    if isstruct(fun), a = optproblem_(fun, {'objective', 'lb', 'ub', 'intcon', 'Aineq', 'bineq', 'Aeq', 'beq', 'options'}); fun = a{1}; lb = a{2}; ub = a{3}; varargin = a(4:end); end
    [args, o] = optlast_(varargin); args = optpad_(args, 5); fun = optfun_(fun); lb = double(lb(:)); ub = double(ub(:)); n = numel(lb); if numel(ub) ~= n || any(~isfinite([lb; ub])) || any(lb > ub), error('globaloptim:surrogateopt:bounds', 'All variables need finite bounds.'); end, ints = double(args{1}(:)).'; if ~isempty(args{4}), error('globaloptim:surrogateopt:equalities', 'Linear equalities are not supported.'); end
    [A, b] = optrows_(n, args{2}, args{3}); most = optget_(o, 'MaxFunctionEvaluations', max(200, 50 * n)); m0 = min(max(20, 2 * n + 1), most); w = ub - lb; X = zeros(0, n); F = []; V = []; at = lb.'; fix_ = @(P) gafix_(P, lb, ub, ints, zeros(0, n), [], []); s = 0.2; miss = 0; hit = 0;
    P = zeros(m0, n); for j = 1:n, P(:, j) = (randperm(m0).' - rand(m0, 1)) / m0; end, P = fix_(lb.' + P .* w.'); x0 = optget_(o, 'InitialPoints', []); if ~isempty(x0), P = [fix_(x0); P]; end
    for k = 1:most
        if k <= size(P, 1), x = P(k, :); else
            u = unique(X, 'rows', 'stable'); [~, i] = ismember(u, X, 'rows'); Z = (u - lb.') ./ max(w, realmin).'; g = F(i); q = isfinite(g) & isreal(g); Z = Z(q, :); g = g(q); g = min(g, median(g) + 3 * (median(g) - min(g)) + 1e-12); m = numel(g); T = [ones(m, 1), Z]; c = [pdist2(Z, Z) .^ 3 + 1e-10 * eye(m), T; T.', zeros(n + 1)] \ [g; zeros(n + 1, 1)];
            Y = fix_([best + s * randn(200 * min(n, 5), n) .* w.' .* (rand(200 * min(n, 5), n) < max(0.3, min(1, 5 / n))); lb.' + rand(100 * min(n, 5), n) .* w.']); if ~isempty(b), Y = Y(all(Y * A.' <= b.' + 1e-9, 2), :); end, D = min(pdist2((Y - lb.') ./ max(w, realmin).', Z), [], 2); Y = Y(D > 1e-6, :); D = D(D > 1e-6); if isempty(Y), break, end
            y = pdist2((Y - lb.') ./ max(w, realmin).', Z) .^ 3 * c(1:m) + [ones(size(Y, 1), 1), (Y - lb.') ./ max(w, realmin).'] * c(m+1:end); a = [0.3 0.5 0.8 0.95 1](mod(k, 5) + 1); y = a * (y - min(y)) / max(max(y) - min(y), realmin) + (1 - a) * (max(D) - D) / max(max(D) - min(D), realmin); [~, i] = min(y); x = Y(i, :);
        end
        r = fun(x); v = 0; if isstruct(r), if isfield(r, 'Ineq'), v = sum(max(r.Ineq(:), 0)); end, if isfield(r, 'Fval'), r = r.Fval; else, r = 0; end, end, if ~isempty(b), v = v + sum(max(A * x.' - b - 1e-9, 0)); end, X(k, :) = x; F(k, 1) = r; V(k, 1) = v; if any(V > 0) && ~all(V > 0), z = max(F(V == 0)); F(k) = F(k) * (v == 0) + (v > 0) * (max(z, r) + v); end
        [~, i] = sortrows([V, F]); if i(1) == k, hit = hit + 1; miss = 0; else, miss = miss + 1; hit = 0; end, best = X(i(1), :); if k > m0, if hit > 1, s = min(2 * s, 0.4); hit = 0; elseif miss > max(5, n), s = s / 2; miss = 0; if s < 1e-5, s = 0.2; end, end, end
    end
    x = best; f = F(i(1)); flag = 0; if V(i(1)) > 1e-6, flag = -2; end, trials = struct('X', X, 'Fval', F); out = struct('funccount', numel(F), 'constrviolation', V(i(1)), 'message', 'surrogateopt stopped because it exceeded the function evaluation limit.'); optsay_(o, out.message);
end

% --- delay differential equations ---
function o = ddeset(varargin), o = odeset(varargin{:}); end
function v = ddeget(varargin), v = odeget(varargin{:}); end
function s = dde23(f, lags, history, span, o, varargin)
    if nargin < 4, error('MATLAB:minrhs', 'Not enough input arguments.'); end, if nargin < 5, o = []; end, lags = double(lags(:)); if any(~(lags > 0)) || any(~isfinite(lags)), error('MATLAB:dde23:NotPosLags', 'The lags must all be positive.'); end
    s = ddesolve_('dde23', odefun_(f), @(t, y) t - lags, history, span, o, varargin, lags);
end
function s = ddesd(f, delays, history, span, o, varargin)
    if nargin < 4, error('MATLAB:minrhs', 'Not enough input arguments.'); end, if nargin < 5, o = []; end, l = []; if isnumeric(delays), l = double(delays(:)); if any(l <= 0), error('MATLAB:ddesd:NotPosLags', 'The lags must all be positive.'); end, d = @(t, y) t - l; else, d = odefun_(delays); d = @(t, y) reshape(min(d(t, y), t), [], 1); end
    s = ddesolve_('ddesd', odefun_(f), d, history, span, o, varargin, l);
end
function s = ddesolve_(name, f, d, history, span, o, args, lags)
    % Bogacki and Shampine's formulas with the solution so far as a cubic interpolant. Steps over a delay are iterated.
    span = double(span(:)).'; old = []; if isstruct(history), old = history; span(1) = old.x(end); elseif isa(history, 'function_handle'), history = @(t) reshape(history(t), [], 1); else, c = double(history(:)); history = @(t) c; end
    if numel(span) < 2 || ~(span(end) > span(1)), error('MATLAB:dde:span', 'The interval must increase.'); end, t = span(1); tf = span(end); rtol = optget_(o, 'RelTol', 1e-3); atol = optget_(o, 'AbsTol', 1e-6); atol = double(atol(:)); ev = optget_(o, 'Events', []); jumps = double(optget_(o, 'Jumps', []));
    if isempty(old), y = history(t); T = t; Y = y; else, T = old.x; Y = old.y; y = Y(:, end); t = T(end); history = old.history; end, y0 = optget_(o, 'InitialY', []); n = numel(y); first = 1; if ~isempty(y0), y = double(y0(:)); if isempty(old), Y = y; else, T = [T, t]; Y = [Y, y]; end, end
    g = @(t, y, look) odecheck_(f(t, y, ddepast_(d(t, y), look, t), args{:}), n); H = struct('T', T, 'Y', Y, 'P', zeros(n, numel(T)), 'n', numel(T), 'h', history); if ~isempty(old), H.P(:, 1:numel(old.x)) = old.yp; end, look = @(z) ddelook_(H, z, [], [], [], []); k1 = g(t, y, look); H.P(:, H.n) = k1;
    % Points where derivatives of the solution jump
    stops = tf; if ~isempty(lags), c = [span(1), jumps(:).']; if ~isempty(old) && isfield(old, 'discont'), c = [c, old.discont]; end, found = c; for i = 1:3, c = unique(reshape(c + lags, 1, [])); c = c(c < tf); if isempty(c) || numel(c) > 2000, break, end, found = [found, c]; end, stops = unique([found, tf]); end, disc = stops; stops = stops(stops > t);
    hmax = min(optget_(o, 'MaxStep', (tf - span(1)) / 10), tf - t); w = max(abs(y), atol / rtol); h = optget_(o, 'InitialStep', []); if isempty(h), h = min(hmax, 0.8 * rtol ^ (1 / 3) / max(norm(k1 ./ w, inf), 1e-3 / hmax)); end, te = []; ye = []; ie = []; if ~isempty(ev), ev = odefun_(ev); v0 = ddeevents_(ev, d, t, y, look, args); end, steps = 0; bad = 0; done = false;
    while ~done
        stops = stops(stops > t + 4 * eps(max(abs(t), 1e-300))); h = min(h, hmax); at = false; if isempty(stops), break, end, if t + 1.01 * h >= stops(1), h = stops(1) - t; at = true; end, if h < 16 * eps(max(abs(t), realmin)), warning(['MATLAB:' name ':IntegrationTolNotMet'], 'Failure at t=%e. Unable to meet the tolerances.', t); break, end
        over = any(d(t + h, y) > t); y1 = y + h * k1; k4 = k1; it = 0; e0 = Inf;
        while true
            look = @(z) ddelook_(H, z, t, h, y1, k4); if ~over && it == 0, look = @(z) ddelook_(H, z, [], [], [], []); end, k2 = g(t + h / 2, y + h / 2 * k1, look); k3 = g(t + 3 * h / 4, y + 3 * h / 4 * k2, look); z1 = y + h * (2 * k1 + 3 * k2 + 4 * k3) / 9; k4n = g(t + h, z1, look); it = it + 1;
            c = norm((z1 - y1) ./ max(max(abs(y), abs(z1)), atol / rtol), inf); y1 = z1; k4 = k4n; if ~over || c <= 0.1 * rtol, ok = true; break, end, if it > 8, ok = false; break, end
        end
        e = h * norm((-5 / 72 * k1 + k2 / 12 + k3 / 9 - k4 / 8) ./ max(max(abs(y), abs(y1)), atol / rtol), inf); if ~all(isfinite(y1)), e = Inf; end
        if ~ok || e > rtol, bad = bad + 1; if ok && isfinite(e), h = h * max(0.5, 0.8 * (rtol / e) ^ (1 / 3)); else, h = h / 2; end, continue, end
        t1 = t + h; if at, t1 = stops(1); end, stop = false;
        if ~isempty(ev)
            look = @(z) ddelook_(H, z, t, h, y1, k4); [v1, term, way] = ddeevents_(ev, d, t1, y1, look, args); hit = zeros(0, 2);
            for i = find(v0 .* v1 < 0 | (v1 == 0 & v0 ~= 0)).', if way(i) && sign(v1(i) - v0(i)) ~= sign(way(i)), continue, end, a = 0; b = 1; va = v0(i); for q = 1:60, m = (a + b) / 2; ym = hermite_(y, y1, k1, k4, h, m); vm = ddeevents_(ev, d, t + m * h, ym, look, args); if sign(vm(i)) == sign(va), a = m; else, b = m; end, if (b - a) * h < 4 * eps(t1), break, end, end, hit(end+1, :) = [b, i]; end
            v0 = v1; hit = sortrows(hit); for q = 1:size(hit, 1), m = hit(q, 1); [z, dz] = hermite_(y, y1, k1, k4, h, m); te(end+1) = t + m * h; ye(:, end+1) = z; ie(end+1) = hit(q, 2); if term(hit(q, 2)), t1 = t + m * h; y1 = z; k4 = dz; stop = true; break, end, end
        end
        t = t1; y = y1; k1 = k4; steps = steps + 1; q = H.n + 1; if q > size(H.T, 2), H.T(1, 2 * q) = 0; H.Y(1, 2 * q) = 0; H.P(1, 2 * q) = 0; end, H.n = q; H.T(q) = t; H.Y(:, q) = y; H.P(:, q) = k1; h = h * min(5, max(0.2, 0.8 * (rtol / max(e, 1e-30)) ^ (1 / 3))); if stop || t >= tf, done = true; end
    end
    q = 1:H.n; s = struct('solver', name, 'history', history, 'discont', disc(disc <= H.T(H.n)), 'x', H.T(q), 'y', H.Y(:, q), 'stats', struct('nsteps', steps, 'nfailed', bad), 'yp', H.P(:, q)); if ~isempty(ev), s.ie = ie; s.xe = te; s.ye = ye; end
end
function Z = ddepast_(z, look, t), Z = zeros(numel(look(t)), numel(z)); for k = 1:numel(z), Z(:, k) = look(z(k)); end, end
function y = ddelook_(H, z, t, h, y1, k)
    a = H.T(1); n = H.n; b = H.T(n); if z < a || n == 1 && z <= a, if z < a, y = H.h(z); else, y = H.Y(:, 1); end, return, end
    if z <= b, i = min(max(sum(H.T(1:n) <= z), 1), n - 1); w = H.T(i + 1) - H.T(i); y = hermite_(H.Y(:, i), H.Y(:, i + 1), H.P(:, i), H.P(:, i + 1), w, (z - H.T(i)) / w); return, end
    if isempty(t), y = H.Y(:, n) + (z - b) * H.P(:, n); else, y = hermite_(H.Y(:, n), y1, H.P(:, n), k, h, (z - t) / h); end
end
function [v, term, way] = ddeevents_(ev, d, t, y, look, args)
    [v, term, way] = ev(t, y, ddepast_(d(t, y), look, t), args{:}); v = v(:); term = term(:); way = way(:); if isempty(way), way = zeros(size(v)); end, term(end+1:numel(v), 1) = 0; way(end+1:numel(v), 1) = 0;
end
