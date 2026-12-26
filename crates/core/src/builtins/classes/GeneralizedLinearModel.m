classdef GeneralizedLinearModel < LinearModel
    % Generalized linear model, from fitglm.
    properties
        Distribution
        Link
        Deviance
        Dispersion
        DispersionEstimated
        Offset
    end
    methods
        function m = GeneralizedLinearModel(X, y, T, names, yname, o)
            if nargin == 0, return, end
            N = ones(size(y, 1), 1); if ~isempty(o.binomialsize), N = N .* o.binomialsize(:); end, z = y ./ N; A = lmdesign_(X, T); use = ~any(isnan([A, y]), 2); if ~isempty(o.exclude), use(o.exclude) = false; end
            [b, dev, s] = glmfit(A(use, :), [z(use), N(use)], o.distribution, 'link', o.link, 'constant', 'off'); [n, p] = size(A(use, :)); [~, ~, g] = glmlink_(o.link, o.distribution);
            m.X = X; m.Y = y; m.Terms = T; m.PredictorNames = names; m.ResponseName = yname; m.NumObservations = n; m.NumCoefficients = p; m.DFE = n - p; m.Distribution = o.distribution; m.Link = o.link; m.Deviance = dev; m.Dispersion = s.s ^ 2; m.DispersionEstimated = any(strcmp(o.distribution, {'normal', 'gamma'}));
            f = g(A * b); m.Fitted = f .* N; m.Residuals = struct('Raw', y - f .* N); m.CoefficientCovariance = s.covb; m.Coefficients = coeftable_(names_(T, names), b, s.se, s.t, s.p); m.CoefficientNames = names_(T, names);
            q = f(use); v = z(use); k = N(use); r = v - q; m.SSE = sum(k .* r .^ 2); m.SST = sum(k .* (v - mean(v)) .^ 2);
            switch o.distribution, case 'normal', L = -n / 2 * (log(2 * pi * m.SSE / n) + 1); case 'binomial', L = sum(lbinom_(k, k .* v) + xlogy_(k .* v, q) + xlogy_(k .* (1 - v), 1 - q)); case 'poisson', L = sum(xlogy_(v, q) - q - gammaln(v + 1)); otherwise, a = 1 / m.Dispersion; L = sum(log(gampdf(v, a, q / a))); end
            m.LogLikelihood = L; m.ModelCriterion = struct('AIC', -2 * L + 2 * p, 'BIC', -2 * L + p * log(n));
            [~, d0] = glmfit(ones(n, 1), [v, k], o.distribution, 'link', o.link, 'constant', 'off'); m.Rsquared = struct('Ordinary', 1 - m.SSE / m.SST, 'Adjusted', 1 - m.SSE / m.SST * (n - 1) / m.DFE, 'Deviance', 1 - dev / d0); c = m.CoefficientNames; c(strcmp(c, '(Intercept)')) = {'1'}; m.Formula = [glmtext_(o.link, yname), ' ~ ', strjoin(c, ' + ')];
            d = p - any(~any(T, 2)); x = max(d0 - dev, 0); if m.DispersionEstimated, F = x / max(d, 1) / m.Dispersion; pv = fcdf(F, max(d, 1), m.DFE, 'upper'); else, F = x; pv = chi2cdf(F, max(d, 1), 'upper'); end, m.ModelFitVsNullModel = struct('Stat', F, 'Pvalue', pv, 'DF', d);
        end
        function [y, ci] = predict(m, X, varargin)
            if nargin < 2, X = m.X; end
            if isobject(X) || isstruct(X), t = X; X = []; for k = 1:numel(m.PredictorNames), v = t.(m.PredictorNames{k}); X(:, k) = double(v(:)); end, end
            if size(X, 2) ~= numel(m.PredictorNames), error('stats:predict:columns', 'The new data must have %d columns.', numel(m.PredictorNames)); end
            o = testopts_(struct('alpha', 0.05), varargin); [~, ~, g] = glmlink_(m.Link, m.Distribution); A = lmdesign_(double(X), m.Terms); e = A * m.Coefficients.Estimate; y = g(e);
            if nargout > 1, s = sqrt(sum((A * m.CoefficientCovariance) .* A, 2)); if m.DispersionEstimated, h = tinv(1 - o.alpha / 2, m.DFE) * s; else, h = norminv(1 - o.alpha / 2) * s; end, ci = sort([g(e - h), g(e + h)], 2); end
        end
        function [p, F, r] = coefTest(m, H, c)
            k = m.NumCoefficients; if nargin < 2, H = eye(k); H(~any(m.Terms, 2), :) = []; end, r = size(H, 1); if nargin < 3, c = zeros(r, 1); end
            if size(H, 2) ~= k, error('stats:coefTest:size', 'H must have %d columns.', k); end
            d = H * m.Coefficients.Estimate - c(:); F = d' * ((H * m.CoefficientCovariance * H') \ d) / r; p = fcdf(F, r, m.DFE, 'upper');
        end
        function t = devianceTest(m), s = m.ModelFitVsNullModel; t = table([m.Deviance / (1 - m.Rsquared.Deviance); m.Deviance], [m.DFE + s.DF; m.DFE], [NaN; s.Stat], [NaN; s.Pvalue], 'VariableNames', {'Deviance', 'DFE', 'Stat', 'pValue'}); end
        function disp(m)
            fprintf('Generalized linear regression model:\n    %s\n    Distribution = %s\n\nEstimated Coefficients:\n', m.Formula, m.Distribution); c = m.Coefficients; n = m.CoefficientNames; w = max(cellfun(@numel, n)); fprintf('    %*s    %10s    %10s    %8s    %10s\n', w, '', 'Estimate', 'SE', 'tStat', 'pValue');
            for k = 1:numel(n), fprintf('    %-*s    %10.5g    %10.5g    %8.5g    %10.5g\n', w, n{k}, c.Estimate(k), c.SE(k), c.tStat(k), c.pValue(k)); end
            fprintf('\n\n%d observations, %d error degrees of freedom\nDispersion: %.3g\nStatistic vs. constant model: %.3g, p-value = %.3g\n', m.NumObservations, m.DFE, m.Dispersion, m.ModelFitVsNullModel.Stat, m.ModelFitVsNullModel.Pvalue);
        end
    end
end
function c = names_(T, names)
    c = cell(1, size(T, 1)); for i = 1:size(T, 1), k = find(T(i, :)); if isempty(k), c{i} = '(Intercept)'; continue, end, q = names(k); for j = 1:numel(k), if T(i, k(j)) > 1, q{j} = sprintf('%s^%d', q{j}, T(i, k(j))); end, end, c{i} = strjoin(q, ':'); end
end
function s = glmtext_(l, y), if strcmp(l, 'identity'), s = y; else, s = [l '(' y ')']; end, end
function t = coeftable_(names, Estimate, SE, tStat, pValue), t = table(Estimate, SE, tStat, pValue, 'RowNames', names(:)); end
