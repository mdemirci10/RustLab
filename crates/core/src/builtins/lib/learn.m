% Statistics, second part: regression models as objects, analysis of variance, and machine learning.

% --- generalized linear and nonlinear regression ---
function m = fitglm(X, varargin)
    [X, y, names, yname, model, rest] = lminput_(X, varargin{:});
    o = testopts_(struct('varnames', {{}}, 'intercept', true, 'distribution', 'normal', 'link', '', 'exclude', [], 'binomialsize', []), rest); if ~isempty(o.varnames), names = cellstr(o.varnames(1:end-1)); yname = char(o.varnames{end}); end
    y = double(y); if size(X, 1) ~= size(y, 1) && isrow(y), y = y(:); end, if size(X, 1) ~= size(y, 1), error('stats:fitlm:InputSizeMismatch', 'The predictors and the response must have the same number of observations.'); end
    o.distribution = lower(char(o.distribution)); i = find(strcmp(o.distribution, {'normal', 'binomial', 'poisson', 'gamma'})); if isempty(i), error('stats:fitglm:distribution', 'The distribution must be normal, binomial, poisson or gamma.'); end
    all = {'identity', 'logit', 'log', 'reciprocal'}; if isempty(o.link), o.link = all{i}; end, o.link = lower(char(o.link)); if size(y, 2) == 2, o.binomialsize = y(:, 2); y = y(:, 1); end
    z = y; if ~isempty(o.binomialsize), z = y ./ o.binomialsize(:); end, if i == 2 && any(z < 0 | z > 1), error('stats:fitglm:response', 'For the binomial distribution the response must lie between 0 and 1, or between 0 and the number of trials.'); elseif i > 2 && any(z < 0), error('stats:fitglm:response', 'The response must not be negative for this distribution.'); end
    m = GeneralizedLinearModel(X, y, lmterms_(model, names, o.intercept), names, yname, o);
end
function m = fitnlm(X, varargin)
    if istable(X), t = X; v = t.Properties; v = v.VariableNames; y = t.(v{end}); X = zeros(numel(y), 0); for k = 1:numel(v) - 1, X(:, k) = double(t.(v{k})); end, names = v(1:end-1);
    else, if nargin < 4, error('MATLAB:minrhs', 'Not enough input arguments.'); end, y = varargin{1}; varargin(1) = []; if isrow(X), X = X(:); end, names = arrayfun(@(k) sprintf('x%d', k), 1:size(X, 2), 'UniformOutput', false); end
    if numel(varargin) < 2, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    f = varargin{1}; b0 = varargin{2}; o = testopts_(struct('coefficientnames', {{}}, 'options', [], 'weights', []), varargin(3:end)); text = '';
    if isa(f, 'function_handle'), text = ['y ~ ' func2str(f)];
    else
        text = char(f); s = regexprep(text, '^[^~]*~', ''); c = unique(regexp(s, '\<b\d+\>', 'match')); if isempty(c), error('stats:fitnlm:formula', 'The coefficients of a formula must be named b1, b2, ...'); end
        s = regexprep(s, '\<b(\d+)\>', 'b($1)'); for k = 1:numel(names), s = regexprep(s, ['\<' names{k} '\>'], sprintf('X(:,%d)', k)); end, f = str2func(['@(b,X) ' vectorize(s)]);
    end
    m = NonLinearModel(double(X), y, f, b0, text, o);
end

