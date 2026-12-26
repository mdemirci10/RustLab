classdef simtform2d < geotform_
    properties, A = eye(3); Dimensionality = 2; end
    properties (Dependent), Scale, RotationAngle, Translation, R, end
    methods
        function t = simtform2d(s, a, b)
            if nargin == 3, if isscalar(a), a = [cosd(a) -sind(a); sind(a) cosd(a)]; end, s = [s * a, b(:); 0 0 1]; end
            if nargin
                if size(s, 1) == 2, s = [s; 0 0 1]; end
                s = geocheck_(double(s), 'A', true); q = s(1:2, 1:2); if abs(q(1) - q(4)) + abs(q(2) + q(3)) > 1e-6 * norm(q), error('images:geotrans:invalidSimilarity', 'The matrix must be a rotation times a scale.'); end
                t.A = s;
            end
        end
        function r = get.Scale(t), r = sqrt(det(t.A(1:2, 1:2))); end
        function r = get.RotationAngle(t), r = atan2d(t.A(2, 1), t.A(1, 1)); end
        function r = get.Translation(t), r = t.A(1:2, 3).'; end
        function r = get.R(t), r = t.A(1:2, 1:2) / t.Scale; end
    end
end
