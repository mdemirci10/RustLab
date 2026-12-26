classdef TreeBagger < learned_
    % Bagged decision trees; class labels are returned as text.
    methods
        function m = TreeBagger(n, varargin)
            if nargin == 0, return, end
            q = baggedtrees_(n, varargin{:}); m = m@learned_(q.d, q.p, q.refit);
        end
        function varargout = predict(m, X, varargin)
            [varargout{1:max(nargout, 1)}] = predict@learned_(m, X, varargin{:}); y = varargout{1}; if ~isempty(m.ClassNames), if isnumeric(y) || islogical(y), y = arrayfun(@(v) num2str(double(v)), y, 'UniformOutput', false); else, y = cellstr(y); end, varargout{1} = y; end
        end
        function e = oobError(m, varargin), e = learnooberror_(m); end
        function e = error(m, X, Y, varargin), e = learnensemble_(m, X, Y); end
    end
end
