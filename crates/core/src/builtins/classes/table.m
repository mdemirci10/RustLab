classdef table < tabular_
    methods
        function T = table(varargin)
            T.dimnames = {'Row', 'Variables'};
            if nargin == 0, return, end
            T = build_(T, varargin, arg_names_());
        end
    end
    methods (Static)
        function T = empty(varargin)
            T = table(); if nargin, d = [varargin{:}]; T = table('Size', d, 'VariableTypes', repmat({'double'}, 1, d(2))); end
        end
    end
end
