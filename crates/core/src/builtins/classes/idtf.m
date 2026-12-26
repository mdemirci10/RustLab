classdef idtf < idmodel
    % Identified transfer function, in s when Ts is zero.
    properties
        Numerator = 0
        Denominator = 1
        IODelay = 0
    end
    methods
        function m = idtf(num, den, ts)
            if nargin == 0, return, end
            if isa(num, 'lti'), [n, d] = tfdata(num, 'v'); m.Ts = num.Ts; m.IODelay = num.InputDelay; num = n; den = d; end
            if nargin > 2, m.Ts = ts; end
            m.Numerator = num(:).' / den(1); m.Denominator = den(:).' / den(1);
        end
        function g = plainmodel(m), g = tf(m.Numerator, m.Denominator, m.Ts); g.InputDelay = m.IODelay; g.InputName = m.InputName; g.OutputName = m.OutputName; end
        function disp(m), fprintf('Identified transfer function:\n'); disp(plainmodel(m)); idfitline_(m); end
    end
end
