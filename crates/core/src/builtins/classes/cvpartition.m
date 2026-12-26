classdef cvpartition
    % Splits of observations into training and test sets.
    properties (SetAccess = private)
        Type = 'kfold'
        NumObservations = 0
        NumTestSets = 0
        TrainSize = []
        TestSize = []
        IsStratified = false
    end
    properties (Access = private)
        Fold = []
        Args = {}
    end
    methods
        function c = cvpartition(g, varargin)
            if nargin == 0, return, end
            if nargin < 2, error('MATLAB:minrhs', 'Not enough input arguments.'); end
            c.Args = [{g}, varargin]; o = testopts_(struct('kfold', [], 'holdout', [], 'leaveout', [], 'resubstitution', [], 'stratify', true), [varargin, repmat({true}, 1, mod(numel(varargin), 2))]);
            if isnumeric(g) && isscalar(g), n = g; g = ones(n, 1); strat = false; else, if ischar(g), g = cellstr(g); end, g = grp2idx(g); n = numel(g); strat = o.stratify; end
            if n < 2 || n ~= round(n), error('stats:cvpartition:n', 'The number of observations must be a whole number greater than 1.'); end
            f = zeros(n, 1); u = unique(g(~isnan(g))).'; if ~strat, u = 1; g(:) = 1; end
            if ~isempty(o.holdout)
                c.Type = 'holdout'; h = o.holdout; if ~isscalar(h) || ~(h > 0) || h >= n, error('stats:cvpartition:holdout', 'HOLDOUT must be a fraction or a number of observations.'); end, if h >= 1, h = h / n; end, k = 1;
                left = round(h * n); for i = 1:numel(u), j = find(g == u(i)); m = round(h * numel(j)); if i == numel(u), m = min(max(left, 0), numel(j)); end, left = left - m; j = j(randperm(numel(j))); f(j(1:m)) = 1; end
            elseif ~isempty(o.leaveout), c.Type = 'leaveout'; k = n; f = (1:n).'; strat = false;
            elseif ~isempty(o.resubstitution), c.Type = 'resubstitution'; k = 1; f(:) = 1;
            else
                k = 10; if ~isempty(o.kfold), k = o.kfold; end, if ~isscalar(k) || k < 2 || k ~= round(k) || k > n, error('stats:cvpartition:kfold', 'The number of folds must be a whole number between 2 and the number of observations.'); end
                at = 0; for i = u, j = find(g == i); j = j(randperm(numel(j))); f(j) = mod(at + (0:numel(j)-1), k) + 1; at = at + numel(j); end
            end
            c.Fold = f; c.NumObservations = n; c.NumTestSets = k; c.IsStratified = strat; c.TestSize = accumarray(f(f > 0), 1, [k 1]).'; c.TrainSize = n - c.TestSize; if strcmp(c.Type, 'resubstitution'), c.TrainSize = n; end
        end
        function r = test(c, i), if nargin < 2, i = 1; end, check_(c, i); r = c.Fold == i; end
        function r = training(c, i), if nargin < 2, i = 1; end, check_(c, i); r = c.Fold ~= i & ~isnan(c.Fold); if strcmp(c.Type, 'resubstitution'), r(:) = true; end, end
        function c = repartition(c), c = cvpartition(c.Args{:}); end
        function disp(c), fprintf('%s cross validation partition\n   NumObservations: %d\n       NumTestSets: %d\n         TrainSize: %s\n          TestSize: %s\n', c.Type, c.NumObservations, c.NumTestSets, num2str(c.TrainSize(1:min(end, 10))), num2str(c.TestSize(1:min(end, 10)))); end
    end
end
function check_(c, i), if ~isscalar(i) || i < 1 || i > c.NumTestSets || i ~= round(i), error('stats:cvpartition:index', 'The number of the test set must lie between 1 and %d.', c.NumTestSets); end, end
