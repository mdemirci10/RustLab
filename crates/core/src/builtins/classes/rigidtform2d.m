classdef rigidtform2d < geotform_
    properties, A = eye(3); Dimensionality = 2; end
    properties (Dependent), RotationAngle, Translation, R, end
    methods
        function t = rigidtform2d(a, b)
            if nargin == 2, if isscalar(a), a = [cosd(a) -sind(a); sind(a) cosd(a)]; end, a = [a, b(:); 0 0 1]; end
            if nargin
                if size(a, 1) == 2, a = [a; 0 0 1]; end
                a = geocheck_(double(a), 'A', true); if norm(a(1:2, 1:2)' * a(1:2, 1:2) - eye(2)) > 1e-6 || det(a) < 0, error('images:geotrans:invalidRotationMatrix', 'The matrix must be a rotation.'); end
                t.A = a;
            end
        end
        function r = get.RotationAngle(t), r = atan2d(t.A(2, 1), t.A(1, 1)); end
        function r = get.Translation(t), r = t.A(1:2, 3).'; end
        function r = get.R(t), r = t.A(1:2, 1:2); end
    end
end
