classdef cornerPoints
    properties, Location = zeros(0, 2); Metric = zeros(0, 1); end
    properties (Dependent), Count, end
    methods
        function p = cornerPoints(x, varargin), if nargin, o = imoptions_(struct('Metric', 0), varargin); p.Location = single(x); m = single(o.Metric(:)); if isscalar(m), m = repmat(m, size(x, 1), 1); end, p.Metric = m; end, end
        function n = get.Count(p), n = size(p.Location, 1); end
        function n = length(p), n = p.Count; end
        function p = subset_(p, k), p.Location = p.Location(k, :); p.Metric = p.Metric(k); end
        function p = selectStrongest(p, n), [~, k] = sort(p.Metric, 'descend'); p = subset_(p, k(1:min(n, end))); end
        function p = selectUniform(p, n, s)
            % One after the other, keeping a distance that shrinks until there are enough.
            [~, k] = sort(p.Metric, 'descend'); x = double(p.Location(k, :)); r = sqrt(prod(double(s(1:2))) / max(n, 1)); n = min(n, numel(k)); t = [];
            while true, t = []; for i = 1:numel(k), if isempty(t) || all(sum((x(t, :) - x(i, :)).^2, 2) >= r^2), t(end+1) = i; if numel(t) == n, break, end, end, end, if numel(t) >= n || r < 1e-3, break, end, r = r * 0.8; end, p = subset_(p, k(t));
        end
        function h = plot(p, varargin), h = plot(double(p.Location(:, 1)), double(p.Location(:, 2)), 'g+'); end
        function disp(p), fprintf('  %d×1 cornerPoints array with properties:\n\n    Location: [%d×2 single]\n      Metric: [%d×1 single]\n       Count: %d\n\n', p.Count, p.Count, p.Count, p.Count); end
    end
end