% --- analysis of variance with several factors ---
function [p, tbl, st, terms] = anovan(y, group, varargin)
    o = testopts_(struct('model', 'linear', 'varnames', {{}}, 'sstype', 3, 'continuous', [], 'display', 'on', 'alpha', 0.05), varargin); y = double(y(:)); n = numel(y); if ~iscell(group) || iscellstr(group), if isnumeric(group), group = num2cell(group, 1); else, group = {group}; end, end
    k = numel(group); G = zeros(n, k); L = cell(1, k); cont = false(1, k); cont(o.continuous) = true; names = arrayfun(@(i) sprintf('X%d', i), 1:k, 'UniformOutput', false); if ~isempty(o.varnames), names = cellstr(o.varnames); if numel(names) ~= k, error('stats:anovan:names', 'There must be a name for each grouping variable.'); end, end
    for i = 1:k, if cont(i), G(:, i) = double(group{i}(:)); L{i} = {}; else, [g, L{i}] = grp2idx(group{i}); if numel(g) ~= n, error('stats:anovan:InputSizeMismatch', 'Grouping variables must have one element for each observation.'); end, G(:, i) = g; end, end
    ok = ~isnan(y) & ~any(isnan(G), 2); y = y(ok); G = G(ok, :); n = numel(y);
    if isnumeric(o.model) && ~isscalar(o.model), T = o.model; if size(T, 2) ~= k, error('stats:anovan:model', 'The matrix of terms must have a column for each grouping variable.'); end
    else, q = o.model; if ischar(q) || isstring(q), i = find(strcmpi(q, {'linear', 'interaction', 'full'})); if isempty(i), error('stats:anovan:model', 'The model must be linear, interaction, full, a number or a matrix of terms.'); end, q = i; if i == 3, q = k; end, end
        T = double(dec2bin(1:2 ^ k - 1, k) == '1'); T = fliplr(T); T = T(sum(T, 2) <= q, :); [~, i] = sortrows([sum(T, 2), -T]); T = T(i, :); end
    % Effects that sum to zero, so every term stands for itself.
    E = cell(1, k); for i = 1:k, if cont(i), E{i} = G(:, i) - mean(G(:, i)); else, m = numel(L{i}); C = [eye(m - 1); -ones(1, m - 1)]; E{i} = C(G(:, i), :); end, end
    t = size(T, 1); X = ones(n, 1); at = 0; for j = 1:t, D = ones(n, 1); for i = find(T(j, :)), D = reshape(permute(D, [1 3 2]) .* 1, n, 1, []); D = reshape(D .* E{i}, n, []); end, X = [X, D]; at = [at, j * ones(1, size(D, 2))]; end
    [r, d] = anovarss_(X, y); dfe = n - d; mse = r / dfe; ss = zeros(t, 1); df = ss;
    for j = 1:t
        switch o.sstype
            case 1, a = at < j; b = at <= j; case 2, c = arrayfun(@(i) i == 0 || ~all(T(i, :) >= T(j, :)), 0:t); a = c(at + 1); b = a | at == j; case 3, a = at ~= j; b = true(size(at)); otherwise, error('stats:anovan:sstype', 'The type of the sums of squares must be 1, 2 or 3.');
        end
        [r1, d1] = anovarss_(X(:, a), y); [r2, d2] = anovarss_(X(:, b), y); ss(j) = r1 - r2; df(j) = d2 - d1;
    end
    F = ss ./ df / mse; if dfe == 0, F(:) = NaN; end, p = fcdf(F, max(df, 1), max(dfe, 1), 'upper'); terms = T; tbl = {'Source', 'Sum Sq.', 'd.f.', 'Singular?', 'Mean Sq.', 'F', 'Prob>F'}; full_ = zeros(1, t);
    for j = 1:t, tbl(end+1, :) = {strjoin(names(T(j, :) > 0), '*'), ss(j), df(j), 0, ss(j) / df(j), F(j), p(j)}; end, tbl(end+1, :) = {'Error', r, dfe, 0, mse, [], []}; tbl(end+1, :) = {'Total', sum((y - mean(y)) .^ 2), n - 1, 0, [], [], []};
    b = pinv(X) * y; st = struct('source', 'anovan', 'resid', y - X * b, 'coeffs', b, 'covb', mse * pinv(X' * X), 'at', at, 'terms', T, 'nlevels', cellfun(@numel, L).', 'grpnames', {L}, 'varnames', {names}, 'continuous', cont, 'dfe', dfe, 'mse', mse);
    if ~strcmpi(o.display, 'off'), anovatable_(tbl(:, [1 2 3 5 6 7])); end
end
function [r, d] = anovarss_(X, y), if isempty(X), r = sum(y .^ 2); d = 0; return, end, [Q, R, ~] = qr(X, 0); s = abs(diag(R)); d = sum(s > 1e-10 * max(s)); Q = Q(:, 1:d); r = sum((y - Q * (Q' * y)) .^ 2); end
function [c, m, h, names] = multcompare(st, varargin)
    % Differences of all pairs of groups with simultaneous limits
    o = testopts_(struct('ctype', 'tukey-kramer', 'alpha', 0.05, 'dimension', 1, 'display', 'on', 'criticalvaluetype', '', 'estimate', ''), varargin); if ~isstruct(st) || ~isfield(st, 'source'), error('stats:multcompare:stats', 'multcompare needs the STATS output of anova1, anovan or kruskalwallis.'); end
    if ~isempty(o.criticalvaluetype), o.ctype = o.criticalvaluetype; end, h = [];
    switch st.source
        case 'anova1', e = st.means(:); S = diag(st.s ^ 2 ./ st.n(:)); v = st.df; names = st.gnames;
        case 'kruskalwallis', N = sum(st.n); e = st.meanranks(:); S = diag(N * (N + 1) / 12 ./ st.n(:)); v = Inf; names = st.gnames;
        case 'anovan'
            D = o.dimension; if any(D < 1 | D > numel(st.nlevels)) || any(st.continuous(D)), error('stats:multcompare:dimension', 'DIMENSION must name grouping variables that are not continuous.'); end
            n = st.nlevels(D); K = prod(n); I = cell(1, numel(D)); [I{:}] = ind2sub([n(:).', 1], (1:K).'); A = zeros(K, numel(st.at)); A(:, 1) = 1;
            for j = 1:size(st.terms, 1), f = find(st.terms(j, :)); if ~all(ismember(f, D)), continue, end, B = ones(K, 1); for i = f, q = st.nlevels(i); C = [eye(q - 1); -ones(1, q - 1)]; B = reshape(reshape(B, K, 1, []) .* C(I{D == i}, :), K, []); end, A(:, st.at == j) = B; end
            e = A * st.coeffs; S = A * st.covb * A'; v = st.dfe; names = cell(K, 1); for r = 1:K, s = {}; for i = 1:numel(D), s{i} = sprintf('%s=%s', st.varnames{D(i)}, st.grpnames{D(i)}{I{i}(r)}); end, names{r} = strjoin(s, ','); end
        otherwise, error('stats:multcompare:stats', 'multcompare supports the results of anova1, anovan and kruskalwallis.');
    end
    k = numel(e); if k < 2, error('stats:multcompare:groups', 'There must be at least two groups.'); end, [j, i] = find(tril(ones(k), -1)); d = e(i) - e(j); dS = diag(S); s = sqrt(max(dS(i) + dS(j) - 2 * S(sub2ind([k k], i, j)), 0)); t = abs(d) ./ s; q = numel(d); a = o.alpha;
    switch lower(char(o.ctype))
        case {'tukey-kramer', 'hsd'}, w = fzero(@(x) tukeycdf_(x, k, v) - (1 - a), [0.01, 1000]) / sqrt(2); p = 1 - arrayfun(@(x) tukeycdf_(x * sqrt(2), k, v), t);
        case 'bonferroni', w = tquant_(1 - a / (2 * q), v); p = min(1, q * 2 * ttail2_(t, v)); case 'lsd', w = tquant_(1 - a / 2, v); p = 2 * ttail2_(t, v);
        case {'dunn-sidak', 'sidak'}, w = tquant_(1 - (1 - (1 - a) ^ (1 / q)) / 2, v); p = 1 - (1 - 2 * ttail2_(t, v)) .^ q;
        case 'scheffe', if isinf(v), w = sqrt(chi2inv(1 - a, k - 1)); p = chi2cdf(t .^ 2, k - 1, 'upper'); else, w = sqrt((k - 1) * finv(1 - a, k - 1, v)); p = fcdf(t .^ 2 / (k - 1), k - 1, v, 'upper'); end
        otherwise, error('stats:multcompare:ctype', 'Unknown critical value type ''%s''.', char(o.ctype));
    end
    c = [i, j, d - w * s, d, d + w * s, max(p, 0)]; m = [e, sqrt(dS)]; if nargout == 0, errorbar(e, 1:k, w / sqrt(2) * sqrt(dS), 'horizontal', 'o'); set(gca, 'YTick', 1:k, 'YTickLabel', names, 'YDir', 'reverse'); title('Multiple comparison of means'); end
end
function t = tquant_(p, v), if isinf(v), t = norminv(p); else, t = tinv(p, v); end, end
function p = ttail2_(t, v), if isinf(v), p = normcdf(-t); else, p = tcdf(-t, v); end, end
function p = tukeycdf_(q, k, v)
    % Studentized range: the integral over the common deviation of the probability of the range
    z = linspace(-8.5, 8.5, 300); if isinf(v), s = 1; g = 1; else, u = linspace(max(-36 / v, -8), log(sqrt(max(chi2inv(1 - 1e-15, v), 1) / v)) + 0.1, 300); s = exp(u); g = exp(v / 2 * log(v / 2) - gammaln(v / 2) + log(2) + v * u - v * s .^ 2 / 2); g = g / sum(g); end
    R = k * (exp(-z .^ 2 / 2) / sqrt(2 * pi)) * (normcdf(z.') - normcdf(z.' - q * s)) .^ (k - 1) * (z(2) - z(1)); p = min(1, R * g.');
end

% --- data and classes ---
function [k, names] = learnclass_(Y)
    % Class numbers and the names of the classes in the type of Y
    if ischar(Y), Y = cellstr(Y); end, if ~iscell(Y) || isrow(Y), Y = Y(:); end
    if isa(Y, 'categorical'), c = categories(Y); k = double(Y); u = unique(k(~isnan(k))); names = categorical(c(u), c(u)); q = nan(numel(c), 1); q(u) = 1:numel(u); k(~isnan(k)) = q(k(~isnan(k)));
    elseif iscell(Y) || isstring(Y), [names, ~, k] = unique(Y); names = names(:); k = double(k(:)); b = cellfun(@isempty, cellstr(names)); if any(b), i = find(b); k(k == i) = NaN; k(k > i) = k(k > i) - 1; names(b) = []; end
    elseif isnumeric(Y) || islogical(Y), names = unique(Y(~isnan(double(Y)))); k = learnidx_(Y, names);
    else, error('stats:learn:labels', 'The class labels must be numbers, logical values, text or categorical.'); end
end
function k = learnidx_(Y, names)
    if ischar(Y), Y = cellstr(Y); end, if isa(names, 'categorical') || iscell(names) || isstring(names), if isnumeric(Y) || islogical(Y), error('stats:learn:labels', 'The labels must have the type of the class names.'); end, [~, k] = ismember(cellstr(Y(:)), cellstr(names(:))); else, if ~isnumeric(Y) && ~islogical(Y), Y = str2double(cellstr(Y)); end, [~, k] = ismember(double(Y(:)), double(names(:))); end
    k = double(k(:)); k(k == 0) = NaN;
end
function [d, args, cv] = learninput_(X, args, classify)
    % Predictors, response and the options that all methods share
    vars = {}; response = 'Y'; if istable(X)
        t = X; if isempty(args), error('stats:learn:response', 'Name the response variable of the table.'); end, r = args{1}; args(1) = []; v = t.Properties; v = v.VariableNames;
        if (ischar(r) && size(r, 1) == 1 || isstring(r) && isscalar(r)), r = char(r); if any(r == '~'), i = find(r == '~', 1); q = strtrim(strsplit(r(i+1:end), '+')); r = strtrim(r(1:i-1)); if ~all(ismember(q, v)), error('stats:learn:formula', 'The formula names a variable that is not in the table.'); end, else, q = v(~strcmp(v, r)); end
            if ~any(strcmp(v, r)), error('stats:learn:response', 'The table has no variable ''%s''.', r); end, Y = t.(r); response = r; else, Y = r; q = v; end
        X = zeros(height(t), numel(q)); for k = 1:numel(q), c = t.(q{k}); if ~(isnumeric(c) || islogical(c)) || size(c, 2) ~= 1, error('stats:learn:predictor', 'The predictor ''%s'' must be a numeric column; use dummyvar for categories.', q{k}); end, X(:, k) = double(c); end, vars = q;
    else
        if isempty(args), error('MATLAB:minrhs', 'Not enough input arguments.'); end, Y = args{1}; args(1) = []; if ~isnumeric(X) && ~islogical(X), error('stats:learn:X', 'The predictors must be a numeric matrix or a table.'); end, X = double(X);
    end
    o = struct('w', [], 'classnames', [], 'prior', 'empirical', 'transform', 'none'); cv = {}; k = 1; if mod(numel(args), 2), error('stats:options', 'Options must be given as pairs of names and values.'); end
    while k < numel(args)
        n = lower(char(args{k})); v = args{k+1};
        switch n
            case 'weights', o.w = v; case 'classnames', o.classnames = v; case 'prior', o.prior = v; case 'predictornames', vars = cellstr(v); case 'responsename', response = char(v); case 'scoretransform', o.transform = v;
            case 'crossval', if strcmpi(v, 'on'), cv = {'KFold', 10}; end, case {'kfold', 'holdout', 'leaveout'}, cv = {n, v}; case 'cvpartition', cv = {'CVPartition', v};
            case 'cost', error('stats:learn:cost', 'Misclassification costs are not supported; use ''Prior'' or ''Weights''.'); case {'optimizehyperparameters', 'hyperparameteroptimizationoptions'}, error('stats:learn:hyper', 'The search for hyperparameters is not supported; compare models with crossval and kfoldLoss.');
            otherwise, k = k + 2; continue
        end
        args(k:k+1) = [];
    end
    if ischar(Y), Y = cellstr(Y); end, if isvector(Y), Y = Y(:); end, n = size(X, 1); if size(Y, 1) ~= n, error('stats:learn:InputSizeMismatch', 'X and Y must have the same number of rows.'); end, w = ones(n, 1); if ~isempty(o.w), w = double(o.w(:)); if numel(w) ~= n || any(w < 0), error('stats:learn:weights', 'There must be a nonnegative weight for each observation.'); end, end
    if ~classify, if ~isnumeric(Y) && ~islogical(Y), error('stats:learn:Y', 'The response of a regression must be numeric.'); end, k = double(Y); names = []; prior = [];
    elseif isempty(o.classnames), [k, names] = learnclass_(Y); else, names = o.classnames; if isvector(names), names = names(:); end, k = learnidx_(Y, names); end
    ok = ~any(isnan(X), 2) & ~isnan(k) & w > 0; X = X(ok, :); k = k(ok); w = w(ok); Y = learnrows_(Y, ok); if isempty(k), error('stats:learn:empty', 'There are no complete observations.'); end
    if classify
        K = numel(names); s = accumarray(k, w, [K 1]); if isnumeric(o.prior), prior = double(o.prior(:)); if numel(prior) ~= K || any(prior < 0), error('stats:learn:prior', 'There must be a nonnegative prior for each class.'); end, elseif strcmpi(o.prior, 'uniform'), prior = double(s > 0); else, prior = s; end
        prior = prior / sum(prior); w = w .* prior(k) ./ s(k); prior = prior.';
    end
    w = w / sum(w); if isempty(vars), vars = arrayfun(@(i) sprintf('x%d', i), 1:size(X, 2), 'UniformOutput', false); end, if numel(vars) ~= size(X, 2), error('stats:learn:names', 'There must be a name for each predictor.'); end
    d = struct('X', X, 'Y', {Y}, 'W', w, 'names', {names}, 'k', k, 'prior', prior, 'vars', {vars}, 'response', response, 'given', {{'Prior', o.prior}}); if classify && isnumeric(o.prior) == false && strcmpi(o.prior, 'empirical'), d.given = {}; end, if classify, d.given = [d.given, {'ClassNames', names}]; else, d.given = {}; end
end
function m = learnmake_(kind, d, p, fit, args, cv)
    g = d.given; a = [args, g, {'PredictorNames', d.vars, 'ResponseName', d.response}]; m = feval(kind, d, p, @(X, Y, W) fit(X, Y, 'Weights', W, a{:})); if ~isempty(cv), m = learncv_(m, cv{:}); end
end
function Y = learnrows_(Y, k), if isempty(Y), return, end, Y = Y(k, :); end
function r = learnmissing_(y), if isnumeric(y), r = isnan(y(:, 1)); elseif iscell(y), r = cellfun(@isempty, y); elseif islogical(y), r = false(size(y, 1), 1); else, r = ismissing(y); end, end
function X = learnnew_(m, X)
    v = m.PredictorNames; if istable(X), t = X; X = zeros(height(t), numel(v)); for k = 1:numel(v), X(:, k) = double(t.(v{k})); end, end
    if ~isnumeric(X) && ~islogical(X) || size(X, 2) ~= numel(v), error('stats:predict:columns', 'The new data must have %d columns.', numel(v)); end, X = double(X);
end
function L = learnloss_(m, yp, Y)
    if isempty(m.ClassNames), L = mean((double(Y(:)) - yp(:)) .^ 2); else, a = learnidx_(Y, m.ClassNames); L = mean(~(learnidx_(yp, m.ClassNames) == a)); end
end
function e = learnmargin_(m, s, Y), k = learnidx_(Y, m.ClassNames); n = size(s, 1); i = (1:n).' + (k - 1) * n; t = s(i); s(i) = -Inf; e = t - max(s, [], 2); end
function m = learncv_(m, varargin)
    if isempty(m.X), error('stats:crossval:compact', 'A compact model has no data for cross-validation.'); end
    c = {}; y = m.Y; if ~isempty(m.ClassNames), y = m.ClassNumber; else, y = size(m.X, 1); end
    if isempty(varargin), c = cvpartition(y, 'KFold', 10); elseif strcmpi(varargin{1}, 'CVPartition'), c = varargin{2}; elseif isa(varargin{1}, 'cvpartition'), c = varargin{1}; else, c = cvpartition(y, varargin{:}); end
    if c.NumObservations ~= size(m.X, 1), error('stats:crossval:partition', 'The partition must have as many observations as the model.'); end
    t = cell(c.NumTestSets, 1); for i = 1:numel(t), k = training(c, i); t{i} = compact(m.Refit(m.X(k, :), learnrows_(m.Y, k), m.W(k))); end, p = m.P; p.Trained = t; p.Partition = c; p.KFold = numel(t); m.P = p;
end
function [y, s] = learnfold_(m)
    if ~isfield(m.P, 'Partition'), error('stats:kfoldLoss:model', 'The model must be cross-validated with crossval.'); end, c = m.Partition; n = size(m.X, 1); K = numel(m.ClassNames);
    if K, s = nan(n, K); k = nan(n, 1); else, s = []; y = nan(n, 1); end
    for i = 1:c.NumTestSets, j = test(c, i); if K, [a, b] = predict(m.Trained{i}, m.X(j, :)); k(j) = learnidx_(a, m.ClassNames); s(j, :) = b; else, y(j) = predict(m.Trained{i}, m.X(j, :)); end, end
    if K, y = learnlabel_(m.ClassNames, k); end
end
function y = learnlabel_(names, k)
    b = isnan(k); if ~any(b), y = names(k); y = reshape(y, [], 1); return, end, k(b) = 1; y = names(k); y = reshape(y, [], 1); if isnumeric(y), y = double(y); y(b) = NaN; elseif iscell(y), y(b) = {''}; elseif islogical(y), y = double(y); y(b) = NaN; else, y(b) = missing; end
end
function varargout = crossval(varargin)
    % crossval(fun, X, ...) or crossval('mse' | 'mcr', X, y, 'Predfun', fun): a row of results for each fold
    k = 2; while k <= nargin && ~((ischar(varargin{k}) || isstring(varargin{k})) && any(strcmpi(varargin{k}, {'KFold', 'Holdout', 'Leaveout', 'Partition', 'Predfun', 'Stratify'}))), k = k + 1; end
    if nargin < 2 || k == 2, error('MATLAB:minrhs', 'Not enough input arguments.'); end
    D = varargin(2:k-1); o = testopts_(struct('kfold', [], 'holdout', [], 'leaveout', [], 'partition', [], 'predfun', [], 'stratify', []), varargin(k:end)); f = varargin{1}; g = size(D{1}, 1); if ~isempty(o.stratify), g = o.stratify; end
    if ~isempty(o.partition), c = o.partition; if isnumeric(c), c = cvpartition(g, 'KFold', c); end, elseif ~isempty(o.holdout), c = cvpartition(g, 'HoldOut', o.holdout); elseif ~isempty(o.leaveout), c = cvpartition(g, 'LeaveOut'); elseif ~isempty(o.kfold), c = cvpartition(g, 'KFold', o.kfold); else, c = cvpartition(g, 'KFold', 10); end
    crit = ''; if ~isa(f, 'function_handle'), crit = lower(char(f)); if ~any(strcmp(crit, {'mse', 'mcr'})) || isempty(o.predfun), error('stats:crossval:criterion', 'The criterion is ''mse'' or ''mcr'' and needs ''Predfun''.'); end, f = o.predfun; end, r = []; e = 0; n = 0;
    for i = 1:c.NumTestSets
        a = training(c, i); b = test(c, i); A = cellfun(@(x) x(a, :), D, 'UniformOutput', false); B = cellfun(@(x) x(b, :), D, 'UniformOutput', false);
        if isempty(crit), v = f(A{:}, B{:}); r = [r; v(:).']; else, v = f(A{:}, B{1:end-1}); if strcmp(crit, 'mse'), e = e + sum((v(:) - B{end}(:)) .^ 2); else, [~, q] = learnclass_(D{end}); e = e + sum(learnidx_(v, q) ~= learnidx_(B{end}, q)); end, n = n + sum(b); end
    end
    if ~isempty(crit), r = e / n; end, varargout = {r};
end

% --- prediction ---
function [y, s, extra] = learnpredict_(m, X, varargin)
    p = m.P; s = []; extra = []; bad = any(isnan(X), 2); X(bad, :) = 0; K = numel(m.ClassNames); if isfield(p, 'Partition') , warning('stats:predict:crossval', 'The prediction uses the model trained on all data.'); end
    switch class(m)
        case {'ClassificationTree', 'RegressionTree'}, extra = treeleaf_(p.Tree, X); s = p.Tree(extra, 9:end); if K == 0, y = s; s = extra; end
        case 'ClassificationKNN'
            Z = m.X; if p.Standardize, X = (X - p.Mu) ./ p.Sigma; Z = (Z - p.Mu) ./ p.Sigma; end, [i, d] = knnsearch(Z, X, 'K', p.NumNeighbors, 'Distance', p.Distance, p.DistanceArgs{:}); c = reshape(m.ClassNumber(i), size(i)); w = reshape(m.W(i), size(i));
            switch p.DistanceWeight, case 'inverse', w = w ./ max(d, 1e-150); case 'squaredinverse', w = w ./ max(d, 1e-150) .^ 2; end, s = zeros(size(X, 1), K); for k = 1:K, s(:, k) = sum(w .* (c == k), 2); end, s = s ./ sum(s, 2);
        case {'ClassificationSVM', 'RegressionSVM'}
            Z = X; if p.Standardize, Z = (X - p.Mu) ./ p.Sigma; end, f = learnkernel_(p.KernelParameters, Z, p.SupportVectors) * p.Weights + p.Bias; if K, s = [-f, f]; else, y = f; end
        case {'ClassificationLinear', 'RegressionLinear'}, f = X * p.Beta + p.Bias; if ~K, y = f; elseif strcmp(p.Learner, 'logistic'), q = 1 ./ (1 + exp(-f)); s = [1 - q, q]; else, s = [-f, f]; end
        case 'ClassificationNaiveBayes'
            L = zeros(size(X, 1), K) + log(max(m.Prior, 1e-300)); for k = 1:K, for j = 1:size(X, 2), q = p.DistributionParameters{k, j}; if strcmp(p.DistributionNames{j}, 'mvmn'), [t, i] = ismember(X(:, j), p.CategoricalLevels{j}); v = -Inf(size(t)); v(t) = log(q(i(t))); L(:, k) = L(:, k) + v; else, L(:, k) = L(:, k) - log(q(2)) - (X(:, j) - q(1)) .^ 2 / (2 * q(2) ^ 2); end, end, end, s = softmax_(L);
        case 'ClassificationDiscriminant'
            L = zeros(size(X, 1), K); for k = 1:K, L(:, k) = log(max(m.Prior(k), 1e-300)) - sum(((X - p.Mu(k, :)) * p.Root{min(k, end)}) .^ 2, 2) / 2 - p.LogDet(min(k, end)) / 2; end, s = softmax_(L);
        case 'ClassificationECOC'
            B = zeros(size(X, 1), numel(p.BinaryLearners)); M = p.CodingMatrix; for j = 1:size(B, 2), b = p.BinaryLearners{j}; [~, t] = predict(b, X); B(:, j) = t(:, 2); end, s = zeros(size(X, 1), K);
            for k = 1:K, if p.Hinge, g = max(0, 1 - M(k, :) .* B) / 2; else, g = (1 - M(k, :) .* (2 * B - 1)) .^ 2 / 2; end, s(:, k) = -sum(abs(M(k, :)) .* g, 2) / sum(abs(M(k, :))); end, extra = B;
        case {'ClassificationEnsemble', 'RegressionEnsemble', 'TreeBagger'}
            f = p.Start; T = p.Trees; for j = 1:numel(T), v = T{j}; f = f + p.Factor(j) * v(treeleaf_(v, X), 9:end); end
            if K == 0, y = f + zeros(size(X, 1), 1); if strcmp(p.Method, 'Bag'), q = zeros(size(X, 1), 1); for j = 1:numel(T), v = T{j}; q = q + (v(treeleaf_(v, X), 9) - y) .^ 2 / numel(T); end, s = sqrt(q); end
            else, switch p.Method, case 'Bag', s = f; case 'LogitBoost', s = [-f, f]; otherwise, s = f; end, end
        case 'RegressionGP'
            Z = X; if p.Standardize, Z = (X - p.Mu) ./ p.Sigma0; end, k = gpkernel_(p.KernelFunction, Z, p.ActiveSetVectors, p.Theta); y = gpbasis_(p.BasisFunction, Z) * p.Beta + k * p.Alpha; if nargout > 1, v = p.L \ k.'; s = sqrt(max(p.SigmaF ^ 2 - sum(v .^ 2, 1).', 0) + p.Sigma ^ 2); o = testopts_(struct('alpha', 0.05), varargin); h = norminv(1 - o.alpha / 2) * s; extra = [y - h, y + h]; end
        otherwise, error('stats:predict:model', 'This model cannot predict.');
    end
    if K, [~, k] = max(s, [], 2); if any(strcmp(class(m), {'ClassificationSVM', 'ClassificationLinear'})), k = 1 + (s(:, 2) >= 0); if strcmp(class(m), 'ClassificationLinear') && strcmp(p.Learner, 'logistic'), k = 1 + (s(:, 2) >= 0.5); end, end, if any(bad), k(bad) = NaN; s(bad, :) = NaN; end, y = learnlabel_(m.ClassNames, k); else, y(bad) = NaN; end
end
function s = softmax_(L), L = L - max(L, [], 2); s = exp(L); s = s ./ sum(s, 2); end

% --- trees and ensembles ---
function o = treeoptions_(args, n, p, d)
    o = testopts_(d, args); if ischar(o.numvariablestosample) || isstring(o.numvariablestosample), o.numvariablestosample = p; end, if ~isempty(o.numpredictorstosample), o.numvariablestosample = o.numpredictorstosample; if ischar(o.numvariablestosample), o.numvariablestosample = p; end, end
    if isempty(o.maxnumsplits), o.maxnumsplits = max(n - 1, 0); end, i = find(strcmpi(o.splitcriterion, {'gdi', 'deviance', 'mse'})); if isempty(i), error('stats:fitctree:criterion', 'The split criterion must be gdi, deviance or mse.'); end
    if any([o.maxnumsplits, o.numvariablestosample] < 0) || o.minleafsize < 1, error('stats:fitctree:sizes', 'The sizes of a tree must be positive.'); end
    if isempty(o.minparentsize), o.minparentsize = 10; end, o.v = [o.maxnumsplits, o.minleafsize, max(o.minparentsize, 2 * o.minleafsize), o.numvariablestosample, i == 2, strcmpi(o.mergeleaves, 'on'), 0];
end
function d = treedefaults_(p), d = struct('maxnumsplits', [], 'minleafsize', 1, 'minparentsize', [], 'splitcriterion', 'gdi', 'numvariablestosample', p, 'numpredictorstosample', [], 'mergeleaves', 'on', 'prune', 'on', 'prunecriterion', '', 'surrogate', 'off', 'type', ''); end
function m = fitctree(X, varargin)
    [d, a, cv] = learninput_(X, varargin, true); [n, q] = size(d.X); o = treeoptions_(a, n, q, treedefaults_(q)); T = treefit_(d.X, d.k, d.W, numel(d.names), treeseed_(o.v, q)); p = treeinfo_(T, d.vars); p.NodeClass = learnlabel_(d.names, maxindex_(T(:, 9:end))); p.ClassProbability = T(:, 9:end); p.Tree = T; m = learnmake_('ClassificationTree', d, p, @fitctree, a, cv);
end
function m = fitrtree(X, varargin)
    [d, a, cv] = learninput_(X, varargin, false); [n, q] = size(d.X); o = treeoptions_(a, n, q, setfield(treedefaults_(q), 'splitcriterion', 'mse')); T = treefit_(d.X, d.k, d.W, 0, treeseed_(o.v, q)); p = treeinfo_(T, d.vars); p.NodeMean = T(:, 9); p.Tree = T; m = learnmake_('RegressionTree', d, p, @fitrtree, a, cv);
end
function v = treeseed_(v, p), if v(4) < p, v(7) = floor(rand * 2 ^ 52); end, end
function i = maxindex_(s), [~, i] = max(s, [], 2); end
function p = treeinfo_(T, vars)
    b = T(:, 1) > 0; c = repmat({''}, size(T, 1), 1); c(b) = vars(T(b, 1)); q = T(:, 2); q(~b) = NaN; p = struct('NumNodes', size(T, 1), 'CutPredictor', {c}, 'CutPoint', q, 'Children', T(:, 3:4), 'IsBranchNode', b, 'NodeSize', T(:, 5), 'NodeRisk', T(:, 7));
end
function learntree_(m)
    T = m.Tree; K = numel(m.ClassNames); v = m.PredictorNames; if K, fprintf('Decision tree for classification\n'); c = learnlabel_(m.ClassNames, maxindex_(T(:, 9:end))); if isnumeric(c) || islogical(c), c = arrayfun(@(x) num2str(double(x)), c, 'UniformOutput', false); else, c = cellstr(c); end, else, fprintf('Decision tree for regression\n'); c = arrayfun(@(x) sprintf('%g', x), T(:, 9), 'UniformOutput', false); end
    w = {'fit', 'class'}{1 + (K > 0)}; for i = 1:size(T, 1), if T(i, 1), n = v{T(i, 1)}; fprintf('%d  if %s<%g then node %d elseif %s>=%g then node %d else %s\n', i, n, T(i, 2), T(i, 3), n, T(i, 2), T(i, 4), c{i}); else, fprintf('%d  %s = %s\n', i, w, c{i}); end, end
end
function v = learnimportance_(m)
    if isfield(m.P, 'Tree'), T = {m.Tree}; elseif isfield(m.P, 'Trees'), T = m.Trees; else, error('stats:predictorImportance:model', 'The importance of predictors is defined for trees and their ensembles.'); end
    v = zeros(1, numel(m.PredictorNames)); for t = T(:).', q = t{1}; b = q(:, 1) > 0; if any(b), v = v + accumarray(q(b, 1), q(b, 8), [numel(v) 1]).' / sum(b); end, end, v = v / numel(T);
end
function q = baggedtrees_(n, X, varargin)
    % Method, then the options of TreeBagger
    k = 1; type = 'classification'; oob = false; a = varargin; tree = {}; s = struct('InBagFraction', 1); if ~istable(X), first = 2; else, first = 1; if ~isempty(a) && ~any(strcmpi(char(string(a{1}(1))), {'Method'})), first = 2; end, end, k = first;
    while k < numel(a), switch lower(char(a{k})), case 'method', type = lower(char(a{k+1})); case {'oobprediction', 'oobpred'}, oob = strcmpi(a{k+1}, 'on'); case 'inbagfraction', s.InBagFraction = a{k+1}; case {'numprint', 'oobpredictorimportance', 'options'}, if strcmpi(a{k}, 'OOBPredictorImportance') && strcmpi(a{k+1}, 'on'), error('stats:TreeBagger:importance', 'Importance by permutation is not supported; use predictorImportance.'); end, otherwise, k = k + 2; continue, end, a(k:k+1) = []; end
    if ~isscalar(n) || n < 1 || n ~= round(n), error('stats:TreeBagger:trees', 'The number of trees must be a positive whole number.'); end, c = strncmp(type, 'c', 1); if ~c && ~strncmp(type, 'r', 1), error('stats:TreeBagger:method', 'The method must be ''classification'' or ''regression''.'); end
    [d, rest] = learninput_(X, a, c); [q.p] = bagfit_(d, rest, n, c, 1 + 4 * ~c, s.InBagFraction, true); q.p.NumTrees = n; q.p.OOB = oob; q.d = d; a0 = varargin(first:end); q.refit = @(X, Y, W) TreeBagger(n, X, Y, a0{:});
end
function p = bagfit_(d, args, n, classify, leaf, part, some)
    [N, q] = size(d.X); t = q; if some, if classify, t = ceil(sqrt(q)); else, t = max(1, ceil(q / 3)); end, end, D = treedefaults_(t); D.minleafsize = leaf; D.mergeleaves = 'off'; if ~classify, D.splitcriterion = 'mse'; end, D.minparentsize = 2; o = treeoptions_(args, N, q, D); K = numel(d.names) * classify; T = cell(n, 1); in = zeros(N, n); m = round(part * N);
    e = cumsum(d.W) / sum(d.W); even = max(d.W) - min(d.W) < 1e-12; for j = 1:n, if even, i = randi(N, m, 1); else, i = min(discpick_(rand(m, 1), e), N); end, c = accumarray(i, 1, [N 1]); in(:, j) = c; T{j} = treefit_(d.X, d.k, c / m, K, treeseed_(o.v, q)); end
    p = struct('Method', 'Bag', 'NumTrained', n, 'Start', 0, 'Factor', ones(n, 1) / n, 'Trees', {T}, 'InBag', in);
end
function i = discpick_(u, e), i = zeros(size(u)); for k = 1:numel(u), i(k) = find(e >= u(k), 1); end, end
function [y, s] = learnoob_(m)
    if ~isfield(m.P, 'InBag'), error('stats:oob:method', 'Out-of-bag predictions need bagged trees.'); end, T = m.Trees; f = 0; c = 0; for j = 1:numel(T), v = T{j}; k = m.InBag(:, j) == 0; f = f + k .* v(treeleaf_(v, m.X), 9:end); c = c + k; end, s = f ./ c; y = s;
    if ~isempty(m.ClassNames), k = maxindex_(s); k(c == 0) = NaN; y = learnlabel_(m.ClassNames, k); end
end
function e = learnooberror_(m)
    T = m.Trees; f = 0; c = 0; e = zeros(numel(T), 1); for j = 1:numel(T), v = T{j}; k = m.InBag(:, j) == 0; f = f + k .* v(treeleaf_(v, m.X), 9:end); c = c + k; u = c > 0; s = f(u, :) ./ c(u); if isempty(m.ClassNames), e(j) = mean((s - m.ClassNumber(u)) .^ 2); else, e(j) = mean(maxindex_(s) ~= m.ClassNumber(u)); end, end
end
function e = learnensemble_(m, X, Y)
    T = m.Trees; X = learnnew_(m, X); f = 0; e = zeros(numel(T), 1); for j = 1:numel(T), v = T{j}; f = f + v(treeleaf_(v, X), 9:end); if isempty(m.ClassNames), e(j) = mean((f / j - Y(:)) .^ 2); else, e(j) = mean(maxindex_(f) ~= learnidx_(Y, m.ClassNames)); end, end
end
function m = fitcensemble(X, varargin)
    [d, a, cv] = learninput_(X, varargin, true); K = numel(d.names); [o, t] = ensembleopts_(a); method = o.method; if isempty(method), if K == 2, method = 'LogitBoost'; else, method = 'Bag'; end, end, n = o.numlearningcycles; N = size(d.X, 1); q = size(d.X, 2); i = find(strcmpi(method, {'Bag', 'AdaBoostM1', 'LogitBoost'})); if isempty(i), error('stats:fitcensemble:method', 'The methods Bag, AdaBoostM1 and LogitBoost are supported.'); end
    if i > 1 && K ~= 2, error('stats:fitcensemble:classes', 'This method needs two classes; use ''Bag'' for more.'); end
    if i == 1, p = bagfit_(d, t, n, true, 1, 1, true);
    else
        D = treedefaults_(q); D.maxnumsplits = 10; if i == 3, D.splitcriterion = 'mse'; D.mergeleaves = 'off'; end, D.minparentsize = 2; u = treeoptions_(t, N, q, D); w = d.W; y = 2 * d.k - 3; T = {}; g = []; f = zeros(N, 1);
        for j = 1:n
            if i == 2
                r = treefit_(d.X, d.k, w, 2, treeseed_(u.v, q)); r(:, 9:10) = double((1:2) == maxindex_(r(:, 9:10))); h = r(treeleaf_(r, d.X), 10) * 2 - 1; e = sum(w(h ~= y)) / sum(w); if e >= 0.5, break, end, b = o.learnrate * 0.5 * log((1 - max(e, 1e-10)) / max(e, 1e-10)); T{end+1, 1} = r; g(end+1, 1) = b; if e == 0, break, end, w = w .* exp(-b * y .* h); w = w / sum(w);
            else, z = 1 ./ (1 + exp(-2 * f)); v = max(z .* (1 - z), 1e-12); r = treefit_(d.X, max(min(((y + 1) / 2 - z) ./ v, 4), -4), d.W .* v / sum(d.W .* v), 0, treeseed_(u.v, q)); f = f + o.learnrate * 0.5 * r(treeleaf_(r, d.X), 9); T{end+1, 1} = r; g(end+1, 1) = o.learnrate * 0.5; end
        end
        if isempty(T), error('stats:fitcensemble:weak', 'The first tree is not better than chance.'); end, p = struct('Method', {'', 'AdaBoostM1', 'LogitBoost'}{i}, 'NumTrained', numel(T), 'Start', 0, 'Factor', g, 'Trees', {T});
        if i == 2, p.Factor = g * 1; end
    end
    m = learnmake_('ClassificationEnsemble', d, p, @fitcensemble, a, cv);
end
function m = fitrensemble(X, varargin)
    [d, a, cv] = learninput_(X, varargin, false); [o, t] = ensembleopts_(a); n = o.numlearningcycles; [N, q] = size(d.X); if isempty(o.method), o.method = 'LSBoost'; end
    if strcmpi(o.method, 'Bag'), p = bagfit_(d, t, n, false, 5, 1, true); elseif strcmpi(o.method, 'LSBoost')
        D = treedefaults_(q); D.maxnumsplits = 10; D.minleafsize = 5; D.splitcriterion = 'mse'; u = treeoptions_(t, N, q, D); f0 = sum(d.W .* d.k); r = d.k - f0; T = cell(n, 1); for j = 1:n, T{j} = treefit_(d.X, r, d.W, 0, treeseed_(u.v, q)); r = r - o.learnrate * T{j}(treeleaf_(T{j}, d.X), 9); end, p = struct('Method', 'LSBoost', 'NumTrained', n, 'Start', f0, 'Factor', o.learnrate * ones(n, 1), 'Trees', {T});
    else, error('stats:fitrensemble:method', 'The methods Bag and LSBoost are supported.'); end, m = learnmake_('RegressionEnsemble', d, p, @fitrensemble, a, cv);
end
function [o, t] = ensembleopts_(a)
    o = testopts_(struct('method', '', 'numlearningcycles', 100, 'learners', 'tree', 'learnrate', 1, 'nprint', 'off'), a); t = {}; if isstruct(o.learners), if ~strcmp(o.learners.Method, 'Tree'), error('stats:ensemble:learners', 'Only trees are supported as learners.'); end, t = o.learners.Args; elseif ~strncmpi(char(o.learners), 'tree', 4), error('stats:ensemble:learners', 'Only trees are supported as learners.'); end
end
function t = templateTree(varargin), t = struct('Method', 'Tree', 'Args', {varargin}); end
function t = templateSVM(varargin), t = struct('Method', 'SVM', 'Args', {varargin}); end
function t = templateKNN(varargin), t = struct('Method', 'KNN', 'Args', {varargin}); end
function t = templateLinear(varargin), t = struct('Method', 'Linear', 'Args', {varargin}); end
function t = templateDiscriminant(varargin), t = struct('Method', 'Discriminant', 'Args', {varargin}); end
function t = templateNaiveBayes(varargin), t = struct('Method', 'NaiveBayes', 'Args', {varargin}); end

% --- neighbors, support vectors, linear models ---
function m = fitcknn(X, varargin)
    [d, a, cv] = learninput_(X, varargin, true); o = testopts_(struct('numneighbors', 1, 'distance', 'euclidean', 'distanceweight', 'equal', 'standardize', false, 'exponent', [], 'scale', [], 'nsmethod', '', 'breakties', 'smallest', 'cov', [], 'includeties', false), a);
    if ~isscalar(o.numneighbors) || o.numneighbors < 1 || o.numneighbors ~= round(o.numneighbors), error('stats:fitcknn:k', 'The number of neighbors must be a positive whole number.'); end, w = lower(char(o.distanceweight)); if ~any(strcmp(w, {'equal', 'inverse', 'squaredinverse'})), error('stats:fitcknn:weight', 'The distance weight must be equal, inverse or squaredinverse.'); end
    v = {}; if ~isempty(o.exponent), v = {'P', o.exponent}; elseif ~isempty(o.scale), v = {'Scale', o.scale}; elseif ~isempty(o.cov), v = {'Cov', o.cov}; end, s = std(d.X, 0, 1); s(s == 0) = 1;
    p = struct('NumNeighbors', o.numneighbors, 'Distance', o.distance, 'DistanceWeight', w, 'Standardize', logical(o.standardize), 'Mu', mean(d.X, 1), 'Sigma', s, 'DistanceArgs', {v}); m = learnmake_('ClassificationKNN', d, p, @fitcknn, a, cv);
end
function K = learnkernel_(k, A, B)
    A = A / k.Scale; B = B / k.Scale;
    switch k.Function, case 'linear', K = A * B.'; case 'polynomial', K = (1 + A * B.') .^ k.Order; case 'gaussian', K = exp(-max(sum(A .^ 2, 2) + sum(B .^ 2, 2).' - 2 * A * B.', 0)); otherwise, K = feval(k.Function, A, B); end
end
function [p, Z] = svmprepare_(d, o)
    f = o.kernelfunction; if isa(f, 'function_handle'), elseif any(strcmpi(f, {'rbf', 'gaussian'})), f = 'gaussian'; elseif strcmpi(f, 'linear') || strcmpi(f, 'polynomial'), f = lower(char(f)); else, f = char(f); if ~exist(f), error('stats:fitcsvm:kernel', 'Unknown kernel function ''%s''.', f); end, end
    p = struct('Mu', [], 'Sigma', [], 'Standardize', logical(o.standardize)); Z = d.X; if p.Standardize, p.Mu = mean(Z, 1); p.Sigma = std(Z, 0, 1); p.Sigma(p.Sigma == 0) = 1; Z = (Z - p.Mu) ./ p.Sigma; end
    s = o.kernelscale; if ischar(s) || isstring(s), if ~strcmpi(s, 'auto'), error('stats:fitcsvm:scale', 'The kernel scale must be a positive number or ''auto''.'); end, i = unique(round(linspace(1, size(Z, 1), min(size(Z, 1), 400)))); s = median(pdist(Z(i, :))); if ~(s > 0), s = 1; end, end, if ~isscalar(s) || ~(s > 0), error('stats:fitcsvm:scale', 'The kernel scale must be a positive number or ''auto''.'); end
    if size(Z, 1) > 10000, error('stats:fitcsvm:size', 'Support vector machines are limited to 10000 observations.'); end, if ~(o.boxconstraint > 0), error('stats:fitcsvm:box', 'The box constraint must be positive.'); end, p.KernelParameters = struct('Function', f, 'Scale', s, 'Order', o.polynomialorder);
end
function m = fitcsvm(X, varargin)
    [d, a, cv] = learninput_(X, varargin, true); o = testopts_(struct('kernelfunction', 'linear', 'kernelscale', 1, 'boxconstraint', 1, 'standardize', false, 'polynomialorder', 3, 'solver', 'SMO', 'kktTolerance', [], 'iterationlimit', 1e6, 'deltagradienttolerance', 1e-3, 'verbose', 0), a);
    if numel(d.names) ~= 2, error('stats:fitcsvm:classes', 'fitcsvm needs two classes; use fitcecoc for %d.', numel(d.names)); end, [p, Z] = svmprepare_(d, o); y = 2 * d.k - 3; n = numel(y); if ~any(y > 0) || ~any(y < 0), error('stats:fitcsvm:classes', 'Both classes must appear in the data.'); end
    C = o.boxconstraint * n * d.W; [u, b, it, ok] = smo_(learnkernel_(p.KernelParameters, Z, Z), -ones(n, 1), y, C, o.deltagradienttolerance, o.iterationlimit); if ~ok, warning('stats:fitcsvm:limit', 'The iteration limit was reached.'); end
    s = u > 0; p.IsSupportVector = s; p.SupportVectors = Z(s, :); p.SupportVectorLabels = y(s); p.Alpha = u(s); p.Weights = u(s) .* y(s); p.Bias = b; p.Beta = []; if strcmp(p.KernelParameters.Function, 'linear'), p.Beta = (p.Weights.' * p.SupportVectors).' / p.KernelParameters.Scale; end
    p.BoxConstraints = C; p.NumIterations = it; p.Converged = ok; m = learnmake_('ClassificationSVM', d, p, @fitcsvm, a, cv);
end
function m = fitrsvm(X, varargin)
    [d, a, cv] = learninput_(X, varargin, false); r = iqr(d.k) / 1.349; if r == 0, r = 1; end, o = testopts_(struct('kernelfunction', 'linear', 'kernelscale', 1, 'boxconstraint', [], 'epsilon', r / 10, 'standardize', false, 'polynomialorder', 3, 'iterationlimit', 1e6, 'deltagradienttolerance', 1e-3), a); if isempty(o.boxconstraint), o.boxconstraint = 1; if strncmpi(char(string(o.kernelfunction)), 'g', 1) || strcmpi(char(string(o.kernelfunction)), 'rbf'), o.boxconstraint = r; end, end
    [p, Z] = svmprepare_(d, o); y = d.k; n = numel(y); C = o.boxconstraint * n * d.W; [u, b, it, ok] = smo_(learnkernel_(p.KernelParameters, Z, Z), [o.epsilon - y; o.epsilon + y], [ones(n, 1); -ones(n, 1)], [C; C], o.deltagradienttolerance * r, o.iterationlimit); if ~ok, warning('stats:fitrsvm:limit', 'The iteration limit was reached.'); end
    u = u(1:n) - u(n+1:end); s = u ~= 0; p.IsSupportVector = s; p.SupportVectors = Z(s, :); p.Alpha = u(s); p.Weights = u(s); p.Bias = b; p.Epsilon = o.epsilon; p.Beta = []; if strcmp(p.KernelParameters.Function, 'linear'), p.Beta = (u(s).' * Z(s, :)).' / p.KernelParameters.Scale; end, p.NumIterations = it; m = learnmake_('RegressionSVM', d, p, @fitrsvm, a, cv);
end
function m = fitcecoc(X, varargin)
    [d, a, cv] = learninput_(X, varargin, true); o = testopts_(struct('learners', 'svm', 'coding', 'onevsone', 'verbose', 0), a); K = numel(d.names); if K < 2, error('stats:fitcecoc:classes', 'There must be at least two classes.'); end
    if isnumeric(o.coding), M = o.coding; elseif strcmpi(o.coding, 'onevsone'), [j, i] = find(tril(ones(K), -1)); M = zeros(K, numel(i)); M(sub2ind(size(M), i, (1:numel(i)).')) = 1; M(sub2ind(size(M), j, (1:numel(j)).')) = -1; elseif strcmpi(o.coding, 'onevsall'), M = 2 * eye(K) - 1; else, error('stats:fitcecoc:coding', 'The coding must be onevsone, onevsall or a matrix.'); end
    t = o.learners; if ~isstruct(t), t = struct('Method', char(t), 'Args', {{}}); end, all = {'svm', 'knn', 'tree', 'linear', 'discriminant', 'naivebayes'}; i = find(strcmpi(t.Method, all)); if isempty(i), error('stats:fitcecoc:learners', 'The learners must be svm, linear, tree, knn, discriminant or naivebayes.'); end, f = {@fitcsvm, @fitcknn, @fitctree, @fitclinear, @fitcdiscr, @fitcnb}{i}; g = t.Args; if i == 4 && ~any(strcmpi('Learner', g(1:2:end))), g = [g, {'Learner', 'svm'}]; end
    B = cell(size(M, 2), 1); for j = 1:numel(B), c = M(d.k, j); u = c ~= 0; B{j} = compactkeep_(f(d.X(u, :), c(u), 'Weights', d.W(u), 'ClassNames', [-1; 1], g{:}), i == 2); end, h = i == 1 || i == 4; m = learnmake_('ClassificationECOC', d, struct('BinaryLearners', {B}, 'CodingMatrix', M, 'Hinge', h), @fitcecoc, a, cv);
end
function m = compactkeep_(m, keep), if ~keep, m = compact(m); end, end
function m = fitclinear(X, varargin)
    [d, a, cv] = learninput_(X, varargin, true); o = testopts_(struct('learner', 'svm', 'lambda', 'auto', 'regularization', 'ridge', 'solver', '', 'fitbias', true), a); if numel(d.names) ~= 2, error('stats:fitclinear:classes', 'fitclinear needs two classes.'); end, n = numel(d.k); l = o.lambda; if ischar(l) || isstring(l), l = 1 / n; end, y = 2 * d.k - 3; if ~strcmpi(o.regularization, 'ridge'), error('stats:fitclinear:reg', 'Only ridge regularization is supported.'); end
    if strcmpi(o.learner, 'svm'), [u, b] = smo_(d.X * d.X.', -ones(n, 1), y, d.W / l, 1e-3, 1e6); B = d.X.' * (u .* y);
    elseif strcmpi(o.learner, 'logistic'), t = zeros(size(d.X, 2) + 1, 1); A = [ones(n, 1), d.X]; R = l * diag([0, ones(1, size(d.X, 2))]); for it = 1:100, q = 1 ./ (1 + exp(-A * t)); g = A.' * (d.W .* (q - (y > 0))) + R * t; H = A.' * (d.W .* q .* (1 - q) .* A) + R; s = (H + 1e-12 * eye(size(H))) \ g; t = t - s; if norm(s) < 1e-10 * (1 + norm(t)), break, end, end, b = t(1); B = t(2:end);
    else, error('stats:fitclinear:learner', 'The learner must be svm or logistic.'); end
    m = learnmake_('ClassificationLinear', d, struct('Beta', B, 'Bias', b, 'Lambda', l, 'Learner', lower(char(o.learner))), @fitclinear, a, cv);
end
function m = fitrlinear(X, varargin)
    [d, a, cv] = learninput_(X, varargin, false); n = numel(d.k); o = testopts_(struct('learner', 'svm', 'lambda', 'auto', 'regularization', '', 'epsilon', iqr(d.k) / 13.49, 'solver', ''), a); l = o.lambda; if ischar(l) || isstring(l), l = 1 / n; end, r = lower(char(o.regularization)); if isempty(r), r = 'ridge'; end, if ~any(strcmp(r, {'ridge', 'lasso'})), error('stats:fitrlinear:reg', 'The regularization must be ridge or lasso.'); end
    if strcmpi(o.learner, 'svm'), if strcmp(r, 'lasso'), error('stats:fitrlinear:reg', 'With the learner svm only ridge regularization is supported.'); end, [u, b] = smo_(d.X * d.X.', [o.epsilon - d.k; o.epsilon + d.k], [ones(n, 1); -ones(n, 1)], [d.W; d.W] / l, 1e-4, 1e6); B = d.X.' * (u(1:n) - u(n+1:end));
    elseif strcmpi(o.learner, 'leastsquares'), mu = d.W.' * d.X; my = d.W.' * d.k; q = sqrt(d.W * n); Z = q .* (d.X - mu); y = q .* (d.k - my); if strcmp(r, 'ridge'), B = (Z.' * Z / n + l * eye(size(Z, 2))) \ (Z.' * y / n); else, B = lasso_(Z, y, l, 1, 1e-9); end, b = my - mu * B;
    else, error('stats:fitrlinear:learner', 'The learner must be svm or leastsquares.'); end
    m = learnmake_('RegressionLinear', d, struct('Beta', B, 'Bias', b, 'Lambda', l, 'Learner', lower(char(o.learner))), @fitrlinear, a, cv);
end
function [B, info] = lasso(X, y, varargin)
    o = testopts_(struct('lambda', [], 'mixing', 1, 'numlambda', 100, 'lambdaratio', 1e-4, 'cv', 'resubstitution', 'standardize', true, 'intercept', true, 'reltol', 1e-6, 'predictornames', {{}}, 'dfmax', Inf), setalpha_(varargin)); X = double(X); y = double(y(:)); if size(X, 1) ~= numel(y), error('stats:lasso:InputSizeMismatch', 'X and Y must have the same number of rows.'); end, ok = ~any(isnan([X y]), 2); X = X(ok, :); y = y(ok); n = numel(y);
    a = o.mixing; if ~(a > 0 && a <= 1), error('stats:lasso:alpha', 'ALPHA must lie in the interval (0, 1].'); end, [Z, z, s, mu, my] = lassoscale_(X, y, o); l = o.lambda; if isempty(l), top = max(abs(Z.' * z)) / (n * a); l = top * o.lambdaratio .^ ((o.numlambda-1:-1:0) / max(o.numlambda - 1, 1)); end, l = sort(l(:).'); L = numel(l);
    f = @(Z, z) fliplr(lasso_(Z, z, fliplr(l), a, min(o.reltol, 1e-6) / 10)); B = f(Z, z) ./ s.'; c = my - mu * B; e = y - X * B - c; info = struct('Intercept', c, 'Lambda', l, 'Alpha', a, 'DF', sum(B ~= 0, 1), 'MSE', mean(e .^ 2, 1), 'PredictorNames', {o.predictornames});
    if ~(ischar(o.cv) || isstring(o.cv))
        p = o.cv; if isnumeric(p), p = cvpartition(n, 'KFold', p); end, k = p.NumTestSets; M = zeros(k, L); for i = 1:k, t = training(p, i); v = test(p, i); [Z, z, s, mu, my] = lassoscale_(X(t, :), y(t), o); b = f(Z, z) ./ s.'; M(i, :) = mean((y(v) - X(v, :) * b - (my - mu * b)) .^ 2, 1); end
        w = p.TestSize(:) / n; info.MSE = sum(w .* M, 1); info.SE = std(M, 0, 1) / sqrt(k); [q, i] = min(info.MSE); j = find(info.MSE <= q + info.SE(i), 1, 'last'); info.LambdaMinMSE = l(i); info.Lambda1SE = l(j); info.IndexMinMSE = i; info.Index1SE = j;
    end
end
function v = setalpha_(v), for k = 1:2:numel(v) - 1, if strcmpi(v{k}, 'Alpha'), v{k} = 'mixing'; end, end, end
function s = vectorize(s), if isa(s, 'function_handle'), s = func2str(s); end, s = regexprep(char(s), '(?<!\.)([\^*/])', '.$1'); end
function [Z, z, s, mu, my] = lassoscale_(X, y, o)
    mu = zeros(1, size(X, 2)); my = 0; if o.intercept, mu = mean(X, 1); my = mean(y); end, Z = X - mu; z = y - my; s = ones(1, size(X, 2)); if o.standardize, s = std(X, 1, 1); s(s == 0) = 1; end, Z = Z ./ s;
end

% --- Bayes, discriminants, Gaussian processes ---
function m = fitcnb(X, varargin)
    [d, a, cv] = learninput_(X, varargin, true); o = testopts_(struct('distributionnames', 'normal', 'categoricalpredictors', []), a); [n, q] = size(d.X); K = numel(d.names); D = cellstr(o.distributionnames); if isscalar(D), D = repmat(D, 1, q); end, D(o.categoricalpredictors) = {'mvmn'}; if ~all(ismember(lower(D), {'normal', 'mvmn'})), error('stats:fitcnb:distribution', 'The distributions normal and mvmn are supported.'); end
    P = cell(K, q); V = cell(1, q);
    for j = 1:q, x = d.X(:, j); if strcmpi(D{j}, 'mvmn'), V{j} = unique(x); end
        for k = 1:K, i = d.k == k; w = d.W(i); if ~any(i), P{k, j} = [NaN; NaN]; continue, end, w = w / sum(w); if strcmpi(D{j}, 'mvmn'), [~, c] = ismember(x(i), V{j}); r = accumarray(c, w, [numel(V{j}) 1]) * sum(i); P{k, j} = (r + 1) / (sum(i) + numel(V{j}));
            else, u = w.' * x(i); s = sqrt(w.' * (x(i) - u) .^ 2 / (1 - sum(w .^ 2))); if ~(s > 0), error('stats:fitcnb:variance', 'The predictor %s has no variance in class %d.', d.vars{j}, k); end, P{k, j} = [u; s]; end, end, end
    m = learnmake_('ClassificationNaiveBayes', d, struct('DistributionNames', {lower(D)}, 'DistributionParameters', {P}, 'CategoricalLevels', {V}), @fitcnb, a, cv);
end
function m = fitcdiscr(X, varargin)
    [d, a, cv] = learninput_(X, varargin, true); o = testopts_(struct('discrimtype', 'linear', 'gamma', 0, 'fillcoeffs', 'on'), a); t = lower(char(o.discrimtype)); [n, q] = size(d.X); K = numel(d.names); if ~any(strcmp(t, {'linear', 'diaglinear', 'pseudolinear', 'quadratic', 'diagquadratic', 'pseudoquadratic'})), error('stats:fitcdiscr:type', 'Unknown discriminant type ''%s''.', t); end, quad = contains(t, 'quadratic');
    M = zeros(K, q); S = zeros(q, q, K); w2 = zeros(K, 1); c = accumarray(d.k, d.W, [K 1]); for k = 1:K, i = d.k == k; if ~any(i), error('stats:fitcdiscr:empty', 'Every class must have observations.'); end, w = d.W(i) / c(k); M(k, :) = w.' * d.X(i, :); Z = d.X(i, :) - M(k, :); S(:, :, k) = Z.' * (w .* Z); w2(k) = sum(w .^ 2); end
    if quad, for k = 1:K, S(:, :, k) = S(:, :, k) / (1 - w2(k)); end, else, p = d.W; Z = 0; for k = 1:K, Z = Z + c(k) * S(:, :, k); end, S = Z / (1 - sum(c .* w2)); end
    R = {}; L = []; for k = 1:size(S, 3), G = S(:, :, k); if o.gamma, G = (1 - o.gamma) * G + o.gamma * diag(diag(G)); end, if strncmp(t, 'diag', 4), G = diag(diag(G)); end, S(:, :, k) = G; [V, E] = eig((G + G.') / 2); e = max(diag(E), 0); s = sqrt(diag(G)); s(s == 0) = 1; if rcond(G ./ (s * s.')) < 1e-14, if ~strncmp(t, 'pseudo', 6), error('stats:fitcdiscr:singular', 'The covariance matrix is singular; use a pseudo type or ''Gamma''.'); end, u = e > 1e-12 * max(e); else, u = true(size(e)); end, R{k} = V(:, u) ./ sqrt(e(u)).'; L(k) = sum(log(e(u))); end
    P = struct('DiscrimType', t, 'Mu', M, 'Sigma', S, 'Root', {R}, 'LogDet', L, 'Gamma', o.gamma); C = struct('Const', cell(K), 'Linear', cell(K)); I = cellfun(@(r) r * r.', R, 'UniformOutput', false);
    for i = 1:K, for j = 1:K, if i == j, continue, end, A = I{min(i, end)}; B = I{min(j, end)}; C(i, j).Linear = A * M(i, :).' - B * M(j, :).'; C(i, j).Const = log(d.prior(i) / d.prior(j)) - (M(i, :) * A * M(i, :).' - M(j, :) * B * M(j, :).') / 2 - (L(min(i, end)) - L(min(j, end))) / 2; if quad, C(i, j).Quadratic = (B - A) / 2; end, end, end, P.Coeffs = C; m = learnmake_('ClassificationDiscriminant', d, P, @fitcdiscr, a, cv);
end
function [c, err, post] = classify(X, T, g, type, prior)
    if nargin < 4, type = 'linear'; end, if strcmpi(type, 'mahalanobis'), error('stats:classify:type', 'The type mahalanobis is not supported.'); end, if nargin < 5, prior = 'uniform'; end, m = fitcdiscr(T, g, 'DiscrimType', type, 'Prior', prior); [c, post] = predict(m, X); k = m.ClassNumber; r = learnidx_(resubPredict(m), m.ClassNames) ~= k; err = m.Prior * accumarray(k, double(r), [], @mean);
end
function K = gpkernel_(f, A, B, t)
    % t: lengths, then the amplitude
    l = t(1:end-1); s = t(end); A = A ./ l(:).'; B = B ./ l(:).'; r2 = max(sum(A .^ 2, 2) + sum(B .^ 2, 2).' - 2 * A * B.', 0); r = sqrt(r2);
    switch strrep(f, 'ard', ''), case 'squaredexponential', K = exp(-r2 / 2); case 'exponential', K = exp(-r); case 'matern32', K = (1 + sqrt(3) * r) .* exp(-sqrt(3) * r); case 'matern52', K = (1 + sqrt(5) * r + 5 / 3 * r2) .* exp(-sqrt(5) * r); otherwise, error('stats:fitrgp:kernel', 'Unknown kernel function ''%s''.', f); end, K = s ^ 2 * K;
end
function H = gpbasis_(b, X), switch b, case 'none', H = zeros(size(X, 1), 0); case 'constant', H = ones(size(X, 1), 1); case 'linear', H = [ones(size(X, 1), 1), X]; otherwise, error('stats:fitrgp:basis', 'The basis must be none, constant or linear.'); end, end
function m = fitrgp(X, varargin)
    [d, a, cv] = learninput_(X, varargin, false); y = d.k; [n, q] = size(d.X); o = testopts_(struct('kernelfunction', 'squaredexponential', 'basisfunction', 'constant', 'sigma', [], 'kernelparameters', [], 'standardize', false, 'fitmethod', 'exact', 'predictmethod', 'exact', 'constantsigma', false), a); f = lower(char(o.kernelfunction)); b = lower(char(o.basisfunction)); if n > 3000, error('stats:fitrgp:size', 'Gaussian processes are limited to 3000 observations.'); end
    Z = d.X; mu = []; sg = []; if o.standardize, mu = mean(Z, 1); sg = std(Z, 0, 1); sg(sg == 0) = 1; Z = (Z - mu) ./ sg; end, s = max(std(Z, 0, 1), 1e-6); t = [mean(s); std(y) / sqrt(2)]; if strncmp(f, 'ard', 3), t = [s.'; std(y) / sqrt(2)]; end, if ~isempty(o.kernelparameters), if numel(o.kernelparameters) ~= numel(t), error('stats:fitrgp:parameters', 'The kernel needs %d parameters.', numel(t)); end, t = o.kernelparameters(:); end
    e = max(std(y) / sqrt(2), 1e-6); if ~isempty(o.sigma), e = o.sigma; end, H = gpbasis_(b, Z); low = 1e-2 * max(std(y), 1e-6); if ~isempty(o.sigma) && o.sigma < low, low = o.sigma; end, t = max(t, 1e-8); g = @(v) gpnll_(v, f, Z, y, H, low, o); v = [log(t); log(max(e - low, 1e-3 * low))];
    if ~strcmpi(o.fitmethod, 'none'), best = Inf; for k = [1, 0.2, 3], v0 = v; v0(1:end-2) = v0(1:end-2) + log(k); [u, c] = fminunc(g, v0, optimset('Display', 'off', 'MaxIter', 200)); if c < best, best = c; w = u; end, if ~isempty(o.kernelparameters), break, end, end, v = w; elseif ~isempty(o.sigma), v(end) = -Inf; low = o.sigma; end
    [L, B, r, A, T, se, bad] = gpparts_(v, f, Z, y, H, low, o); p = struct('KernelFunction', f, 'BasisFunction', b, 'Theta', T, 'SigmaF', T(end), 'Sigma', se, 'Beta', B, 'Alpha', A, 'L', L, 'ActiveSetVectors', Z, 'Standardize', logical(o.standardize), 'Mu', mu, 'Sigma0', sg, 'LogLikelihood', -gpnll_(v, f, Z, y, H, low, o)); p.KernelInformation = struct('Name', f, 'KernelParameters', T); m = learnmake_('RegressionGP', d, p, @fitrgp, a, cv);
end
function [L, B, r, A, T, se, bad] = gpparts_(v, f, Z, y, H, low, o)
    T = exp(v(1:end-1)); se = low + exp(v(end)); if o.constantsigma && ~isempty(o.sigma), se = o.sigma; end, n = numel(y); K = gpkernel_(f, Z, Z, T) + se ^ 2 * eye(n); [L, bad] = chol((K + K.') / 2, 'lower'); B = []; r = []; A = []; if bad, return, end
    h = L \ H; z = L \ y; if isempty(H), B = zeros(0, 1); else, B = h \ z; end, r = z - h * B; A = L.' \ r;
end
function e = gpnll_(v, varargin), if any(abs(v(1:end-1)) > 30) || v(end) > 30, e = 1e10; return, end, [L, B, r, A, T, se, bad] = gpparts_(v, varargin{:}); if bad, e = 1e10; else, e = r.' * r / 2 + sum(log(diag(L))) + numel(r) / 2 * log(2 * pi); end, end

% --- clusters and embeddings ---
function g = fitgmdist(X, k, varargin)
    o = testopts_(struct('covariancetype', 'full', 'sharedcovariance', false, 'regularizationvalue', 0, 'replicates', 1, 'start', 'plus', 'options', [], 'probabilitytolerance', 1e-8), varargin); X = double(X); X = X(~any(isnan(X), 2), :); [n, d] = size(X); if ~isscalar(k) || k < 1 || k ~= round(k), error('stats:fitgmdist:k', 'The number of components must be a positive whole number.'); end, if n <= d, error('stats:fitgmdist:size', 'X must have more rows than columns.'); end
    most = 100; tol = 1e-6; if ~isempty(o.options), if isfield(o.options, 'MaxIter') && ~isempty(o.options.MaxIter), most = o.options.MaxIter; end, if isfield(o.options, 'TolFun') && ~isempty(o.options.TolFun), tol = o.options.TolFun; end, end, diag_ = strncmpi(o.covariancetype, 'd', 1); best = Inf;
    for rep = 1:o.replicates
        if isstruct(o.start), g = gmdistribution(o.start.mu, o.start.Sigma, o.start.ComponentProportion); R = posterior(g, X); elseif isnumeric(o.start), R = double(o.start(:) == 1:k);
        else, c = X(randi(n), :); for j = 2:k, D = min(pdist2(X, c), [], 2) .^ 2; if ~any(D), D(:) = 1; end, c(j, :) = X(find(rand * sum(D) <= cumsum(D), 1), :); end, if diag_, S = var(X); else, S = diag(var(X)); end, g = gmdistribution(c, repmat(S + 1e-12 * (S ~= 0), [1 1 k]), ones(1, k) / k); R = posterior(g, X); end
        old = Inf; ok = false;
        for it = 1:most
            w = sum(R, 1); mu = (R.' * X) ./ w.'; S = zeros(d, d, k); for j = 1:k, Z = X - mu(j, :); C = Z.' * (R(:, j) .* Z) / w(j); if diag_, C = diag(diag(C)); end, S(:, :, j) = C + o.regularizationvalue * eye(d); end, if o.sharedcovariance, S = sum(S .* reshape(w / n, 1, 1, []), 3); end
            for j = 1:size(S, 3), [~, bad] = chol(S(:, :, j)); if bad || rcond(S(:, :, j)) < eps, error('stats:fitgmdist:IllCondCov', 'Ill-conditioned covariance created at iteration %d. Use ''RegularizationValue''.', it); end, end
            if diag_, V = zeros(1, d, size(S, 3)); for j = 1:size(S, 3), V(1, :, j) = diag(S(:, :, j)); end, S = V; end, g = gmdistribution(mu, S, w / n); [R, L] = posterior(g, X); if abs(old - L) < tol * abs(L), ok = true; break, end, old = L;
        end
        g.Converged = ok; g.NumIterations = it; g.NegativeLogLikelihood = L; if L < best, best = L; G = g; end
    end
    g = G; if ~g.Converged, warning('stats:gmdistribution:FailedToConverge', 'Failed to converge in %d iterations for %d components.', most, k); end, c = d * (d + 1) / 2; if diag_, c = d; end, p = k - 1 + k * d + c * size(g.Sigma, 3); g.AIC = 2 * best + 2 * p; g.BIC = 2 * best + p * log(n); g.SharedCovariance = o.sharedcovariance; g.RegularizationValue = o.regularizationvalue; if diag_, g.CovarianceType = 'diagonal'; end
end
function S = gmcov_(g, k), S = g.Sigma(:, :, min(k, size(g.Sigma, 3))); if size(S, 1) == 1 && g.NumVariables > 1, S = diag(S); end, end
function L = gmlog_(g, X)
    if size(X, 2) ~= g.NumVariables, error('stats:gmdistribution:columns', 'X must have %d columns.', g.NumVariables); end, L = zeros(size(X, 1), g.NumComponents); for k = 1:g.NumComponents, [R, bad] = chol(gmcov_(g, k)); if bad, error('stats:gmdistribution:sigma', 'The covariance matrices must be positive definite.'); end, L(:, k) = log(g.ComponentProportion(k)) - sum(((X - g.mu(k, :)) / R) .^ 2, 2) / 2 - sum(log(diag(R))) - g.NumVariables / 2 * log(2 * pi); end
end
function [idx, core] = dbscan(X, r, m, varargin)
    o = testopts_(struct('distance', 'euclidean', 'p', 2), varargin); if ~isscalar(r) || ~(r >= 0) || ~isscalar(m) || m < 1, error('stats:dbscan:input', 'EPSILON must be nonnegative and MINPTS a positive whole number.'); end, if strcmpi(o.distance, 'precomputed'), D = X; else, if strcmpi(o.distance, 'minkowski'), D = pdist2(X, X, 'minkowski', o.p); else, D = pdist2(X, X, o.distance); end, end
    N = D <= r; core = sum(N, 2) >= m; n = size(D, 1); idx = -ones(n, 1); c = 0; for i = 1:n, if idx(i) > 0 || ~core(i), continue, end, c = c + 1; f = false(n, 1); f(i) = true; idx(i) = c; while any(f), q = any(N(:, f), 2) & idx < 0; idx(q) = c; f = q & core; end, end
end
function [Y, loss] = tsne(X, varargin)
    o = testopts_(struct('perplexity', 30, 'numdimensions', 2, 'exaggeration', 4, 'learnrate', 500, 'initialy', [], 'numpcacomponents', 0, 'standardize', false, 'distance', 'euclidean', 'algorithm', 'exact', 'options', [], 'verbose', 0), varargin); X = double(X); X = X(~any(isnan(X), 2), :); n = size(X, 1); if n > 5000, error('stats:tsne:size', 'tsne uses exact sums and is limited to 5000 observations.'); end, if o.perplexity >= n, error('stats:tsne:perplexity', 'The perplexity must be less than the number of observations.'); end
    if o.standardize, X = zscore(X); end, if o.numpcacomponents, [~, X] = pca(X, 'NumComponents', o.numpcacomponents); end, D = pdist2(X, X, o.distance) .^ 2; D(1:n+1:end) = Inf; b = ones(n, 1); lo = zeros(n, 1); hi = Inf(n, 1); D0 = min(D, [], 2); H = log(o.perplexity);
    for it = 1:60, P = exp(-(D - D0) .* b); s = sum(P, 2); Q = P ./ s; T = D - D0; T(isinf(T)) = 0; h = log(s) + b .* sum(T .* Q, 2); u = h > H; lo(u) = b(u); hi(~u) = b(~u); k = isinf(hi); b(k) = 2 * b(k); b(~k) = (lo(~k) + hi(~k)) / 2; if max(abs(h - H)) < 1e-6, break, end, end
    P = (Q + Q.') / (2 * n); Y = o.initialy; if isempty(Y), Y = 1e-4 * randn(n, o.numdimensions); end, most = 1000; if ~isempty(o.options) && isfield(o.options, 'MaxIter') && ~isempty(o.options.MaxIter), most = o.options.MaxIter; end, [Y, loss] = tsne_(P, Y, min(o.learnrate, max(n, 10)), o.exaggeration, most);
end

% --- results of classification ---
function [C, order] = confusionmat(g, h, varargin)
    if nargin < 2, error('MATLAB:minrhs', 'Not enough input arguments.'); end, o = testopts_(struct('order', []), varargin); if ischar(g), g = cellstr(g); end, if ischar(h), h = cellstr(h); end, if numel(g) ~= numel(h), error('stats:confusionmat:InputSizeMismatch', 'Both groups must have the same number of elements.'); end
    order = o.order; if isempty(order), if isa(g, 'categorical'), order = learnnames_(g, h); else, if islogical(g) ~= islogical(h), g = double(g); h = double(h); end, [~, order] = learnclass_([g(:); h(:)]); end, end, order = order(:); a = learnidx_(g, order); b = learnidx_(h, order); k = ~isnan(a) & ~isnan(b); C = accumarray([a(k), b(k)], 1, [numel(order), numel(order)]);
end
function o = learnnames_(g, h), c = union(categories(g), categories(categorical(h)), 'stable'); o = categorical(c(:), c(:)); end
function varargout = confusionchart(varargin)
    if nargin > 1 && ~(isnumeric(varargin{1}) && size(varargin{1}, 1) > 1 && size(varargin{1}, 1) == size(varargin{1}, 2)), [C, o] = confusionmat(varargin{1:2}); else, C = varargin{1}; o = (1:size(C, 1)).'; if nargin > 1, o = varargin{2}; end, end, if isnumeric(o) || islogical(o), o = arrayfun(@(x) num2str(double(x)), o, 'UniformOutput', false); else, o = cellstr(o); end
    h = imagesc(C); colormap(gca, [linspace(1, 0.2, 64).', linspace(1, 0.5, 64).', linspace(1, 0.8, 64).']); n = size(C, 1); for i = 1:n, for j = 1:n, if C(i, j), text(j, i, num2str(C(i, j)), 'HorizontalAlignment', 'center'); end, end, end, set(gca, 'XTick', 1:n, 'YTick', 1:n, 'XTickLabel', o, 'YTickLabel', o); xlabel('Predicted Class'); ylabel('True Class'); if nargout, varargout = {h}; end
end
function [X, Y, T, auc, opt] = perfcurve(labels, scores, pos, varargin)
    o = testopts_(struct('xcrit', 'fpr', 'ycrit', 'tpr', 'negclass', 'all'), varargin); if ischar(labels), labels = cellstr(labels); end, if (ischar(pos) || isstring(pos)) && ~isnumeric(labels), p = strcmp(cellstr(labels(:)), char(pos)); elseif isa(pos, 'categorical'), p = labels(:) == pos; else, p = double(labels(:)) == double(pos); end
    scores = scores(:); if numel(p) ~= numel(scores), error('stats:perfcurve:InputSizeMismatch', 'There must be a score for each label.'); end, if ~any(p) || all(p), error('stats:perfcurve:classes', 'Both the positive and the negative class must appear in the labels.'); end
    [T, i] = sort(scores, 'descend'); p = p(i); k = [find(diff(T)); numel(T)]; tp = cumsum(p); fp = cumsum(~p); T = [T(1); T(k)]; tp = [0; tp(k)]; fp = [0; fp(k)]; P = tp(end); N = fp(end); r = struct('fpr', fp / N, 'tpr', tp / P, 'reca', tp / P, 'sens', tp / P, 'spec', 1 - fp / N, 'prec', tp ./ (tp + fp), 'ppv', tp ./ (tp + fp), 'accu', (tp + N - fp) / (P + N), 'tp', tp, 'fp', fp);
    n = lower({char(o.xcrit), char(o.ycrit)}); if ~all(isfield(r, n)), error('stats:perfcurve:criterion', 'The criteria are fpr, tpr, reca, sens, spec, prec, ppv, accu, tp and fp.'); end, X = r.(n{1}); Y = r.(n{2}); u = ~isnan(X) & ~isnan(Y); auc = trapz(X(u), Y(u)); [~, j] = max(P * r.tpr - N * r.fpr); opt = [X(j), Y(j)]; if nargout == 0, plot(X, Y); xlabel(n{1}); ylabel(n{2}); end
end
