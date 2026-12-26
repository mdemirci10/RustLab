classdef affinetform2d < geotform_
    properties, A = eye(3); Dimensionality = 2; end
    methods
        function t = affinetform2d(M), if nargin, if size(M, 1) == 2, M = [double(M); 0 0 1]; end, t.A = geocheck_(double(M), 'A', true); end
        end
    end
end
