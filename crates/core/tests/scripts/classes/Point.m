classdef Point
    % A point in the plane.
    properties
        X (1,1) double = 0
        Y (1,1) double = 0
    end
    properties (Dependent)
        R
    end
    properties (Constant)
        Origin = Point(0, 0)
        Dims = 2
    end
    properties (SetAccess = private)
        Moves = 0
    end
    properties (Access = private)
        Secret = 42
    end
    methods
        function obj = Point(x, y)
            if nargin > 0
                obj.X = x;
                obj.Y = y;
            end
        end
        function r = get.R(obj)
            r = hypot(obj.X, obj.Y);
        end
        function obj = set.R(obj, r)
            t = atan2(obj.Y, obj.X);
            obj.X = r * cos(t);
            obj.Y = r * sin(t);
        end
        function obj = move(obj, dx, dy)
            obj.X = obj.X + dx;
            obj.Y = obj.Y + dy;
            obj.Moves = obj.Moves + 1;
        end
        function c = plus(a, b)
            if isnumeric(b), b = Point(b, b); end
            if isnumeric(a), a = Point(a, a); end
            c = Point(a.X + b.X, a.Y + b.Y);
        end
        function c = uminus(a), c = Point(-a.X, -a.Y); end
        function t = eq(a, b), t = a.X == b.X && a.Y == b.Y; end
        function s = reveal(obj), s = helper(obj.Secret); end
        function disp(obj)
            for k = 1:numel(obj), fprintf('  (%g, %g)\n', obj(k).X, obj(k).Y); end
        end
    end
    methods (Static)
        function p = polar(r, t), p = Point(r * cos(t), r * sin(t)); end
    end
    methods (Access = private)
        function hiddenOne(obj), disp('no'); end
    end
end
function y = helper(x), y = x + 1; end
