% Tables, dates and categories: functions that go with the classes in ../classes.
function r = istext_(x), r = ischar(x) || isstring(x) || iscellstr(x); end
function r = isdatetime(x), r = isa(x, 'datetime'); end
function r = isduration(x), r = isa(x, 'duration'); end
function r = iscalendarduration(x), r = isa(x, 'calendarDuration'); end
function r = iscategorical(x), r = isa(x, 'categorical'); end
function r = istable(x), r = isa(x, 'table'); end
function r = istimetable(x), r = isa(x, 'timetable'); end
function r = istabular(x), r = isa(x, 'tabular_'); end
function r = isnat(x), r = false(size(x)); end

% --- dates ---
function t = NaT(varargin)
    t = datetime(0, 0, 0);
    k = find(cellfun(@istext_, varargin), 1); o = {};
    if ~isempty(k), o = varargin(k:end); varargin = varargin(1:k - 1); end
    t.ms = nan(varargin{:});
    for k = 1:2:numel(o), t.(o{k}) = o{k + 1}; end
end
function d = span_make_(x, k, f)
    if ~isnumeric(x) && ~islogical(x), error('MATLAB:duration:InvalidInput', 'Input must be numeric.'); end
    d = duration(0, 0, 0, double(x) * k); d.Format = f;
end
function d = milliseconds(x), d = span_make_(x, 1, 's'); end
function d = seconds(x), d = span_make_(x, 1000, 's'); end
function d = minutes(x), d = span_make_(x, 60000, 'm'); end
function d = hours(x), d = span_make_(x, 3600000, 'h'); end
function d = days(x), d = span_make_(x, 86400000, 'd'); end
function d = years(x), d = span_make_(x, 365.2425 * 86400000, 'y'); end
function d = calyears(x), if nargin == 0, x = 1; end, d = calendarDuration(x, 0 * x, 0 * x); end
function d = calquarters(x), if nargin == 0, x = 1; end, d = calendarDuration(0 * x, 3 * x, 0 * x); end
function d = calmonths(x), if nargin == 0, x = 1; end, d = calendarDuration(0 * x, x, 0 * x); end
function d = calweeks(x), if nargin == 0, x = 1; end, d = calendarDuration(0 * x, 0 * x, 7 * x); end
function d = caldays(x), if nargin == 0, x = 1; end, d = calendarDuration(0 * x, 0 * x, x); end
function t = datenum_time_(x), if istext_(x), t = datetime(x); else, t = datetime(x, 'ConvertFrom', 'datenum'); end, end
function v = year(x, varargin), v = year(datenum_time_(x), varargin{:}); end
function v = month(x, varargin), v = month(datenum_time_(x), varargin{:}); end
function v = day(x, varargin), v = day(datenum_time_(x), varargin{:}); end
function v = hour(x, varargin), v = hour(datenum_time_(x), varargin{:}); end
function v = minute(x, varargin), v = minute(datenum_time_(x), varargin{:}); end
function v = second(x, varargin), v = second(datenum_time_(x), varargin{:}); end
function [a, b] = same_size_(a, b)
    z = zeros(size(a)) + zeros(size(b));
    a = a + z; b = b + z;
end
function t = add_months_(t, m)
    [t, m] = same_size_(t, m);
    if isempty(t), return, end
    f = date_fields_(t); y = f(:, 1); n = f(:, 2) + m(:); z = 0 * y;
    a = date_stamp_(y, n, z + 1, z, z, z); b = date_stamp_(y, n + 1, z + 1, z, z, z);
    d = min(f(:, 3), (b - a) / 86400000);
    t = reshape(a + (d - 1) * 86400000 + mod(t(:), 86400000), size(t));
end
function r = shift_(a, b, s)
    % a + s*b for dates and lengths of time.
    if isstring(a) || isstring(b), r = string(a) + string(b); return, end
    if isa(a, 'datetime') || isa(b, 'datetime')
        if ~isa(a, 'datetime')
            if s < 0, error('MATLAB:datetime:minus', 'Cannot subtract a datetime from a value of class ''%s''.', class(a)); end
            [a, b] = deal(b, a);
        end
        if isa(b, 'datetime'), error('MATLAB:datetime:DatetimeAdditionNotDefined', 'Addition is not defined between datetime arrays.'); end
        if isa(b, 'calendarDuration')
            t = local_(a);
            t = add_months_(t, s * b.mo);
            r = from_local_(a, t + s * (b.da * 86400000 + b.ms));
        else
            r = a; r.ms = a.ms + s * span_(b);
        end
        return
    end
    a = calendar_(a); b = calendar_(b);
    r = calendarDuration(0, 0, 0);
    r.mo = a.mo + s * b.mo; r.da = a.da + s * b.da; r.ms = a.ms + s * b.ms;
