classdef idss < idmodel
    % Identified state-space model x' = A x + B u + K e, y = C x + D u + e.
    properties
        A = []
        B = []
        C = []
        D = []
        K = []
        X0 = []
    end
    methods
        function m = idss(a, b, c, d, k, x0, ts)
            if nargin == 0, return, end
            if isa(a, 'lti'), if nargin > 1, k = b; else, k = []; end, ts = a.Ts; [a, b, c, d] = ssdata(a); x0 = []; elseif nargin < 7, ts = 1; end
            if nargin < 5 && ~exist('k', 'var') || isempty(k), k = zeros(size(a, 1), size(c, 1)); end
            if nargin < 6 || isempty(x0), x0 = zeros(size(a, 1), 1); end
            m.A = a; m.B = b; m.C = c; m.D = d; m.K = k; m.X0 = x0; m.Ts = ts; m.NoiseVariance = eye(size(c, 1));
        end
        function g = plainmodel(m), g = ss(m.A, m.B, m.C, m.D, m.Ts); g.InputName = m.InputName; g.OutputName = m.OutputName; end
        function disp(m)
            fprintf('Identified state-space model:\n'); disp(plainmodel(m)); fprintf('  K =\n'); disp(m.K); idfitline_(m);
        end
    end
end
