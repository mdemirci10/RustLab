classdef Recent < matlab.System
    % A System object whose step changes it through methods of its own.
    properties
        Gain = 2
        Order = 3
    end
    properties (Access = private)
        Buf
        Count = 0
        Best = -Inf
    end
    properties (Constant)
        Scale = 0.5
    end
    methods (Access = protected)
        function setupImpl(obj, u)
            obj.Buf = zeros(obj.Order, numel(u));
        end
        function resetImpl(obj), obj.Buf(:) = 1; obj.Count = 0; end
        function [y, n] = stepImpl(obj, u)
            obj.push(u(:)');
            [w, obj.Best] = obj.top(u);
            y = obj.Gain * mean(obj.Buf, 1)' * Recent.Scale + w + Recent.twice(offset(obj.Count));
            obj.Count = obj.Count + 1;
            n = nout_(obj, nargin);
        end
        function push(obj, u)
            for k = obj.Order:-1:2, obj.Buf(k, :) = obj.Buf(k - 1, :); end
            obj.Buf(1, :) = u;
        end
        function [w, b] = top(obj, u)
            b = max(obj.Best, max(u));
            if b > 1, w = b; else, w = 0; end
        end
        function n = nout_(obj, k), n = obj.Count * 10 + k; end
    end
    methods (Static)
        function y = twice(x), y = 2 * x; end
    end
end
function y = offset(k), y = 0.01 * k; end
