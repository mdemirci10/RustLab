classdef dlnetwork
    % A network without loss, for custom training loops and trainnet.
    properties
        Layers = []
        Initialized = false
        Vals = {}
        Where = zeros(0, 1)
        Names = {}
        State = {}
    end
    properties (Dependent)
        Learnables
        InputNames
        OutputNames
    end
    methods
        function n = dlnetwork(l, varargin)
            if nargin == 0, return, end, init = true; for k = 1:2:numel(varargin) - 1, if strcmpi(varargin{k}, 'Initialize'), init = logical(varargin{k + 1}); else, error('deep:dlnetwork:option', 'Unknown option ''%s''.', char(varargin{k})); end, end, n.Layers = netcheck_(l); if any(ismember({n.Layers.Type}, {'Classification Output', 'Regression Output'})), error('deep:dlnetwork:output', 'Leave out the output layer: the loss belongs to the training loop.'); end, if init, n = initialize(n); end
        end
        function n = initialize(n, varargin), [n.Layers, n.Vals, n.Where, n.Names, n.State] = netinit_(n.Layers); n.Initialized = true; end
        function t = get.Learnables(n), l = {n.Layers.Name}; t = table(string(l(n.Where(:).').'), string(n.Names(:)), n.Vals(:), 'VariableNames', {'Layer', 'Parameter', 'Value'}); end
        function n = set.Learnables(n, t), v = t.Value; if numel(v) ~= numel(n.Vals), error('deep:dlnetwork:learnables', 'The table must have a row for each parameter.'); end, n.Vals = v(:).'; end
        function r = get.InputNames(n), r = {n.Layers(1).Name}; end
        function r = get.OutputNames(n), r = {n.Layers(end).Name}; end
        function [y, state] = forward(n, x, varargin), [y, state] = netforward_(n.Layers, n.Vals, n.Where, n.State, netinput_(n.Layers, x), true); end
        function [y, state] = predict(n, x, varargin), raw = ~isa(x, 'dlarray'); if raw, x = netdata_(n.Layers, x); end, [y, state] = netforward_(n.Layers, n.Vals, n.Where, n.State, netinput_(n.Layers, x), false); if raw, y = netout_(y); end, end
        function n = setLearnRateFactor(n, layer, name, f), i = find(strcmp({n.Layers.Name}, layer)); if isempty(i), error('deep:dlnetwork:layer', 'There is no layer named ''%s''.', char(layer)); end, if strcmpi(name, 'Bias'), n.Layers(i).BiasLearnRateFactor = f; else, n.Layers(i).WeightLearnRateFactor = f; end, end
        function disp(n), fprintf('  dlnetwork with %d layers, %d learnable parameters\n\n', numel(n.Layers), sum(cellfun(@numel, n.Vals))); disp(n.Layers); end
        function summary(n), disp(n); end
    end
end
