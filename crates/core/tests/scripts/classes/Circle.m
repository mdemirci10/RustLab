classdef Circle < Shape
    properties
        Radius = 1
    end
    methods
        function obj = Circle(r)
            obj@Shape('circle');
            if nargin, obj.Radius = r; end
        end
        function a = area(obj), a = pi * obj.Radius ^ 2; end
        function s = kind(obj), s = ['circle/' kind@Shape(obj)]; end
        function set.Radius(obj, r)
            if r < 0, error('Circle:negative', 'The radius must not be negative.'); end
            obj.Radius = r;
        end
    end
end
