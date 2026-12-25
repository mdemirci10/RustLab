classdef onCleanup < handle
    properties
        task
    end
    methods
        function obj = onCleanup(f)
            obj.task = f;
        end
        function delete(obj)
            obj.task();
        end
        function cancel(obj)
            obj.task = @() [];
        end
    end
end
