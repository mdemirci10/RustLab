classdef ForegroundDetector < matlab.System
    % Every pixel is a mixture of Gaussians that learns the background.
    properties, NumTrainingFrames = 150; LearningRate = 0.005; MinimumBackgroundRatio = 0.7; NumGaussians = 5; InitialVariance = 'Auto'; end
    properties (Access = private), N_ = 0; W_; M_; V_; end
    methods
        function o = ForegroundDetector(varargin), setProperties(o, nargin, varargin{:}); end
    end
    methods (Access = protected)
        function setupImpl(o, varargin), o.N_ = 0; end
        function resetImpl(o), o.N_ = 0; end
        function f = stepImpl(o, I, r)
            c = size(I, 3); s = [size(I, 1), size(I, 2)]; x = reshape(imunit_(I), [], 1, c); n = size(x, 1); K = o.NumGaussians; v0 = o.InitialVariance; if ~isnumeric(v0), v0 = (30 / 255)^2; elseif ~isfloat(I), v0 = v0 / 255^2; end
            if o.N_ == 0, o.W_ = zeros(n, K); o.M_ = zeros(n, K, c); o.V_ = v0 * ones(n, K); end, o.N_ = o.N_ + 1; if nargin < 3, r = o.LearningRate; if o.N_ <= o.NumTrainingFrames, r = max(1 / o.N_, r); end, end
            if size(o.W_, 1) ~= n || size(o.M_, 3) ~= c, error('vision:ForegroundDetector:size', 'The size of the frames must not change.'); end
            d = sum((x - o.M_).^2, 3); near = d < 6.25 * o.V_ & o.W_ > 0; [~, order] = sort(o.W_ ./ sqrt(o.V_), 2, 'descend'); i = (1:n).'; at = i + n * (order - 1); q = near(at); [hit, first] = max(q, [], 2); hit = hit > 0; k = order(i + n * (first - 1));
            w = o.W_(at); before = cumsum(w, 2) - w; b = before(i + n * (first - 1)) < o.MinimumBackgroundRatio * max(sum(w, 2), eps); f = ~(hit & b); if o.N_ == 1, f(:) = false; end
            m = i + n * (k - 1); h = zeros(n, K); h(m(hit)) = 1; o.W_ = (1 - r) * o.W_ + r * h; g = r ./ max(o.W_(m), r); for p = 0:c-1, M = o.M_(m + p * n * K); y = x(i + p * n); M(hit) = M(hit) + g(hit) .* (y(hit) - M(hit)); o.M_(m + p * n * K) = M; end
            V = o.V_(m); D = d(m) / c; V(hit) = max(V(hit) + g(hit) .* (D(hit) - V(hit)), (4 / 255)^2); o.V_(m) = V; [~, l] = min(o.W_, [], 2); l = i(~hit) + n * (l(~hit) - 1); o.W_(l) = r; o.V_(l) = v0; for p = 0:c-1, y = x(i + p * n); o.M_(l + p * n * K) = y(~hit); end
            o.W_ = o.W_ ./ sum(o.W_, 2); f = reshape(f, s);
        end
    end
end
