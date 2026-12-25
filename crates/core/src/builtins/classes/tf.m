classdef tf < lti
    % Transfer function: polynomials in s or z for every pair of output and input.
    properties
        Numerator = {0}
        Denominator = {1}
        Variable = 's'
    end
    methods
        function g = tf(num, den, varargin)
            if nargin == 0, return, end
            if nargin > 1 && ischar(den), varargin = [{den}, varargin]; den = {}; end
            [ts, rest] = ltiopts_(varargin);
            if ischar(num) || isstring(num)
                % tf('s') and tf('z', Ts)
                if nargin > 1 && isnumeric(den), ts = den; elseif any(strcmp(num, {'z', 'q'})), ts = -1; end
                if any(strcmp(num, {'s', 'p'})), ts = 0; end
                g.Numerator = {[1 0]}; g.Denominator = {[0 1]};
                g.Ts = ts; g.Variable = char(num);
                return
            end
            if isobject(num)
                [g.Numerator, g.Denominator] = ltitf_(num);
                g.Ts = num.Ts; g.InputDelay = num.InputDelay;
                if g.Ts ~= 0, g.Variable = 'z'; end
                g = set(g, rest{:});
                return
            end
            if nargin < 2 || isempty(den)
                if ~iscell(num), num = num2cell(num); end
                den = 1;
            end
            if ~iscell(num), num = {num}; end
            if ~iscell(den), den = {den}; end
            if numel(den) == 1, den = repmat(den, size(num)); end
            if numel(num) == 1, num = repmat(num, size(den)); end
            if ~isequal(size(num), size(den)), error('Control:ltiobject:tf1', 'The numerator and denominator must have the same number of channels.'); end
            for k = 1:numel(num), [num{k}, den{k}] = ltipoly_(num{k}, den{k}); end
            g.Numerator = num; g.Denominator = den; g.Ts = ts;
            if ts ~= 0, g.Variable = 'z'; end
            g = set(g, rest{:});
        end
    end
end
