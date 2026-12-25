classdef Accumulator < matlab.System
    % Sums its input, for the tests of System objects.
    properties
        Gain = 1
    end
    properties (Access = private)
        Total
    end
    methods
        function obj = Accumulator(varargin), setProperties(obj, nargin, varargin{:}); end
    end
    methods (Access = protected)
        function setupImpl(obj), obj.Total = 100; end
        function resetImpl(obj), obj.Total = 0; end
        function [y, n] = stepImpl(obj, u, v)
            obj.Total = obj.Total + obj.Gain * (u + v);
            y = obj.Total; n = numel(u);
        end
    end
end
