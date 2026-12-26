classdef PulseFilter_ < matlab.System
    % Shared part of the raised cosine filters of a transmitter and a receiver.
    properties, Shape = 'Square root'; RolloffFactor = 0.2; FilterSpanInSymbols = 10; Gain = 1; end
    properties (Access = protected), Z_ = []; end
    methods
        function c = coeffs(o), c = struct('Numerator', pulse_(o)); end
    end
    methods (Access = protected)
        function h = pulse_(o), s = 'sqrt'; if strcmpi(o.Shape, 'Normal'), s = 'normal'; end, h = o.Gain * rcosdesign(o.RolloffFactor, o.FilterSpanInSymbols, rate_(o), s); end
        function resetImpl(o), o.Z_ = []; end
        function y = run_(o, u), h = pulse_(o); if isempty(o.Z_), o.Z_ = zeros(numel(h) - 1, size(u, 2)); end, [y, o.Z_] = filter(h, 1, u, o.Z_); end
    end
end
