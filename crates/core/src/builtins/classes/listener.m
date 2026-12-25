classdef listener < handle
    properties
        Source
        EventName
        Callback
        Enabled = true
        Recursive = false
    end
    methods
        function obj = listener(src, name, f)
            obj.Source = {src};
            obj.EventName = name;
            obj.Callback = f;
        end
    end
end
