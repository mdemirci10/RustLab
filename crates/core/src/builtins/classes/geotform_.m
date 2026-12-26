classdef geotform_
    % Base of the geometric transformations of the plane. rows_ gives the matrix that acts on row vectors [x y 1].
    methods
        function T = rows_(t), if isprop(t, 'T'), T = t.T; else, T = t.A.'; end, end
        function [u, v] = transformPointsForward(t, x, y), if nargin < 3, y = x(:, 2); x = x(:, 1); end, [u, v] = geoapply_(rows_(t), x, y); if nargout < 2, u = [u(:), v(:)]; end, end
        function [u, v] = transformPointsInverse(t, x, y), if nargin < 3, y = x(:, 2); x = x(:, 1); end, [u, v] = geoapply_(inv(rows_(t)), x, y); if nargout < 2, u = [u(:), v(:)]; end, end
        function [xl, yl] = outputLimits(t, xl, yl)
            [x, y] = meshgrid(linspace(xl(1), xl(2), 3), linspace(yl(1), yl(2), 3)); [u, v] = geoapply_(rows_(t), x, y);
            xl = [min(u(:)), max(u(:))]; yl = [min(v(:)), max(v(:))];
        end
        function r = invert(t), r = t; M = inv(rows_(t)); if isprop(t, 'T'), r.T = M; else, r.A = M.'; end, end
        function disp(t)
            if isprop(t, 'T'), n = 'T'; else, n = 'A'; end, M = t.(n);
            fprintf('  %s with properties:\n\n                 %s: [3×3 double]\n    Dimensionality: 2\n\n', class(t), n); disp(M);
        end
    end
end
