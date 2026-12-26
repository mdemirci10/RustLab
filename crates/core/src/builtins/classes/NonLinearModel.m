classdef NonLinearModel
    % Nonlinear regression model, from fitnlm.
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
        ModelFcn
        X
        Y
    end
    methods
        function m = NonLinearModel(X, y, f, b0, text, o)
            if nargin == 0, return, end
            v = {}; if ~isempty(o.weights), v = {'Weights', o.weights}; end, if ~isempty(o.options), v = [{o.options}, v]; end
            y = double(y(:)); [b, r, ~, C, mse] = nlinfit(X, y, f, b0, v{:}); ok = ~isnan(y); n = sum(ok); p = numel(b); w = ones(n, 1); if ~isempty(o.weights), w = o.weights(:); w = w(ok); end, b = b(:); se = sqrt(diag(C)); t = b ./ se;
            m.X = X; m.Y = y; m.ModelFcn = f; m.Formula = text; m.NumObservations = n; m.NumCoefficients = p; m.DFE = n - p; m.MSE = mse; m.RMSE = sqrt(mse); m.CoefficientCovariance = C; m.CoefficientNames = arrayfun(@(k) sprintf('b%d', k), 1:p, 'UniformOutput', false); if ~isempty(o.coefficientnames), m.CoefficientNames = cellstr(o.coefficientnames); end
            m.Coefficients = table(b, se, t, 2 * tcdf(-abs(t), n - p), 'VariableNames', {'Estimate', 'SE', 'tStat', 'pValue'}, 'RowNames', m.CoefficientNames(:)); m.Residuals = struct('Raw', r); m.Fitted = y - r; z = y(ok);
            m.SSE = sum(w .* r(ok) .^ 2); m.SST = sum(w .* (z - sum(w .* z) / sum(w)) .^ 2); m.SSR = m.SST - m.SSE; m.Rsquared = struct('Ordinary', 1 - m.SSE / m.SST, 'Adjusted', 1 - m.SSE / m.SST * (n - 1) / (n - p)); L = -n / 2 * (log(2 * pi * m.SSE / n) + 1); m.LogLikelihood = L; m.ModelCriterion = struct('AIC', -2 * L + 2 * p, 'BIC', -2 * L + p * log(n));
            F = (sum(w .* z .^ 2) - m.SSE) / p / mse; m.ModelFitVsNullModel = struct('Fstat', F, 'Pvalue', fcdf(F, p, n - p, 'upper'), 'NullModel', 'zero');
        end
        function [y, ci] = predict(m, X, varargin)
            if nargin < 2, X = m.X; end, o = testopts_(struct('alpha', 0.05, 'prediction', 'curve', 'simultaneous', false), varargin); if istable(X), X = table2array(X); end, b = m.Coefficients.Estimate; y = reshape(m.ModelFcn(b, X), [], 1); if nargout < 2, return, end
            J = zeros(numel(y), numel(b)); for k = 1:numel(b), h = 1e-6 * max(abs(b(k)), 1e-3); q = b; q(k) = q(k) + h; p = b; p(k) = p(k) - h; J(:, k) = reshape(m.ModelFcn(q, X) - m.ModelFcn(p, X), [], 1) / (2 * h); end
            v = sum((J * m.CoefficientCovariance) .* J, 2); if strcmp(o.prediction, 'observation'), v = v + m.MSE; end, h = tinv(1 - o.alpha / 2, m.DFE) * sqrt(v); ci = [y - h, y + h];
        end
        function y = feval(m, varargin), X = cellfun(@(x) x(:), varargin, 'UniformOutput', false); if nargin == 2, X = varargin; end, y = predict(m, [X{:}]); end
        function c = coefCI(m, alpha), if nargin < 2, alpha = 0.05; end, b = m.Coefficients.Estimate; h = tinv(1 - alpha / 2, m.DFE) * m.Coefficients.SE; c = [b - h, b + h]; end
        function [p, F] = coefTest(m, H, c)
            k = m.NumCoefficients; if nargin < 2, H = eye(k); end, r = size(H, 1); if nargin < 3, c = zeros(r, 1); end, d = H * m.Coefficients.Estimate - c(:); F = d' * ((H * m.CoefficientCovariance * H') \ d) / r; p = fcdf(F, r, m.DFE, 'upper');
        end
        function disp(m)
            fprintf('Nonlinear regression model:\n    %s\n\nEstimated Coefficients:\n', m.Formula); disp(m.Coefficients); fprintf('\nNumber of observations: %d, Error degrees of freedom: %d\nRoot Mean Squared Error: %.3g\nR-Squared: %.3g,  Adjusted R-Squared %.3g\n', m.NumObservations, m.DFE, m.RMSE, m.Rsquared.Ordinary, m.Rsquared.Adjusted);
        end
    end
end
