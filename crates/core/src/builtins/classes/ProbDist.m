classdef ProbDist
    % A probability distribution with fixed parameters, from makedist or fitdist.
    properties
        kind = 'norm'
        DistributionName = 'Normal'
        ParameterNames = {'mu', 'sigma'}
        values = {0, 1}
        InputData = []
        ci = []
        Truncation = []
    end
    methods
        function d = ProbDist(kind, title, names, values)
            if nargin == 0, return, end
            d.kind = kind; d.DistributionName = title; d.ParameterNames = names; d.values = values;
        end
        function y = pdf(d, x)
            y = pdf_(d.kind, double(x), d.values);
            if ~isempty(d.Truncation), t = d.Truncation; y = y / diff(cdf_(d.kind, t, d.values)); y(x < t(1) | x > t(2)) = 0; end
        end
        function y = cdf(d, x, tail)
            y = cdf_(d.kind, double(x), d.values, nargin > 2 && isempty(d.Truncation));
            if ~isempty(d.Truncation), c = cdf_(d.kind, d.Truncation, d.values); y = min(max((y - c(1)) / (c(2) - c(1)), 0), 1); if nargin > 2, y = 1 - y; end, end
        end
        function x = icdf(d, p)
            if ~isempty(d.Truncation), c = cdf_(d.kind, d.Truncation, d.values); p = c(1) + p * (c(2) - c(1)); end
            x = inv_(d.kind, double(p), d.values);
        end
        function r = random(d, varargin)
            if ~isempty(d.Truncation), r = icdf(d, rand(varargin{:})); else, if isempty(varargin), varargin = {1, 1}; end, r = distrnd_(d.kind, [d.values, varargin]); end
        end
        function m = mean(d)
            if isempty(d.Truncation), m = diststat_(d.kind, d.values); else, t = limits_(d); m = integral(@(x) x .* pdf(d, x), t(1), t(2)); end
        end
        function v = var(d)
            if isempty(d.Truncation), [~, v] = diststat_(d.kind, d.values); else, m = mean(d); t = limits_(d); v = integral(@(x) (x - m) .^ 2 .* pdf(d, x), t(1), t(2)); end
        end
        function s = std(d), s = sqrt(var(d)); end
        function m = median(d), m = icdf(d, 0.5); end
        function r = iqr(d), r = icdf(d, 0.75) - icdf(d, 0.25); end
        function t = limits_(d), t = d.Truncation; e = inv_(d.kind, [1e-14, 1 - 1e-14], d.values); t = [max(t(1), e(1)), min(t(2), e(2))]; end
        function d = truncate(d, a, b)
            if ~(a < b), error('stats:truncate', 'The lower limit must be below the upper limit.'); end
            d.Truncation = [a b];
        end
        function c = paramci(d, varargin)
            if isempty(d.InputData), c = [cell2mat(d.values); cell2mat(d.values)]; return, end
            o = testopts_(struct('alpha', 0.05), varargin); [~, c] = fitparams_(d.kind, d.InputData.data, o.alpha, d.values{1});
        end
        function v = negloglik(d)
            v = []; if ~isempty(d.InputData), v = -sum(log(pdf(d, d.InputData.data))); end
        end
        function h = plot(d)
            x = linspace(icdf(d, 0.001), icdf(d, 0.999), 200); h = plot(x, pdf(d, x)); title('PDF of the distribution');
        end
        function varargout = subsref(d, s)
            if strcmp(s(1).type, '.')
                n = s(1).subs; i = find(strcmp(d.ParameterNames, n), 1);
                if ~isempty(i), r = d.values{i}; elseif strcmp(n, 'ParameterValues'), r = cell2mat(d.values); elseif strcmp(n, 'NumParameters'), r = numel(d.values);
                elseif ismethod(d, n), a = {}; if numel(s) > 1 && strcmp(s(2).type, '()'), a = s(2).subs; s(2) = []; end, r = feval(n, d, a{:});
                else, r = builtin('subsref', d, s(1)); end
                if numel(s) > 1, r = subsref(r, s(2:end)); end
                varargout{1} = r;
            else, varargout{1} = builtin('subsref', d, s); end
        end
        function d = subsasgn(d, s, v)
            i = []; if strcmp(s(1).type, '.'), i = find(strcmp(d.ParameterNames, s(1).subs), 1); end
            if isempty(i), d = builtin('subsasgn', d, s, v); return, end
            d.values{i} = double(v); if ~isscalar(v) || ~distvalid_(d.kind, d.values), error('stats:parameter', 'The parameter is not valid for this distribution.'); end
        end
        function disp(d)
            fprintf('  %sDistribution\n\n  %s distribution\n', d.DistributionName, d.DistributionName); w = max(cellfun(@numel, d.ParameterNames));
            for k = 1:numel(d.values)
                fprintf('    %*s = %s', w, d.ParameterNames{k}, num2str(d.values{k}, 6)); if ~isempty(d.ci), fprintf('   [%s, %s]', num2str(d.ci(1, k), 6), num2str(d.ci(2, k), 6)); end, fprintf('\n');
            end
            if ~isempty(d.Truncation), fprintf('  Truncated to the interval [%g, %g]\n', d.Truncation); end
        end
    end
end
