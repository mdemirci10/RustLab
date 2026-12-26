% Neural networks: arrays with gradients, layers and training, and shallow networks.

% --- derivatives ---
function t = dltop_(x), persistent cur; if nargin, cur = x; end, t = cur; end
function varargout = dlfeval(f, varargin)
    % Record the operations of f on its dlarray inputs
    persistent base; if isempty(base), base = 0; end, old = dltop_(); t = dltape_(); base = base + 1e8; t.Base = base; dltop_(t);
    try, a = cellfun(@(x) dlmap_(@trace_, x), varargin, 'UniformOutput', false); if ischar(f) || isstring(f), f = str2func(f); end, [varargout{1:max(nargout, 1)}] = f(a{:}); catch e, dltop_(old); rethrow(e); end, dltop_(old);
end
function x = dlmap_(f, x)
    % Apply f to every dlarray inside x
    if isa(x, 'dlarray'), x = f(x); elseif iscell(x), for k = 1:numel(x), x{k} = dlmap_(f, x{k}); end, elseif isstruct(x), for n = fieldnames(x).', for k = 1:numel(x), x(k).(n{1}) = dlmap_(f, x(k).(n{1})); end, end, elseif istable(x), x.Value = dlmap_(f, x.Value); elseif isa(x, 'dlnetwork'), x.Vals = dlmap_(f, x.Vals); end
end
function p = dlupdate(f, p, varargin)
    % f for every parameter together with the parts of the other arguments that belong to it
    if isa(p, 'dlnetwork'), q = cellfun(@dlcells_, varargin, 'UniformOutput', false); v = p.Vals; for k = 1:numel(v), a = cellfun(@(c) c{k}, q, 'UniformOutput', false); v{k} = f(v{k}, a{:}); end, p.Vals = v; elseif istable(p), v = dlupdate(f, p.Value, varargin{:}); p.Value = v; elseif iscell(p), q = cellfun(@dlcells_, varargin, 'UniformOutput', false); for k = 1:numel(p), a = cellfun(@(c) c{k}, q, 'UniformOutput', false); p{k} = f(p{k}, a{:}); end, elseif isstruct(p), for n = fieldnames(p).', a = cellfun(@(c) c.(n{1}), varargin, 'UniformOutput', false); p.(n{1}) = dlupdate(f, p.(n{1}), a{:}); end, else, p = f(p, varargin{:}); end
end
function c = dlcells_(x), if istable(x), c = x.Value; elseif isa(x, 'dlnetwork'), c = x.Vals; else, c = x; end, end
function s = dlzeros_(g), s = dlmap_(@(x) x * 0, g); end
function [p, a, s] = adamupdate(p, g, a, s, k, lr, b1, b2, ep)
    if nargin < 6 || isempty(lr), lr = 1e-3; end, if nargin < 7 || isempty(b1), b1 = 0.9; end, if nargin < 8 || isempty(b2), b2 = 0.999; end, if nargin < 9, ep = 1e-8; end, if isempty(a), a = dlzeros_(g); end, if isempty(s), s = dlzeros_(g); end, a = dlupdate(@(a, g) b1 * a + (1 - b1) * g, a, g); s = dlupdate(@(s, g) b2 * s + (1 - b2) * g .* g, s, g); q = lr * sqrt(1 - b2 ^ k) / (1 - b1 ^ k); p = dlupdate(@(p, a, s) p - q * a ./ (sqrt(s) + ep), p, a, s);
end
function [p, v] = sgdmupdate(p, g, v, lr, m), if nargin < 4 || isempty(lr), lr = 0.01; end, if nargin < 5, m = 0.9; end, if isempty(v), v = dlzeros_(g); end, v = dlupdate(@(v, g) m * v - lr * g, v, g); p = dlupdate(@(p, v) p + v, p, v); end
function [p, s] = rmspropupdate(p, g, s, lr, d, ep), if nargin < 4 || isempty(lr), lr = 1e-3; end, if nargin < 5 || isempty(d), d = 0.9; end, if nargin < 6, ep = 1e-8; end, if isempty(s), s = dlzeros_(g); end, s = dlupdate(@(s, g) d * s + (1 - d) * g .* g, s, g); p = dlupdate(@(p, g, s) p - lr * g ./ (sqrt(s) + ep), p, g, s); end
function o = netwindow_(stride, pad, dil, s, k)
    % [stride top bottom left right dilation] for windows of size k on images of size s
    stride = double(stride(:)).' .* [1 1]; dil = double(dil(:)).' .* [1 1]; if ischar(pad) || isstring(pad), if ~strcmpi(pad, 'same'), error('deep:padding', 'The padding must be ''same'' or whole numbers.'); end, s = s(1:2); w = (k - 1) .* dil + 1; t = max((ceil(s ./ stride) - 1) .* stride + w - s, 0); a = floor(t / 2); pad = [a(1), t(1) - a(1), a(2), t(2) - a(2)]; else, pad = double(pad); if isscalar(pad), pad = pad * ones(1, 4); elseif isequal(size(pad), [1 2]), pad = pad([1 1 2 2]); elseif isequal(size(pad), [2 2]), pad = pad(:).'; elseif numel(pad) ~= 4, error('deep:padding', 'The padding needs 1, 2 or 4 numbers.'); end, end, o = [stride, pad(:).', dil];
end
function y = onehotencode(x, d, varargin)
    c = []; for k = 1:2:numel(varargin) - 1, if strcmpi(varargin{k}, 'ClassNames'), c = varargin{k + 1}; end, end, if ~iscategorical(x), if isempty(c), error('deep:onehotencode:classes', 'Give the class names for data that are not categorical.'); end, x = categorical(x, c); elseif ~isempty(c), x = categorical(x, c); end, s = size(x); if s(d) ~= 1, error('deep:onehotencode:dimension', 'The dimension %d must have the size 1.', d); end, n = numel(categories(x)); i = double(x); o = ones(1, max(numel(s), d)); o(d) = n; y = double(reshape(1:n, o) == i); y(isnan(i + zeros(size(y)))) = NaN;
end
function y = onehotdecode(x, c, d, varargin), if isa(x, 'dlarray'), x = extractdata(x); end, [~, i] = max(x, [], d); if ~iscategorical(c), c = categorical(c, c); end, c = c(:); y = reshape(c(i(:)), size(i)); end
function y = scores2label(s, c, varargin), if isa(s, 'dlarray'), if any(dims(s) == 'C') && find(dims(s) == 'C') == 1, s = extractdata(s).'; else, s = extractdata(s); end, end, y = onehotdecode(s, c, 2); end

