classdef Money
    properties
        Amount = 0
    end
    methods
        function m = Money(a), m.Amount = a; end
        s = show(m)
    end
end
