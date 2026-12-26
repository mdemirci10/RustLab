classdef RayleighChannel < matlab.System
    % Paths with delays and gains that fade like a sum of many waves (Jakes' spectrum).
    properties, SampleRate = 1; PathDelays = 0; AveragePathGains = 0; NormalizePathGains = true; MaximumDopplerShift = 0.001; RandomStream = 'Global stream'; Seed = 73; PathGainsOutputPort = false; ChannelFiltering = true; end
    properties (Access = protected), S_ = []; end
    methods
        function o = RayleighChannel(varargin), setProperties(o, nargin, varargin{:}); end
        function s = info(o), d = o.PathDelays(:).' * o.SampleRate; s = struct('ChannelFilterDelay', 7 * any(abs(d - round(d)) > 1e-9), 'ChannelFilterCoefficients', fadetaps_(d)); end
    end
    methods (Access = protected)
        function k = kfactor_(o), k = 0; end
        function setupImpl(o, varargin), d = o.PathDelays(:); if any(d < 0) || numel(d) ~= numel(o.AveragePathGains), error('comm:channel:paths', 'PathDelays must not be negative, and AveragePathGains needs a gain for each path.'); end, if o.MaximumDopplerShift < 0 || o.MaximumDopplerShift > o.SampleRate / 10, error('comm:channel:doppler', 'MaximumDopplerShift must be from 0 to a tenth of the sample rate.'); end, if ~o.ChannelFiltering, error('comm:channel:filtering', 'ChannelFiltering = false is not supported.'); end, end
        function resetImpl(o), old = []; if ~strcmpi(o.RandomStream, 'Global stream'), old = rng; rng(o.Seed); end, n = numel(o.PathDelays); o.S_ = struct('t', 0, 'a', (2 * pi * (1:48).' + 2 * pi * rand(1, n)) / 48, 'p', 2 * pi * rand(48, n), 'z', []); if ~isempty(old), rng(old); end, end
        function [y, g] = stepImpl(o, x)
            if ~iscolumn(x), error('comm:channel:input', 'The signal must be a column.'); end, s = o.S_; m = numel(x); t = (s.t + (0:m - 1).') / o.SampleRate; n = numel(o.PathDelays); a = 10 .^ (o.AveragePathGains(:).' / 20); if o.NormalizePathGains, a = a / norm(a); end, K = kfactor_(o); K(end+1:n) = 0; g = complex(zeros(m, n)); w = 2 * pi * o.MaximumDopplerShift;
            for k = 1:n, f = w * cos(s.a(:, k)).'; p = s.p(:, k).'; if w == 0, q = repmat(sum(exp(1i * p)), m, 1); else, q = zeros(m, 1); for i = 1:4096:m, j = i:min(m, i + 4095); q(j) = sum(exp(1i * (t(j) * f + p)), 2); end, end, g(:, k) = a(k) * (q / sqrt(48 * (1 + K(k))) + sqrt(K(k) / (1 + K(k)))); end
            h = fadetaps_(o.PathDelays(:).' * o.SampleRate); L = size(h, 2) - 1; if isempty(s.z), s.z = zeros(L, 1); end, u = [s.z; x]; y = complex(zeros(m, 1)); for k = 1:n, q = filter(h(k, :), 1, u); y = y + g(:, k) .* q(L + 1:end); end, s.z = u(end - L + 1:end); s.t = s.t + m; o.S_ = s;
        end
    end
end
function h = fadetaps_(d)
    % A filter for each path; delays between samples use a windowed sinc and 7 samples more
    r = round(d); if all(abs(d - r) < 1e-9), h = zeros(numel(d), max(r) + 1); for k = 1:numel(d), h(k, r(k) + 1) = 1; end, return, end, L = ceil(max(d)) + 15; h = zeros(numel(d), L); for k = 1:numel(d), t = (0:L - 1) - 7 - d(k); w = 0.5 + 0.5 * cos(pi * t / 8); w(abs(t) >= 8) = 0; h(k, :) = sinc(t) .* w; end
end
