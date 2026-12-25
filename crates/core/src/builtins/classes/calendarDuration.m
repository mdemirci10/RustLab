classdef (ArrayLike = 'mo da ms') calendarDuration
    properties (Hidden)
        mo = 0
        da = 0
        ms = 0
    end
    properties
        Format = 'ymdt'
    end
    methods
        function o = calendarDuration(y, m, d, h, mi, s)
            if nargin == 0, return, end
            if isa(y, 'calendarDuration'), o = y; return, end
            if isa(y, 'duration'), o.ms = y.ms; o.mo = 0 * y.ms; o.da = o.mo; return, end
            if nargin < 3, error('MATLAB:calendarDuration:InvalidInput', 'Specify years, months and days.'); end
            z = zeros(size(y + m + d));
            o.mo = y * 12 + m + z; o.da = d + z; o.ms = z;
            if nargin == 4, o.ms = z + milliseconds(h); end
            if nargin == 6, o.ms = z + ((h * 60 + mi) * 60 + s) * 1000; end
        end
        function r = plus(a, b), r = shift_(a, b, 1); end
        function r = minus(a, b), r = shift_(a, b, -1); end
        function o = uminus(o), o.mo = -o.mo; o.da = -o.da; o.ms = -o.ms; end
        function o = times(a, b)
            if isa(a, 'calendarDuration'), o = a; k = b; else, o = b; k = a; end
            o.mo = o.mo .* k; o.da = o.da .* k; o.ms = o.ms .* k;
        end
        function o = mtimes(a, b), o = times(a, b); end
        function r = eq(a, b), r = a.mo == b.mo & a.da == b.da & a.ms == b.ms; end
        function r = ne(a, b), r = ~eq(a, b); end
        function r = isnan(o), r = isnan(o.mo + o.da + o.ms); end
        function r = ismissing(o), r = isnan(o); end
        function r = isequal(a, b), r = isa(b, 'calendarDuration') && isequal(size(a), size(b)) && all(eq(a(:), b(:))); end
        function x = calyears(o), x = fix(o.mo / 12); end
        function x = calquarters(o), x = fix(o.mo / 3); end
        function x = calmonths(o), x = o.mo; end
        function x = calweeks(o), x = fix(o.da / 7); end
        function x = caldays(o), x = o.da; end
        function t = time(o), t = duration(0, 0, 0, o.ms); end
        function varargout = split(o, u)
            u = cellstr(u); v = o.mo; varargout = {};
            for k = 1:numel(u)
                switch u{k}
                    case {'year', 'years'}, varargout{k} = fix(v / 12); v = v - 12 * varargout{k};
                    case {'quarter', 'quarters'}, varargout{k} = fix(v / 3); v = v - 3 * varargout{k};
                    case {'month', 'months'}, varargout{k} = v;
                    case {'day', 'days'}, varargout{k} = o.da;
                    case {'time'}, varargout{k} = duration(0, 0, 0, o.ms);
                end
            end
        end
        function c = cellstr(o)
            c = cell(size(o.mo));
            for k = 1:numel(c)
                if isnan(o.mo(k) + o.da(k) + o.ms(k)), c{k} = 'NaN'; continue, end
                y = fix(o.mo(k) / 12); m = o.mo(k) - 12 * y; s = '';
                if y, s = sprintf('%dy ', y); end
                if m, s = [s sprintf('%dmo ', m)]; end
                if o.da(k) || (isempty(s) && o.ms(k) == 0), s = [s sprintf('%dd ', o.da(k))]; end
                if o.ms(k)
                    t = abs(o.ms(k)); h = floor(t / 3600000); i = floor(mod(t, 3600000) / 60000); q = mod(t, 60000) / 1000;
                    if o.ms(k) < 0, s = [s '-']; end
                    s = [s sprintf('%dh %dm %gs ', h, i, q)];
                end
                c{k} = strtrim(s);
            end
        end
        function c = char(o), c = char(cellstr(o)); end
        function s = string(o), s = string(cellstr(o)); end
        function disp(o), if ~isempty(o.mo), fprintf('%s', grid_text_(cellstr(o))); end, end
        function head_(o)
            if isscalar(o.mo), fprintf('  calendarDuration\n\n'); else, fprintf('  %s calendarDuration array\n\n', dims_text_(o.mo)); end
        end
    end
end