end
function c = calendar_(x)
    if isa(x, 'calendarDuration'), c = x; elseif isa(x, 'duration'), c = calendarDuration(x); else, c = caldays(x); end
end
function v = span_(x)
    if isa(x, 'duration'), v = x.ms;
    elseif isnumeric(x) || islogical(x), v = double(x) * 86400000;
    elseif istext_(x), d = duration(x); v = d.ms;
    elseif isa(x, 'calendarDuration'), error('MATLAB:duration:InvalidCalendar', 'Calendar durations have no fixed length. Combine them with a datetime.');
    else, error('MATLAB:duration:InvalidInput', 'Unable to use a value of class ''%s'' as a duration.', class(x)); end
end
function varargout = time_plot_(name, varargin)
    a = varargin; j = 0; seen = 0;
    n = 0;
    for k = 1:numel(a)
        if istext_(a{k}) && ~isa(a{k}, 'mstime_'), break, end
        n = k;
    end
    if n > 1 && isscalar(a{1}) && isnumeric(a{1}) && ishghandle(a{1}), j = 1; end
    kind = {[], []};
    for k = j + 1:n
        if ~isa(a{k}, 'mstime_'), continue, end
        ax = 2 - mod(k - j, 2);
        if n - j == 1, ax = 2; end
        if any(strcmp(name, {'xline', 'xlim', 'histogram'})), ax = 1; end
        if isa(a{k}, 'duration')
            f = a{k}.Format;
            if any(f == ':'), kind{ax} = ['span:' f]; a{k} = days(a{k}); else, u = struct('s', 1000, 'm', 60000, 'h', 3600000, 'd', 86400000, 'y', 365.2425 * 86400000); a{k} = a{k}.ms / u.(f); end
        else
            kind{ax} = ''; a{k} = axis_values_(a{k});
        end
    end
    [varargout{1:nargout}] = feval(name, a{:});
    for ax = 1:2, if ischar(kind{ax}), axis_dates_(ax, kind{ax}); end, end
end
function datetick(varargin)
    if nargin && isnumeric(varargin{1}), varargin(1) = []; end
    ax = 1; f = '';
    if ~isempty(varargin) && strcmpi(varargin{1}, 'y'), ax = 2; end
    if numel(varargin) > 1 && ~any(strcmpi(varargin{2}, {'keeplimits', 'keepticks'}))
        f = varargin{2};
        if isnumeric(f)
            known = {'dd-mmm-yyyy HH:MM:SS', 'dd-mmm-yyyy', 'mm/dd/yy', 'mmm', 'm', 'mm', 'mm/dd', 'dd', 'ddd', 'd', 'yyyy', 'yy', 'mmmyy', 'HH:MM:SS', 'HH:MM:SS PM', 'HH:MM', 'HH:MM PM'};
            f = known{min(f + 1, numel(known))};
        end
        % datestr codes to the codes of datetime.
        f = strrep(strrep(f, 'MM', char(1)), 'SS', 'ss');
        f = strrep(strrep(strrep(f, 'mm', 'MM'), 'MMm', 'MMM'), 'm', 'M');
        f = strrep(strrep(strrep(f, 'dddd', 'eeee'), 'ddd', 'eee'), char(1), 'mm');
        if contains(f, 'PM'), f = strrep(strrep(f, 'PM', 'a'), 'HH', 'hh'); end
        f = strrep(f, 'FFF', 'SSS');
    end
    axis_dates_(ax, f);
