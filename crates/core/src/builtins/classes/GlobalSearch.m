classdef GlobalSearch
    % Samples the region and runs fmincon from the promising points.
    properties
        Display = 'final'
        FunctionTolerance = 1e-6
        XTolerance = 1e-6
        MaxTime = Inf
        NumTrialPoints = 1000
        NumStageOnePoints = 200
        StartPointsToRun = 'all'
        OutputFcn = []
        PlotFcn = []
        BasinRadiusFactor = 0.2
        DistanceThresholdFactor = 0.75
        MaxWaitCycle = 20
        PenaltyThresholdFactor = 0.2
    end
    methods
        function m = GlobalSearch(varargin), for k = 1:2:nargin, if ~isprop(m, varargin{k}), error('globaloptim:options', 'Unknown option ''%s''.', char(varargin{k})); end, m.(varargin{k}) = varargin{k+1}; end, end
        function varargout = run(m, p), [varargout{1:max(nargout, 1)}] = multistart_(m, p, m.NumTrialPoints, true); end
    end
end
