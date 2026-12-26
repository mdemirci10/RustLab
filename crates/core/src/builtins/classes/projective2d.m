classdef projective2d < geotform_
    properties, T = eye(3); Dimensionality = 2; end
    methods
        function t = projective2d(M), if nargin, t.T = geocheck_(double(M), 'T', false); end
        end
    end
end
