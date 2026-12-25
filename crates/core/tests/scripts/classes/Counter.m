classdef Counter < handle
    properties
        Value = 0
        Data = []
        Next
    end
    events
        Changed
    end
    methods
        function obj = Counter(v), if nargin, obj.Value = v; end, end
        function add(obj, n)
            obj.Value = obj.Value + n;
            notify(obj, 'Changed');
        end
        function delete(obj)
            global gone
            gone(end+1) = obj.Value;
        end
    end
end
