classdef affine2d < geotform_
    properties, T = eye(3); Dimensionality = 2; end
    methods
        function t = affine2d(M), if nargin, t.T = geocheck_(double(M), 'T', true); end
        end
    end
end
