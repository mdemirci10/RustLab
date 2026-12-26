classdef ErrorRate < matlab.System
    % Counts of wrong symbols: [rate; errors; compared].
    properties, ReceiveDelay = 0; ComputationDelay = 0; ResetInputPort = false; end
    properties (Access = private), S_ = [0 0]; Q_ = []; Seen_ = 0; end
    methods
        function o = ErrorRate(varargin), setProperties(o, nargin, varargin{:}); end
    end
    methods (Access = protected)
        function resetImpl(o), o.S_ = [0 0]; o.Q_ = zeros(o.ReceiveDelay, 1); o.Seen_ = 0; end
        function r = stepImpl(o, a, b, z)
            if nargin > 3 && z, resetImpl(o); end, a = double(a(:)); b = double(b(:)); if numel(a) ~= numel(b), error('comm:ErrorRate:size', 'Both signals must have the same length.'); end, n = numel(b); a = [o.Q_; a]; o.Q_ = a(n + 1:end); a = a(1:n); k = o.Seen_ + (1:n).' > o.ReceiveDelay + o.ComputationDelay; o.Seen_ = o.Seen_ + n; o.S_ = o.S_ + [sum(a(k) ~= b(k)), sum(k)]; r = [o.S_(1) / max(o.S_(2), 1); o.S_(1); o.S_(2)];
        end
    end
end
