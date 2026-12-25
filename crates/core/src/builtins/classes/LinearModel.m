classdef LinearModel
    % Linear regression model, from fitlm.
    properties
        Coefficients
        CoefficientNames
        CoefficientCovariance
        Rsquared
        RMSE
        MSE
        DFE
        SSE
        SSR
        SST
        NumObservations
        NumCoefficients
        LogLikelihood
        ModelCriterion
        ModelFitVsNullModel
        Fitted
        Residuals
        Formula
        PredictorNames
        ResponseName
        Terms
        X
        Y
    end
    methods
        function m = LinearModel(X, y, T, names, yname, o)
            if nargin == 0, return, end
            A = lmdesign_(X, T); use = ~any(isnan([A, y]), 2); if ~isempty(o.exclude), use(o.exclude) = false; end
            w = ones(size(y)); if ~isempty(o.weights), w = double(o.weights(:)); end
            if ~strcmp(o.robustopts, 'off'), [~, st] = robustfit(A(use, :), y(use), 'bisquare', [], 'off'); w(use) = st.w; end
            q = sqrt(w(use)); [n, p] = size(A(use, :)); [Q, R] = qr(q .* A(use, :), 0);
            if n < p || rank(R) < p, warning('stats:LinearModel:RankDefDesignMat', 'Regression design matrix is rank deficient to within machine precision.'); b = pinv(q .* A(use, :)) * (q .* y(use)); C = pinv(R' * R); else, b = R \ (Q' * (q .* y(use))); C = inv(R); C = C * C'; end
            m.X = X; m.Y = y; m.Terms = T; m.PredictorNames = names; m.ResponseName = yname; m.NumObservations = n; m.NumCoefficients = p; m.DFE = n - p;
            f = A * b; e = y - f; const = any(~any(T, 2)); a = 0; if const, a = sum(w(use) .* y(use)) / sum(w(use)); end
            m.SSE = sum(w(use) .* e(use) .^ 2); m.SST = sum(w(use) .* (y(use) - a) .^ 2); m.SSR = m.SST - m.SSE; m.MSE = m.SSE / m.DFE; m.RMSE = sqrt(m.MSE);
            m.CoefficientCovariance = m.MSE * C; se = sqrt(diag(m.CoefficientCovariance)); t = b ./ se; pv = 2 * tcdf(-abs(t), max(m.DFE, 1)); m.Fitted = f; m.Residuals = struct('Raw', e); if any(~use), m.Residuals.Raw(~use) = NaN; end
            label = cell(1, p); for k = 1:p, label{k} = term_(T(k, :), names); end, m.CoefficientNames = label;
            m.Coefficients = coeftable_(label, b, se, t, pv);
            m.Rsquared = struct('Ordinary', 1 - m.SSE / m.SST, 'Adjusted', 1 - m.SSE / m.SST * (n - const) / m.DFE);
            L = -n / 2 * (log(2 * pi) + log(m.SSE / n) + 1); m.LogLikelihood = L; m.ModelCriterion = struct('AIC', -2 * L + 2 * p, 'AICc', -2 * L + 2 * p + 2 * p * (p + 1) / (n - p - 1), 'BIC', -2 * L + p * log(n));
            F = m.SSR / max(p - const, 1) / m.MSE; m.ModelFitVsNullModel = struct('Fstat', F, 'Pvalue', fcdf(F, max(p - const, 1), max(m.DFE, 1), 'upper'));
            s = label; s(strcmp(s, '(Intercept)')) = {'1'}; m.Formula = [yname, ' ~ ', strjoin(s, ' + ')];
        end
        function [y, ci] = predict(m, X, varargin)
            if nargin < 2, X = m.X; end
            if isobject(X) || isstruct(X), t = X; X = []; for k = 1:numel(m.PredictorNames), v = t.(m.PredictorNames{k}); X(:, k) = double(v(:)); end, end
            if size(X, 2) ~= numel(m.PredictorNames) && size(X, 1) == numel(m.PredictorNames), X = X.'; end
            if size(X, 2) ~= numel(m.PredictorNames), error('stats:predict:columns', 'The new data must have %d columns.', numel(m.PredictorNames)); end
            o = testopts_(struct('alpha', 0.05, 'prediction', 'curve', 'simultaneous', false), varargin);
            A = lmdesign_(double(X), m.Terms); y = A * m.Coefficients.Estimate;
            if nargout > 1, v = sum((A * m.CoefficientCovariance) .* A, 2); if strcmp(o.prediction, 'observation'), v = v + m.MSE; end, h = tinv(1 - o.alpha / 2, m.DFE) * sqrt(v); ci = [y - h, y + h]; end
        end
        function y = feval(m, varargin), s = size(varargin{1}); X = []; if isscalar(varargin) && size(varargin{1}, 2) == numel(m.PredictorNames), X = varargin{1}; s = [size(X, 1), 1]; else, for k = 1:numel(varargin), X(:, k) = varargin{k}(:); end, end, y = reshape(predict(m, X), s); end
        function c = coefCI(m, alpha), if nargin < 2, alpha = 0.05; end, b = m.Coefficients.Estimate; h = tinv(1 - alpha / 2, m.DFE) * m.Coefficients.SE; c = [b - h, b + h]; end
        function [p, F] = coefTest(m), p = m.ModelFitVsNullModel.Pvalue; F = m.ModelFitVsNullModel.Fstat; end
        function h = plot(m)
            if numel(m.PredictorNames) == 1
                [x, i] = sort(m.X); [y, c] = predict(m, x); h = plot(m.X, m.Y, 'bx', x, y, 'r-', x, c(:, 1), 'r:', x, c(:, 2), 'r:'); xlabel(m.PredictorNames{1}); legend('Data', 'Fit', 'Confidence bounds');
            else, h = plot(m.Fitted, m.Y, 'bx', m.Fitted, m.Fitted, 'r-'); xlabel('Fitted values'); end
            ylabel(m.ResponseName); title([m.ResponseName, ' vs. ', strjoin(m.PredictorNames, ', ')]);
        end
        function h = plotResiduals(m), h = histogram(m.Residuals.Raw); title('Histogram of residuals'); xlabel('Residuals'); end
        function disp(m)
            fprintf('Linear regression model:\n    %s\n\nEstimated Coefficients:\n', m.Formula); c = m.Coefficients; n = m.CoefficientNames; w = max(cellfun(@numel, n));
            fprintf('    %*s    %10s    %10s    %8s    %10s\n    %*s    %10s    %10s    %8s    %10s\n\n', w, '', 'Estimate', 'SE', 'tStat', 'pValue', w, '', '________', '__________', '________', '__________');
            for k = 1:numel(n), fprintf('    %-*s    %10.5g    %10.5g    %8.5g    %10.5g\n', w, n{k}, c.Estimate(k), c.SE(k), c.tStat(k), c.pValue(k)); end
            fprintf('\n\nNumber of observations: %d, Error degrees of freedom: %d\nRoot Mean Squared Error: %.3g\n', m.NumObservations, m.DFE, m.RMSE);
            if m.NumCoefficients > 1, fprintf('R-squared: %.3g,  Adjusted R-Squared: %.3g\nF-statistic vs. constant model: %.3g, p-value = %.3g\n', m.Rsquared.Ordinary, m.Rsquared.Adjusted, m.ModelFitVsNullModel.Fstat, m.ModelFitVsNullModel.Pvalue); end
        end
    end
end
function s = term_(e, names)
    k = find(e); if isempty(k), s = '(Intercept)'; return, end
    c = cell(1, numel(k)); for j = 1:numel(k), c{j} = names{k(j)}; if e(k(j)) > 1, c{j} = sprintf('%s^%d', c{j}, e(k(j))); end, end, s = strjoin(c, ':');
end
function t = coeftable_(names, Estimate, SE, tStat, pValue)
    % A table where tables exist, else a structure with the same fields
    try, t = table(Estimate, SE, tStat, pValue, 'RowNames', names(:)); catch, t = struct('Estimate', Estimate, 'SE', SE, 'tStat', tStat, 'pValue', pValue); end
end