end
function xtickformat(varargin), tick_format_(1, varargin{:}); end
function ytickformat(varargin), tick_format_(2, varargin{:}); end
function tick_format_(ax, varargin)
    f = char(varargin{end});
    if any(f == '%') || any(strcmp(f, {'auto', 'usd', 'eur', 'gbp', 'jpy', 'percentage', 'degrees'}))
        names = {'usd', 'eur', 'gbp', 'jpy', 'percentage', 'degrees'}; codes = {'$%,.2f', '€%,.2f', '£%,.2f', '¥%,d', '%g%%', '%g°'};
        k = find(strcmp(f, names)); if ~isempty(k), f = strrep(codes{k}, ',', ''); end
        if strcmp(f, 'auto'), return, end
        if ax == 1, t = xticks(); else, t = yticks(); end
        l = arrayfun(@(v) sprintf(f, v), t, 'UniformOutput', false);
        if ax == 1, xticks(t); xticklabels(l); else, yticks(t); yticklabels(l); end
    else
        axis_dates_(ax, f);
    end
end
function m = missing(), m = "<missing>"; end

% --- helpers of the table classes ---
function n = unique_names_(n)
    for k = 1:numel(n)
        b = n{k}; i = 0;
        while any(strcmp(n{k}, n(1:k - 1))), i = i + 1; n{k} = sprintf('%s_%d', b, i); end
    end
end
function v = row_(v, k)
    if ndims(v) > 2, d = size(v); v = reshape(v(k, :), [numel(k) d(2:end)]); else, v = v(k, :); end
end
function r = blank_like_(v, n)
    % n rows of missing values, or zeros where the class has none.
    w = max(size(v, 2), 1);
    if iscell(v), r = repmat({''}, n, w); elseif isstring(v), r = strings(n, w); r(:) = missing;
    elseif isa(v, 'datetime'), r = v(zeros(1, 0)); r.ms = nan(n, w); elseif isa(v, 'duration'), r = v; r.ms = nan(n, w);
    elseif isa(v, 'categorical'), r = v; r.codes = nan(n, w); elseif islogical(v), r = false(n, w); elseif isfloat(v), r = nan(n, w, class(v)); elseif ischar(v), r = repmat(' ', n, w);
    elseif isnumeric(v), r = zeros(n, w, class(v)); elseif isstruct(v), r = repmat(v(1), n, w); elseif isa(v, 'tabular_'), r = row_or_missing_(v, zeros(n, 1)); else, r = v; end
end
function r = row_or_missing_(v, k)
    if all(k > 0), r = row_(v, k); return, end
    if isa(v, 'tabular_'), c = columns_(v); for j = 1:numel(c), c{j} = row_or_missing_(c{j}, k); end, r = table(c{:}, 'VariableNames', column_names_(v)); return, end
    r = blank_like_(v, numel(k)); f = k > 0; if any(f), r(f, :) = v(k(f), :); end
end
function v = pad_column_(v, n)
    m = size(v, 1);
    if isnumeric(v) || islogical(v), if n > m, v(n, :) = zeros(1, max(1, size(v, 2)), class_or_double_(v)); end
    elseif iscell(v), if iscellstr(v), x = {''}; else, x = {[]}; end, v(m + 1:n, :) = x;
    else, v = [v; blank_like_(v, n - m)]; end
end
function c = class_or_double_(v), c = class(v); if islogical(v), c = 'double'; end, end
function v = put_column_(v, k, x, n)
    if size(v, 1) < n, v = pad_column_(v, n); end
    if iscell(v)
        if iscell(x), if isscalar(x), v(k, :) = x; else, v(k, :) = x; end, elseif ischar(x) && size(x, 1) == 1 || isscalar(x) || isscalar(k), if isstring(x), x = char(x); end, v(k, :) = {x}; else, v(k, :) = cellstr(x); end
    else
        if iscell(x), if isstring(v) || isa(v, 'categorical'), x = string(x); elseif isscalar(x), x = x{1}; end, end
        if ischar(x) && ~ischar(v), x = string(x); end
        if islogical(v) && isnumeric(x), v = double(v); end
        v(k, :) = x;
    end
end
function v = cell_column_(c)
    % The contents of a column of cells as one array when they allow it.
    v = c; if isempty(c), return, end
    k = c{1};
    if ischar(k), return, end
    if isstring(k) && isscalar(k) && all(cellfun(@(x) istext_(x) && ~iscell(x), c)), v = string(cellfun(@char, c, 'UniformOutput', false)); return, end
    if ~(isnumeric(k) || islogical(k) || isobject(k)) || isempty(k) || size(k, 1) ~= 1, return, end
    w = size(k, 2);
    if all(cellfun(@(x) (strcmp(class(x), class(k)) || (isnumeric(x) && isnumeric(k)) || (islogical(x) && isnumeric(k)) || (isnumeric(x) && islogical(k))) && size(x, 1) == 1 && size(x, 2) == w, c)), v = vertcat(c{:}); end
