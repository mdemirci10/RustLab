classdef ss < lti
    % State-space model x' = A x + B u, y = C x + D u (or x[k+1] when Ts is not zero).
    properties
        A = []
        B = zeros(0, 1)
        C = zeros(1, 0)
        D = 0
        StateName = {}
    end
    methods
        function g = ss(a, b, c, d, varargin)
            if nargin == 0, return, end
            if isobject(a)
                [g.A, g.B, g.C, g.D] = ltiss_(a);
                g.Ts = a.Ts; g.InputDelay = a.InputDelay;
                return
            end
            if nargin == 1
                g.D = a; g.B = zeros(0, size(a, 2)); g.C = zeros(size(a, 1), 0);
                return
            end
            if nargin < 4, error('MATLAB:minrhs', 'Not enough input arguments.'); end
            n = size(a, 1);
            if isempty(a), a = zeros(0); n = 0; b = zeros(0, size(d, 2)); c = zeros(size(d, 1), 0); end
            if isequal(d, 0), d = zeros(size(c, 1), size(b, 2)); end
            if size(a, 2) ~= n, error('Control:ltiobject:ssA', 'The "A" matrix must be square.'); end
            if size(b, 1) ~= n || size(d, 2) ~= size(b, 2), error('Control:ltiobject:ssB', 'The "A" and "B" matrices must have the same number of rows, and "B" and "D" the same number of columns.'); end
            if size(c, 2) ~= n || size(d, 1) ~= size(c, 1), error('Control:ltiobject:ssC', 'The "A" and "C" matrices must have the same number of columns, and "C" and "D" the same number of rows.'); end
            [ts, rest] = ltiopts_(varargin);
            g.A = a; g.B = b; g.C = c; g.D = d; g.Ts = ts;
            g = set(g, rest{:});
        end
    end
end