% --- layers ---
function l = netlayer_(type, varargin), l = nnet.cnn.layer.Layer(type, varargin{:}); end
function n = netcount_(n, what), if ~isnumeric(n) || isempty(n) || any(n(:) < 1 | n(:) ~= round(n(:)) | isinf(n(:))), error('nnet_cnn:layer:size', '%s must be a positive whole number.', what); end, n = double(n); end
function l = featureInputLayer(n, varargin), l = netlayer_('Feature Input', 'InputSize', netcount_(n, 'The number of features'), varargin{:}); end
function l = imageInputLayer(s, varargin), s = netcount_(s(:).', 'The input size'); if numel(s) == 2, s(3) = 1; end, l = netlayer_('Image Input', 'InputSize', s, 'Normalization', 'zerocenter', varargin{:}); end
function l = sequenceInputLayer(n, varargin), if ~isscalar(n), error('nnet_cnn:layer:size', 'Only sequences of vectors are supported.'); end, l = netlayer_('Sequence Input', 'InputSize', netcount_(n, 'The number of features'), varargin{:}); end
function l = fullyConnectedLayer(n, varargin), l = netlayer_('Fully Connected', 'OutputSize', netcount_(n, 'The output size'), varargin{:}); end
function l = convolution2dLayer(k, n, varargin), l = netlayer_('2-D Convolution', 'FilterSize', netcount_(k(:).', 'The filter size') .* [1 1], 'NumFilters', netcount_(n, 'The number of filters'), varargin{:}); end
function l = maxPooling2dLayer(k, varargin), l = netlayer_('2-D Max Pooling', 'PoolSize', netcount_(k(:).', 'The pool size') .* [1 1], varargin{:}); end
function l = averagePooling2dLayer(k, varargin), l = netlayer_('2-D Average Pooling', 'PoolSize', netcount_(k(:).', 'The pool size') .* [1 1], varargin{:}); end
function l = globalAveragePooling2dLayer(varargin), l = netlayer_('2-D Global Average Pooling', varargin{:}); end
function l = globalMaxPooling2dLayer(varargin), l = netlayer_('2-D Global Max Pooling', varargin{:}); end
function l = reluLayer(varargin), l = netlayer_('ReLU', varargin{:}); end
function l = leakyReluLayer(varargin), if mod(nargin, 2), varargin = [{'Scale'}, varargin]; end, l = netlayer_('Leaky ReLU', varargin{:}); end
function l = eluLayer(varargin), if mod(nargin, 2), varargin = [{'Scale'}, varargin]; end, l = netlayer_('ELU', 'Scale', 1, varargin{:}); end
function l = geluLayer(varargin), l = netlayer_('GELU', varargin{:}); end
function l = tanhLayer(varargin), l = netlayer_('Tanh', varargin{:}); end
function l = sigmoidLayer(varargin), l = netlayer_('Sigmoid', varargin{:}); end
function l = softplusLayer(varargin), l = netlayer_('Softplus', varargin{:}); end
function l = softmaxLayer(varargin), l = netlayer_('Softmax', varargin{:}); end
function l = flattenLayer(varargin), l = netlayer_('Flatten', varargin{:}); end
function l = functionLayer(f, varargin), l = netlayer_('Function', 'PredictFcn', f, varargin{:}); end
function l = dropoutLayer(varargin), if mod(nargin, 2), varargin = [{'Probability'}, varargin]; end, l = netlayer_('Dropout', varargin{:}); if ~(l.Probability >= 0 && l.Probability < 1), error('nnet_cnn:layer:probability', 'The probability must be at least 0 and below 1.'); end, end
function l = batchNormalizationLayer(varargin), l = netlayer_('Batch Normalization', varargin{:}); end
function l = layerNormalizationLayer(varargin), l = netlayer_('Layer Normalization', varargin{:}); end
function l = lstmLayer(n, varargin), l = netlayer_('LSTM', 'NumHiddenUnits', netcount_(n, 'The number of hidden units'), varargin{:}); if ~any(strcmpi(l.OutputMode, {'sequence', 'last'})), error('nnet_cnn:layer:mode', 'The output mode must be ''sequence'' or ''last''.'); end, end
function l = classificationLayer(varargin), l = netlayer_('Classification Output', varargin{:}); if ~isequal(l.ClassWeights, 'none'), error('nnet_cnn:layer:weights', 'Class weights are not supported.'); end, end
function l = regressionLayer(varargin), l = netlayer_('Regression Output', varargin{:}); end
function l = netcheck_(l)
    if ~isa(l, 'nnet.cnn.layer.Layer') || isempty(l), error('nnet_cnn:layers', 'The layers must be an array of layers.'); end, l = l(:); if ~endsWith(l(1).Type, 'Input'), error('nnet_cnn:layers:input', 'The first layer must be an input layer.'); end, for k = 2:numel(l), if endsWith(l(k).Type, ' Input'), error('nnet_cnn:layers:input', 'Only the first layer may be an input layer.'); end, end
    short = struct('FeatureInput', 'input', 'ImageInput', 'imageinput', 'SequenceInput', 'sequenceinput', 'FullyConnected', 'fc', 'x2DConvolution', 'conv', 'x2DMaxPooling', 'maxpool', 'x2DAveragePooling', 'avgpool', 'x2DGlobalAveragePooling', 'gap', 'x2DGlobalMaxPooling', 'gmp', 'BatchNormalization', 'batchnorm', 'LayerNormalization', 'layernorm', 'ClassificationOutput', 'classoutput', 'RegressionOutput', 'regressionoutput', 'LeakyReLU', 'leakyrelu'); used = {l.Name};
    for k = 1:numel(l), if isempty(l(k).Name), t = strrep(strrep(l(k).Type, ' ', ''), '-', ''); if t(1) == '2', t = ['x' t]; end, if isfield(short, t), t = short.(t); else, t = lower(t); end, n = t; j = 0; if sum(strcmp({l.Type}, l(k).Type)) > 1, j = 1; n = sprintf('%s_1', t); end, while any(strcmp(n, used)), j = j + 1; n = sprintf('%s_%d', t, j); end, l(k).Name = n; used{k} = n; end, end, if numel(unique(used)) < numel(used), error('nnet_cnn:layers:names', 'The names of the layers must be different.'); end
end
function w = netweights_(how, s, in, out)
    if isa(how, 'function_handle'), w = double(how(s)); if ~isequal(size(w), size(zeros(s))), error('nnet_cnn:layer:initializer', 'The initializer returned an array of the wrong size.'); end, return, end
    switch lower(char(how)), case 'glorot', w = (2 * rand(s) - 1) * sqrt(6 / (in + out)); case 'he', w = randn(s) * sqrt(2 / in); case 'zeros', w = zeros(s); case 'ones', w = ones(s); case 'narrow-normal', w = 0.01 * randn(s); otherwise, error('nnet_cnn:layer:initializer', 'Unknown initializer ''%s''.', char(how)); end
end
function [l, V, at, names, state] = netinit_(l)
    % Sizes through the network, and parameters where none are given
    V = {}; at = []; names = {}; s = l(1).InputSize; state = cell(1, numel(l)); kind = numel(s) == 3; seq = strcmp(l(1).Type, 'Sequence Input');
    for k = 1:numel(l)
        q = l(k); p = {}; n = {};
        switch q.Type
            case 'Fully Connected', m = prod(s); o = q.OutputSize; p = {netgiven_(q.Weights, [o m], q, m, o), netbias_(q, [o 1])}; n = {'Weights', 'Bias'}; s = o; kind = false;
            case '2-D Convolution', if ~kind, error('nnet_cnn:layers:size', 'Layer ''%s'' needs images.', q.Name); end, f = [q.FilterSize, s(3), q.NumFilters]; r = prod(q.FilterSize); p = {netgiven_(q.Weights, f, q, r * s(3), r * f(4)), reshape(netbias_(q, [f(4) 1]), 1, 1, [])}; n = {'Weights', 'Bias'}; s = [netoutsize_(q, s, q.FilterSize), q.NumFilters];
            case {'2-D Max Pooling', '2-D Average Pooling'}, if ~kind, error('nnet_cnn:layers:size', 'Layer ''%s'' needs images.', q.Name); end, s(1:2) = netoutsize_(q, s, q.PoolSize);
            case {'2-D Global Average Pooling', '2-D Global Max Pooling'}, if ~kind, error('nnet_cnn:layers:size', 'Layer ''%s'' needs images.', q.Name); end, s(1:2) = 1;
            case {'Batch Normalization', 'Layer Normalization'}, c = s(end); a = q.Offset; if isempty(a), a = zeros(c, 1); end, b = ones(c, 1); p = {a, b}; n = {'Offset', 'Scale'}; if q.Type(1) == 'B', state{k} = {zeros(c, 1), ones(c, 1)}; if ~isempty(q.TrainedMean), state{k} = {q.TrainedMean(:), q.TrainedVariance(:)}; end, end
            case 'LSTM', if ~seq, error('nnet_cnn:layers:size', 'Layer ''%s'' needs sequences.', q.Name); end, h = q.NumHiddenUnits; r = q.RecurrentWeights; if isempty(r), r = zeros(4 * h, h); for j = 0:3, [r(j * h + (1:h), :), ~] = qr(randn(h)); end, end, b = q.Bias; if isempty(b), b = zeros(4 * h, 1); b(h + (1:h)) = 1; end, p = {netgiven_(q.Weights, [4 * h, s], q, s, 4 * h), r, b}; n = {'InputWeights', 'RecurrentWeights', 'Bias'}; s = h; if strcmpi(q.OutputMode, 'last'), seq = false; end
            case 'Flatten', s = prod(s); kind = false; case 'Function', if kind, x = dlarray(zeros([s, 2]), 'SSCB'); elseif seq, x = dlarray(zeros([s, 2, 3]), 'CBT'); else, x = dlarray(zeros(prod(s), 2), 'CB'); end, x = netfun_(q, x); if ~isa(x, 'dlarray'), error('nnet_cnn:layer:function', 'The function of layer ''%s'' must return a dlarray.', q.Name); end, s = size(x, 1:1 + 2 * kind); case {'Classification Output', 'Regression Output'}, if isempty(q.OutputSize), l(k).OutputSize = prod(s); end
        end
        for j = 1:numel(p), V{end + 1} = dlarray(p{j}); at(end + 1) = k; names{end + 1} = n{j}; end
    end
end
function s = netoutsize_(q, s, k), o = netwindow_(q.Stride, q.Padding, q.DilationFactor, s, k); s = floor((s(1:2) + [o(3) + o(4), o(5) + o(6)] - (k - 1) .* o(7:8) - 1) ./ o(1:2)) + 1; if any(s < 1), error('nnet_cnn:layers:size', 'The windows of layer ''%s'' are larger than its input.', q.Name); end, end
function w = netgiven_(w, s, q, in, out), if isempty(w), w = netweights_(q.WeightsInitializer, s, in, out); elseif ~isequal(size(w), size(zeros(s))), error('nnet_cnn:layer:weights', 'The weights of layer ''%s'' must have the size %s.', q.Name, mat2str(s)); end, end
function b = netbias_(q, s), b = q.Bias; if isempty(b), b = netweights_(q.BiasInitializer, s, s(1), s(1)); elseif numel(b) ~= prod(s), error('nnet_cnn:layer:weights', 'The bias of layer ''%s'' must have %d elements.', q.Name, prod(s)); end, end
function x = netinput_(l, x)
    if ~isa(x, 'dlarray'), error('deep:input:type', 'The input must be a dlarray with a format such as ''CB'' or ''SSCB''.'); end, f = dims(x); want = {'Feature Input', 'CB'; 'Image Input', 'SSCB'; 'Sequence Input', 'CBT'}; w = want{strcmp(want(:, 1), l(1).Type), 2}; if isempty(f), error('deep:input:format', 'The input needs a format; use dlarray(X, ''%s'').', w); end, if strcmp(w, 'SSCB') && strcmp(f, 'SSC'), x = dlarray(extractdata(x), 'SSCB'); f = 'SSCB'; end, if ~strcmp(f, w), error('deep:input:format', 'The input layer needs the format %s, not %s.', w, f); end
    s = size(x, 1:numel(f)); n = l(1).InputSize; if ~isequal(s(1:numel(n)), n), error('deep:input:size', 'The input has the size %s, but the network needs %s.', mat2str(s(1:numel(n))), mat2str(n)); end, if ~isempty(l(1).Mean), x = x - l(1).Mean; end, if ~isempty(l(1).StandardDeviation), x = x ./ l(1).StandardDeviation; end
end
function y = netfun_(q, x), y = q.PredictFcn(x); end
function [x, state] = netforward_(l, V, at, state, x, training)
    for k = 1:numel(l)
        q = l(k); p = V(at == k);
        switch q.Type
            case 'Fully Connected', x = fullyconnect(x, p{1}, p{2}); case '2-D Convolution', x = dlconv(x, p{1}, p{2}, 'Stride', q.Stride, 'Padding', q.Padding, 'DilationFactor', q.DilationFactor);
            case '2-D Max Pooling', x = maxpool(x, q.PoolSize, 'Stride', q.Stride, 'Padding', q.Padding); case '2-D Average Pooling', x = avgpool(x, q.PoolSize, 'Stride', q.Stride, 'Padding', q.Padding); case '2-D Global Average Pooling', x = avgpool(x, 'global'); case '2-D Global Max Pooling', x = maxpool(x, 'global');
            case 'ReLU', x = relu(x); case 'Leaky ReLU', x = leakyrelu(x, q.Scale); case 'ELU', x = elu(x, q.Scale); case 'GELU', x = gelu(x); case 'Tanh', x = tanh(x); case 'Sigmoid', x = sigmoid(x); case 'Softplus', x = softplus(x); case 'Softmax', x = softmax(x); case 'Function', x = netfun_(q, x);
            case 'Flatten', f = dims(x); if numel(f) == 4, s = size(x); s(end + 1:4) = 1; x = dlarray(reshape(x, prod(s(1:3)), s(4)), 'CB'); end
            case 'Dropout', if training && q.Probability > 0, x = x .* ((rand(size(x)) >= q.Probability) / (1 - q.Probability)); end
            case 'Batch Normalization', if training, [x, m, v] = batchnorm(x, p{1}, p{2}, 'Epsilon', q.Epsilon); s = state{k}; d = q.MeanDecay; state{k} = {(1 - d) * s{1} + d * extractdata(m), (1 - d) * s{2} + d * extractdata(v)}; else, s = state{k}; x = batchnorm(x, p{1}, p{2}, s{1}, s{2}, 'Epsilon', q.Epsilon); end
            case 'Layer Normalization', x = layernorm(x, p{1}, p{2});
            case 'LSTM', if strcmpi(q.OutputMode, 'last'), [~, x] = lstm(x, 0, 0, p{1}, p{2}, p{3}); else, x = lstm(x, 0, 0, p{1}, p{2}, p{3}); end
        end
    end
end

% --- data ---
function x = netdata_(l, x)
    % Rows of features, images along the fourth dimension or cells of sequences as a dlarray
    if istable(x), x = table2array(x); end, switch l(1).Type
        case 'Feature Input', if ~isnumeric(x) || size(x, 2) ~= l(1).InputSize, error('nnet_cnn:data:size', 'The features must be a matrix with %d columns.', l(1).InputSize); end, x = dlarray(double(x).', 'CB');
        case 'Image Input', s = size(x, 1:4); if ~isnumeric(x) || ~isequal(s(1:3), l(1).InputSize), error('nnet_cnn:data:size', 'The images must have the size %s.', mat2str(l(1).InputSize)); end, x = dlarray(double(x), 'SSCB');
        otherwise, if ~iscell(x), x = {x}; end, n = l(1).InputSize; T = max(cellfun(@(q) size(q, 2), x)); y = zeros(n, numel(x), T); for k = 1:numel(x), q = double(x{k}); if size(q, 1) ~= n, error('nnet_cnn:data:size', 'Each sequence must have %d rows, one for each feature.', n); end, y(:, k, 1:size(q, 2)) = reshape(q, n, 1, []); end, x = dlarray(y, 'CBT'); end
end
function y = netout_(y), f = dims(y); y = extractdata(y); if strcmp(f, 'CB'), y = y.'; elseif strcmp(f, 'SSCB') && size(y, 1) * size(y, 2) == 1, y = reshape(y, size(y, 3), []).'; elseif strcmp(f, 'CBT'), y = arrayfun(@(k) reshape(y(:, k, :), size(y, 1), []), (1:size(y, 2)).', 'UniformOutput', false); end, end
function y = netrun_(l, V, at, state, x, a)
    n = 128; for k = 1:2:numel(a) - 1, if strcmpi(a{k}, 'MiniBatchSize'), n = a{k + 1}; end, end, N = netobs_(l, x); y = []; for k = 1:n:N, q = netforward_(l, V, at, state, netinput_(l, netdata_(l, netpick_(l, x, k:min(N, k + n - 1)))), false); q = netout_(q); if ndims(q) > 2, y = cat(4, y, q); else, y = [y; q]; end, end, if iscell(y) && ~iscell(x), y = y{1}; end
end
function n = netobs_(l, x), if strcmp(l(1).Type, 'Image Input'), n = size(x, 4); elseif strcmp(l(1).Type, 'Sequence Input'), n = 1; if iscell(x), n = numel(x); end, else, n = size(x, 1); end, end
function x = netpick_(l, x, i), if strcmp(l(1).Type, 'Image Input'), x = x(:, :, :, i); elseif strcmp(l(1).Type, 'Sequence Input'), if iscell(x), x = x(i); end, else, x = x(i, :); end, end
function y = minibatchpredict(n, x, varargin), if ~isa(n, 'dlnetwork'), error('deep:minibatchpredict:network', 'The first argument must be a dlnetwork.'); end, y = netrun_(n.Layers, n.Vals, n.Where, n.State, x, varargin); end
function r = testnet(n, x, t, metric)
    y = minibatchpredict(n, x); if ~iscell(metric), metric = cellstr(metric); end, r = zeros(1, numel(metric)); for k = 1:numel(metric), switch lower(metric{k}), case 'accuracy', if iscategorical(t), [~, i] = max(y, [], 2); r(k) = 100 * mean(i == double(t(:))); else, [~, i] = max(y, [], 2); [~, j] = max(t, [], 2); r(k) = 100 * mean(i == j); end, case 'rmse', r(k) = sqrt(mean((y(:) - t(:)) .^ 2)); case {'mse', 'l2loss'}, r(k) = mean((y(:) - t(:)) .^ 2); otherwise, error('deep:testnet:metric', 'Unknown metric ''%s''.', metric{k}); end, end
end

% --- training ---
function o = trainingOptions(solver, varargin)
    i = find(strcmpi(solver, {'sgdm', 'adam', 'rmsprop'})); if isempty(i), error('nnet_cnn:trainingOptions:solver', 'The solver must be ''sgdm'', ''adam'' or ''rmsprop''.'); end
    o = struct('Solver', lower(char(solver)), 'InitialLearnRate', [0.01 0.001 0.001](i), 'MaxEpochs', 30, 'MiniBatchSize', 128, 'Shuffle', 'once', 'L2Regularization', 1e-4, 'Momentum', 0.9, 'GradientDecayFactor', 0.9, 'SquaredGradientDecayFactor', [0.999 0.999 0.9](i), 'Epsilon', 1e-8, 'GradientThreshold', Inf, 'GradientThresholdMethod', 'l2norm', 'LearnRateSchedule', 'none', 'LearnRateDropFactor', 0.1, 'LearnRateDropPeriod', 10, 'Verbose', true, 'VerboseFrequency', 50, 'ValidationData', [], 'ValidationFrequency', 50, 'ValidationPatience', Inf, 'Plots', 'none', 'Metrics', [], 'OutputFcn', [], 'ExecutionEnvironment', 'auto', 'SequenceLength', 'longest', 'SequencePaddingDirection', 'right', 'InputDataFormats', 'auto', 'OutputNetwork', 'auto', 'ResetInputNormalization', true); f = fieldnames(o);
    if mod(numel(varargin), 2), error('nnet_cnn:trainingOptions:pairs', 'Options must be given as pairs of names and values.'); end, for k = 1:2:numel(varargin), j = find(strcmpi(varargin{k}, f)); if isempty(j), error('nnet_cnn:trainingOptions:option', 'The option ''%s'' is not supported.', char(varargin{k})); end, v = varargin{k + 1}; if isstring(v) && isscalar(v), v = char(v); end, o.(f{j}) = v; end
    if ~(o.InitialLearnRate > 0), error('nnet_cnn:trainingOptions:rate', 'InitialLearnRate must be positive.'); end, for n = {'MaxEpochs', 'MiniBatchSize', 'ValidationFrequency'}, v = o.(n{1}); if ~isscalar(v) || v < 1 || v ~= round(v), error('nnet_cnn:trainingOptions:count', '%s must be a positive whole number.', n{1}); end, end, if ~any(strcmpi(o.Shuffle, {'once', 'never', 'every-epoch'})), error('nnet_cnn:trainingOptions:shuffle', 'Shuffle must be ''once'', ''never'' or ''every-epoch''.'); end, if ~any(strcmpi(o.LearnRateSchedule, {'none', 'piecewise'})), error('nnet_cnn:trainingOptions:schedule', 'LearnRateSchedule must be ''none'' or ''piecewise''.'); end, if ~strcmpi(o.SequencePaddingDirection, 'right') || ~strcmpi(o.SequenceLength, 'longest'), error('nnet_cnn:trainingOptions:sequence', 'Sequences are always padded at the right to the longest one.'); end, if ~any(strcmpi(o.GradientThresholdMethod, {'l2norm', 'global-l2norm', 'absolute-value'})), error('nnet_cnn:trainingOptions:threshold', 'Unknown gradient threshold method.'); end
end
function [net, info] = trainNetwork(X, Y, l, o)
    if nargin == 3, o = l; l = Y; if ~istable(X), error('nnet_cnn:trainNetwork:data', 'Give the data, the responses, the layers and the options.'); end, Y = X{:, end}; X = table2array(X(:, 1:end - 1)); end, l = netcheck_(l); if ~isstruct(o) || ~isfield(o, 'Solver'), error('nnet_cnn:trainNetwork:options', 'The options must come from trainingOptions.'); end
    cls = strcmp(l(end).Type, 'Classification Output'); if ~cls && ~strcmp(l(end).Type, 'Regression Output'), error('nnet_cnn:trainNetwork:output', 'The last layer must be a classification or regression layer.'); end, if cls && ~strcmp(l(end - 1).Type, 'Softmax') && ~strcmp(l(end - 1).Type, 'Sigmoid'), error('nnet_cnn:trainNetwork:softmax', 'The layer before the classification layer must be a softmax layer.'); end
    if cls, if ~iscategorical(Y), error('nnet_cnn:trainNetwork:labels', 'The labels must be categorical.'); end, c = categories(Y); cats = categorical(c, c); T = onehotencode(Y(:), 2); else, cats = []; if iscell(Y), error('nnet_cnn:trainNetwork:responses', 'Responses for each time step are not supported.'); end, T = double(Y); end
    [l, V, at, state, info] = netfit_(X, T, l, o, @(y, t) netloss_(y, t, cls), cls, true); l(end).Classes = cats; net = SeriesNetwork(); net.Layers = netstore_(l, V, at, state); net.Vals = V; net.Where = at; net.State = state; net.Classes = cats;
end
function l = netstore_(l, V, at, state)
    % The parameters also show in the layers
    for k = 1:numel(l), p = cellfun(@extractdata, V(at == k), 'UniformOutput', false); switch l(k).Type, case {'Fully Connected', '2-D Convolution'}, l(k).Weights = p{1}; l(k).Bias = p{2}; case 'LSTM', l(k).Weights = p{1}; l(k).RecurrentWeights = p{2}; l(k).Bias = p{3}; case 'Batch Normalization', l(k).Offset = p{1}; l(k).Scale = p{2}; l(k).TrainedMean = state{k}{1}; l(k).TrainedVariance = state{k}{2}; case 'Layer Normalization', l(k).Offset = p{1}; l(k).Scale = p{2}; end, end
end
function f = netloss_(y, t, cls), if cls, f = crossentropy(y, t); else, f = mse(y, t); end, end
function [net, info] = trainnet(X, T, net, loss, o)
    if nargin < 5, error('MATLAB:minrhs', 'Give the data, the targets, the network, the loss and the options.'); end, if isa(net, 'dlnetwork'), l = net.Layers; V = net.Vals; if ~net.Initialized, V = {}; end, else, l = netcheck_(net); V = {}; end, if any(ismember({l.Type}, {'Classification Output', 'Regression Output'})), error('deep:trainnet:output', 'Leave out the output layer and give the loss instead.'); end
    if strcmp(l(1).Type, 'Sequence Input') && iscell(X), X = cellfun(@(q) q.', X, 'UniformOutput', false); end, cls = false; if isa(loss, 'function_handle'), f = loss; else, switch lower(char(loss)), case {'crossentropy', 'index-crossentropy'}, f = @(y, t) crossentropy(y, t); cls = true; case {'binary-crossentropy'}, f = @(y, t) crossentropy(y, t, 'TargetCategories', 'independent'); case {'mse', 'mean-squared-error', 'l2loss'}, f = @(y, t) mse(y, t) * (2 * size(t, 2) / numel(t)); case {'mae', 'mean-absolute-error', 'l1loss'}, f = @(y, t) l1loss(y, t) * (size(t, 2) / numel(t)); case 'huber', f = @(y, t) huber(y, t) * (size(t, 2) / numel(t)); otherwise, error('deep:trainnet:loss', 'Unknown loss ''%s''.', char(loss)); end, end
    if iscategorical(T), T = onehotencode(T(:), 2); end, if iscell(T), error('deep:trainnet:targets', 'Targets for each time step are not supported.'); end, [l, V, at, state, info] = netfit_(X, double(T), l, o, f, cls, false, V); net = dlnetwork(l, 'Initialize', false); [~, ~, ~, names] = netinit_(l); net.Vals = V; net.Where = at; net.Names = names; net.State = state; net.Initialized = true;
end
function [l, V, at, state, info] = netfit_(X, T, l, o, loss, cls, old, V0)
    N = netobs_(l, X); if size(T, 1) ~= N, error('nnet_cnn:train:count', 'There are %d observations but %d responses.', N, size(T, 1)); end, if N == 0, error('nnet_cnn:train:empty', 'There are no training data.'); end, if iscell(X), bad = any(cellfun(@(q) any(isnan(q(:))), X)); else, bad = any(isnan(X(:))); end, if bad || any(isnan(T(:))), error('nnet_cnn:train:nan', 'The training data contain missing values.'); end
    in = l(1); if ~strcmpi(in.Normalization, 'none') && isempty(in.Mean), x = extractdata(netdata_(l, X)); if strcmp(in.Type, 'Image Input'), d = 4; else, d = 2; end, m = mean(x, d); if ndims(x) == 3 && d == 2, m = mean(m, 3); end, switch lower(in.Normalization), case 'zerocenter', l(1).Mean = m; case 'zscore', l(1).Mean = m; if ndims(x) == 3 && d == 2, x = reshape(x, size(x, 1), []); end, s = std(x, 1, d); s(s == 0) = 1; l(1).StandardDeviation = s; case 'rescale-zero-one', if ndims(x) == 3 && d == 2, x = reshape(x, size(x, 1), []); end, a = min(x, [], d); s = max(x, [], d) - a; s(s == 0) = 1; l(1).Mean = a; l(1).StandardDeviation = s; otherwise, error('nnet_cnn:layer:normalization', 'Unknown normalization ''%s''.', in.Normalization); end, end
    [l, V, at, ~, state] = netinit_(l); if nargin > 7 && ~isempty(V0), V = V0; end, y = netforward_(l, V, at, state, netinput_(l, netdata_(l, netpick_(l, X, 1))), false); if numel(y) ~= size(T, 2), error('nnet_cnn:train:output', 'The network has %d outputs, but the responses have %d.', numel(y), size(T, 2)); end
    B = min(o.MiniBatchSize, N); per = floor(N / B); lr = o.InitialLearnRate; A = []; S = []; it = 0; L = []; M = []; R = []; VL = []; VM = []; order = 1:N; if ~strcmpi(o.Shuffle, 'never'), order = randperm(N); end, best = Inf; wait_ = 0; stop = false; t0 = tic; fac = zeros(1, numel(V)); for k = 1:numel(V), q = l(at(k)); j = sum(at(1:k) == at(k)); f = q.WeightLearnRateFactor; if j == sum(at == at(k)), f = q.BiasLearnRateFactor; end, fac(k) = f; decay(k) = ~any(strcmp(q.Type, {'Batch Normalization', 'Layer Normalization'})) && j < sum(at == at(k)); end
    if o.Verbose, fprintf('    Epoch   Iteration   Time (s)   %s   Learn rate\n', netpad_(cls)); end
    for ep = 1:o.MaxEpochs
        if strcmpi(o.Shuffle, 'every-epoch') && ep > 1, order = randperm(N); end, if strcmpi(o.LearnRateSchedule, 'piecewise') && ep > 1 && mod(ep - 1, o.LearnRateDropPeriod) == 0, lr = lr * o.LearnRateDropFactor; end
        for b = 1:per
            it = it + 1; i = order((b - 1) * B + (1:B)); t = T(i, :).'; [f, g, y, state] = dlfeval(@netgrad_, l, V, at, state, netinput_(l, netdata_(l, netpick_(l, X, i))), t, loss); f = extractdata(f); if ~isfinite(f), warning('nnet_cnn:train:diverged', 'The loss is no longer finite; training stops. Try a smaller learning rate.'); stop = true; end
            g = cellfun(@extractdata, g, 'UniformOutput', false); P = cellfun(@extractdata, V, 'UniformOutput', false); for k = find(decay), g{k} = g{k} + o.L2Regularization * P{k}; end, if isfinite(o.GradientThreshold), g = netclip_(g, o); end, if isempty(A), A = cellfun(@(q) 0 * q, g, 'UniformOutput', false); S = A; end
            if ~stop, for k = 1:numel(P), r = lr * fac(k); switch o.Solver, case 'sgdm', A{k} = o.Momentum * A{k} - r * g{k}; P{k} = P{k} + A{k}; case 'adam', b1 = o.GradientDecayFactor; b2 = o.SquaredGradientDecayFactor; A{k} = b1 * A{k} + (1 - b1) * g{k}; S{k} = b2 * S{k} + (1 - b2) * g{k} .^ 2; P{k} = P{k} - r * sqrt(1 - b2 ^ it) / (1 - b1 ^ it) * A{k} ./ (sqrt(S{k}) + o.Epsilon); otherwise, b2 = o.SquaredGradientDecayFactor; S{k} = b2 * S{k} + (1 - b2) * g{k} .^ 2; P{k} = P{k} - r * g{k} ./ (sqrt(S{k}) + o.Epsilon); end, V{k} = dlarray(P{k}); end, end
            L(it) = f; M(it) = netmetric_(extractdata(y), t, cls); R(it) = lr; VL(it) = NaN; VM(it) = NaN;
            if ~isempty(o.ValidationData) && (mod(it, o.ValidationFrequency) == 0 || it == 1 || (ep == o.MaxEpochs && b == per)), [VL(it), VM(it)] = netvalidate_(l, V, at, state, o.ValidationData, loss, cls, old); if VL(it) < best, best = VL(it); wait_ = 0; else, wait_ = wait_ + 1; if wait_ >= o.ValidationPatience, stop = true; end, end, end
            if o.Verbose && (mod(it, o.VerboseFrequency) == 0 || it == 1 || stop || (ep == o.MaxEpochs && b == per)), fprintf('%9d %11d %10.1f %10.4f %10.4f %12.2g\n', ep, it, toc(t0), f, M(it), lr); end, if ~isempty(o.OutputFcn), stop = stop || isequal(o.OutputFcn(struct('Epoch', ep, 'Iteration', it, 'TrainingLoss', f, 'LearnRate', lr, 'State', 'iteration')), true); end, if stop, break, end
        end, if stop, break, end
    end
    if old, info = struct('TrainingLoss', L, netname_(cls, 'Training'), M, 'ValidationLoss', VL, netname_(cls, 'Validation'), VM, 'BaseLearnRate', R); else, n = {'RMSE', 'Accuracy'}{1 + cls}; k = (1:it).'; v = ~isnan(VL(:)); info = struct('TrainingHistory', table(k, L(:), M(:), R(:), 'VariableNames', {'Iteration', 'Loss', n, 'LearnRate'}), 'ValidationHistory', table(k(v), VL(v).', VM(v).', 'VariableNames', {'Iteration', 'Loss', n}), 'NumIterations', it); end
    if strcmpi(o.Plots, 'training-progress'), figure; subplot(2, 1, 1); plot(M); ylabel({'RMSE', 'Accuracy (%)'}{1 + cls}); title('Training Progress'); subplot(2, 1, 2); plot(L); ylabel('Loss'); xlabel('Iteration'); end
end
function s = netpad_(cls), if cls, s = '     Loss   Accuracy'; else, s = '     Loss       RMSE'; end, end
function s = netname_(cls, a), if cls, s = [a 'Accuracy']; else, s = [a 'RMSE']; end, end
function [f, g, y, state] = netgrad_(l, V, at, state, x, t, loss), [y, state] = netforward_(l, V, at, state, x, true); y = netflat_(y); f = loss(y, t); g = dlgradient(f, V); end
function y = netflat_(y), if strcmp(dims(y), 'SSCB'), s = size(y); s(end + 1:4) = 1; y = dlarray(reshape(y, prod(s(1:3)), s(4)), 'CB'); elseif strcmp(dims(y), 'CBT'), error('nnet_cnn:train:sequence', 'Outputs for each time step are not supported in training; use OutputMode ''last''.'); end, end
function m = netmetric_(y, t, cls), if cls, [~, i] = max(y, [], 1); [~, j] = max(t, [], 1); m = 100 * mean(i == j); else, m = sqrt(mean((y(:) - t(:)) .^ 2)); end, end
function [f, m] = netvalidate_(l, V, at, state, d, loss, cls, old)
    if istable(d), d = {table2array(d(:, 1:end - 1)), d{:, end}}; end, if ~iscell(d) || numel(d) ~= 2, error('nnet_cnn:train:validation', 'The validation data must be {X, Y}.'); end, X = d{1}; T = d{2}; if ~old && iscell(X), X = cellfun(@(q) q.', X, 'UniformOutput', false); end, if iscategorical(T), T = onehotencode(T(:), 2); end, y = netflat_(netforward_(l, V, at, state, netinput_(l, netdata_(l, X)), false)); f = extractdata(loss(y, T.')); m = netmetric_(extractdata(y), T.', cls);
end
function g = netclip_(g, o), t = o.GradientThreshold; switch lower(o.GradientThresholdMethod), case 'l2norm', for k = 1:numel(g), n = norm(g{k}(:)); if n > t, g{k} = g{k} * (t / n); end, end, case 'global-l2norm', n = sqrt(sum(cellfun(@(q) sum(q(:) .^ 2), g))); if n > t, g = cellfun(@(q) q * (t / n), g, 'UniformOutput', false); end, otherwise, g = cellfun(@(q) max(min(q, t), -t), g, 'UniformOutput', false); end, end

% --- shallow networks ---
function n = feedforwardnet(h, f), if nargin < 1, h = 10; end, if nargin < 2, f = 'trainlm'; end, n = shallownew_(h, f, 'tansig', 'purelin', 'mse', 'Feed-Forward Neural Network'); end
function n = fitnet(varargin), n = feedforwardnet(varargin{:}); n.name = 'Function Fitting Neural Network'; end
function n = patternnet(h, f, p), if nargin < 1, h = 10; end, if nargin < 2, f = 'trainscg'; end, if nargin < 3, p = 'crossentropy'; end, n = shallownew_(h, f, 'tansig', 'softmax', p, 'Pattern Recognition Neural Network'); end
function n = shallownew_(h, f, a, b, p, name)
    h = netcount_(h(:).', 'The number of neurons'); n = network(); n.name = name; n.numLayers = numel(h) + 1; n.layers = arrayfun(@(k) struct('name', 'Hidden', 'size', k, 'transferFcn', a), h, 'UniformOutput', false); n.layers{end + 1} = struct('name', 'Output', 'size', 0, 'transferFcn', b); n.inputs = {struct('processFcns', {{'mapminmax'}}, 'size', 0)}; n.trainFcn = f; n.trainParam = shallowparam_(f); n.performFcn = p;
end
function p = shallowparam_(f)
    if ~any(strcmp(f, {'trainlm', 'trainscg', 'traingd', 'traingdm', 'traingdx', 'trainrp'})), error('nnet:train:function', 'The training function ''%s'' is not supported; use trainlm, trainscg, trainrp, traingd, traingdm or traingdx.', char(f)); end, p = struct('showWindow', false, 'showCommandLine', false, 'show', 25, 'epochs', 1000, 'time', Inf, 'goal', 0, 'min_grad', 1e-7, 'max_fail', 6, 'mu', 0.001, 'mu_dec', 0.1, 'mu_inc', 10, 'mu_max', 1e10, 'lr', 0.01, 'mc', 0.9, 'lr_inc', 1.05, 'lr_dec', 0.7, 'max_perf_inc', 1.04, 'delta0', 0.07, 'delt_inc', 1.2, 'delt_dec', 0.5, 'deltamax', 50); if strcmp(f, 'trainscg'), p.min_grad = 1e-6; elseif strncmp(f, 'traing', 6) || strcmp(f, 'trainrp'), p.min_grad = 1e-5; end
end
function n = shallowconfigure_(n, x, t)
    if size(x, 2) ~= size(t, 2), error('nnet:train:samples', 'The inputs and the targets must have the same number of columns.'); end, if any(~isfinite([x(:); t(:)])), error('nnet:train:finite', 'The data must be finite.'); end, [~, n.inputSettings] = mapminmax(x); if strcmp(n.layers{end}.transferFcn, 'softmax'), n.outputSettings = []; else, [~, n.outputSettings] = mapminmax(t); end, n.layers{end}.size = size(t, 1); n.inputs{1}.size = size(x, 1); n = shallowinit_(n);
end
function n = shallowinit_(n)
    % Nguyen and Widrow's spread for the hidden layers
    m = n.inputs{1}.size; if m == 0, error('nnet:init:size', 'The sizes are not known yet; use configure or train.'); end, for k = 1:n.numLayers, s = n.layers{k}.size; if k < n.numLayers, w = 2 * rand(s, m) - 1; w = 0.7 * s ^ (1 / m) * w ./ sqrt(sum(w .^ 2, 2)); v = 0; if s > 1, v = linspace(-1, 1, s).'; end, v = 0.7 * s ^ (1 / m) * v .* sign(w(:, 1)); else, w = 2 * rand(s, m) - 1; v = 2 * rand(s, 1) - 1; if strcmp(n.layers{k}.transferFcn, 'softmax'), w = 0 * w; v = 0 * v; end, end, if k == 1, n.IW{1} = w; else, n.LW{k, k - 1} = w; end, n.b{k} = v; m = s; end
end
function y = shallowsim_(n, x), if size(x, 1) ~= n.inputs{1}.size, error('nnet:sim:size', 'The inputs must have %d rows.', n.inputs{1}.size); end, y = mapminmax('apply', x, n.inputSettings); [W, b, f] = shallowparts_(n); a = shallowforward_(W, b, f, y); y = a{end}; if ~isempty(n.outputSettings), y = mapminmax('reverse', y, n.outputSettings); end, end
function [W, b, f] = shallowparts_(n), W = [n.IW(1), arrayfun(@(k) n.LW{k, k - 1}, 2:n.numLayers, 'UniformOutput', false)]; b = n.b; f = cellfun(@(l) l.transferFcn, n.layers, 'UniformOutput', false); end
function a = shallowforward_(W, b, f, x), a = {x}; for k = 1:numel(W), a{k + 1} = feval(f{k}, W{k} * a{k} + b{k}); end, end
function y = tansig(x), y = tanh(x); end
function y = logsig(x), y = 1 ./ (1 + exp(-x)); end
function y = purelin(x), y = x; end
function y = poslin(x), y = max(x, 0); end
function y = radbas(x), y = exp(-x .^ 2); end
function y = softmax(x), y = exp(x - max(x, [], 1)); y = y ./ sum(y, 1); end
function d = shallowslope_(f, a), switch f, case 'tansig', d = 1 - a .^ 2; case 'logsig', d = a .* (1 - a); case 'purelin', d = ones(size(a)); case 'poslin', d = double(a > 0); otherwise, error('nnet:train:transfer', 'The transfer function ''%s'' cannot be trained.', f); end, end
function p = shallowperf_(f, t, y), if ~isequal(size(t), size(y)), error('nnet:perform:size', 'The targets and the outputs must have the same size.'); end, switch f, case 'mse', p = mean((t(:) - y(:)) .^ 2); case 'sse', p = sum((t(:) - y(:)) .^ 2); case 'mae', p = mean(abs(t(:) - y(:))); case 'crossentropy', p = -mean(t(:) .* log(max(y(:), realmin)) + (size(t, 1) == 1) * (1 - t(:)) .* log(max(1 - y(:), realmin))); otherwise, error('nnet:perform:function', 'Unknown performance function ''%s''.', f); end, end
function [n, tr] = shallowtrain_(n, x, t)
    if isempty(n.b) || n.inputs{1}.size ~= size(x, 1) || n.layers{end}.size ~= size(t, 1), n = shallowconfigure_(n, x, t); end, if size(x, 2) ~= size(t, 2), error('nnet:train:samples', 'The inputs and the targets must have the same number of columns.'); end, Q = size(x, 2); d = n.divideParam; switch n.divideFcn, case 'dividerand', p = randperm(Q); case {'dividetrain', ''}, p = 1:Q; d = struct('trainRatio', 1, 'valRatio', 0, 'testRatio', 0); case 'divideblock', p = 1:Q; case 'divideind', p = []; otherwise, error('nnet:train:divide', 'The function ''%s'' is not supported.', n.divideFcn); end
    if strcmp(n.divideFcn, 'divideind'), tri = d.trainInd; vi = d.valInd; ti = d.testInd; else, s = d.trainRatio + d.valRatio + d.testRatio; nv = round(Q * d.valRatio / s); nt = round(Q * d.testRatio / s); tri = sort(p(1:Q - nv - nt)); vi = sort(p(Q - nv - nt + 1:Q - nt)); ti = sort(p(Q - nt + 1:Q)); end, if isempty(tri), error('nnet:train:samples', 'There are no samples for training.'); end
    q = n.trainParam; X = mapminmax('apply', x, n.inputSettings); T = t; if ~isempty(n.outputSettings), T = mapminmax('apply', t, n.outputSettings); end, [~, ~, f] = shallowparts_(n); if strcmp(n.trainFcn, 'trainlm') && ~strcmp(n.performFcn, 'mse'), error('nnet:train:performance', 'trainlm needs the performance function mse.'); end, if ~any(strcmp(n.performFcn, {'mse', 'crossentropy'})), error('nnet:train:performance', 'Training supports the performance functions mse and crossentropy.'); end
    sm = strcmp(f{end}, 'softmax'); ce = strcmp(n.performFcn, 'crossentropy'); if sm && ~ce && strcmp(n.trainFcn, 'trainlm'), error('nnet:train:performance', 'trainlm cannot train a softmax layer.'); end, w = getwb(n); perf = @(w, i) shallowvalue_(n, w, X(:, i), T(:, i)); P = perf(w, tri); vp = NaN; if ~isempty(vi), vp = perf(w, vi); end, best = vp; wb = w; be = 0; fail = 0; H = [P, vp, 0]; mu = q.mu; why = 'Maximum epoch reached.'; e = 0; st = []; t0 = tic; lr = q.lr; dw = 0 * w;
    while e < q.epochs
        [g, J, r] = shallowgrad_(n, w, X(:, tri), T(:, tri), strcmp(n.trainFcn, 'trainlm')); H(end, 3) = norm(g); if norm(g) < q.min_grad, why = 'Minimum gradient reached.'; break, end, if P <= q.goal, why = 'Performance goal met.'; break, end, if toc(t0) > q.time, why = 'Maximum time elapsed.'; break, end, e = e + 1;
        switch n.trainFcn
            case 'trainlm', A = J.' * J; c = J.' * r; ok = false; while mu <= q.mu_max, w1 = w - (A + mu * eye(numel(w))) \ c; P1 = perf(w1, tri); if P1 < P, ok = true; mu = max(mu * q.mu_dec, 1e-20); break, end, mu = mu * q.mu_inc; end, if ~ok, why = 'Maximum MU reached.'; e = e - 1; break, end, w = w1; P = P1;
            case 'trainscg'
                % Moller's scaled conjugate gradients
                if isempty(st), st = struct('p', -g, 'r', -g, 'lam', 5e-7, 'bar', 0, 'good', true, 'd', 0, 'k', 0); end, st.k = st.k + 1; pp = st.p.' * st.p; if st.good, s = 5e-5 / sqrt(pp); st.d = st.p.' * (shallowgrad_(n, w + s * st.p, X(:, tri), T(:, tri), false) - g) / s; end, st.d = st.d + (st.lam - st.bar) * pp; if st.d <= 0, st.bar = 2 * (st.lam - st.d / pp); st.d = -st.d + st.lam * pp; st.lam = st.bar; end, m = st.p.' * st.r; a = m / st.d; P1 = perf(w + a * st.p, tri); D = 2 * st.d * (P - P1) / m ^ 2;
                if D >= 0, w = w + a * st.p; P = P1; r1 = -shallowgrad_(n, w, X(:, tri), T(:, tri), false); st.bar = 0; st.good = true; if mod(st.k, numel(w)) == 0, st.p = r1; else, st.p = r1 + (r1.' * r1 - r1.' * st.r) / m * st.p; end, st.r = r1; if D >= 0.75, st.lam = st.lam / 4; end, if st.p.' * st.r <= 0, st.p = st.r; end, else, st.bar = st.lam; st.good = false; end, if D < 0.25, st.lam = st.lam + st.d * (1 - D) / pp; end, if st.lam > 1e60, why = 'Minimum step size reached.'; break, end
            case 'trainrp', if isempty(st), st = struct('d', q.delta0 * ones(size(w)), 'g', 0 * g, 's', 0 * g); end, k = g .* st.g; st.d(k > 0) = min(st.d(k > 0) * q.delt_inc, q.deltamax); st.d(k < 0) = max(st.d(k < 0) * q.delt_dec, 1e-12); g(k < 0) = 0; w = w - sign(g) .* st.d; st.g = g; P = perf(w, tri);
            otherwise, c = 0; if ~strcmp(n.trainFcn, 'traingd'), c = q.mc; end, dw = c * dw - lr * (1 - c) * g; w1 = w + dw; P1 = perf(w1, tri); if strcmp(n.trainFcn, 'traingdx'), if P1 > P * q.max_perf_inc, lr = lr * q.lr_dec; dw = 0 * dw; w1 = w; P1 = P; elseif P1 < P, lr = lr * q.lr_inc; end, end, w = w1; P = P1;
        end
        if ~isfinite(P), error('nnet:train:diverged', 'The training diverged; use a smaller learning rate.'); end, if ~isempty(vi), vp = perf(w, vi); if vp < best, best = vp; wb = w; be = e; fail = 0; elseif vp > best, fail = fail + 1; end, else, wb = w; be = e; end, H(end + 1, :) = [P, vp, 0]; if fail >= q.max_fail, why = 'Validation stop.'; break, end
    end
    if isempty(vi), wb = w; be = size(H, 1) - 1; end, n = setwb(n, wb); tr = struct('trainFcn', n.trainFcn, 'performFcn', n.performFcn, 'trainInd', tri, 'valInd', vi, 'testInd', ti, 'stop', why, 'num_epochs', size(H, 1) - 1, 'best_epoch', be, 'epoch', 0:size(H, 1) - 1, 'perf', H(:, 1).', 'vperf', H(:, 2).', 'gradient', H(:, 3).'); g = @(i) shallowtail_(n, x, t, i); tr.best_perf = g(tri); tr.best_vperf = g(vi); tr.best_tperf = g(ti); if q.showCommandLine, fprintf('%s %d epochs, performance %g\n', why, tr.num_epochs, tr.best_perf); end
end
function p = shallowtail_(n, x, t, i), p = NaN; if ~isempty(i), p = shallowperf_(n.performFcn, t(:, i), shallowsim_(n, x(:, i))); end, end
function p = shallowvalue_(n, w, x, t), n = setwb(n, w); [W, b, f] = shallowparts_(n); a = shallowforward_(W, b, f, x); p = shallowperf_(n.performFcn, t, a{end}) + n.performParam.regularization * mean(w .^ 2); end
function [g, J, r] = shallowgrad_(n, w, x, t, lm)
    % The gradient of the performance, and for trainlm the Jacobian of the errors
    n = setwb(n, w); [W, b, f] = shallowparts_(n); a = shallowforward_(W, b, f, x); y = a{end}; K = numel(W); [R, Q] = size(y); N = R * Q; J = []; r = []; reg = n.performParam.regularization;
    if lm
        r = (y(:) - t(:)); J = zeros(N, numel(w)); for o = 1:R, D = zeros(R, Q); D(o, :) = 1; D = D .* shallowslope_(f{K}, y); at = numel(w); rows = o:R:N; for k = K:-1:1, s = size(W{k}, 1); m = size(W{k}, 2); c = repelem(a{k}, s, 1) .* repmat(D, m, 1); J(rows, at - s * m + 1:at) = c.'; J(rows, at - s * m - s + 1:at - s * m) = D.'; at = at - s * m - s; if k > 1, D = W{k}.' * D .* shallowslope_(f{k - 1}, a{k}); end, end, end
        if reg, J = [J; sqrt(reg * N / numel(w)) * eye(numel(w))]; r = [r; sqrt(reg * N / numel(w)) * w]; end, g = 2 * (J.' * r) / N; return
    end
    ce = strcmp(n.performFcn, 'crossentropy'); if strcmp(f{K}, 'softmax'), if ce, d = -t ./ max(y, realmin) / N; if R == 1, d = d + (1 - t) ./ max(1 - y, realmin) / N; end, else, d = 2 * (y - t) / N; end, D = y .* (d - sum(d .* y, 1)); else, if ce, d = -t ./ max(y, realmin) / N; if R == 1, d = d + (1 - t) ./ max(1 - y, realmin) / N; end, else, d = 2 * (y - t) / N; end, D = d .* shallowslope_(f{K}, y); end
    g = []; for k = K:-1:1, q = D * a{k}.'; g = [sum(D, 2); q(:); g]; if k > 1, D = W{k}.' * D .* shallowslope_(f{k - 1}, a{k}); end, end, g = g + 2 * reg * w / numel(w);
end
function [y, s] = mapminmax(x, varargin)
    if ischar(x) || isstring(x), s = varargin{2}; v = varargin{1}; switch char(x), case 'apply', y = (v - s.xmin) .* s.gain + s.ymin; case 'reverse', y = (v - s.ymin) ./ s.gain + s.xmin; otherwise, error('nnet:mapminmax:mode', 'Unknown mode ''%s''.', char(x)); end, return, end, lo = -1; hi = 1; if numel(varargin) > 1, lo = varargin{1}; hi = varargin{2}; end, a = min(x, [], 2); b = max(x, [], 2); g = (hi - lo) ./ (b - a); g(b == a) = 1; s = struct('name', 'mapminmax', 'xrows', size(x, 1), 'xmin', a, 'xmax', b, 'xrange', b - a, 'ymin', lo, 'ymax', hi, 'gain', g); y = (x - a) .* g + lo;
end
function [y, s] = mapstd(x, varargin), if ischar(x) || isstring(x), s = varargin{2}; v = varargin{1}; if strcmp(x, 'apply'), y = (v - s.xmean) ./ s.xstd; else, y = v .* s.xstd + s.xmean; end, return, end, d = std(x, 0, 2); d(d == 0) = 1; s = struct('name', 'mapstd', 'xmean', mean(x, 2), 'xstd', d); y = (x - s.xmean) ./ s.xstd; end
function y = ind2vec(i, n), i = double(i(:)).'; if nargin < 2, n = max(i); end, if any(i < 1 | i ~= round(i) | i > n), error('nnet:ind2vec:index', 'The indices must be whole numbers from 1 to %d.', n); end, y = sparse(i, 1:numel(i), 1, n, numel(i)); end
function [i, n] = vec2ind(v), v = full(v); n = size(v, 1); [~, i] = max(v, [], 1); end