end
function c = num2cell_text_(v), if isstring(v) || ischar(v), c = cellstr(v); else, c = num2cell(v); end, end
function k = kind_(v)
    if islogical(v), k = 'logical'; elseif isnumeric(v), k = 'number'; elseif iscell(v), k = 'cell'; if iscellstr(v), k = 'text'; end, else, k = class(v); end
end
function r = is_type_(v, t)
    switch t
        case 'numeric', r = isnumeric(v); case 'cellstr', r = iscellstr(v); case 'text', r = istext_(v); otherwise, r = isa(v, t);
    end
end
function s = vartype(t), s = struct('vartype_', char(t)); end
function s = timerange(a, b, how)
    if nargin < 3, how = 'openright'; end
    if istext_(a), a = datetime(a); end, if istext_(b), b = datetime(b); end
    s = struct('timerange_', char(how), 'a', a, 'b', b);
end
function r = isbetween_(t, s)
    a = s.a; b = s.b; if isinf(a), a = -Inf; else, a = a.ms; end, if isinf(b), b = Inf; else, b = b.ms; end, t = t.ms;
    switch s.timerange_
        case 'open', r = t > a & t < b; case {'closed'}, r = t >= a & t <= b; case {'openleft', 'closedright'}, r = t > a & t <= b; otherwise, r = t >= a & t < b;
    end
end
function g = gone_(v)
    if iscell(v), g = cellfun(@(x) ischar(x) && isempty(x), v); elseif ischar(v), g = all(v == ' ', 2); elseif isa(v, 'tabular_'), g = any(ismissing(v), 2);
    elseif isfloat(v) || isstring(v) || isobject(v), g = ismissing(v); else, g = false(size(v)); end
end
function r = rank_(v)
    g = gone_(v); [~, ~, r] = unique(v(:)); r = double(r); r(g(:)) = NaN;
end
function [i, j] = matches_(p, q)
    % Row pairs with equal keys, sorted by key.
    i = zeros(0, 1); j = i; p(isnan(p)) = Inf; q(isnan(q)) = -Inf;
    [~, ~, c] = unique([p; q], 'rows'); a = c(1:size(p, 1)); b = c(size(p, 1) + 1:end);
    m = max([c; 0]); [~, sb] = sort(b); nb = accumarray(b(:), 1, [m 1]); at = cumsum([0; nb]); [~, sa] = sort(a);
    n = nb(a(sa)); n = n(:); i = repelem(sa(:), n); if isempty(i), i = zeros(0, 1); j = i; return, end
    s = at(a(sa)); s = s(:); k = cumsum([0; n]); o = (1:k(end)).' - repelem(k(1:end - 1), n); j = sb(repelem(s, n) + o); j = j(:);
end
function v = text_or_same_(b), if isstring(b), v = char(b); else, v = b; end, end
function v = bin_(v, b)
    if isnumeric(b) || isa(b, 'mstime_')
        if isscalar(b) && isnumeric(b), lo = min(v); hi = max(v); b = linspace(lo, hi, b + 1); end
        v = discretize(v, b); return
    end
    switch b
        case {'year', 'quarter', 'month', 'week', 'day', 'hour', 'minute', 'second'}
            v = dateshift(v, 'start', b); f = struct('year', 'yyyy', 'quarter', 'yyyy QQQ', 'month', 'MMM-yyyy', 'week', 'dd-MMM-yyyy', 'day', 'dd-MMM-yyyy', 'hour', 'dd-MMM-yyyy HH:mm', 'minute', 'dd-MMM-yyyy HH:mm', 'second', 'dd-MMM-yyyy HH:mm:ss');
            [u, ~, j] = unique(v); v = categorical(j(:), 1:numel(u), cellstr(u, f.(b)), 'Ordinal', true);
        case 'monthname', n = {'January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'}; v = categorical(month(v), 1:12, n, 'Ordinal', true);
        case 'dayname', n = {'Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'}; v = categorical(weekday(v), 1:7, n, 'Ordinal', true);
        case 'monthofyear', v = month(v); case 'dayofmonth', v = day(v); case 'dayofweek', v = weekday(v); case 'hourofday', v = hour(v); case 'dayofyear', v = day(v, 'dayofyear');
        otherwise, error('MATLAB:groupsummary:InvalidGroupBin', 'Unknown kind of group bins ''%s''.', b);
    end
