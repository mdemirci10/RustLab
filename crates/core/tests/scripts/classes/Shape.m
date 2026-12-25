classdef (Abstract) Shape < handle
    properties
        Name = 'shape'
    end
    methods
        function obj = Shape(name)
            if nargin > 0, obj.Name = name; end
        end
        function s = describe(obj), s = sprintf('%s with area %.2f', obj.Name, obj.area()); end
        function s = kind(~), s = 'base'; end
    end
    methods (Abstract)
        a = area(obj)
    end
end
