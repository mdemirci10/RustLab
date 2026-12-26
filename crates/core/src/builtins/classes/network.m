classdef network
    % A shallow feedforward network: weights, transfer functions and training settings.
    properties
        name = 'Feed-Forward Neural Network'
        numLayers = 0
        numInputs = 1
        inputs = {}
        layers = {}
        IW = {}
        LW = {}
        b = {}
        trainFcn = 'trainlm'
        trainParam = struct()
        performFcn = 'mse'
        performParam = struct('regularization', 0)
        divideFcn = 'dividerand'
        divideParam = struct('trainRatio', 0.7, 'valRatio', 0.15, 'testRatio', 0.15)
        inputSettings = []
        outputSettings = []
        userdata = struct()
    end
    methods
        function varargout = subsref(n, s)
            if strcmp(s(1).type, '()'), varargout{1} = sim(n, s(1).subs{:}); if numel(s) > 1, varargout{1} = subsref(varargout{1}, s(2:end)); end, return, end, [varargout{1:max(nargout, 1)}] = builtin('subsref', n, s);
        end
        function n = subsasgn(n, s, v), old = n.trainFcn; n = builtin('subsasgn', n, s, v); if ~strcmp(old, n.trainFcn), n.trainParam = shallowparam_(n.trainFcn); end, end
        function y = sim(n, x), if isempty(n.b) || isempty(n.b{1}), error('nnet:sim:configure', 'The network has no weights yet; use train or configure.'); end, y = shallowsim_(n, double(x)); end
        function [n, tr, y, e] = train(n, x, t, varargin), if nargin < 3, error('nnet:train:targets', 'Give the inputs and the targets.'); end, [n, tr] = shallowtrain_(n, double(x), double(t)); if nargout > 2, y = sim(n, x); e = t - y; end, end
        function n = configure(n, x, t), n = shallowconfigure_(n, double(x), double(t)); end
        function n = init(n), n = shallowinit_(n); end
        function p = perform(n, t, y), p = shallowperf_(n.performFcn, double(t), double(y)); end
        function w = getwb(n), w = []; for k = 1:n.numLayers, q = n.b{k}; if k == 1, m = n.IW{1}; else, m = n.LW{k, k - 1}; end, w = [w; q(:); m(:)]; end, end
        function n = setwb(n, w), at = 0; for k = 1:n.numLayers, c = numel(n.b{k}); n.b{k} = reshape(w(at + (1:c)), [], 1); at = at + c; if k == 1, m = size(n.IW{1}); else, m = size(n.LW{k, k - 1}); end, q = reshape(w(at + (1:prod(m))), m); at = at + prod(m); if k == 1, n.IW{1} = q; else, n.LW{k, k - 1} = q; end, end, end
        function view(n), disp(n); end
        function disp(n), fprintf('  Neural Network ''%s''\n\n', n.name); for k = 1:n.numLayers, fprintf('    layer %d: %d x %s\n', k, n.layers{k}.size, n.layers{k}.transferFcn); end, fprintf('    trainFcn: ''%s''\n    performFcn: ''%s''\n', n.trainFcn, n.performFcn); end
    end
end
