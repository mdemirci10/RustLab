% Tables, matrices and cells in Excel workbooks and text files.
function r = isxl_(f), r = ~isempty(regexpi(char(f), '\.(xlsx|xlsm|xltx|xltm|xls|xlsb)$', 'once')); end
function [c, d] = xlraw_(file, a)
    [c, d] = xlsxread_(char(file), option_(a, 'Sheet', []), xlrange_(option_(a, 'Range', ''))); k = option_(a, 'NumHeaderLines', 0); c = c(k+1:end, :); d = d(k+1:end, :);
end
function r = xlrange_(r), if isnumeric(r) && numel(r) == 4, r = sprintf('%s%d:%s%d', xlletters_(r(2)), r(1), xlletters_(r(4)), r(3)); end, r = char(r); end
function s = xlletters_(k), s = ''; while k > 0, s = [char('A' + mod(k - 1, 26)), s]; k = floor((k - 1) / 26); end, end
function c = readcell(file, varargin)
    if isxl_(file)
        [c, d] = xlraw_(file, varargin); for k = find(d(:))', c{k} = datetime(c{k}, 'ConvertFrom', 'excel'); end
    else
        c = read_text_table_(char(file), delimiter_(varargin)); c = c(option_(varargin, 'NumHeaderLines', 0)+1:end, :); x = str2double(c); k = ~isnan(x) | strcmpi(c, 'nan'); c(k) = num2cell(x(k));
        for k = find(~k(:))', v = guess_column_(c(k), 'char'); if ~iscell(v) && ~isnumeric(v), c{k} = v; end, end
    end
    c(cellfun(@(x) isnumeric(x) && isempty(x) || ischar(x) && isempty(x), c)) = {missing};
end
function x = xlmatrix_(file, varargin)
    a = varargin; if numel(a) && mod(numel(a), 2), a = [{'Sheet'}, a]; end, [c, d] = xlraw_(file, a); t = char(option_(a, 'OutputType', 'double')); num = cellfun(@(v) isnumeric(v) && ~isempty(v) || islogical(v), c);
    if isempty(option_(a, 'Range', '')) && isempty(option_(a, 'NumHeaderLines', [])) && any(num(:)) && ~any(strcmp(t, {'string', 'char'})), k = find(any(num, 2), 1); c = c(k:end, :); num = num(k:end, :); end
    if strcmp(t, 'string'), x = strings(size(c)); x(:) = missing; for k = 1:numel(c), if ~isempty(c{k}), x(k) = string(c{k}); end, end, return, end
    if strcmp(t, 'datetime'), x = NaT(size(c)); for k = find(d(:))', x(k) = datetime(c{k}, 'ConvertFrom', 'excel'); end, return, end
    x = nan(size(c)); x(num) = cellfun(@double, c(num)); if ~strcmp(t, 'double'), x = cast(x, t); end
end
function T = xltable_(file, a)
    [c, d] = xlraw_(file, a); if isempty(c), T = table(); return, end, w = size(c, 2); text = char(option_(a, 'TextType', 'char')); heads = option_(a, 'ReadVariableNames', []); e = cellfun(@isempty, c); s = cellfun(@ischar, c);
    if isempty(heads), heads = all(s(1, :) | e(1, :)) && any(s(1, :)) && size(c, 1) > 1; end, n = cell(1, w);
    if heads, for j = 1:w, n{j} = char(string(c{1, j})); if isempty(c{1, j}), n{j} = ''; end, end, c = c(2:end, :); d = d(2:end, :); e = e(2:end, :); s = s(2:end, :); else, n(:) = {''}; end, keep = strcmp(option_(a, 'VariableNamingRule', 'modify'), 'preserve'); v = cell(1, w);
    for j = 1:w
        if isempty(n{j}), n{j} = sprintf('Var%d', j); elseif ~keep && ~isvarname(n{j}), n{j} = matlab.lang.makeValidName(n{j}); end, q = c(:, j); g = e(:, j); b = cellfun(@islogical, q);
        if all(g | d(:, j)) && ~all(g), x = NaT(size(q)); k = find(~g); x(k) = datetime(cell2mat(q(k)), 'ConvertFrom', 'excel'); elseif all(b), x = logical(cell2mat(q)); elseif ~any(s(:, j)), x = nan(size(q)); x(~g) = cellfun(@double, q(~g));
        else, x = q; for k = 1:numel(q), if isempty(q{k}), x{k} = ''; elseif d(k, j), x{k} = char(datetime(q{k}, 'ConvertFrom', 'excel')); elseif ~ischar(q{k}), x{k} = char(string(q{k})); end, end, if strcmp(text, 'string'), x = string(x); x(g) = missing; end, end
        v{j} = x;
    end
    n = unique_names_(n); if option_(a, 'ReadRowNames', false), T = table(v{2:end}, 'VariableNames', n(2:end), 'RowNames', cellstr(string(v{1}))); else, T = table(v{:}, 'VariableNames', n); end
