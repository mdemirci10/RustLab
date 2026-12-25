classdef (ArrayLike = 'ms') mstime_
    % What datetime and duration share: an array of milliseconds.
    properties (Hidden)
        ms = 0
    end
    methods
        function r = eq(a, b), [a, b] = pair_(a, b); r = a == b; end
        function r = ne(a, b), [a, b] = pair_(a, b); r = a ~= b; end
        function r = lt(a, b), [a, b] = pair_(a, b); r = a < b; end
        function r = le(a, b), [a, b] = pair_(a, b); r = a <= b; end
        function r = gt(a, b), [a, b] = pair_(a, b); r = a > b; end
        function r = ge(a, b), [a, b] = pair_(a, b); r = a >= b; end
        function r = isequal(a, b, varargin)
            r = isa(b, class(a)) && isequal(a.ms, b.ms);
            if r && ~isempty(varargin), r = isequal(b, varargin{:}); end
        end
        function r = isequaln(a, b, varargin)
            r = isa(b, class(a)) && isequaln(a.ms, b.ms);
            if r && ~isempty(varargin), r = isequaln(b, varargin{:}); end
        end
        function r = ismissing(o), r = isnan(o.ms); end
        function r = isfinite(o), r = isfinite(o.ms); end
        function r = isinf(o), r = isinf(o.ms); end
        function [o, i] = sort(o, varargin), [o.ms, i] = sort(o.ms, varargin{:}); end
        function r = issorted(o), r = issorted(o.ms); end
        function varargout = sortrows(o, varargin), [o.ms, i] = sortrows(o.ms, varargin{:}); varargout = {o, i}; end
        function [o, i, j] = unique(o, varargin), [o.ms, i, j] = unique(o.ms, varargin{:}); end
        function [r, i] = ismember(a, b, varargin), [a, b] = pair_(a, b); [r, i] = ismember(a, b, varargin{:}); end
        function [r, i, j] = intersect(a, b, varargin), r = either_(a, b); [a, b] = pair_(a, b); [r.ms, i, j] = intersect(a, b, varargin{:}); end
        function [r, i] = setdiff(a, b, varargin), r = either_(a, b); [a, b] = pair_(a, b); [r.ms, i] = setdiff(a, b, varargin{:}); end
        function r = union(a, b, varargin), r = either_(a, b); [a, b] = pair_(a, b); r.ms = union(a, b, varargin{:}); end
        function varargout = min(a, varargin), [varargout{1:max(nargout, 1)}] = extreme_(@min, a, varargin{:}); end
        function varargout = max(a, varargin), [varargout{1:max(nargout, 1)}] = extreme_(@max, a, varargin{:}); end
        function [lo, hi] = bounds(o), lo = min(o); hi = max(o); end
        function o = mean(o, varargin), o.ms = mean(o.ms, varargin{:}); end
        function o = median(o, varargin), o.ms = median(o.ms, varargin{:}); end
        function o = mode(o, varargin), o.ms = mode(o.ms, varargin{:}); end
        function d = std(o, varargin), d = duration(0, 0, 0, std(o.ms, varargin{:})); end
        function d = diff(o, varargin), d = duration(0, 0, 0, diff(o.ms, varargin{:})); end
        function o = linspace(a, b, n)
            if nargin < 3, n = 100; end
            o = either_(a, b); [a, b] = pair_(a, b); o.ms = linspace(a, b, n);
        end
        function o = fillmissing(o, how, varargin)
            if strcmp(how, 'constant'), v = varargin{1}; [~, v] = pair_(o, v); o.ms(isnan(o.ms)) = v; else, o.ms = fillmissing(o.ms, how, varargin{:}); end
        end
        function o = rmmissing(o), o.ms = o.ms(~isnan(o.ms)); end
        function h = keyHash(o), h = keyHash(o.ms); end
        function disp(o)
            if isempty(o.ms), return, end
            fprintf('%s', grid_text_(cellstr(o)));
        end
        function head_(o)
            if isscalar(o.ms), fprintf('  %s\n\n', class(o)); elseif isempty(o.ms), fprintf('  %s empty %s array\n', dims_text_(o.ms), class(o)); else, fprintf('  %s %s array\n\n', dims_text_(o.ms), class(o)); end
        end
        function c = char(o, varargin), c = char(cellstr(o, varargin{:})); end
        function s = string(o, varargin)
            s = string(cellstr(o, varargin{:}));
            s(isnan(o.ms)) = missing;
        end
        function varargout = plot(varargin), [varargout{1:nargout}] = time_plot_('plot', varargin{:}); end
        function varargout = scatter(varargin), [varargout{1:nargout}] = time_plot_('scatter', varargin{:}); end
        function varargout = stairs(varargin), [varargout{1:nargout}] = time_plot_('stairs', varargin{:}); end
        function varargout = stem(varargin), [varargout{1:nargout}] = time_plot_('stem', varargin{:}); end
        function varargout = bar(varargin), [varargout{1:nargout}] = time_plot_('bar', varargin{:}); end
        function varargout = area(varargin), [varargout{1:nargout}] = time_plot_('area', varargin{:}); end
        function varargout = histogram(varargin), [varargout{1:nargout}] = time_plot_('histogram', varargin{:}); end
        function varargout = xline(varargin), [varargout{1:nargout}] = time_plot_('xline', varargin{:}); end
        function varargout = xlim(varargin), [varargout{1:nargout}] = time_plot_('xlim', varargin{:}); end
        function v = axis_values_(o), v = o.ms / 86400000; end
        function v = interp1(x, varargin)
            % Times as sample points, as values, or both.
            y = []; a = [{x} varargin];
            if numel(a) > 1 && isa(a{2}, 'mstime_'), y = a{2}; end
            for k = 1:numel(a), if isa(a{k}, 'mstime_'), a{k} = a{k}.ms; end, end
            v = interp1(a{:});
            if ~isempty(y) && numel(a) > 2, y.ms = v; v = y; end
        end
    end
    methods (Hidden)
        function o = either_(a, b), if isa(a, 'mstime_'), o = a; else, o = b; end, end
        function varargout = extreme_(f, a, varargin)
            if ~isempty(varargin) && ~(isempty(varargin{1}) && isnumeric(varargin{1})) && ~ischar(varargin{1})
                o = either_(a, varargin{1}); [x, y] = pair_(a, varargin{1}); o.ms = f(x, y);
                varargout = {o};
            else
                o = a; [o.ms, i] = f(a.ms, varargin{:});
                varargout = {o, i};
            end
        end
    end
end
