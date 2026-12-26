classdef SymbolSynchronizer < matlab.System
    % Timing recovery: a piecewise parabolic interpolator, an error detector and a loop with a modulo-1 counter.
    properties, TimingErrorDetector = 'Zero-Crossing (decision-directed)'; Modulation = 'PAM/PSK/QAM'; SamplesPerSymbol = 2; DampingFactor = 1; NormalizedLoopBandwidth = 0.01; DetectorGain = 2.7; end
    properties (Access = private), S_ = []; end
    methods
        function o = SymbolSynchronizer(varargin), setProperties(o, nargin, varargin{:}); end
    end
    methods (Access = protected)
        function setupImpl(o, varargin), n = o.SamplesPerSymbol; if n < 2 || n ~= round(n), error('comm:SymbolSynchronizer:samples', 'SamplesPerSymbol must be a whole number of at least 2.'); end, if isempty(commted_(o.TimingErrorDetector)), error('comm:SymbolSynchronizer:detector', 'Unknown timing error detector ''%s''.', char(o.TimingErrorDetector)); end, end
        function resetImpl(o), n = o.SamplesPerSymbol; o.S_ = struct('x', zeros(1, 4), 'mu', 0, 'cnt', 0, 'v', 0, 'strobe', false, 'h', zeros(1, n), 'since', n); end
        function [y, err] = stepImpl(o, x)
            if ~iscolumn(x), error('comm:SymbolSynchronizer:input', 'The signal must be a column.'); end, n = o.SamplesPerSymbol; t = o.NormalizedLoopBandwidth / n / (o.DampingFactor + 1 / (4 * o.DampingFactor)); d = (1 + 2 * o.DampingFactor * t + t ^ 2) * o.DetectorGain; k1 = -4 * o.DampingFactor * t / d; k2 = -4 * t ^ 2 / d; kind = commted_(o.TimingErrorDetector); s = o.S_; b = s.x; mu = s.mu; c = s.cnt; v = s.v; strobe = s.strobe; h = s.h; m = numel(x); y = complex(zeros(m, 1)); err = zeros(m, 1); at = 0; half = n / 2; since = s.since;
            for k = 1:m
                b = [x(k), b(1:3)]; f2 = 0.5 * (b(1) - b(2) - b(3) + b(4)); f1 = 0.5 * (-b(1) + 3 * b(2) - b(3) - b(4)); z = (f2 * mu + f1) * mu + b(3); e = 0; since = since + 1;
                % h holds the interpolated samples before this one, newest first
                if strobe && since >= half
                    if mod(n, 2), mid = (h(floor(half)) + h(ceil(half))) / 2; else, mid = h(half); end, old = h(n);
                    switch kind, case 1, e = real(mid) * (sign(real(old)) - sign(real(z))) + imag(mid) * (sign(imag(old)) - sign(imag(z))); case 2, e = real(mid) * (real(old) - real(z)) + imag(mid) * (imag(old) - imag(z)); case 3, e = real(z) * sign(real(old)) - real(old) * sign(real(z)) + imag(z) * sign(imag(old)) - imag(old) * sign(imag(z)); end
                    at = at + 1; y(at) = z; since = 0;
                end
                err(k) = e; h = [z, h(1:n - 1)]; v = v + k2 * e; w = 1 / n + k1 * e + v; w = min(max(w, 0.5 / n), 1.5 / n); strobe = c < w; if strobe, mu = c / w; end, c = mod(c - w, 1);
            end
            y = y(1:at); if isreal(x), y = real(y); end, o.S_ = struct('x', b, 'mu', mu, 'cnt', c, 'v', v, 'strobe', strobe, 'h', h, 'since', since);
        end
    end
end
function k = commted_(n), k = find(strncmpi(n, {'Zero-Crossing', 'Gardner', 'Mueller-Muller'}, 7)); end
