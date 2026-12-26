classdef RaisedCosineTransmitFilter < comm.PulseFilter_
    properties, OutputSamplesPerSymbol = 8; end
    methods
        function o = RaisedCosineTransmitFilter(varargin), setProperties(o, nargin, varargin{:}); end
    end
    methods (Access = protected)
        function n = rate_(o), n = o.OutputSamplesPerSymbol; end
        function y = stepImpl(o, x), n = rate_(o); u = zeros(size(x, 1) * n, size(x, 2)); u(1:n:end, :) = x; y = run_(o, u); end
    end
end
