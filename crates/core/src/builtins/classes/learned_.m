classdef learned_
    % A trained classifier or regression model; its special properties are the fields of P.
    properties
        X = []
        Y = []
        W = []
        ClassNames = []
        ClassNumber = []
        Prior = []
        PredictorNames = {}
        ResponseName = 'Y'
        NumObservations = 0
        P = struct()
        Refit = []
        ScoreTransform = 'none'
    end
    methods
        function m = learned_(d, p, refit)
            if nargin == 0, return, end
            m.X = d.X; m.Y = d.Y; m.W = d.W; m.ClassNames = d.names; m.ClassNumber = d.k; m.Prior = d.prior; m.PredictorNames = d.vars; m.ResponseName = d.response; m.NumObservations = size(d.X, 1); m.P = p; m.Refit = refit;
        end
        function varargout = subsref(m, s)
            if strcmp(s(1).type, '.') && isfield(m.P, s(1).subs)
                r = m.P.(s(1).subs); if numel(s) > 1, r = subsref(r, s(2:end)); end, varargout{1} = r;
            elseif strcmp(s(1).type, '.') && ismethod(m, s(1).subs) && ~isprop(m, s(1).subs)
                a = {}; if numel(s) > 1 && strcmp(s(2).type, '()'), a = s(2).subs; end, [varargout{1:max(nargout, 1)}] = feval(s(1).subs, m, a{:});
            else, [varargout{1:max(nargout, 1)}] = builtin('subsref', m, s);
            end
        end
        function m = subsasgn(m, s, v)
            if strcmp(s(1).type, '.') && isfield(m.P, s(1).subs), if numel(s) > 1, v = subsasgn(m.P.(s(1).subs), s(2:end), v); end, m.P.(s(1).subs) = v; else, m = builtin('subsasgn', m, s, v); end
        end
        function varargout = predict(m, X, varargin)
            if nargin < 2, if ~isempty(m.X), X = m.X; else, error('MATLAB:minrhs', 'Not enough input arguments.'); end, end
            [varargout{1:max(nargout, 1)}] = learnpredict_(m, learnnew_(m, X), varargin{:});
        end
        function varargout = resubPredict(m), [varargout{1:max(nargout, 1)}] = predict(m, m.X); end
        function L = loss(m, X, Y, varargin), if nargin < 3, if istable(X), Y = X.(m.ResponseName); else, error('MATLAB:minrhs', 'Not enough input arguments.'); end, end, if istable(X) && (ischar(Y) || isstring(Y)) && size(Y, 1) == 1, Y = X.(char(Y)); end, L = learnloss_(m, predict(m, X), Y); end
        function L = resubLoss(m, varargin), L = learnloss_(m, predict(m, m.X), m.Y); end
        function e = margin(m, X, Y), [~, s] = predict(m, X); e = learnmargin_(m, s, Y); end
        function e = edge(m, X, Y), e = mean(margin(m, X, Y)); end
        function m = compact(m), m.X = []; m.Y = []; m.W = []; end
        function c = crossval(m, varargin), c = learncv_(m, varargin{:}); end
        function varargout = kfoldPredict(m), [varargout{1:max(nargout, 1)}] = learnfold_(m); end
        function L = kfoldLoss(m, varargin), if ~isfield(m.P, 'Partition'), error('stats:kfoldLoss:model', 'The model must be cross-validated with crossval.'); end, y = learnfold_(m); k = ~learnmissing_(y); L = learnloss_(m, y(k, :), learnrows_(m.Y, k)); end
        function varargout = oobPredict(m), [varargout{1:max(nargout, 1)}] = learnoob_(m); end
        function L = oobLoss(m, varargin), y = learnoob_(m); k = ~learnmissing_(y); L = learnloss_(m, y(k, :), learnrows_(m.Y, k)); end
        function view(m, varargin), if ~isfield(m.P, 'Tree'), disp(m); else, learntree_(m); end, end
        function v = predictorImportance(m), v = learnimportance_(m); end
        function disp(m)
            fprintf('  %s\n    ResponseName: ''%s''\n    NumObservations: %d\n', class(m), m.ResponseName, m.NumObservations); if ~isempty(m.ClassNames), c = m.ClassNames; if isnumeric(c) || islogical(c), c = num2str(double(c(:).')); else, c = strjoin(cellstr(c(:)).', ', '); end, fprintf('    ClassNames: %s\n', c); end
            f = fieldnames(m.P); for k = 1:numel(f), v = m.P.(f{k}); if ischar(v), fprintf('    %s: %s\n', f{k}, v); elseif isnumeric(v) && isscalar(v), fprintf('    %s: %g\n', f{k}, v); elseif ~isstruct(v), fprintf('    %s: [%s %s]\n', f{k}, strjoin(arrayfun(@num2str, size(v), 'UniformOutput', false), 'x'), class(v)); end, end
        end
    end
end
