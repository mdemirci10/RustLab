classdef datetime < mstime_
    % ms counts from 1970-01-01 00:00: UTC when there is a time zone, local time otherwise.
    properties
        Format = ''
        TimeZone = ''
    end
    properties (Dependent)
        Year
        Month
        Day
        Hour
        Minute
        Second
    end
    methods
        function o = datetime(varargin)
            a = varargin; f = ''; z = ''; in = ''; from = ''; pivot = [];
            k = 1;
            while k < numel(a)
                if istext_(a{k}) && isrow(char(a{k})) && ~iscell(a{k})
                    q = lower(char(a{k}));
                    if any(strcmp(q, {'format', 'timezone', 'inputformat', 'convertfrom', 'locale', 'epoch', 'tickspersecond', 'pivotyear'})) && (k > 1 || mod(numel(a), 2) == 0)
                        v = a{k + 1};
                        switch q
                            case 'format', f = char(v);
                            case 'timezone', z = char(v);
                            case 'inputformat', in = char(v);
                            case 'convertfrom', from = lower(char(v));
                            case 'epoch', pivot = datetime(v);
                        end
                        a(k:k + 1) = [];
                        continue
                    end
                end
                k = k + 1;
            end
            if isempty(a)
                o.ms = date_now_();
                if ~isempty(z), o.ms = o.ms - date_now_(1) + zone_offset_(o.ms - date_now_(1), z); end
            elseif numel(a) == 1
                x = a{1};
                if isa(x, 'datetime')
                    o = x;
                    if ~isempty(z), o.TimeZone = z; end
                    if ~isempty(f), o.Format = f; end
                    return
                elseif istext_(x)
                    today_ = floor(date_now_() / 86400000) * 86400000;
                    word = '';
                    if ~iscell(x) && isrow(char(x)), word = lower(char(x)); end
                    switch word
                        case 'now', o.ms = date_now_();
                        case 'today', o.ms = today_;
                        case 'tomorrow', o.ms = today_ + 86400000;
                        case 'yesterday', o.ms = today_ - 86400000;
                        otherwise
                            [o.ms, g] = date_parse_(x, in);
                            if isempty(f) && ~isempty(g), f = g; end
                    end
                elseif ~isempty(from)
                    x = double(x);
                    switch from
                        case 'datenum', o.ms = (x - 719529) * 86400000;
                        case 'posixtime', o.ms = x * 1000;
                        case 'epochtime'
                            o.ms = x * 1000; if ~isempty(pivot), o.ms = o.ms + pivot.ms; end
                        case {'excel', 'excel1900'}, o.ms = (x - 25569) * 86400000;
                        case 'excel1904', o.ms = (x - 24107) * 86400000;
                        case 'juliandate', o.ms = (x - 2440587.5) * 86400000;
                        case 'modifiedjuliandate', o.ms = (x - 40587) * 86400000;
                        case 'yyyymmdd', o.ms = date_stamp_(floor(x / 10000), mod(floor(x / 100), 100), mod(x, 100), 0, 0, 0);
                        otherwise, error('MATLAB:datetime:InvalidConvertFrom', 'Unknown date type ''%s''.', from);
                    end
                    o.ms = round(o.ms * 1000) / 1000;
                elseif isnumeric(x) && any(size(x, 2) == [3 6])
                    x = double(x); if size(x, 2) == 3, x(1, 6) = 0; end
                    o.ms = date_stamp_(x(:, 1), x(:, 2), x(:, 3), x(:, 4), x(:, 5), x(:, 6));
                elseif isempty(x)
                    o.ms = zeros(size(x));
                elseif isnumeric(x) && all(isnan(x(:)))
                    o.ms = double(x);
                elseif isnumeric(x) && all(isinf(x(:)))
                    o.ms = double(x);
                else
                    error('MATLAB:datetime:InvalidInput', 'Specify text, a date vector, or separate year, month and day values. To convert other numbers use ''ConvertFrom''.');
                end
            elseif numel(a) >= 3
                a = cellfun(@double, a, 'UniformOutput', false);
                b = {0, 0, 0, 0}; b(1:numel(a) - 3) = a(4:end);
                o.ms = date_stamp_(a{1:3}, b{1:3}) + b{4};
            else
                error('MATLAB:datetime:InvalidInput', 'Specify text, a date vector, or separate year, month and day values.');
            end
            if ~isempty(f), o.Format = f; end
            if ~isempty(z), o.TimeZone = z; end
        end
        function o = set.Format(o, f)
            f = char(f);
            if any(strcmpi(f, {'default', 'defaultdate'})), f = ''; end
            o.Format = f;
        end
        function o = set.TimeZone(o, z)
            z = char(z); t = local_(o);
            zone_offset_(0, z);
            if isempty(z), o.ms = t; elseif isempty(o.TimeZone), o.ms = t - zone_offset_(t - zone_offset_(t, z), z); end
            o.TimeZone = z;
        end
        function v = get.Format(o)
            v = o.Format;
            if isempty(v)
                t = local_(o); if all(isnan(t(:)) | mod(t(:), 86400000) == 0), v = 'dd-MMM-uuuu'; else, v = 'dd-MMM-uuuu HH:mm:ss'; end
            end
        end
        function v = get.Year(o), v = field_(o, 1); end
        function v = get.Month(o), v = field_(o, 2); end
        function v = get.Day(o), v = field_(o, 3); end
        function v = get.Hour(o), v = field_(o, 4); end
        function v = get.Minute(o), v = field_(o, 5); end
        function v = get.Second(o), v = field_(o, 6); end
        function o = set.Year(o, v), o = put_(o, 1, v); end
        function o = set.Month(o, v), o = put_(o, 2, v); end
        function o = set.Day(o, v), o = put_(o, 3, v); end
        function o = set.Hour(o, v), o = put_(o, 4, v); end
        function o = set.Minute(o, v), o = put_(o, 5, v); end
        function o = set.Second(o, v), o = put_(o, 6, v); end

        function c = cellstr(o, f)
            if nargin < 2, f = o.Format; end
            c = date_text_(local_(o), char(f));
        end
        function r = isnat(o), r = isnan(o.ms); end
        function r = plus(a, b), r = shift_(a, b, 1); end
        function r = minus(a, b)
            if isa(b, 'datetime') || istext_(b)
                [a, b] = pair_(a, b); r = duration(0, 0, 0, a - b);
            else
                r = shift_(a, b, -1);
            end
        end
        function r = colon(a, s, b)
            if nargin < 3, b = s; s = caldays(1); end
            r = either_(a, b); [x, y] = pair_(a, b);
            if isa(s, 'calendarDuration')
                % Steps are counted from the start, so that month ends do not drift.
                r.ms = x; k = 0; v = zeros(1, 0);
                up = 1; w = shift_(r, s, 1); if w.ms < x, up = -1; end
                if w.ms == x, error('MATLAB:datetime:colon', 'The step must not be zero.'); end
                n = ceil((y - x) / (w.ms - x)) + 2;
                if n > 0
                    q = shift_(r, s .* (0:n), 1); v = q.ms;
                    if up > 0, v = v(v <= y); else, v = v(v >= y); end
                end
                r.ms = v;
            else
                r.ms = x:span_(duration(s)):y;
            end
        end
        function o = sum(varargin), error('MATLAB:datetime:sum', 'The sum of datetimes is not defined.'); end

        function v = year(o), v = field_(o, 1); end
        function v = quarter(o), v = ceil(field_(o, 2) / 3); end
        function v = month(o, how)
            v = field_(o, 2);
            if nargin > 1
                switch lower(char(how))
                    case 'name', v = cellstr(o, 'MMMM');
                    case 'shortname', v = cellstr(o, 'MMM');
                    case 'monthofyear'
                    otherwise, error('MATLAB:datetime:InvalidComponent', 'Unknown kind of month ''%s''.', how);
                end
            end
        end
        function v = week(o, how)
            j = datetime(field_(o, 1), 1, 1);
            v = floor((floor(local_(o) / 86400000) - floor(j.ms / 86400000) + weekday(j) - 1) / 7) + 1;
            if nargin > 1 && strcmpi(how, 'iso-weekofyear')
                t = local_(o) / 86400000; t = floor(t) - mod(floor(t) + 3, 7) + 3;
                u = datetime(0, 0, 0); u.ms = t * 86400000; y = datetime(field_(u, 1), 1, 1);
                v = floor((t - y.ms / 86400000) / 7) + 1;
            end
        end
        function v = day(o, how)
            if nargin < 2, how = 'dayofmonth'; end
            switch lower(char(how))
                case 'dayofmonth', v = field_(o, 3);
                case 'dayofweek', v = weekday(o);
                case 'iso-dayofweek', v = mod(weekday(o) + 5, 7) + 1;
                case 'dayofyear', y = datetime(field_(o, 1), 1, 1); v = floor((local_(o) - y.ms) / 86400000) + 1;
                case 'name', v = cellstr(o, 'eeee');
                case 'shortname', v = cellstr(o, 'eee');
                otherwise, error('MATLAB:datetime:InvalidComponent', 'Unknown kind of day ''%s''.', how);
            end
        end
        function [n, s] = weekday(o, varargin)
            n = mod(floor(local_(o) / 86400000) + 4, 7) + 1;
            if nargout > 1, s = char(cellstr(o, 'eee')); end
        end
        function r = isweekend(o), n = weekday(o); r = n == 1 | n == 7; end
        function v = hour(o), v = field_(o, 4); end
        function v = minute(o), v = field_(o, 5); end
        function v = second(o, how)
            v = field_(o, 6);
            if nargin > 1 && strcmpi(how, 'secondofday'), v = mod(local_(o), 86400000) / 1000; end
        end
        function [y, m, d] = ymd(o), y = field_(o, 1); m = field_(o, 2); d = field_(o, 3); end
        function [h, m, s] = hms(o), h = field_(o, 4); m = field_(o, 5); s = field_(o, 6); end
        function d = timeofday(o), d = duration(0, 0, 0, mod(local_(o), 86400000)); end
        function varargout = datevec(o)
            v = date_fields_(local_(o));
            if nargout < 2, varargout = {v}; else, varargout = num2cell(v, 1); end
        end
        function x = datenum(o), x = local_(o) / 86400000 + 719529; end
        function s = datestr(o, varargin), s = datestr(datenum(o), varargin{:}); end
        function x = posixtime(o), x = o.ms / 1000; end
        function x = juliandate(o), x = o.ms / 86400000 + 2440587.5; end
        function x = exceltime(o), x = local_(o) / 86400000 + 25569; end
        function x = yyyymmdd(o), x = field_(o, 1) * 10000 + field_(o, 2) * 100 + field_(o, 3); end
        function x = convertTo(o, how)
            switch lower(char(how))
                case 'datenum', x = datenum(o);
                case 'posixtime', x = posixtime(o);
                case 'excel', x = exceltime(o);
                case 'juliandate', x = juliandate(o);
                case 'yyyymmdd', x = yyyymmdd(o);
                case 'epochtime', x = int64(posixtime(o));
                otherwise, error('MATLAB:datetime:InvalidConvertTo', 'Unknown date type ''%s''.', how);
            end
        end
        function d = tzoffset(o)
            d = duration(0, 0, 0, local_(o) - o.ms); d.Format = 'hh:mm';
            if isempty(o.TimeZone), d = d * NaN; end
        end
        function r = isbetween(o, a, b, how)
            if nargin < 4, how = 'closed'; end
            switch char(how)
                case 'open', r = o > a & o < b;
                case {'openleft', 'closedright'}, r = o > a & o <= b;
                case {'openright', 'closedleft'}, r = o >= a & o < b;
                otherwise, r = o >= a & o <= b;
            end
        end
        function o = dateshift(o, where, unit, k)
            if nargin < 4, k = 0; end
            unit = lower(char(unit)); where = lower(char(where));
            if istext_(k), names = {'current', 'next', 'previous', 'nearest'}; v = [0 1 -1 NaN]; k = v(strcmp(names, char(k))); end
            if strcmp(where, 'dayofweek') || strcmp(unit, 'dayofweek') || any(strcmp(unit, {'sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'weekday', 'weekend'}))
                t = floor(local_(o) / 86400000) * 86400000; o = from_local_(o, t);
                w = find(strcmp(unit, {'sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday'}));
                n = weekday(o);
                if ~isempty(w)
                    o = from_local_(o, t + (mod(w - n, 7) + 7 * k) * 86400000);
                elseif strcmp(unit, 'weekend')
                    o = from_local_(o, t + (n ~= 1) .* mod(7 - n, 7) * 86400000);
                else
                    o = from_local_(o, t + ((n == 7) * 2 + (n == 1)) * 86400000);
                end
                return
            end
            if isnan(k)
                a = dateshift(o, where, unit); b = dateshift(o, where, unit, 1);
                near = abs(b.ms - o.ms) < abs(a.ms - o.ms); o = a; o.ms(near) = b.ms(near);
                return
            end
            v = date_fields_(local_(o)); y = v(:, 1); m = v(:, 2); d = v(:, 3); z = 0 * y; t = local_(o); sz = size(o.ms);
            k = k(:); atend = strcmp(where, 'end');
            u = struct('second', 1000, 'minute', 60000, 'hour', 3600000);
            switch unit
                case 'year', s = date_stamp_(y + k + atend, z + 1, z + 1, z, z, z);
                case 'quarter', s = date_stamp_(y, 3 * (ceil(m / 3) - 1 + k + atend) + 1, z + 1, z, z, z);
                case 'month', s = date_stamp_(y, m + k + atend, z + 1, z, z, z);
                case 'week', s = date_stamp_(y, m, d - reshape(weekday(o), [], 1) + 1 + 7 * (k + atend), z, z, z);
                case 'day', s = date_stamp_(y, m, d + k + atend * strcmp(where, 'end'), z, z, z);
                case {'second', 'minute', 'hour'}, s = (floor(t(:) / u.(unit)) + k + atend) * u.(unit);
                otherwise, error('MATLAB:datetime:InvalidUnit', 'Unknown unit of time ''%s''.', unit);
            end
            % The end of a month or year is its last day; the end of a day is the next midnight.
            if atend && any(strcmp(unit, {'year', 'quarter', 'month', 'week'})), s = s - 86400000; end
            if isscalar(k) || numel(s) == prod(sz), s = reshape(s, sz); else, s = s.'; end
            o = from_local_(o, s);
        end
        function c = between(a, b, how)
            [x, y] = pair_(a, b); [x, y] = same_size_(x, y);
            p = date_fields_(x); q = date_fields_(y);
            neg = reshape(y < x, [], 1); t = p; p(neg, :) = q(neg, :); q(neg, :) = t(neg, :);
            lo = reshape(min(x, y), [], 1); hi = reshape(max(x, y), [], 1);
            m = (q(:, 1) - p(:, 1)) * 12 + q(:, 2) - p(:, 2);
            at = add_months_(lo, m); over = at > hi; m(over) = m(over) - 1; at = add_months_(lo, m);
            d = floor((hi - at) / 86400000); r = hi - at - d * 86400000;
            if nargin > 2
                switch lower(char(how))
                    case {'days', 'day'}, m = 0 * m; d = floor((hi - lo) / 86400000); r = 0 * r;
                    case {'months', 'month'}, d = 0 * d; r = 0 * r;
                    case {'years', 'year'}, m = 12 * floor(m / 12); d = 0 * d; r = 0 * r;
                    case {'weeks', 'week'}, m = 0 * m; d = 7 * floor((hi - lo) / 604800000); r = 0 * r;
                    case 'time', m = 0 * m; d = m; r = hi - lo;
                end
            end
            s = 1 - 2 * neg; c = calendarDuration(0 * m, 0 * m, 0 * m);
            c.mo = reshape(s .* m, size(x)); c.da = reshape(s .* d, size(x)); c.ms = reshape(s .* r, size(x));
        end
        function c = caldiff(o, varargin), n = numel(o.ms); c = between(o(1:n - 1), o(2:n), varargin{:}); end
        function o = NaT_(o), o.ms = NaN; end
    end
    methods (Static)
        function o = empty(varargin)
            if nargin == 0, d = [0 0]; else, d = [varargin{:}]; end
            o = datetime(zeros(d));
        end
    end
    methods (Hidden)
        function t = local_(o)
            t = o.ms;
            if ~isempty(o.TimeZone), t = t + zone_offset_(t, o.TimeZone); end
        end
        function o = from_local_(o, t)
            if ~isempty(o.TimeZone), t = t - zone_offset_(t - zone_offset_(t, o.TimeZone), o.TimeZone); end
            o.ms = t;
        end
        function v = field_(o, k), v = date_fields_(local_(o)); v = reshape(v(:, k), size(o.ms)); end
        function o = put_(o, k, v)
            f = date_fields_(local_(o)); f(:, k) = v(:);
            o = from_local_(o, reshape(date_stamp_(f(:, 1), f(:, 2), f(:, 3), f(:, 4), f(:, 5), f(:, 6)), size(o.ms)));
        end
        function [a, b] = pair_(a, b)
            if ~isa(a, 'datetime'), a = like_(b, a); end
            if ~isa(b, 'datetime'), b = like_(a, b); end
            if isempty(a.TimeZone) ~= isempty(b.TimeZone) && ~all(isnan(a.ms(:))) && ~all(isnan(b.ms(:)))
                error('MATLAB:datetime:IncompatibleTZ', 'Cannot combine or compare a datetime array with a time zone with one without a time zone.');
            end
            a = a.ms; b = b.ms;
        end
        function r = like_(o, x)
            if istext_(x), r = datetime(x); if ~isempty(o.TimeZone), r.TimeZone = o.TimeZone; end
            elseif isnumeric(x) && isempty(x), r = datetime(x);
            else, error('MATLAB:datetime:InvalidComparison', 'Comparison is not defined between datetime and %s arrays.', class(x)); end
        end
        function v = axis_values_(o), v = local_(o) / 86400000 + 719529; end
    end
end
