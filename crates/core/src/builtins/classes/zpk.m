classdef zpk < lti
    % Model given by its zeros, poles and gain.
    properties
        Z = {zeros(0, 1)}
        P = {zeros(0, 1)}
        K = 0
        Variable = 's'
    end
    methods
        function g = zpk(z, p, k, varargin)
            if nargin == 0, return, end
            if isobject(z)
                [g.Z, g.P, g.K] = ltizpk_(z);
                g.Ts = z.Ts; g.InputDelay = z.InputDelay;
                if g.Ts ~= 0, g.Variable = 'z'; end
                return
            end
            if ischar(z) || isstring(z)
                g.Z = {0}; g.K = 1; g.Variable = char(z);
                if any(strcmp(z, {'z', 'q'})), g.Ts = -1; if nargin > 1, g.Ts = p; end, end
                return
            end
            if nargin == 1
                g.K = z; g.Z = repmat({zeros(0, 1)}, size(z)); g.P = g.Z;
                return
            end
            if nargin < 3, error('MATLAB:minrhs', 'Not enough input arguments.'); end
            if ~iscell(z), z = {z}; end
            if ~iscell(p), p = {p}; end
            if ~isnumeric(k) || ~isequal(size(z), size(p), size(k)), error('Control:ltiobject:zpk1', 'Z, P and K must describe the same number of channels.'); end
            [ts, rest] = ltiopts_(varargin);
            g.Z = cellfun(@(x) reshape(x, [], 1), z, 'UniformOutput', false);
            g.P = cellfun(@(x) reshape(x, [], 1), p, 'UniformOutput', false);
            g.K = k; g.Ts = ts;
            if ts ~= 0, g.Variable = 'z'; end
            g = set(g, rest{:});
        end
    end
end