end
function w = reduce_(how, w)
    if isa(how, 'function_handle'), w = how(w); return, end
    switch how
        case {'mean', 'sum', 'median', 'std', 'var'}
            if isnumeric(w) || islogical(w), w = double(w); w = w(~any(isnan(w), 2) | size(w, 2) > 1, :); a = dim_arg_(how); w = feval(how, w, a{:}); else, w = feval(how, w); end
        case {'min', 'max'}, w = feval(how, w, [], 1);
        case 'range', w = max(w, [], 1) - min(w, [], 1);
        case 'mode', w = mode(w, 1);
        case 'prod', w = prod(w, 1);
        case 'nnz', w = sum(w ~= 0 & ~isnan(w), 1);
        case 'nummissing', w = sum(gone_(w), 1);
        case 'numunique', w = numel(unique(w));
        case 'count', w = size(w, 1) * ones(1, size(w, 2));
        case 'firstvalue', w = w(1, :);
        case 'lastvalue', w = w(end, :);
        otherwise, error('MATLAB:groupsummary:InvalidMethod', 'Unknown method ''%s''.', how);
    end
end
function a = dim_arg_(how), if any(strcmp(how, {'std', 'var'})), a = {0, 1}; else, a = {1}; end, end
function r = by_group_(how, v, g, n)
    d = cell(n, 1); for k = 1:n, d{k} = reduce_(how, v(g == k, :)); end
    r = vertcat(d{:}); if n == 0, r = zeros(0, 1); end
end
function v = transform_(how, v)
    if isa(how, 'function_handle'), v = how(v); return, end
    switch char(how)
        case 'zscore', v = (v - mean(v, 1)) ./ std(v, 0, 1); case 'norm', v = v ./ sqrt(sum(v .^ 2, 1)); case 'meancenter', v = v - mean(v, 1);
        case 'rescale', v = (v - min(v, [], 1)) ./ (max(v, [], 1) - min(v, [], 1)); case 'meanfill', m = mean(v, 1, 'omitnan'); for j = 1:size(v, 2), v(isnan(v(:, j)), j) = m(j); end
        case 'linearfill', v = fillmissing(v, 'linear'); otherwise, error('MATLAB:grouptransform:InvalidMethod', 'Unknown method ''%s''.', char(how));
    end
end
function n = func_name_(f), n = func2str(f); if n(1) == '@', n = 'Fun'; end, end
function v = fill_text_(v, how)
    g = gone_(v); n = size(v, 1);
    for j = 1:size(v, 2)
        if strcmp(how, 'previous'), for i = 2:n, if g(i, j) && ~g(i - 1, j), v(i, j) = v(i - 1, j); g(i, j) = false; end, end
        elseif strcmp(how, 'next'), for i = n - 1:-1:1, if g(i, j) && ~g(i + 1, j), v(i, j) = v(i + 1, j); g(i, j) = false; end, end, end
    end
end
function v = blank_column_(t, n)
    switch t
        case {'double', 'doublenan'}, v = zeros(n, 1) + strcmp(t, 'doublenan') * 0; if strcmp(t, 'doublenan'), v(:) = NaN; end
        case {'single', 'int8', 'int16', 'int32', 'int64', 'uint8', 'uint16', 'uint32', 'uint64'}, v = zeros(n, 1, t);
        case 'logical', v = false(n, 1); case 'string', v = strings(n, 1); v(:) = missing; case 'cellstr', v = repmat({''}, n, 1); case 'cell', v = cell(n, 1);
        case 'datetime', v = NaT(n, 1); case 'duration', v = seconds(zeros(n, 1)); v.Format = 'hh:mm:ss'; case 'categorical', v = categorical(repmat({''}, n, 1)); case 'char', v = repmat(' ', n, 1);
        otherwise, error('MATLAB:table:InvalidVariableTypes', 'Unknown variable type ''%s''.', t);
    end
end

