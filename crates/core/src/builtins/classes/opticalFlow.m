classdef opticalFlow
    properties, Vx = []; Vy = []; end
    properties (Dependent), Orientation, Magnitude, end
    methods
        function f = opticalFlow(x, y), if nargin, f.Vx = x; f.Vy = y; end, end
        function v = get.Orientation(f), v = atan2(f.Vy, f.Vx); end
        function v = get.Magnitude(f), v = hypot(f.Vx, f.Vy); end
        function plot(f, varargin)
            o = imoptions_(struct('DecimationFactor', [5 5], 'ScaleFactor', 5, 'Parent', []), varargin); d = o.DecimationFactor; [x, y] = meshgrid(1:d(1):size(f.Vx, 2), 1:d(2):size(f.Vx, 1)); quiver(x, y, double(f.Vx(1:d(2):end, 1:d(1):end)) * o.ScaleFactor, double(f.Vy(1:d(2):end, 1:d(1):end)) * o.ScaleFactor, 0);
        end
    end
end
