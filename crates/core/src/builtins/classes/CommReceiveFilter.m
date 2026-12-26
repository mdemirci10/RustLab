classdef RaisedCosineReceiveFilter < comm.PulseFilter_
    properties, InputSamplesPerSymbol = 8; DecimationFactor = 8; DecimationOffset = 0; end
    methods
        function o = RaisedCosineReceiveFilter(varargin), setProperties(o, nargin, varargin{:}); end
    end
    methods (Access = protected)
        function n = rate_(o), n = o.InputSamplesPerSymbol; end
        function y = stepImpl(o, x), if mod(size(x, 1), o.DecimationFactor), error('comm:filter:length', 'The length of the signal must be a multiple of the decimation factor.'); end, y = run_(o, x); y = y(1 + o.DecimationOffset:o.DecimationFactor:end, :); end
    end
end