% --- making tables ---
function T = array2table(a, varargin)
    b = inputname(1); if isempty(b), b = 'Var'; end
    if ~(isnumeric(a) || islogical(a) || ischar(a) || iscell(a) || isstring(a) || isobject(a)) || ndims(a) > 2, error('MATLAB:array2table:Mismatch', 'The input must be a matrix.'); end
    w = size(a, 2); c = cell(1, w); for k = 1:w, c{k} = a(:, k); end
    n = {}; if ~any(cellfun(@(q) istext_(q) && ~iscell(q) && strcmpi(q, 'VariableNames'), varargin)), n = {'VariableNames', arrayfun(@(k) sprintf('%s%d', b, k), 1:w, 'UniformOutput', false)}; end
    if w == 0, T = table('Size', [size(a, 1) 0], 'VariableTypes', {}); else, T = table(c{:}, varargin{:}, n{:}); end
end
function T = cell2table(a, varargin)
    b = inputname(1); if isempty(b), b = 'Var'; end
    if ~iscell(a), error('MATLAB:cell2table:NonCell', 'The input must be a cell array.'); end
    w = size(a, 2); c = cell(1, w); for k = 1:w, c{k} = cell_column_(a(:, k)); end
    n = {}; if ~any(cellfun(@(q) istext_(q) && ~iscell(q) && strcmpi(q, 'VariableNames'), varargin)), n = {'VariableNames', arrayfun(@(k) sprintf('%s%d', b, k), 1:w, 'UniformOutput', false)}; end
    if w == 0, T = table(); else, T = table(c{:}, varargin{:}, n{:}); end
end
function T = struct2table(s, varargin)
    if ~isstruct(s), error('MATLAB:struct2table:NonStruct', 'The input must be a structure array.'); end
    n = fieldnames(s).'; c = cell(1, numel(n)); arr = numel(s) ~= 1; a = varargin;
    k = find(cellfun(@(q) ischar(q) && strcmpi(q, 'AsArray'), a), 1); if ~isempty(k), arr = arr || a{k + 1}; a(k:k + 1) = []; end
    for k = 1:numel(n), if arr, v = reshape({s.(n{k})}, [], 1); c{k} = cell_column_(v); else, c{k} = s.(n{k}); end, end
    if ~arr && any(cellfun(@(v) ischar(v), c)), h = cellfun(@(v) size(v, 1), c); if all(h == 1), for k = 1:numel(c), if ischar(c{k}), c{k} = c(k); end, end, end, end
    T = table(c{:}, 'VariableNames', n, a{:});
end
function [g, varargout] = findgroups(varargin)
    r = []; first = varargin{1};
    for k = 1:nargin, v = varargin{k}; if ischar(v), v = cellstr(v); end, r(:, k) = rank_(v(:)); end
    bad = any(isnan(r), 2); [~, i, j] = unique(r(~bad, :), 'rows'); g = nan(size(r, 1), 1); g(~bad) = j; at = find(~bad); at = at(i);
    for k = 1:nargin, v = varargin{k}; if ischar(v), v = cellstr(v); end, w = v(at); if isrow(v), w = reshape(w, 1, []); else, w = w(:); end, varargout{k} = w; end
    if isrow(first) && ~isscalar(first), g = g.'; end
