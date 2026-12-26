classdef AWGNChannel < matlab.System
    properties, NoiseMethod = 'Signal to noise ratio (Eb/No)'; EbNo = 10; EsNo = 10; SNR = 10; BitsPerSymbol = 1; SignalPower = 1; SamplesPerSymbol = 1; Variance = 1; end
    methods
        function o = AWGNChannel(varargin), setProperties(o, nargin, varargin{:}); end
    end
    methods (Access = protected)
        function y = stepImpl(o, x)
            switch lower(o.NoiseMethod), case 'signal to noise ratio (eb/no)', s = o.EbNo + 10 * log10(o.BitsPerSymbol / o.SamplesPerSymbol); if isreal(x), s = s + 10 * log10(2); end, case 'signal to noise ratio (es/no)', s = o.EsNo - 10 * log10(o.SamplesPerSymbol); if isreal(x), s = s + 10 * log10(2); end, case 'signal to noise ratio (snr)', s = o.SNR; case 'variance', s = 10 * log10(o.SignalPower / o.Variance); otherwise, error('comm:AWGNChannel:method', 'Unknown noise method ''%s''.', o.NoiseMethod); end, y = awgn(x, s, 10 * log10(o.SignalPower));
        end
    end
end
