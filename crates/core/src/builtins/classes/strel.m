classdef strel
    % A flat structuring element for the morphological functions.
    properties
        Neighborhood = true
        Dimensionality = 2
    end
    methods
        function s = strel(shape, varargin)
            if nargin == 0, return, end
            if isa(shape, 'strel'), s = shape; return, end
            if ischar(shape) || isstring(shape), s.Neighborhood = strelshape_(lower(char(shape)), varargin); else, s.Neighborhood = logical(shape); end
        end
        function h = getnhood(s), h = s.Neighborhood; end
        function s = reflect(s), s.Neighborhood = rot90(s.Neighborhood, 2); end
        function disp(s)
            [m, n] = size(s.Neighborhood); fprintf('strel is a flat structuring element with properties:\n\n      Neighborhood: [%dx%d logical]\n    Dimensionality: %d\n', m, n, s.Dimensionality);
        end
    end
end
