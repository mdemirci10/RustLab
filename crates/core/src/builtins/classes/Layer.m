classdef Layer
    % One layer of a network with its settings; the parameters are filled in when a network is made.
    properties
        Type = ''
        Name = ''
        InputSize = []
        OutputSize = []
        Normalization = 'none'
        Mean = []
        StandardDeviation = []
        FilterSize = []
        NumFilters = []
        PoolSize = []
        Stride = 1
        Padding = 0
        DilationFactor = 1
        NumHiddenUnits = []
        OutputMode = 'sequence'
        Probability = 0.5
        Scale = 0.01
        Epsilon = 1e-5
        MeanDecay = 0.1
        PredictFcn = []
        Classes = 'auto'
        ClassWeights = 'none'
        WeightsInitializer = 'glorot'
        BiasInitializer = 'zeros'
        WeightLearnRateFactor = 1
        BiasLearnRateFactor = 1
        Weights = []
        Bias = []
        RecurrentWeights = []
        Offset = []
        TrainedMean = []
        TrainedVariance = []
    end
    methods
        function l = Layer(type, varargin)
            if nargin == 0, return, end, l.Type = type; p = properties(l); for k = 1:2:numel(varargin) - 1, n = char(varargin{k}); i = find(strcmpi(n, p)); if isempty(i), error('nnet_cnn:layer:option', 'The option ''%s'' is not supported by this layer.', n); end, v = varargin{k + 1}; if isstring(v) && isscalar(v), v = char(v); end, l.(p{i}) = v; end
        end
        function disp(l)
            if isscalar(l), fprintf('  %s\n\n', l.Type); for q = {'Name', 'InputSize', 'OutputSize', 'FilterSize', 'NumFilters', 'PoolSize', 'NumHiddenUnits'}, v = l.(q{1}); if ~isempty(v), if ischar(v), fprintf('    %s: ''%s''\n', q{1}, v); else, fprintf('    %s: %s\n', q{1}, mat2str(v)); end, end, end, else, fprintf('  %s Layer array with layers:\n\n', strjoin(arrayfun(@num2str, size(l), 'UniformOutput', false), char(215))); for k = 1:numel(l), fprintf('  %4d   ''%s''   %s\n', k, l(k).Name, l(k).Type); end, end
        end
    end
end
