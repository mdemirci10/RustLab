classdef projtform2d < geotform_
    properties, A = eye(3); Dimensionality = 2; end
    methods
        function t = projtform2d(M), if nargin, t.A = geocheck_(double(M), 'A', false); end
        end
    end
end