end
function varargout = readvars(file, varargin), T = readtable(file, varargin{:}); for k = 1:max(nargout, 1), varargout{k} = T{:, k}; end, end
function xlwrite_(c, file, varargin)
    a = varargin; if numel(a) && mod(numel(a), 2), a = [{'Sheet'}, a]; end, file = char(file); if ~isempty(regexpi(file, '\.(xls|xlsb)$', 'once')), error('MATLAB:spreadsheet:book:format', 'Workbooks are written as .xlsx files only.'); end
    if ~iscell(c), if isstring(c), c = cellstr(c); elseif ischar(c), c = cellstr(c); elseif isdatetime(c), c = arrayfun(@(k) c(k), reshape(1:numel(c), size(c)), 'UniformOutput', false); else, c = num2cell(c); end, end
    d = false(size(c));
    for k = 1:numel(c)
        x = c{k}; if ischar(x) && size(x, 1) < 2 || (isnumeric(x) || islogical(x)) && isreal(x) && numel(x) < 2, continue, end
        if isdatetime(x) && isscalar(x), if isnat(x), c{k} = []; else, c{k} = exceltime(x); d(k) = true; end, elseif isstring(x) && isscalar(x), if ismissing(x), c{k} = ''; else, c{k} = char(x); end, elseif isduration(x) && isscalar(x), c{k} = days(x); elseif isa(x, 'missing'), c{k} = []; elseif iscategorical(x) && isscalar(x), c{k} = char(x); if isundefined(x), c{k} = ''; end, else, error('MATLAB:spreadsheet:sheet:value', 'A cell of a sheet holds a text, a date or a single real number.'); end
    end
    m = lower(char(option_(a, 'WriteMode', 'inplace'))); if ~any(strcmp(m, {'inplace', 'overwritesheet', 'append', 'replacefile'})), error('MATLAB:spreadsheet:WriteMode', 'WriteMode must be inplace, overwritesheet, append or replacefile.'); end
    xlsxwrite_(file, option_(a, 'Sheet', []), c, d, xlrange_(option_(a, 'Range', '')), m);
end
function xltablewrite_(T, file, a)
    T = splitvars(T); n = column_names_(T); v = columns_(T); m = height(T); if option_(a, 'WriteRowNames', false), n = [{'Row'} n]; v = [{T.Properties.RowNames} v]; end, c = cell(m, numel(v));
    for j = 1:numel(v), x = v{j}; if iscell(x), c(:, j) = x; else, for i = 1:m, c{i, j} = x(i); end, end, end
    if option_(a, 'WriteVariableNames', ~strcmpi(option_(a, 'WriteMode', ''), 'append')), c = [n; c]; end, k = find(cellfun(@(q) istext_(q) && any(strcmpi(char(q), {'WriteRowNames', 'WriteVariableNames', 'FileType'})), a(1:2:end))); a([2 * k - 1, 2 * k]) = []; xlwrite_(c, file, a{:});
end
function [x, t, c] = xlsread(file, varargin)
    a = {}; if nargin > 1 && ~isempty(varargin{1}), if ischar(varargin{1}) && any(varargin{1} == ':') && nargin == 2, a = {'Range', varargin{1}}; else, a = {'Sheet', varargin{1}}; end, end, if nargin > 2 && ~isempty(varargin{2}), a = [a, {'Range', varargin{2}}]; end
    [c, d] = xlraw_(file, a); s = cellfun(@ischar, c); num = ~s & ~cellfun(@isempty, c); t = repmat({''}, size(c)); t(s) = c(s); r = find(any(s, 2), 1, 'last'); k = find(any(s, 1), 1, 'last'); if isempty(r), t = {}; else, t = t(1:r, 1:k); end
    x = nan(size(c)); x(num) = cellfun(@double, c(num)); r = find(any(num, 2)); k = find(any(num, 1)); if isempty(r), x = []; else, x = x(r(1):r(end), k(1):k(end)); end, c(cellfun(@isempty, c)) = {NaN};
