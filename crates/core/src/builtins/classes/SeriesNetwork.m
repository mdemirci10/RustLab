classdef SeriesNetwork
    % A trained network from trainNetwork.
    properties
        Layers = []
        Vals = {}
        Where = zeros(0, 1)
        State = {}
        Classes = []
    end
    methods
        function varargout = predict(n, x, varargin), y = netrun_(n.Layers, n.Vals, n.Where, n.State, x, varargin); varargout{1} = y; end
        function [c, s] = classify(n, x, varargin), if isempty(n.Classes), error('nnet_cnn:classify:output', 'The network has no classification output layer; use predict.'); end, s = predict(n, x, varargin{:}); [~, i] = max(s, [], 2); c = n.Classes(i); c = c(:); end
        function a = activations(n, x, layer, varargin), i = layer; if ~isnumeric(i), i = find(strcmp({n.Layers.Name}, layer)); end, if isempty(i) || i > numel(n.Layers), error('nnet_cnn:activations:layer', 'There is no such layer.'); end, k = n.Where <= i; a = netrun_(n.Layers(1:i), n.Vals(k), n.Where(k), n.State(1:i), x, varargin); end
        function disp(n), fprintf('  SeriesNetwork with %d layers\n\n', numel(n.Layers)); disp(n.Layers); end
    end
end
