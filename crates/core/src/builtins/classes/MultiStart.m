classdef MultiStart
    % Runs a local solver from many starting points.
    properties
        Display = 'final'
        FunctionTolerance = 1e-6
        XTolerance = 1e-6
        MaxTime = Inf
        UseParallel = false
        StartPointsToRun = 'all'
        OutputFcn = []
        PlotFcn = []
    end
    methods
        function m = MultiStart(varargin), k = 1; if nargin && isobject(varargin{1}), m.Display = varargin{1}.Display; k = 2; end, for k = k:2:nargin, if ~isprop(m, varargin{k}), error('globaloptim:options', 'Unknown option ''%s''.', char(varargin{k})); end, m.(varargin{k}) = varargin{k+1}; end, end
        function varargout = run(m, p, n), if nargin < 3, error('MATLAB:minrhs', 'Give the number of starting points.'); end, [varargout{1:max(nargout, 1)}] = multistart_(m, p, n, false); end
    end
end