end
function [ok, msg] = xlswrite(file, x, varargin)
    a = {}; if nargin > 2 && ~isempty(varargin{1}), if ischar(varargin{1}) && nargin == 3 && any(varargin{1} == ':'), a = {'Range', varargin{1}}; else, a = {'Sheet', varargin{1}}; end, end, if nargin > 3 && ~isempty(varargin{2}), a = [a, {'Range', varargin{2}}]; end
    if isempty(regexp(file, '\.\w+$', 'once')), file = [file '.xlsx']; end, xlwrite_(x, file, a{:}); ok = true; msg = struct('message', '', 'identifier', '');
end
% Objects in MAT-files: the properties under the names that MATLAB gives them.
function s = matsave_(o)
    switch class(o)
        case 'datetime', s = struct('data', o.ms, 'fmt', o.Format, 'tz', o.TimeZone);
        case 'duration', s = struct('millis', o.ms, 'fmt', o.Format);
        case 'calendarDuration', s = struct('components', struct('months', o.mo, 'days', o.da, 'millis', o.ms), 'fmt', o.Format);
        case 'categorical', n = numel(o.cats); k = o.codes; k(isnan(k)) = 0; t = 'uint8'; if n > 65534, t = 'uint32'; elseif n > 254, t = 'uint16'; end, s = struct('categoryNames', {{}}, 'codes', cast(k, t), 'isOrdinal', logical(o.ordinal), 'isProtected', logical(o.protected)); s.categoryNames = o.cats;
        case {'table', 'timetable'}, s = matsavetable_(o);
        otherwise, s = [];
    end
end
function [o, known] = matload_(c, s)
    known = true; g = @(k, d) matfield_(s, k, d);
    switch c
        case 'datetime', o = datetime(zeros(0, 1)); x = s.data; o.ms = real(x) + imag(x); z = char(g('tz', g('tmz', ''))); if ~isempty(z), o.TimeZone = 'UTC'; o.TimeZone = z; o.ms = real(x) + imag(x); end, f = char(g('fmt', '')); if ~isempty(f), o.Format = f; end
        case 'duration', o = milliseconds(double(s.millis)); f = char(g('fmt', '')); if ~isempty(f), o.Format = f; end
        case 'calendarDuration', q = s.components; o = calendarDuration(); z = zeros(max([size(q.months); size(q.days); size(q.millis)])); o.mo = q.months + z; o.da = q.days + z; o.ms = q.millis + z; f = char(g('fmt', matfield_(q, 'fmt', ''))); if ~isempty(f), o.Format = f; end
        case 'categorical', o = categorical(); k = double(s.codes); k(k == 0) = NaN; o.codes = k; o.cats = reshape(cellstr(s.categoryNames), [], 1); o.ordinal = logical(g('isOrdinal', false)); o.protected = logical(g('isProtected', false));
        case 'table', o = table(); p = g('props', struct()); o = mattable_(o, s.data, s.varnames, s.nrows, matfield_(p, 'DimensionNames', {}), p, 'VariableUnits', 'VariableDescriptions'); r = g('rownames', {}); if ~isempty(r), o.Properties.RowNames = reshape(cellstr(r), [], 1); end
        case 'timetable'
            if isfield(s, 'any'), s = s.any; end, o = timetable(); t = s.rowTimes; if isstruct(t), n = s.numRows; if isfield(t, 'sampleRate') && ~isempty(t.sampleRate) && ~isnan(t.sampleRate), t = t.origin + seconds((0:n - 1)' / t.sampleRate); else, t = t.origin + (0:n - 1)' * t.stepSize; end, end
            a = matfield_(s, 'arrayProps', struct()); o = mattable_(o, s.data, s.varNames, s.numRows, s.dimNames, a, '', ''); o = mattimes_(o, t, matfield_(s, 'varUnits', {}), matfield_(s, 'varDescriptions', {}));
        case 'containers.Map'
            q = s.serialization; k = q.keys; v = q.values; t = char(q.keyType); w = char(q.valueType); if ~iscell(k), if ischar(k), k = {k}; else, k = num2cell(k); end, end, if ~iscell(v), if ischar(v), v = {v}; else, v = num2cell(v); end, end
            o = containers.Map('KeyType', t, 'ValueType', w); for i = 1:numel(k), o(k{i}) = v{i}; end
        case 'sym', x = g('s', {}); if ~iscell(x), x = {char(x)}; end, o = sym(zeros(size(x))); for i = 1:numel(x), o(i) = str2sym(x{i}); end
        case 'function_handle_workspace', o = g('any', struct());
        otherwise, known = false; o = s;
    end
end
function v = matfield_(s, k, d), if isfield(s, k), v = s.(k); else, v = d; end, end