end
function varargout = splitapply(f, varargin)
    g = varargin{end}(:); a = varargin(1:end - 1); if isscalar(a) && isa(a{1}, 'tabular_'), a = columns_(a{1}); end
    n = max(g); out = max(nargout, 1); r = cell(n, out);
    if ~isequal(unique(g(~isnan(g))), (1:n).'), error('MATLAB:splitapply:InvalidGroupNums', 'Group numbers must be positive integers without gaps.'); end
    for k = 1:n
        b = a; for j = 1:numel(a), if isrow(a{j}) && numel(g) > 1, b{j} = a{j}(g == k); else, b{j} = row_(a{j}, find(g == k)); end, end
        [r{k, 1:out}] = f(b{:});
    end
    varargout = cell(1, out); for j = 1:out, varargout{j} = vertcat(r{:, j}); end
end
function varargout = groupsummary(x, g, varargin)
    how = {}; if ~isempty(varargin), how = varargin{1}; if ~iscell(how), how = {how}; end, end
    if ~iscell(g) || iscellstr(g), g = {g}; end
    [k, b] = findgroups(g{1}); n = max([k(:); 0]); r = [];
    for q = 1:numel(how), h = how{q}; if isstring(h), h = char(h); end, r = [r by_group_(h, x, k(:), n)]; end
    varargout = {r, b(:), accumarray(k(~isnan(k)), 1, [n 1])};
end
function varargout = groupcounts(x, varargin)
    [k, b] = findgroups(x(:)); n = accumarray(k(~isnan(k)), 1, [max([k; 0]) 1]); varargout = {n, b(:), 100 * n / sum(n)};
end
function k = discretize(x, e, varargin)
    if isnumeric(e) && isscalar(e) && isnumeric(x), lo = min(x(:)); hi = max(x(:)); s = (hi - lo) / e; if s == 0, s = 1; end, e = lo + (0:e) * s; end
    if isa(x, 'mstime_'), [x, e] = pair_(x, e); end
    k = nan(size(x)); right = any(cellfun(@(q) ischar(q) && strcmp(q, 'right'), varargin));
    for i = 1:numel(e) - 1
        if right, f = x > e(i) & x <= e(i + 1); if i == 1, f = f | x == e(1); end, else, f = x >= e(i) & x < e(i + 1); if i == numel(e) - 1, f = f | x == e(end); end, end
        k(f) = i;
    end
    if ~isempty(varargin)
        if strcmp(varargin{1}, 'categorical')
            if numel(varargin) > 1 && iscell(varargin{2}), n = varargin{2}; else, n = cell(1, numel(e) - 1); for i = 1:numel(n), c = ')'; if i == numel(n), c = ']'; end, n{i} = sprintf('[%g, %g%s', e(i), e(i + 1), c); end, end
            k = categorical(k, 1:numel(n), n, 'Ordinal', true);
        elseif isnumeric(varargin{1}), v = varargin{1}; f = ~isnan(k); r = nan(size(k)); r(f) = v(k(f)); k = r; end
    end
end
function y = anymissing(x), y = any(reshape(ismissing(x), [], 1)); end

% --- files ---
function [d, k] = option_(a, name, d)
    k = find(cellfun(@(q) (ischar(q) || isstring(q) && isscalar(q)) && strcmpi(q, name), a), 1); if ~isempty(k), d = a{k + 1}; end
end
function T = readtable(file, varargin)
    if isxl_(file), T = xltable_(file, varargin); return, end
    T = cells_to_table_(read_text_table_(char(file), delimiter_(varargin)), varargin{:});
end
function T = readtimetable(file, varargin), T = table2timetable(readtable(file, varargin{:})); end
function d = delimiter_(a)
    d = char(option_(a, 'Delimiter', ''));
    names = {'comma', 'tab', 'space', 'semi', 'bar'}; codes = {',', '\t', ' ', ';', '|'}; k = find(strcmp(d, names)); if ~isempty(k), d = codes{k}; end
end
function T = cells_to_table_(c, varargin)
    a = varargin; skip = option_(a, 'NumHeaderLines', option_(a, 'HeaderLines', 0)); c = c(skip + 1:end, :);
    heads = option_(a, 'ReadVariableNames', []); rn = option_(a, 'ReadRowNames', false); keep = strcmp(option_(a, 'VariableNamingRule', 'modify'), 'preserve');
    text = char(option_(a, 'TextType', 'char')); w = size(c, 2);
    if isempty(c), T = table(); return, end
    if isempty(heads)
        % Headings are text above columns that hold something else, or a first row of plain words.
        first = c(1, :); num = ~isnan(str2double(first)); heads = ~any(num & ~cellfun(@isempty, first)) && size(c, 1) > 1 && ~all(cellfun(@isempty, first));
    end
    if heads, n = c(1, :); c = c(2:end, :); else, n = repmat({''}, 1, w); end
    d = cell(1, w);
    for j = 1:w
        if isempty(n{j}), n{j} = sprintf('Var%d', j); elseif ~keep && ~isvarname(n{j}), n{j} = matlab.lang.makeValidName(n{j}); end
        d{j} = guess_column_(c(:, j), text);
    end
    n = unique_names_(n);
    if rn, r = c(:, 1); T = table(d{2:end}, 'VariableNames', n(2:end), 'RowNames', r); else, T = table(d{:}, 'VariableNames', n); end
end
function v = guess_column_(c, text)
    e = cellfun(@isempty, c); v = c; x = str2double(c); gone = e | ismember(lower(c), {'nan', 'na', 'n/a'});
    if all(gone | ~isnan(x)), v = x; return, end
    if all(ismember(lower(c(~e)), {'true', 'false'})) && ~any(e), v = strcmpi(c, 'true'); return, end
    first = c{find(~e, 1)};
    if any(first(1) == '0123456789') && (sum(first == '-') == 2 || sum(first == '/') == 2 || sum(first == '.') == 2 || sum(first == ':') >= 1)
        try
            if ~any(first == '-' | first == '/' | first == '.') && sum(first == ':') >= 1, t = duration(c); else, t = datetime(c); end
            if ~any(ismissing(t(~e))), v = t; return, end
        catch
        end
    end
    if strcmp(text, 'string'), v = string(c); v(e) = missing; end
end
function write_table_(T, file, varargin)
    if isxl_(file), xltablewrite_(T, file, varargin); return, end
    a = varargin; d = delimiter_(a); if isempty(d), d = ','; elseif strcmp(d, '\t'), d = sprintf('\t'); end
    T = splitvars(T); n = column_names_(T); c = columns_(T); m = height(T); q = option_(a, 'QuoteStrings', false); if ischar(q) || isstring(q), q = strcmp(q, 'all'); end
    if option_(a, 'WriteRowNames', false), r = T.Properties.RowNames; n = [{'Row'} n]; c = [{r} c]; end
    out = cell(m, numel(c));
    for j = 1:numel(c)
        v = c{j};
        if isnumeric(v) || islogical(v), for i = 1:m, out{i, j} = sprintf('%.15g', v(i)); if strcmp(out{i, j}, 'NaN'), out{i, j} = 'NaN'; end, end
        elseif iscell(v), for i = 1:m, x = v{i}; if ~istext_(x), x = num2str(x); end, out{i, j} = quote_(char(x), d, q); end
        else, s = cellstr(string(v)); for i = 1:m, x = s{i}; if any(strcmp(x, {'<missing>', '<undefined>'})), x = ''; end, out{i, j} = quote_(x, d, q); end, end
    end
    how = 'w'; if strcmpi(option_(a, 'WriteMode', 'overwrite'), 'append'), how = 'a'; end
    f = fopen(char(file), how); if f < 0, error('MATLAB:writetable:OpenFailed', 'Unable to write to ''%s''.', char(file)); end
    if option_(a, 'WriteVariableNames', how == 'w'), fprintf(f, '%s\n', strjoin(cellfun(@(x) quote_(x, d, false), n, 'UniformOutput', false), d)); end
    for i = 1:m, fprintf(f, '%s\n', strjoin(out(i, :), d)); end
    fclose(f);
end
function s = quote_(s, d, all_), if all_ || any(s == d) || any(s == '"') || any(s == newline), s = ['"' strrep(s, '"', '""') '"']; end, end
function varargout = category_plot_(name, varargin)
    a = varargin; k = find(cellfun(@(x) isa(x, 'categorical'), a), 1); o = a{k}; n = categories(o); a{k} = reshape(double(o), size(o));
    [varargout{1:nargout}] = feval(name, a{:});
    if strcmp(name, 'barh') || (k == 2 && ~strcmp(name, 'bar')), yticks(1:numel(n)); yticklabels(n); else, xticks(1:numel(n)); xticklabels(n); end
end
function o = first_object_(a), o = a{find(cellfun(@isobject, a), 1)}; end
function writelines(lines, file, varargin)
if ~ischar(lines) && ~isstring(lines) && ~iscellstr(lines), error('MATLAB:writelines:InvalidLines', 'The first argument must be text: a string array, a character vector, or a cell array of them.'); end
mode = 'w'; e = "\n"; if ispc, e = "\r\n"; end
if mod(numel(varargin), 2), error('MATLAB:writelines:NameValue', 'Options must come as names with values.'); end
for k = 1:2:numel(varargin)
    v = varargin{k+1};
    switch lower(char(varargin{k}))
        case 'writemode', mode = char(extractBefore(string(validatestring(v, {'overwrite', 'append'})), 2)); if mode == 'o', mode = 'w'; end
        case 'lineending', e = string(v);
        case 'encoding'
        otherwise, error('MATLAB:writelines:UnknownOption', 'Unknown option ''%s''. Use WriteMode, LineEnding or Encoding.', char(varargin{k}));
    end
end
f = fopen(char(file), mode);
if f < 0, error('MATLAB:writelines:FileOpen', 'Unable to open file ''%s'' for writing.', char(file)); end
s = string(lines); s = s(:);
for k = 1:numel(s), fprintf(f, '%s', char(s(k)), sprintf(char(e))); end
fclose(f);
end
