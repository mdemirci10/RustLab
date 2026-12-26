classdef CarrierSynchronizer < matlab.System
    % A phase-locked loop of second order that removes offsets of the carrier.
    properties, Modulation = 'QAM'; ModulationPhaseOffset = 'Auto'; CustomPhaseOffset = 0; SamplesPerSymbol = 2; DampingFactor = 0.707; NormalizedLoopBandwidth = 0.01; end
    properties (Access = private), S_ = [0 0 0]; end
    methods
        function o = CarrierSynchronizer(varargin), setProperties(o, nargin, varargin{:}); end
    end
    methods (Access = protected)
        function setupImpl(o, varargin), if ~any(strcmpi(o.Modulation, {'QAM', 'QPSK', 'OQPSK', 'BPSK', 'PAM', '8PSK'})), error('comm:CarrierSynchronizer:modulation', 'The modulation must be QAM, QPSK, BPSK, PAM or 8PSK.'); end, if strcmpi(o.Modulation, 'OQPSK'), error('comm:CarrierSynchronizer:modulation', 'OQPSK is not supported.'); end, end
        function resetImpl(o), o.S_ = [0 0 0]; end
        function [y, est] = stepImpl(o, x)
            if ~iscolumn(x), error('comm:CarrierSynchronizer:input', 'The signal must be a column.'); end, z = o.DampingFactor; t = o.NormalizedLoopBandwidth / (z + 1 / (4 * z)); d = 1 + 2 * z * t + t ^ 2; kind = find(strcmpi(o.Modulation, {'BPSK', 'PAM', '8PSK'})); if isempty(kind), kind = 0; end, kp = 2; if kind == 1 || kind == 2 || kind == 3, kp = 1; end, k0 = o.SamplesPerSymbol; gp = 4 * z * t / d / (kp * k0); gi = 4 * t ^ 2 / d / (kp * k0);
            turn = 0; if strcmpi(o.ModulationPhaseOffset, 'Custom'), turn = o.CustomPhaseOffset; if kind == 0, turn = turn - pi / 4; end, end, r = exp(-1i * turn); s = o.S_; ph = s(1); v = s(2); m = numel(x); y = complex(zeros(m, 1)); est = zeros(m, 1);
            for k = 1:m
                q = x(k) * exp(-1i * ph); y(k) = q; est(k) = ph; q = q * r; a = real(q); b = imag(q); switch kind, case 0, e = sign(a) * b - sign(b) * a; case {1, 2}, e = sign(a) * b; case 3, c = sqrt(2) - 1; if abs(a) >= abs(b), e = sign(a) * b - c * sign(b) * a; else, e = c * sign(a) * b - sign(b) * a; end, end, v = v + gi * e * k0; ph = ph + (gp * e * k0 + v);
            end
            o.S_ = [ph, v, 0];
        end
    end
end
