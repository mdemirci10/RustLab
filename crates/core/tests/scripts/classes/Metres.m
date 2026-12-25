classdef Metres < double
    methods
        function m = Metres(v), m = m@double(v); end
        function f = feet(m), f = double(m) / 0.3048; end
    end
end
