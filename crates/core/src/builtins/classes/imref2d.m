classdef imref2d
    % Where an image lies in the plane.
    properties, XWorldLimits = [0.5 2.5]; YWorldLimits = [0.5 2.5]; ImageSize = [2 2]; end
    properties (Dependent), PixelExtentInWorldX, PixelExtentInWorldY, ImageExtentInWorldX, ImageExtentInWorldY, XIntrinsicLimits, YIntrinsicLimits, end
    methods
        function r = imref2d(s, x, y)
            if ~nargin, return, end
            r.ImageSize = double(s); s = r.ImageSize;
            if nargin == 1, x = [0.5, s(2) + 0.5]; y = [0.5, s(1) + 0.5]; elseif isscalar(x), x = [0.5, 0.5 + s(2)] * x; y = [0.5, 0.5 + s(1)] * y; end
            r.XWorldLimits = double(x); r.YWorldLimits = double(y);
        end
        function v = get.ImageExtentInWorldX(r), v = diff(r.XWorldLimits); end
        function v = get.ImageExtentInWorldY(r), v = diff(r.YWorldLimits); end
        function v = get.PixelExtentInWorldX(r), v = diff(r.XWorldLimits) / r.ImageSize(2); end
        function v = get.PixelExtentInWorldY(r), v = diff(r.YWorldLimits) / r.ImageSize(1); end
        function v = get.XIntrinsicLimits(r), v = [0.5, r.ImageSize(2) + 0.5]; end
        function v = get.YIntrinsicLimits(r), v = [0.5, r.ImageSize(1) + 0.5]; end
        function [x, y] = intrinsicToWorld(r, u, v), x = r.XWorldLimits(1) + (u - 0.5) * r.PixelExtentInWorldX; y = r.YWorldLimits(1) + (v - 0.5) * r.PixelExtentInWorldY; end
        function [u, v] = worldToIntrinsic(r, x, y), u = 0.5 + (x - r.XWorldLimits(1)) / r.PixelExtentInWorldX; v = 0.5 + (y - r.YWorldLimits(1)) / r.PixelExtentInWorldY; end
        function k = contains(r, x, y), k = x >= r.XWorldLimits(1) & x <= r.XWorldLimits(2) & y >= r.YWorldLimits(1) & y <= r.YWorldLimits(2); end
        function [i, j] = worldToSubscript(r, x, y), [u, v] = worldToIntrinsic(r, x, y); i = min(round(v), r.ImageSize(1)); j = min(round(u), r.ImageSize(2)); k = ~contains(r, x, y); i(k) = NaN; j(k) = NaN; end
    end
end
