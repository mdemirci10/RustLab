classdef duration < mstime_
    properties
        Format = 'hh:mm:ss'
    end
    methods
        function o = duration(varargin)
            [a, f, in] = deal(varargin, '', '');
            for k = numel(a) - 1:-1:1
                if istext_(a{k}) && isrow(char(a{k})) && any(strcmpi(a{k}, {'Format', 'InputFormat'})) && k > 1
                    if strcmpi(a{k}, 'Format'), f = char(a{k + 1}); else, in = char(a{k + 1}); end
                    a(k:k + 1) = [];
                end
            end
            if numel(a) == 1
                x = a{1};
                if isa(x, 'duration')
                    o = x;
                elseif istext_(x)
                    o.ms = span_parse_(x);
                    if strcmp(in, 'mm:ss'), o.ms = o.ms / 60; end
                    if isnumeric(o.ms) && all(isnan(o.ms(:))) && ~isempty(o.ms) && ~all(ismember(cellstr(x), {'', 'NaN'}))
                        error('MATLAB:duration:InvalidText', 'Unable to convert the text to a duration. Use a form such as ''hh:mm:ss''.');
                    end
                elseif isnumeric(x) && size(x, 2) == 3
                    o.ms = ((x(:, 1) * 60 + x(:, 2)) * 60 + x(:, 3)) * 1000;
                elseif isempty(x)
                    o.ms = double(x);
                elseif isnumeric(x) || islogical(x)
                    o.ms = double(x) * 86400000;
                else
                    error('MATLAB:duration:InvalidInput', 'Unable to convert a value of class ''%s'' to a duration.', class(x));
                end
            elseif numel(a) >= 3
                a = cellfun(@double, a, 'UniformOutput', false);
                o.ms = ((a{1} * 60 + a{2}) * 60 + a{3}) * 1000;
                if numel(a) > 3, o.ms = o.ms + a{4}; end
            elseif numel(a) == 2
                error('MATLAB:duration:InvalidInput', 'Specify hours, minutes and seconds.');
            end
            if ~isempty(f), o.Format = f; end
        end
        function o = set.Format(o, f)
            f = char(f);
            if ~any(strcmp(regexprep(f, '\.S+$', ''), {'y', 'd', 'h', 'm', 's', 'dd:hh:mm:ss', 'hh:mm:ss', 'mm:ss', 'hh:mm'}))
                error('MATLAB:duration:UnrecognizedFormat', 'Unrecognized duration format ''%s''.', f);
            end
            o.Format = f;
        end
        function c = cellstr(o, f)
            if nargin < 2, f = o.Format; end
            c = span_text_(o.ms, char(f));
        end
        function r = isnan(o), r = isnan(o.ms); end
        function x = years(o), x = o.ms / (365.2425 * 86400000); end
        function x = days(o), x = o.ms / 86400000; end
        function x = hours(o), x = o.ms / 3600000; end
        function x = minutes(o), x = o.ms / 60000; end
        function x = seconds(o), x = o.ms / 1000; end
        function x = milliseconds(o), x = o.ms; end
        function [h, m, s] = hms(o)
            h = fix(o.ms / 3600000); m = fix((o.ms - h * 3600000) / 60000); s = (o.ms - h * 3600000 - m * 60000) / 1000;
        end
        function r = plus(a, b)
            if isa(a, 'datetime') || isa(b, 'datetime') || isa(a, 'calendarDuration') || isa(b, 'calendarDuration'), r = shift_(a, b, 1); return, end
            r = either_(a, b); [a, b] = pair_(a, b); r.ms = a + b;
        end
        function r = minus(a, b)
            if isa(a, 'datetime') || isa(a, 'calendarDuration') || isa(b, 'calendarDuration'), r = shift_(a, b, -1); return, end
            r = either_(a, b); [a, b] = pair_(a, b); r.ms = a - b;
        end
        function o = uminus(o), o.ms = -o.ms; end
        function o = uplus(o), end
        function o = times(a, b)
            if isa(a, 'duration'), o = a; o.ms = a.ms .* double(b); else, o = b; o.ms = double(a) .* b.ms; end
        end
        function o = mtimes(a, b)
            if isa(a, 'duration'), o = a; o.ms = a.ms * double(b); else, o = b; o.ms = double(a) * b.ms; end
        end
        function o = rdivide(a, b)
            if isa(b, 'duration')
                if ~isa(a, 'duration'), error('MATLAB:duration:InvalidDivision', 'Division of a number by a duration is not defined.'); end
                o = a.ms ./ b.ms;
            else
                o = a; o.ms = a.ms ./ double(b);
            end
        end
        function o = mrdivide(a, b), o = rdivide(a, b); end
        function o = ldivide(a, b), o = rdivide(b, a); end
        function o = mldivide(a, b), o = rdivide(b, a); end
        function o = abs(o), o.ms = abs(o.ms); end
        function s = sign(o), s = sign(o.ms); end
        function o = sum(o, varargin), o.ms = sum(o.ms, varargin{:}); end
        function o = cumsum(o, varargin), o.ms = cumsum(o.ms, varargin{:}); end
        function o = var(varargin), error('MATLAB:duration:var', 'The variance of durations is not defined. Convert them with a function such as seconds.'); end
        function o = mod(a, b), o = either_(a, b); [a, b] = pair_(a, b); o.ms = mod(a, b); end
        function o = rem(a, b), o = either_(a, b); [a, b] = pair_(a, b); o.ms = rem(a, b); end
        function o = floor(o, varargin), o = round_(o, @floor, varargin{:}); end
        function o = ceil(o, varargin), o = round_(o, @ceil, varargin{:}); end
        function o = fix(o, varargin), o = round_(o, @fix, varargin{:}); end
        function o = round(o, varargin), o = round_(o, @round, varargin{:}); end
        function r = colon(a, s, b)
            if nargin < 3, b = s; s = duration(24, 0, 0); end
            r = either_(a, b); [~, s] = pair_(r, s); [a, b] = pair_(a, b); r.ms = a:s:b;
        end
        function d = datevec(o), d = [zeros(numel(o.ms), 3), fix(o.ms(:) / 3600000), mod(fix(o.ms(:) / 60000), 60), mod(o.ms(:), 60000) / 1000]; end
    end
    methods (Hidden)
        function [a, b] = pair_(a, b), a = span_(a); b = span_(b); end
        function v = span_(o), v = o.ms; end
        function o = round_(o, f, u)
            k = struct('seconds', 1000, 'minutes', 60000, 'hours', 3600000, 'days', 86400000, 'milliseconds', 1);
            if nargin < 3, u = 'seconds'; end
            u = k.(char(u)); o.ms = f(o.ms / u) * u;
        end
    end
end
