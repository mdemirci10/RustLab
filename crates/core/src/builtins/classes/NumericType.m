classdef NumericType
    properties
        DataTypeMode = 'Double'
        Signedness = 'Signed'
        WordLength = 16
        FractionLength = 15
        Slope = 2^-15
        Bias = 0
    end
    methods
        function o = NumericType(varargin)
            if nargin == 0, return, end
            o = fixdt(varargin{:});
        end
        function disp(o)
            fprintf('      DataTypeMode: ''%s''\n', o.DataTypeMode);
            if ~startsWith(o.DataTypeMode, 'Fixed'), return, end
            fprintf('        Signedness: ''%s''\n        WordLength: %d\n', o.Signedness, o.WordLength);
            if contains(o.DataTypeMode, 'binary'), fprintf('    FractionLength: %d\n', o.FractionLength);
            elseif contains(o.DataTypeMode, 'slope'), fprintf('             Slope: %g\n              Bias: %g\n', o.Slope, o.Bias); end
        end
    end
end
