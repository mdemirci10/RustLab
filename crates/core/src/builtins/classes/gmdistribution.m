classdef gmdistribution
    % Mixture of Gaussian distributions.
    properties
        mu = []
        Sigma = []
        ComponentProportion = 1
        NumVariables = 0
        NumComponents = 0
        CovarianceType = 'full'
        SharedCovariance = false
        NumIterations = 0
        Converged = false
        NegativeLogLikelihood = NaN
        AIC = NaN
        BIC = NaN
        RegularizationValue = 0
    end
    methods
        function g = gmdistribution(mu, S, p)
            if nargin == 0, return, end
            [k, d] = size(mu); if nargin < 3, p = ones(1, k) / k; end, if numel(p) ~= k || any(p < 0), error('stats:gmdistribution:p', 'There must be a nonnegative proportion for each component.'); end
            if size(S, 2) ~= d || (size(S, 1) ~= d && size(S, 1) ~= 1) || ~any(size(S, 3) == [1 k]), error('stats:gmdistribution:sigma', 'SIGMA must be d-by-d or 1-by-d for each component.'); end
            g.mu = mu; g.Sigma = S; g.ComponentProportion = p(:).' / sum(p); g.NumVariables = d; g.NumComponents = k; g.SharedCovariance = size(S, 3) == 1 && k > 1; if size(S, 1) == 1 && d > 1, g.CovarianceType = 'diagonal'; end
        end
        function y = pdf(g, X), y = sum(exp(gmlog_(g, X)), 2); end
        function [q, nll] = posterior(g, X), L = gmlog_(g, X); m = max(L, [], 2); e = exp(L - m); q = e ./ sum(e, 2); nll = -sum(m + log(sum(e, 2))); end
        function [i, nll, q, lp, d] = cluster(g, X), [q, nll] = posterior(g, X); [~, i] = max(q, [], 2); lp = gmlog_(g, X); d = mahal(g, X); end
        function D = mahal(g, X), D = zeros(size(X, 1), g.NumComponents); for k = 1:g.NumComponents, R = chol(gmcov_(g, k)); D(:, k) = sum(((X - g.mu(k, :)) / R) .^ 2, 2); end, end
        function [X, c] = random(g, n)
            if nargin < 2, n = 1; end, u = rand(n, 1); e = cumsum(g.ComponentProportion); e(end) = 1; c = sum(u > e, 2) + 1; X = zeros(n, g.NumVariables); for k = 1:g.NumComponents, i = c == k; X(i, :) = randn(sum(i), g.NumVariables) * chol(gmcov_(g, k)) + g.mu(k, :); end
        end
        function disp(g), fprintf('Gaussian mixture distribution with %d components in %d dimensions\n', g.NumComponents, g.NumVariables); for k = 1:g.NumComponents, fprintf('Component %d:\nMixing proportion: %f\nMean: %s\n\n', k, g.ComponentProportion(k), num2str(g.mu(k, :))); end, end
    end
end
