classdef (TableLike = 'data') tabular_
    % What table and timetable share.
    properties (Hidden)
        data = cell(1, 0)
        names = cell(1, 0)
        rows = 0
        rownames = {}
        times = []
        dimnames = {'Row', 'Variables'}
        meta = struct('Description', '', 'UserData', [], 'VariableUnits', {{}}, 'VariableDescriptions', {{}})
    end
    methods (Hidden)
        % For MAT-files.
        function s = matsavetable_(o)
            m = o.meta; w = numel(o.data); none = cell(1, 0); e = struct();
            if isa(o, 'table')
                p = struct('useVariableNamesOriginal', false, 'useDimensionNamesOriginal', false, 'CustomProps', e, 'VariableCustomProps', e, 'versionSavedFrom', 4, 'minCompatibleVersion', 1, 'incompatibilityMsg', '', 'VersionSavedFrom', 4, 'Description', m.Description, 'VariableNamesOriginal', [], 'DimensionNames', [], 'DimensionNamesOriginal', [], 'UserData', [], 'VariableDescriptions', [], 'VariableUnits', [], 'VariableContinuity', []);
                p.VariableNamesOriginal = none; p.DimensionNames = o.dimnames; p.DimensionNamesOriginal = none; p.UserData = m.UserData; p.VariableDescriptions = m.VariableDescriptions; p.VariableUnits = m.VariableUnits;
                s = struct('data', [], 'ndims', 2, 'nrows', o.rows, 'rownames', [], 'nvars', w, 'varnames', [], 'props', p); s.data = o.data; s.rownames = o.rownames; s.varnames = o.names;
            else
                a = struct('Description', m.Description, 'UserData', [], 'TableCustomProperties', e); a.UserData = m.UserData;
                q = struct('CustomProps', e, 'VariableCustomProps', e, 'versionSavedFrom', 6, 'minCompatibleVersion', 2, 'incompatibilityMsg', '', 'arrayProps', a, 'data', [], 'numDims', 2, 'dimNames', [], 'numRows', o.rows, 'rowTimes', [], 'numVars', w, 'varNames', [], 'useVarNamesOrig', false, 'useDimNamesOrig', false, 'dimNamesOrig', [], 'varNamesOrig', [], 'varDescriptions', [], 'varUnits', [], 'timeEvents', [], 'varContinuity', []);
                q.data = o.data; q.dimNames = o.dimnames; q.rowTimes = o.times; q.varNames = o.names; q.dimNamesOrig = none; q.varNamesOrig = none; q.varDescriptions = m.VariableDescriptions; q.varUnits = m.VariableUnits; s = struct('any', q);
            end
        end
        function o = mattable_(o, d, n, m, dims, p, units, desc)
            o.data = reshape(d, 1, []); o.names = reshape(cellstr(n), 1, []); o.rows = double(m); if numel(dims) == 2, o.dimnames = reshape(cellstr(dims), 1, []); end
            q = o.meta; q.Description = char(matfield_(p, 'Description', '')); q.UserData = matfield_(p, 'UserData', []); if ~isempty(units), q.VariableUnits = matfield_(p, units, {}); q.VariableDescriptions = matfield_(p, desc, {}); end, o.meta = q;
        end
        function o = mattimes_(o, t, units, desc), o.times = reshape(t, [], 1); q = o.meta; q.VariableUnits = units; q.VariableDescriptions = desc; o.meta = q; end
        function T = build_(T, a, names)
            n = {}; rn = {}; sz = []; ty = {}; k = 1;
            while k < numel(a)
                if istext_(a{k}) && ~iscell(a{k}) && isrow(char(a{k}))
                    hit = true;
                    switch lower(char(a{k}))
                        case 'variablenames', n = cellstr(a{k + 1});
                        case 'rownames', rn = cellstr(a{k + 1});
                        case 'size', sz = a{k + 1};
                        case 'variabletypes', ty = cellstr(a{k + 1});
                        case 'dimensionnames', T.dimnames = cellstr(a{k + 1});
                        otherwise, hit = false;
                    end
                    if hit, a(k:k + 1) = []; names(k:min(k + 1, numel(names))) = []; continue, end
                end
                k = k + 1;
            end
            if ~isempty(sz)
                if isscalar(ty), ty = repmat(ty, 1, sz(2)); end
                if numel(ty) ~= sz(2), error('MATLAB:table:InvalidVariableTypes', 'Specify one type for each variable.'); end
                a = cell(1, sz(2));
                for k = 1:sz(2), a{k} = blank_column_(ty{k}, sz(1)); end
                names = repmat({''}, 1, sz(2)); T.rows = sz(1);
            end
            for k = 1:numel(a)
                if ischar(a{k}) && size(a{k}, 1) == 1 && numel(a) > 1 && size(a{1}, 1) ~= 1, error('MATLAB:table:InvalidInput', 'Unknown option ''%s''.', a{k}); end
                if isa(a{k}, 'function_handle'), error('MATLAB:table:InvalidInput', 'A function handle cannot be a table variable.'); end
                if k == 1 && isempty(sz), T.rows = size(a{1}, 1); end
                if size(a{k}, 1) ~= T.rows, error('MATLAB:table:UnequalVarLengths', 'All table variables must have the same number of rows.'); end
            end
            T.data = reshape(a, 1, []);
            if isempty(n)
                n = names;
                for k = 1:numel(a), if k > numel(n) || isempty(n{k}), n{k} = sprintf('Var%d', k); end, end
                n = unique_names_(n(1:numel(a)));
            elseif numel(n) ~= numel(a)
                error('MATLAB:table:IncorrectNumberOfVarNames', 'The VariableNames property must contain one name for each variable in the table.');
            end
            T = put_names_(T, n);
            if ~isempty(rn), T = put_rownames_(T, rn); end
        end
        function T = put_names_(T, n)
            n = reshape(cellstr(n), 1, []);
            if numel(n) ~= numel(T.data), error('MATLAB:table:IncorrectNumberOfVarNames', 'The VariableNames property must contain one name for each variable in the table.'); end
            if any(cellfun(@isempty, n)), error('MATLAB:table:ZeroLengthVarName', 'Variable names must not be empty.'); end
            [~, i] = unique(n); if numel(i) < numel(n), k = setdiff(1:numel(n), i); error('MATLAB:table:DuplicateVarNames', 'Duplicate table variable name: ''%s''.', n{k(1)}); end
            T.names = n;
        end
        function T = put_rownames_(T, n)
            n = reshape(cellstr(n), [], 1);
            if ~isempty(n) && numel(n) ~= T.rows, error('MATLAB:table:IncorrectNumberOfRowNames', 'The RowNames property must contain one name for each row in the table.'); end
            if numel(unique(n)) < numel(n), error('MATLAB:table:DuplicateRowNames', 'Row names must be unique.'); end
            T.rownames = n;
        end
        function n = column_names_(T), n = T.names; end
        function c = columns_(T), c = T.data; end
        function T = make_(T, data, names)
            % The same kind of table with other variables.
            T.data = data; T.names = names;
            T.meta.VariableUnits = {}; T.meta.VariableDescriptions = {};
        end
        function k = vars_(T, s)
            % Positions of the selected variables.
            n = numel(T.names);
            if ischar(s) && isequal(s, ':'), k = 1:n; return, end
            if istext_(s)
                s = cellstr(s); [f, k] = ismember(s, T.names); k = reshape(k, 1, []);
                if ~all(f), error('MATLAB:table:UnrecognizedVarName', 'Unrecognized table variable name ''%s''.', s{find(~f, 1)}); end
            elseif isa(s, 'function_handle'), k = find(cellfun(s, T.data));
            elseif isstruct(s) && isfield(s, 'vartype_'), k = find(cellfun(@(v) is_type_(v, s.vartype_), T.data));
            elseif islogical(s), k = reshape(find(s), 1, []);
            else, k = reshape(double(s), 1, []); end
            if any(k > n | k < 1 | k ~= floor(k)), error('MATLAB:table:VarIndexOutOfRange', 'The index exceeds the number of table variables, %d.', n); end
        end
        function k = rows_(T, s)
            if ischar(s) && isequal(s, ':'), k = (1:T.rows).'; return, end
            if isstruct(s) && isfield(s, 'timerange_')
                k = find(isbetween_(T.times, s)); return
            end
            if isa(s, 'mstime_') && ~isempty(T.times), [f, k] = ismember(s, T.times); k = k(f); return, end
            if istext_(s)
                s = cellstr(s);
                if ~isempty(T.times), [f, k] = ismember(datetime(s), T.times); k = k(f); return, end
                [f, k] = ismember(s, T.rownames);
                if ~all(f), error('MATLAB:table:UnrecognizedRowName', 'Unrecognized table row name ''%s''.', s{find(~f, 1)}); end
            elseif islogical(s)
                if numel(s) > T.rows && any(s(T.rows + 1:end)), error('MATLAB:table:RowIndexOutOfRange', 'The index exceeds the number of table rows, %d.', T.rows); end
                k = find(s);
            else, k = double(s); end
            k = k(:);
        end
        function T = sub_(T, r, c)
            c = vars_(T, c); whole = ischar(r) && isequal(r, ':');
            [u, i] = unique(c); if numel(u) < numel(c), n = unique_names_(T.names(c)); else, n = T.names(c); end
            T.data = T.data(c); T.names = n;
            for f = {'VariableUnits', 'VariableDescriptions'}, if ~isempty(T.meta.(f{1})), T.meta.(f{1}) = T.meta.(f{1})(c); end, end
            if ~whole, T = take_(T, rows_(T, r)); end
        end
        function T = take_(T, k)
            if any(k > T.rows | k < 1), error('MATLAB:table:RowIndexOutOfRange', 'The index exceeds the number of table rows, %d.', T.rows); end
            for j = 1:numel(T.data), T.data{j} = row_(T.data{j}, k); end
            if ~isempty(T.rownames)
                T.rownames = T.rownames(k);
                if numel(unique(T.rownames)) < numel(k), T.rownames = unique_names_(T.rownames.').'; end
            end
            if ~isempty(T.times), T.times = T.times(k); end
            T.rows = numel(k);
        end
        function T = grow_(T, n)
            for j = 1:numel(T.data), if size(T.data{j}, 1) < n, T.data{j} = pad_column_(T.data{j}, n); end, end
            if ~isempty(T.rownames), for k = numel(T.rownames) + 1:n, T.rownames{k, 1} = sprintf('Row%d', k); end, end
            if isa(T, 'timetable') && numel(T.times) < n, if isa(T.times, 'datetime'), T.times(numel(T.times) + 1:n, 1) = NaT; else, T.times(numel(T.times) + 1:n, 1) = seconds(NaN); end, end
            T.rows = max(T.rows, n);
        end
        function P = props_(T)
            P = struct('Description', T.meta.Description, 'UserData', [], 'DimensionNames', {T.dimnames}, 'VariableNames', {T.names}, 'VariableDescriptions', {T.meta.VariableDescriptions}, 'VariableUnits', {T.meta.VariableUnits});
            P.UserData = T.meta.UserData;
            if isa(T, 'timetable'), P.RowTimes = T.times; else, P.RowNames = T.rownames; end
        end
        function T = put_props_(T, P)
            if ~isequal(P.VariableNames, T.names), T = put_names_(T, P.VariableNames); end
            T.dimnames = reshape(cellstr(P.DimensionNames), 1, []);
            if isfield(P, 'RowNames'), if ~isequal(P.RowNames, T.rownames), T = put_rownames_(T, P.RowNames); end, else, T.times = P.RowTimes(:); end
            for f = {'Description', 'UserData', 'VariableUnits', 'VariableDescriptions'}, T.meta.(f{1}) = P.(f{1}); end
        end
        function v = concat_(T, c)
            % The contents of several variables side by side.
            c = T.data(c);
            if isempty(c), v = zeros(T.rows, 0); return, end
            kinds = cellfun(@(x) kind_(x), c, 'UniformOutput', false);
            if numel(unique(kinds)) > 1 && ~all(ismember(kinds, {'number', 'logical'})) && ~all(ismember(kinds, {'string', 'text', 'categorical'})) && ~all(ismember(kinds, {'number', 'logical', 'duration'}))
                k = find(~strcmp(kinds, kinds{1}), 1);
                error('MATLAB:table:ExtractDataIncompatibleTypeError', 'Unable to concatenate the specified table variables ''%s'' and ''%s'': they are of types ''%s'' and ''%s''.', T.names{1}, T.names{k}, class(c{1}), class(c{k}));
            end
            v = [c{:}];
        end
    end
    methods
        function varargout = subsref(T, s)
            n = 1;
            switch s(1).type
                case '.'
                    f = s(1).subs;
                    k = find(strcmp(f, T.names), 1);
                    if ~isempty(k), v = T.data{k};
                    elseif strcmp(f, 'Properties'), v = props_(T);
                    elseif strcmp(f, T.dimnames{1}), if isa(T, 'timetable'), v = T.times; else, v = T.rownames; end
                    elseif strcmp(f, T.dimnames{2}), v = concat_(T, 1:numel(T.data));
                    elseif f(1) == '#', v = T.data{vars_(T, str2double(f(2:end)))};
                    elseif numel(s) > 1 && strcmp(s(2).type, '()') && any(strcmp(f, {'height', 'width', 'size'})), v = feval(f, T, s(2).subs{:}); n = 2;
                    else
                        near = T.names(strcmpi(f, T.names)); hint = '';
                        if ~isempty(near), hint = sprintf(' Did you mean ''%s''?', near{1}); end
                        error('MATLAB:table:UnrecognizedVarName', 'Unrecognized table variable name ''%s''.%s', f, hint);
                    end
                case '()'
                    if numel(s(1).subs) ~= 2, error('MATLAB:table:LinearSubscript', 'A table needs a row and a variable subscript, as in T(rows, variables).'); end
                    v = sub_(T, s(1).subs{:});
                otherwise
                    if numel(s(1).subs) ~= 2, error('MATLAB:table:LinearSubscript', 'A table needs a row and a variable subscript, as in T{rows, variables}.'); end
                    v = sub_(T, s(1).subs{:}); v = concat_(v, 1:numel(v.data));
            end
            if numel(s) > n, [varargout{1:max(nargout, 1)}] = subsref(v, s(n + 1:end)); else, varargout = {v}; end
        end
        function T = subsasgn(T, s, v)
            gone = isnumeric(v) && isequal(size(v), [0 0]) && numel(s) == 1;
            switch s(1).type
                case '.'
                    f = s(1).subs;
                    if strcmp(f, 'Properties')
                        T = put_props_(T, subsasgn(props_(T), s(2:end), v)); return
                    end
                    k = find(strcmp(f, T.names), 1);
                    if f(1) == '#', k = str2double(f(2:end)); f = sprintf('Var%d', k); if k <= numel(T.names), f = T.names{k}; end, end
                    if strcmp(f, T.dimnames{1}) && isempty(k)
                        if numel(s) > 1, if isa(T, 'timetable'), v = subsasgn(T.times, s(2:end), v); else, v = subsasgn(T.rownames, s(2:end), v); end, end
                        if isa(T, 'timetable'), T.times = v(:); else, T = put_rownames_(T, v); end
                        return
                    end
                    if strcmp(f, T.dimnames{2}) && isempty(k), T = subsasgn(T, substruct('{}', {':', ':'}), v); return, end
                    if gone
                        if ~isempty(k), T = drop_(T, k); end
                        return
                    end
                    if numel(s) > 1
                        if isempty(k), old = []; else, old = T.data{k}; end
                        if isempty(k) && isstring(v), old = strings(T.rows, 0); end
                        if ~isempty(old) || ~isempty(k), v = subsasgn(old, s(2:end), v); else, w = []; v = subsasgn(w, s(2:end), v); end
                        if size(v, 1) == 1 && size(v, 2) > 1 && isempty(k) && T.rows ~= 1, v = v.'; end
                        if size(v, 1) < T.rows, v = pad_column_(v, T.rows); end
                    end
                    if ischar(v) && isrow(v) && T.rows ~= 1 && ~isempty(T.data), error('MATLAB:table:RowDimensionMismatch', 'To assign to or create a variable in a table, the number of rows must match the height of the table.'); end
                    if isempty(T.data) && T.rows == 0 && isempty(T.times), T.rows = size(v, 1); end
                    if size(v, 1) > T.rows && numel(s) > 1, T = grow_(T, size(v, 1)); end
                    if size(v, 1) ~= T.rows, error('MATLAB:table:RowDimensionMismatch', 'To assign to or create a variable in a table, the number of rows must match the height of the table.'); end
                    if isempty(k), k = numel(T.data) + 1; T.names{k} = f; elseif k > numel(T.names), T.names{k} = f; end
                    T.data{k} = v;
                otherwise
                    if numel(s(1).subs) ~= 2, error('MATLAB:table:LinearSubscript', 'A table needs a row and a variable subscript, as in T(rows, variables).'); end
                    [r, c] = s(1).subs{:};
                    if numel(s) > 1
                        if strcmp(s(1).type, '()'), w = sub_(T, r, c); w = subsasgn(w, s(2:end), v); else, w = sub_(T, r, c); w = subsasgn(concat_(w, 1:numel(w.data)), s(2:end), v); end
                        T = subsasgn(T, s(1), w); return
                    end
                    if gone && strcmp(s(1).type, '()')
                        if ischar(r) && isequal(r, ':'), T = drop_(T, vars_(T, c));
                        elseif (ischar(c) && isequal(c, ':')) || numel(vars_(T, c)) == numel(T.data), k = rows_(T, r); q = (1:T.rows).'; q(k) = []; T = take_(T, q);
                        else, error('MATLAB:table:InvalidEmptyAssignment', 'Delete whole rows or whole variables.'); end
                        return
                    end
                    [T, c, new] = add_vars_(T, c, v);
                    if istext_(r) && ~isequal(r, ':') && isempty(T.times)
                        r = cellstr(r); [f, k] = ismember(r, T.rownames);
                        if ~all(f)
                            if isempty(T.rownames) && T.rows > 0, error('MATLAB:table:UnrecognizedRowName', 'Unrecognized table row name ''%s''.', r{find(~f, 1)}); end
                            m = T.rows; k = double(k); k(~f) = m + (1:sum(~f)); T.rownames = [T.rownames; reshape(r(~f), [], 1)];
                            T.rows = m; for j = 1:numel(T.data), if size(T.data{j}, 1) < max(k), T.data{j} = pad_column_(T.data{j}, max(k)); end, end, T.rows = max(k);
                        end
                    elseif ischar(r) && isequal(r, ':') && T.rows == 0 && isempty(T.times)
                        k = (1:size(v, 1)).';
                    else
                        k = rows_(T, r);
                    end
                    k = k(:);
                    if ~isempty(k) && max(k) > T.rows, T = grow_(T, max(k)); end
                    at = 0;
                    if isa(v, 'tabular_') && strcmp(s(1).type, '()')
                        if numel(v.data) ~= numel(c), error('MATLAB:table:WidthMismatch', 'The number of variables on the right side must match the number of variables on the left side.'); end
                        if ~isempty(T.times) && ~isempty(v.times), T.times(k) = v.times; end
                    end
                    for j = 1:numel(c)
                        if isa(v, 'tabular_'), x = v.data{j};
                        elseif strcmp(s(1).type, '()')
                            if ~iscell(v), error('MATLAB:table:InvalidRHS', 'The right side of an assignment to a subscripted table must be another table or a cell array.'); end
                            if isscalar(v), x = v{1}; elseif size(v, 2) ~= numel(c), error('MATLAB:table:WidthMismatch', 'The number of variables on the right side must match the number of variables on the left side.'); else, x = cell_column_(v(:, j)); end
                        else
                            w = max(size(T.data{c(j)}, 2), 1);
                            if new, w = size(v, 2) / numel(c); end
                            if size(v, 2) == 1 && ~(numel(c) == 1), x = v; elseif isscalar(v) || (ischar(v) && isrow(v)), x = v;
                            else
                                if at + w > size(v, 2), error('MATLAB:table:WidthMismatch', 'The number of columns on the right side must match the width of the variables on the left side.'); end
                                x = v(:, at + 1:at + w); at = at + w;
                            end
                        end
                        T.data{c(j)} = put_column_(T.data{c(j)}, k, x, T.rows);
                    end
            end
        end
        function T = horzcat(varargin)
            T = varargin{1};
            for i = 2:nargin
                b = varargin{i};
                if isempty(b) && isnumeric(b), continue, end
                if ~isa(b, 'tabular_'), if iscell(b), b = cell2table(b); else, error('MATLAB:table:horzcat:InvalidInput', 'Only tables can be joined with a table.'); end, end
                if isempty(T) && isnumeric(T), T = b; continue, end
                if isempty(T.data) && T.rows == 0, T = b; continue, end
                if b.rows ~= T.rows, error('MATLAB:table:horzcat:SizeMismatch', 'All tables must have the same number of rows.'); end
                both = intersect(T.names, b.names);
                if ~isempty(both), error('MATLAB:table:DuplicateVarNames', 'Duplicate table variable name: ''%s''.', both{1}); end
                T.data = [T.data b.data]; T.names = [T.names b.names];
                if isempty(T.rownames) && isa(T, 'table'), T.rownames = b.rownames; end
            end
        end
        function T = vertcat(varargin)
            a = varargin(~cellfun(@(x) isnumeric(x) && isempty(x), varargin));
            k = find(cellfun(@(x) isa(x, 'tabular_') && ~isempty(x.data), a), 1);
            if isempty(k), T = a{1}; return, end
            T = a{k};
            parts = cell(1, numel(a)); keep = true(1, numel(a));
            for i = 1:numel(a)
                b = a{i};
                if iscell(b)
                    if size(b, 2) ~= numel(T.data), error('MATLAB:table:vertcat:SizeMismatch', 'All tables must have the same number of variables.'); end
                    b = cell2table(b, 'VariableNames', T.names);
                end
                if ~isa(b, 'tabular_'), error('MATLAB:table:vertcat:InvalidInput', 'Only tables and cell arrays can be appended to a table.'); end
                if isempty(b.data) && b.rows == 0, keep(i) = false; continue, end
                if numel(b.data) ~= numel(T.data), error('MATLAB:table:vertcat:SizeMismatch', 'All tables must have the same number of variables.'); end
                [f, p] = ismember(T.names, b.names);
                if ~all(f), error('MATLAB:table:vertcat:UnequalVarNames', 'All tables must have the same variable names: ''%s'' is missing.', T.names{find(~f, 1)}); end
                parts{i} = b.data(p); a{i} = b;
            end
            parts = parts(keep); a = a(keep);
            for j = 1:numel(T.data)
                c = cellfun(@(p) p{j}, parts, 'UniformOutput', false);
                if any(cellfun(@iscell, c)) && ~all(cellfun(@iscell, c)), for i = 1:numel(c), if ~iscell(c{i}), c{i} = num2cell_text_(c{i}); end, end, end
                T.data{j} = vertcat(c{:});
            end
            n = cellfun(@(b) b.rows, a); T.rows = sum(n);
            if isa(T, 'timetable'), c = cellfun(@(b) b.times, a, 'UniformOutput', false); T.times = vertcat(c{:}); end
            named = cellfun(@(b) ~isempty(b.rownames), a);
            if any(named)
                r = {}; at = 0;
                for i = 1:numel(a), if named(i), r = [r; a{i}.rownames]; else, r = [r; arrayfun(@(q) sprintf('Row%d', q), (at + 1:at + n(i)).', 'UniformOutput', false)]; end, at = at + n(i); end
                T = put_rownames_(T, r);
            end
        end
        function T = transpose(T), error('MATLAB:table:transpose', 'A table cannot be transposed. Use rows2vars.'); end
        function T = ctranspose(T), T = transpose(T); end
        function r = isequal(a, b, varargin)
            r = strcmp(class(a), class(b)) && a.rows == b.rows && isequal(a.names, b.names) && isequal(a.rownames, b.rownames) && (isa(a, 'table') || isequal(a.times, b.times));
            for j = 1:numel(a.data), if ~r, break, end, r = isequal(a.data{j}, b.data{j}); end
            if r && ~isempty(varargin), r = isequal(b, varargin{:}); end
        end
        function r = isequaln(a, b)
            r = strcmp(class(a), class(b)) && a.rows == b.rows && isequal(a.names, b.names) && isequal(a.rownames, b.rownames) && (isa(a, 'table') || isequaln(a.times, b.times));
            for j = 1:numel(a.data), if ~r, break, end, r = isequaln(a.data{j}, b.data{j}); end
        end
        function n = height(T), n = T.rows; end
        function n = width(T), n = numel(T.data); end

        % --- showing ---
        function disp(T)
            if isempty(T.data) && isempty(T.times) || T.rows == 0, return, end
            c = {}; left = []; h = {};
            if ~isempty(T.rownames), c = {T.rownames}; left = 1; h = {''}; end
            if isa(T, 'timetable'), c = {cellstr(T.times)}; left = 1; h = T.dimnames(1); end
            named = ~isempty(T.rownames);
            for j = 1:numel(T.data)
                v = T.data{j};
                if isa(v, 'tabular_')
                    t = repmat({sprintf('1×%d table', numel(v.data))}, T.rows, 1); l = true;
                else
                    [t, l] = column_text_(v);
                    if isempty(t)
                        if isobject(v) && ismethod(v, 'cellstr'), t = cellstr(v); t = reshape(t, T.rows, []); l = true;
                        elseif isa(v, 'sym'), t = arrayfun(@char, v, 'UniformOutput', false); l = true;
                        else, t = repmat({['1×' sprintf('%d ', numel(v) / T.rows) class(v)]}, T.rows, 1); l = true; end
                    end
                end
                c{end + 1} = t; left(end + 1) = l; h{end + 1} = T.names{j};
            end
            fprintf('%s', table_text_(h, c, left, named));
        end
        function head_(T)
            e = ''; if T.rows == 0 || (isempty(T.data) && isempty(T.times)), e = 'empty '; end
            fprintf('  %d×%d %s%s\n', T.rows, numel(T.data), e, class(T)); if isempty(e), fprintf('\n'); end
        end
        function varargout = head(T, n), if nargin < 2, n = 8; end, varargout = show_(sub_(T, 1:min(n, T.rows), ':'), nargout); end
        function varargout = tail(T, n), if nargin < 2, n = 8; end, varargout = show_(sub_(T, max(1, T.rows - n + 1):T.rows, ':'), nargout); end
        function varargout = show_(T, n), if n, varargout = {{T}}; else, disp(T); varargout = {{}}; end, end
        function varargout = summary(T)
            S = struct();
            for j = 1:numel(T.data)
                v = T.data{j}; q = struct('Size', size(v), 'Type', class(v));
                if isnumeric(v), q.Min = min(v, [], 1); q.Median = median(v, 1, 'omitnan'); q.Max = max(v, [], 1); q.NumMissing = sum(isnan(v), 1);
                elseif islogical(v), q.True = sum(v, 1); q.False = sum(~v, 1);
                elseif isa(v, 'mstime_'), q.Min = min(v); q.Median = median(v); q.Max = max(v); q.NumMissing = sum(ismissing(v));
                elseif isa(v, 'categorical'), q.Categories = categories(v); q.Counts = countcats(v); q.NumMissing = sum(ismissing(v)); end
                S.(matlab.lang.makeValidName(T.names{j})) = q;
            end
            if nargout, varargout = {S}; return, end
            fprintf('Variables:\n\n');
            for j = 1:numel(T.data)
                v = T.data{j}; t = class(v); if iscellstr(v), t = 'cell array of character vectors'; end
                fprintf('    %s: %s %s\n', T.names{j}, dims_text_(v), t);
                q = S.(matlab.lang.makeValidName(T.names{j}));
                if isfield(q, 'Categories'), rows = [q.Categories, arrayfun(@num2str, q.Counts, 'UniformOutput', false)];
                else
                    rows = cell(0, 2);
                    for f = {'Min', 'Median', 'Max', 'True', 'False', 'NumMissing'}
                        if ~isfield(q, f{1}) || (strcmp(f{1}, 'NumMissing') && ~any(q.NumMissing)), continue, end
                        x = q.(f{1}); if isobject(x), x = char(x); else, x = strtrim(sprintf('%g  ', x)); end
                        rows(end + 1, :) = {f{1}, x};
                    end
                end
                if ~isempty(rows), g = strsplit(grid_text_(rows), newline); fprintf('\n'); for k = 1:numel(g) - 1, fprintf('         %s\n', g{k}); end, end
                fprintf('\n');
            end
        end

        % --- order and sets ---
        function r = ranks_(T, c)
            % Numbers in the order of the values, NaN for missing ones.
            r = zeros(T.rows, 0);
            for j = c
                v = T.data{j}; if ischar(v), v = cellstr(v); end
                for q = 1:max(1, size(v, 2)), r(:, end + 1) = rank_(v(:, q)); end
            end
        end
        function [T, i] = sortrows(T, by, varargin)
            dir = 1; k = 1;
            while k <= numel(varargin)
                q = varargin{k};
                if istext_(q) && all(ismember(cellstr(q), {'ascend', 'descend'})), dir = 1 - 2 * reshape(strcmp(cellstr(q), 'descend'), 1, []); k = k + 1; else, k = k + 2; end
            end
            if nargin < 2 || (istext_(by) && ~iscell(by) && any(strcmp(by, {'RowNames', T.dimnames{1}})) && ~any(strcmp(by, T.names)))
                if nargin < 2 && isa(T, 'table'), r = ranks_(T, 1:numel(T.data)); elseif isa(T, 'timetable'), r = rank_(T.times); else, r = rank_(T.rownames); end
            else
                if istext_(by) && ~iscell(by) && isscalar(string(by)) && any(strcmp(by, {'ascend', 'descend'})) && ~any(strcmp(by, T.names))
                    dir = 1 - 2 * strcmp(by, 'descend'); if isa(T, 'timetable'), r = rank_(T.times); else, r = ranks_(T, 1:numel(T.data)); end
                else
                    if isnumeric(by), dir = sign(by); by = abs(by); end
                    r = ranks_(T, vars_(T, by));
                end
            end
            if size(r, 2) == 0, i = (1:T.rows).'; return, end
            r(isnan(r)) = Inf; if isscalar(dir), dir = repmat(dir, 1, size(r, 2)); end
            [~, i] = sortrows(r .* dir(1:size(r, 2)), 1:size(r, 2)); T = take_(T, i);
        end
        function [T, i] = topkrows(T, k, varargin), if nargin < 3, varargin = {1:numel(T.data)}; end, if nargin < 4, varargin{2} = 'descend'; end, [T, i] = sortrows(T, varargin{:}); T = take_(T, (1:min(k, T.rows)).'); i = i(1:T.rows); end
        function r = issortedrows(T, varargin), [~, i] = sortrows(T, varargin{:}); r = isequal(i(:), (1:T.rows).'); end
        function [T, i, j] = unique(T, varargin)
            r = ranks_(T, 1:numel(T.data)); if ~isempty(T.times), r = [rank_(T.times) r]; end
            a = varargin(~strcmp(varargin, 'rows')); [~, i, j] = unique(r, 'rows', a{:}); T = take_(T, i);
        end
        function [p, q] = both_ranks_(A, B, ca, cb)
            p = zeros(A.rows, 0); q = zeros(B.rows, 0);
            for k = 1:numel(ca)
                x = A.data{ca(k)}; y = B.data{cb(k)};
                if iscellstr(x) || iscellstr(y) || isstring(x) || isstring(y), x = string(x); y = string(y); end
                r = rank_([x; y]); p(:, k) = r(1:A.rows); q(:, k) = r(A.rows + 1:end);
            end
        end
        function [f, i] = ismember(A, B), [f, c] = ismember(A.names, B.names); if ~all(f), error('MATLAB:table:setmembership:DisjointVars', 'Both tables must have the same variables.'); end, [p, q] = both_ranks_(A, B, 1:numel(A.data), c); [f, i] = ismember(p, q, 'rows'); end
        function [T, i] = setdiff(A, B), f = ismember(A, B); k = find(~f); [T, i] = unique(take_(A, k)); i = k(i); end
        function [T, i] = intersect(A, B), f = ismember(A, B); k = find(f); [T, i] = unique(take_(A, k)); i = k(i); end
        function T = union(A, B), T = unique([A; B]); end

        % --- variables ---
        function T = drop_(T, k)
            T.data(k) = []; T.names(k) = [];
            for f = {'VariableUnits', 'VariableDescriptions'}, if ~isempty(T.meta.(f{1})), T.meta.(f{1})(k) = []; end, end
        end
        function T = removevars(T, v), T = drop_(T, vars_(T, v)); end
        function T = renamevars(T, a, b), n = T.names; n(vars_(T, a)) = cellstr(b); T = put_names_(T, n); end
        function T = addvars(T, varargin)
            names = arg_names_(); names = names(2:end); a = varargin; at = numel(T.data); n = {}; k = 1;
            while k < numel(a)
                if istext_(a{k}) && ~iscell(a{k}) && isrow(char(a{k})) && any(strcmpi(a{k}, {'Before', 'After', 'NewVariableNames'}))
                    switch lower(char(a{k}))
                        case 'before', at = vars_(T, a{k + 1}) - 1;
                        case 'after', at = vars_(T, a{k + 1});
                        otherwise, n = cellstr(a{k + 1});
                    end
                    a(k:k + 1) = []; names(k:min(k + 1, numel(names))) = [];
                else, k = k + 1; end
            end
            if isempty(n), for k = 1:numel(a), if k > numel(names) || isempty(names{k}), n{k} = sprintf('Var%d', numel(T.data) + k); else, n{k} = names{k}; end, end, end
            if isempty(T.data) && T.rows == 0, T.rows = size(a{1}, 1); end
            for k = 1:numel(a), if size(a{k}, 1) ~= T.rows, error('MATLAB:table:addmovevars:UnequalHeights', 'New variables must have as many rows as the table.'); end, end
            m = [T.names(1:at) reshape(n, 1, []) T.names(at + 1:end)];
            T.data = [T.data(1:at) reshape(a, 1, []) T.data(at + 1:end)]; T = put_names_(T, m);
        end
        function T = movevars(T, v, how, where)
            v = vars_(T, v); n = numel(T.data); if nargin < 3, how = 'After'; where = n; end
            w = vars_(T, where); rest = setdiff(1:n, v, 'stable');
            if strcmpi(how, 'Before'), p = sum(rest < w); else, p = sum(rest <= w); end
            T = sub_(T, ':', [rest(1:p) v rest(p + 1:end)]);
        end
        function T = mergevars(T, v, varargin)
            v = vars_(T, v); n = sprintf('Var%d', v(1)); astable = false;
            for k = 1:2:numel(varargin), if strcmpi(varargin{k}, 'NewVariableName'), n = char(varargin{k + 1}); else, astable = varargin{k + 1}; end, end
            if astable, c = table(T.data{v}, 'VariableNames', T.names(v)); else, c = concat_(T, v); end
            T.data{v(1)} = c; T.names{v(1)} = n; T = drop_(T, v(2:end)); T = put_names_(T, T.names);
        end
        function T = splitvars(T, v, varargin)
            if nargin < 2, v = find(cellfun(@(x) size(x, 2) > 1 && ~ischar(x), T.data)); else, v = vars_(T, v); end
            new = {}; if numel(varargin) > 1, new = varargin{2}; if isscalar(v) && ~iscell(new), new = {cellstr(new)}; elseif isscalar(v) && ~iscell(new{1}), new = {new}; end, end
            d = {}; n = {};
            for j = 1:numel(T.data)
                x = T.data{j}; i = find(v == j);
                if isempty(i), d{end + 1} = x; n{end + 1} = T.names{j}; continue, end
                if isa(x, 'tabular_'), d = [d x.data]; m = x.names; else, for q = 1:size(x, 2), d{end + 1} = x(:, q); end, m = arrayfun(@(q) sprintf('%s_%d', T.names{j}, q), 1:size(x, 2), 'UniformOutput', false); end
                if ~isempty(new), m = reshape(cellstr(new{i}), 1, []); end
                n = [n m];
            end
            T.data = d; T = put_names_(T, n);
        end
        function T = convertvars(T, v, f)
            for j = vars_(T, v), if isa(f, 'function_handle'), T.data{j} = f(T.data{j}); elseif strcmp(f, 'cellstr'), T.data{j} = cellstr(T.data{j}); else, T.data{j} = feval(char(f), T.data{j}); end, end
        end
        function r = ismissing(T, varargin)
            r = false(T.rows, numel(T.data));
            for j = 1:numel(T.data), r(:, j) = any(gone_(T.data{j}), 2); end
        end
        function r = anymissing(T), r = any(reshape(ismissing(T), [], 1)); end
        function [T, gone] = rmmissing(T, varargin)
            c = 1:numel(T.data); m = 1;
            for k = 1:2:numel(varargin) - 1, switch lower(char(varargin{k})), case 'datavariables', c = vars_(T, varargin{k + 1}); case 'minnummissing', m = varargin{k + 1}; end, end
            r = ismissing(T); gone = sum(r(:, c), 2) >= m; T = take_(T, find(~gone));
        end
        function T = fillmissing(T, how, varargin)
            c = 1:numel(T.data); a = varargin; k = find(cellfun(@(q) ischar(q) && strcmpi(q, 'DataVariables'), a), 1);
            if ~isempty(k), c = vars_(T, a{k + 1}); a(k:k + 1) = []; end
            for i = 1:numel(c)
                j = c(i); v = T.data{j};
                if strcmp(how, 'constant')
                    x = a{1}; if iscell(x) && numel(x) == numel(c), x = x{i}; elseif isnumeric(x) && ~isscalar(x), x = x(i); end
                    m = gone_(v);
                    if any(m(:)), if iscell(v), v(m) = {char(x)}; else, v(m) = x; end, end
                    T.data{j} = v;
                elseif isnumeric(v) || isa(v, 'mstime_'), T.data{j} = fillmissing(v, how, a{:});
                else, T.data{j} = fill_text_(v, how); end
            end
        end
        function T = standardizeMissing(T, x)
            for j = 1:numel(T.data)
                v = T.data{j}; if ~iscell(x), x = {x}; end
                for q = 1:numel(x)
                    if isnumeric(v) && isnumeric(x{q}), v(v == x{q}) = NaN; elseif iscellstr(v) && istext_(x{q}), v(strcmp(v, x{q})) = {''}; elseif isstring(v) && istext_(x{q}), v(v == x{q}) = missing; end
                end
                T.data{j} = v;
            end
        end

        % --- conversion ---
        function a = table2array(T), a = concat_(T, 1:numel(T.data)); end
        function c = table2cell(T)
            c = cell(T.rows, 0);
            for j = 1:numel(T.data), v = T.data{j}; if iscell(v), c = [c v]; else, for i = 1:T.rows, w{i, 1} = row_(v, i); end, if T.rows, c = [c w(1:T.rows, 1)]; end, end, end
            if T.rows == 0, c = cell(0, numel(T.data)); end
        end
        function s = table2struct(T, varargin)
            n = cellfun(@matlab.lang.makeValidName, T.names, 'UniformOutput', false);
            if numel(varargin) == 2 && varargin{2}, s = struct(); for j = 1:numel(n), s.(n{j}) = T.data{j}; end, return, end
            c = table2cell(T); s = cell2struct(c, reshape(n, [], 1), 2);
        end
        function T = timetable2table(T, varargin)
            keep = true; if numel(varargin) == 2, keep = varargin{2}; end
            t = T.times; d = T.data; n = T.names; T = table();
            if keep, d = [{t} d]; n = [{'Time'} n]; end
            T = table(d{:}, 'VariableNames', n);
        end
        function R = table2timetable(T, varargin)
            t = []; a = varargin; k = 1; step = {};
            while k < numel(a), if strcmpi(a{k}, 'RowTimes'), t = a{k + 1}; else, step = [step a(k:k + 1)]; end, k = k + 2; end
            n = 'Time';
            if istext_(t), k = vars_(T, t); t = T.data{k}; n = T.names{k}; T = drop_(T, k);
            elseif isempty(t) && isempty(step)
                k = find(cellfun(@(v) isa(v, 'mstime_'), T.data), 1);
                if isempty(k), error('MATLAB:table2timetable:NoTimeVarFound', 'The table has no datetime or duration variable for the row times.'); end
                t = T.data{k}; n = T.names{k}; T = drop_(T, k);
            end
            if isempty(step), R = timetable(t, T.data{:}, 'VariableNames', T.names); else, R = timetable(step{:}, T.data{:}, 'VariableNames', T.names); end
            R.dimnames{1} = n;
        end
        function R = rows2vars(T, varargin)
            n = T.rownames; c = 1:numel(T.data);
            for k = 1:2:numel(varargin) - 1, if strcmpi(varargin{k}, 'VariableNamesSource'), q = vars_(T, varargin{k + 1}); n = cellstr(string(T.data{q})); c(c == q) = []; else, c = vars_(T, varargin{k + 1}); end, end
            if isempty(n), n = arrayfun(@(k) sprintf('Var%d', k), 1:T.rows, 'UniformOutput', false); end
            v = concat_(T, c).'; d = cell(1, T.rows); for i = 1:T.rows, d{i} = v(:, i); end
            R = table(reshape(T.names(c), [], 1), d{:}, 'VariableNames', [{'OriginalVariableNames'} reshape(n, 1, [])]);
        end
        function writetable(T, file, varargin), write_table_(T, file, varargin{:}); end
        function writetimetable(T, file, varargin), write_table_(timetable2table(T), file, varargin{:}); end

        % --- joining ---
        function [ka, kb, va, vb, o] = join_options_(A, B, a)
            o = struct('Type', 'full', 'MergeKeys', false); ka = []; kb = []; va = []; vb = [];
            for k = 1:2:numel(a) - 1
                x = a{k + 1};
                switch lower(char(a{k}))
                    case 'keys', ka = vars_(A, x); if istext_(x), kb = vars_(B, x); else, kb = vars_(B, A.names(ka)); end
                    case 'leftkeys', ka = vars_(A, x);
                    case 'rightkeys', kb = vars_(B, x);
                    case 'leftvariables', va = vars_(A, x);
                    case 'rightvariables', vb = vars_(B, x);
                    case 'type', o.Type = lower(char(x));
                    case 'mergekeys', o.MergeKeys = x;
                    case 'keeponecopy'
                    otherwise, error('MATLAB:table:parseArgs:BadParamName', 'Unknown option ''%s''.', char(a{k}));
                end
            end
            if isempty(ka)
                [f, kb] = ismember(A.names, B.names); ka = find(f); kb = kb(f);
                if isempty(ka), error('MATLAB:table:join:CantInferKey', 'The tables have no variable in common. Specify ''Keys''.'); end
            end
            if isempty(va), va = 1:numel(A.data); end
        end
        function T = pair_rows_(A, B, ia, ib, va, vb, na, nb)
            T = A; T.rownames = {}; T.data = {}; T.names = {};
            T.rows = numel(ia);
            x = A.names(va); y = B.names(vb); both = intersect(x, y);
            if isempty(na), na = 'left'; end, if isempty(nb), nb = 'right'; end
            for k = 1:numel(both), x{strcmp(x, both{k})} = [both{k} '_' na]; y{strcmp(y, both{k})} = [both{k} '_' nb]; end
            d = {}; for j = va, d{end + 1} = row_or_missing_(A.data{j}, ia); end
            for j = vb, d{end + 1} = row_or_missing_(B.data{j}, ib); end
            if isa(A, 'timetable'), T.times = A.times(ia); end
            T.data = d; T = put_names_(T, unique_names_([x y]));
        end
        function [T, ib] = join(A, B, varargin)
            na = inputname(1); nb = inputname(2);
            [ka, kb, va, vb] = join_options_(A, B, varargin); [p, q] = both_ranks_(A, B, ka, kb);
            if size(unique(q, 'rows'), 1) < B.rows, error('MATLAB:table:join:DuplicateRightKeyVarValues', 'The key values of the right table must be unique.'); end
            [f, ib] = ismember(p, q, 'rows');
            if ~all(f), error('MATLAB:table:join:LeftKeyValueNotFound', 'The key variables of the right table must contain all values of the left table.'); end
            if isempty(vb), vb = setdiff(1:numel(B.data), kb); end
            r = A.rownames; T = pair_rows_(A, B, (1:A.rows).', ib, va, vb, na, nb); T.rownames = r;
        end
        function [T, ia, ib] = innerjoin(A, B, varargin)
            na = inputname(1); nb = inputname(2);
            [ka, kb, va, vb] = join_options_(A, B, varargin); [p, q] = both_ranks_(A, B, ka, kb);
            [ia, ib] = matches_(p, q); if isempty(vb), vb = setdiff(1:numel(B.data), kb); end
            T = pair_rows_(A, B, ia, ib, va, vb, na, nb);
        end
        function [T, ia, ib] = outerjoin(A, B, varargin)
            na = inputname(1); nb = inputname(2);
            [ka, kb, va, vb, o] = join_options_(A, B, varargin); [p, q] = both_ranks_(A, B, ka, kb);
            [ia, ib] = matches_(p, q); la = setdiff((1:A.rows).', ia); lb = setdiff((1:B.rows).', ib);
            if strcmp(o.Type, 'right'), la = zeros(0, 1); elseif strcmp(o.Type, 'left'), lb = zeros(0, 1); end
            ia = [ia; la(:); zeros(numel(lb), 1)]; ib = [ib; zeros(numel(la), 1); lb(:)];
            r = zeros(numel(ia), numel(ka)); f = ia > 0; r(f, :) = p(ia(f), :); r(~f, :) = q(ib(~f), :); r(isnan(r)) = Inf;
            [~, i] = sortrows([r (1:numel(ia)).']); ia = ia(i); ib = ib(i);
            if isempty(vb), vb = 1:numel(B.data); end
            if o.MergeKeys, vb = setdiff(vb, kb, 'stable'); end
            T = pair_rows_(A, B, ia, ib, va, vb, na, nb);
            if o.MergeKeys
                gone = ia == 0;
                for k = 1:numel(ka)
                    j = find(va == ka(k), 1); if isempty(j) || ~any(gone), continue, end
                    x = B.data{kb(k)}; v = T.data{j}; v(gone, :) = x(ib(gone), :); T.data{j} = v;
                    T.names{j} = A.names{ka(k)};
                end
            end
        end

        % --- groups ---
        function [g, T] = groups_(T, c, bins)
            % Group number of every row and the table of the groups.
            for k = 1:numel(bins)
                b = bins{k}; if ischar(b) && strcmp(b, 'none'), continue, end
                T.data{c(k)} = bin_(T.data{c(k)}, b); if ischar(b), T.names{c(k)} = [b '_' T.names{c(k)}]; else, T.names{c(k)} = ['disc_' T.names{c(k)}]; end
            end
            r = ranks_(T, c); r(isnan(r)) = Inf;
            if isempty(c), g = ones(T.rows, 1); i = min(1, T.rows); i = i(i > 0); else, [~, i, g] = unique(r, 'rows'); end
            T = sub_(T, ':', c); T = take_(T, i(:)); T.rownames = {};
        end
        function [g, varargout] = findgroups(T)
            [g, G] = groups_(T, 1:numel(T.data), {}); bad = any(ismissing(G), 2);
            m = cumsum(~bad); m(bad) = NaN; g = m(g); varargout = {take_(G, find(~bad))};
        end
        function G = groupsummary(T, by, varargin)
            c = vars_(T, by); a = varargin; bins = {}; how = {}; d = [];
            k = find(cellfun(@(q) istext_(q) && ~iscell(q) && isrow(char(q)) && any(strcmpi(q, {'IncludeMissingGroups', 'IncludeEmptyGroups', 'IncludedEdge'})), a), 1);
            miss = true; if ~isempty(k), if strcmpi(a{k}, 'IncludeMissingGroups'), miss = a{k + 1}; end, a = a(1:k - 1); end
            known = {'mean', 'sum', 'min', 'max', 'range', 'median', 'mode', 'var', 'std', 'nummissing', 'nnz', 'numunique', 'all'};
            ismethod_ = @(q) isa(q, 'function_handle') || (istext_(q) && all(ismember(cellstr(q), known))) || (iscell(q) && ~isempty(q) && all(cellfun(@(z) isa(z, 'function_handle') || any(strcmp(z, known)), q)));
            if ~isempty(a) && ~ismethod_(a{1}), bins = a{1}; if ~iscell(bins), bins = {bins}; end, if isscalar(bins), bins = repmat(bins, 1, numel(c)); end, bins = cellfun(@(b) text_or_same_(b), bins, 'UniformOutput', false); a(1) = []; end
            if ~isempty(a), how = a{1}; if ~iscell(how), if isa(how, 'function_handle'), how = {how}; else, how = cellstr(how); end, end, a(1) = []; end
            if ~isempty(a), d = vars_(T, a{1}); else, d = setdiff(find(cellfun(@(v) isnumeric(v) || islogical(v) || isa(v, 'duration'), T.data)), c); end
            if isequal(how, {'all'}), how = {'mean', 'sum', 'min', 'max', 'range', 'median', 'mode', 'var', 'std', 'nummissing', 'nnz'}; end
            [g, G] = groups_(T, c, bins); n = accumarray(g, 1, [G.rows 1]); if T.rows == 0, n = zeros(0, 1); end
            m = numel(G.data); if isa(G, 'timetable'), G = table(G.data{:}, 'VariableNames', G.names); end
            G.data{m + 1} = n; G.names{m + 1} = 'GroupCount'; f = 0;
            for j = d
                f = 0;
                for q = 1:numel(how)
                    h = how{q}; v = T.data{j};
                    if ischar(h), nm = h; else, f = f + 1; nm = sprintf('fun%d', f); end
                    G.data{end + 1} = by_group_(h, v, g, G.rows); G.names{end + 1} = [nm '_' T.names{j}];
                end
            end
            if ~miss, bad = any(ismissing(sub_(G, ':', 1:m)), 2); G = take_(G, find(~bad)); end
        end
        function G = groupcounts(T, by, varargin)
            G = groupsummary(T, by, varargin{:}); m = find(strcmp(G.names, 'GroupCount')); G = sub_(G, ':', 1:m);
            G.data{m + 1} = 100 * G.data{m} / max(1, sum(G.data{m})); G.names{m + 1} = 'Percent';
        end
        function G = grouptransform(T, by, how, varargin)
            c = vars_(T, by); if isempty(varargin), d = setdiff(find(cellfun(@isnumeric, T.data)), c); else, d = vars_(T, varargin{1}); end
            [g, G] = groups_(T, c, {}); G = T;
            for j = d, v = T.data{j}; for k = 1:max(g), i = g == k; v(i, :) = transform_(how, v(i, :)); end, G.data{j} = v; end
        end
        function R = varfun(f, T, varargin)
            c = 1:numel(T.data); by = []; out = 'table'; eh = [];
            for k = 1:2:numel(varargin) - 1
                x = varargin{k + 1};
                switch lower(char(varargin{k}))
                    case 'inputvariables', c = vars_(T, x);
                    case 'groupingvariables', by = vars_(T, x);
                    case 'outputformat', out = char(x);
                    case 'errorhandler', eh = x;
                    otherwise, error('MATLAB:table:parseArgs:BadParamName', 'Unknown option ''%s''.', char(varargin{k}));
                end
            end
            if ~isempty(by) && numel(c) == numel(T.data), c = setdiff(c, by); end
            nm = func_name_(f);
            if isempty(by)
                r = cell(1, numel(c)); for k = 1:numel(c), r{k} = f(T.data{c(k)}); end
                if strcmp(out, 'uniform'), R = [r{:}]; return, elseif strcmp(out, 'cell'), R = r; return, end
                if isa(T, 'timetable') && ~isempty(r) && size(r{1}, 1) == T.rows, R = timetable(T.times, r{:}, 'VariableNames', strcat(nm, '_', T.names(c))); else, R = table(r{:}, 'VariableNames', strcat(nm, '_', T.names(c))); end
                if ~isempty(T.rownames) && height(R) == T.rows, R.rownames = T.rownames; end
                return
            end
            [g, G] = groups_(T, by, {}); d = cell(G.rows, numel(c));
            for k = 1:numel(c), for i = 1:G.rows, d{i, k} = f(row_(T.data{c(k)}, find(g == i))); end, end
            if strcmp(out, 'cell'), R = d; return, end
            n = cellfun(@(x) size(x, 1), d(:, 1)); e = repelem((1:G.rows).', n); q = accumarray(g, 1, [G.rows 1]);
            R = take_(G, e); R.data{end + 1} = q(e); R.names{end + 1} = 'GroupCount';
            for k = 1:numel(c), R.data{end + 1} = vertcat(d{:, k}); R.names{end + 1} = [nm '_' T.names{c(k)}]; end
            if strcmp(out, 'uniform'), R = [R.data{end - numel(c) + 1:end}]; end
        end
        function R = rowfun(f, T, varargin)
            c = 1:numel(T.data); by = []; out = 'table'; names = {}; nout = 1; sep = true;
            for k = 1:2:numel(varargin) - 1
                x = varargin{k + 1};
                switch lower(char(varargin{k}))
                    case 'inputvariables', c = vars_(T, x);
                    case 'groupingvariables', by = vars_(T, x);
                    case 'outputformat', out = char(x);
                    case 'outputvariablenames', names = cellstr(x); nout = numel(names);
                    case 'numoutputs', nout = x;
                    case 'separateinputs', sep = x;
                    case {'extractcellcontents', 'errorhandler'}
                    otherwise, error('MATLAB:table:parseArgs:BadParamName', 'Unknown option ''%s''.', char(varargin{k}));
                end
            end
            if isempty(by), g = (1:T.rows).'; n = T.rows; else, [g, G] = groups_(T, by, {}); n = G.rows; if numel(c) == numel(T.data), c = setdiff(c, by); end, end
            r = cell(n, nout);
            for i = 1:n
                k = find(g == i); a = cell(1, numel(c)); for j = 1:numel(c), a{j} = row_(T.data{c(j)}, k); if iscell(a{j}) && isscalar(a{j}) && isempty(by), a{j} = a{j}{1}; end, end
                if ~sep, a = {[a{:}]}; end
                if nout, [r{i, 1:nout}] = f(a{:}); else, f(a{:}); end
            end
            if strcmp(out, 'cell'), R = r; return, end
            d = cell(1, nout); for j = 1:nout, if n && ischar(r{1, j}), d{j} = r(:, j); else, d{j} = vertcat(r{:, j}); end, end
            if strcmp(out, 'uniform'), R = d{1}; return, end
            if isempty(names), names = arrayfun(@(k) sprintf('Var%d', k), 1:nout, 'UniformOutput', false); end
            if isempty(by), R = table(d{:}, 'VariableNames', names); if ~isempty(T.rownames), R.rownames = T.rownames; end
            else
                e = repelem((1:n).', cellfun(@(x) size(x, 1) * ~ischar(x) + ischar(x), r(:, 1))); q = accumarray(g, 1, [n 1]);
                R = take_(G, e); R.data = [R.data {q(e)} d]; R.names = [R.names {'GroupCount'} names];
            end
        end
        function [S, i] = stack(T, v, varargin)
            nd = ''; ni = '';
            for k = 1:2:numel(varargin) - 1, switch lower(char(varargin{k})), case 'newdatavariablename', nd = char(varargin{k + 1}); case 'indexvariablename', ni = char(varargin{k + 1}); end, end
            v = vars_(T, v); if isempty(nd), nd = strjoin(T.names(v), '_'); end, if isempty(ni), ni = [nd '_Indicator']; end
            m = numel(v); keep = setdiff(1:numel(T.data), v); i = repelem((1:T.rows).', m);
            S = take_(sub_(T, ':', keep), i); S.rownames = {};
            q = categorical(repmat((1:m).', T.rows, 1), 1:m, T.names(v)); x = vertcat(T.data{v}); k = reshape(reshape(1:T.rows * m, T.rows, m).', [], 1);
            S.data = [S.data {q, x(k, :)}]; S = put_names_(S, [S.names {ni, nd}]);
        end
        function [U, i] = unstack(T, dv, iv, varargin)
            dv = vars_(T, dv); iv = vars_(T, iv); gv = []; f = []; nn = {};
            for k = 1:2:numel(varargin) - 1, switch lower(char(varargin{k})), case 'groupingvariables', gv = vars_(T, varargin{k + 1}); case 'aggregationfunction', f = varargin{k + 1}; case 'newdatavariablenames', nn = cellstr(varargin{k + 1}); end, end
            if isempty(gv), gv = setdiff(1:numel(T.data), [dv iv]); end
            [g, U] = groups_(T, gv, {}); x = T.data{iv}; if ~isa(x, 'categorical'), x = categorical(x); end
            n = categories(x); code = double(x); [~, i] = unique(g);
            for k = 1:numel(n)
                y = T.data{dv(1)}; r = blank_like_(y, U.rows);
                for q = 1:U.rows
                    w = y(g == q & code == k, :); if isempty(w), continue, end
                    if ~isempty(f), w = f(w); elseif isnumeric(w), w = sum(w, 1); else, w = w(1, :); end
                    r(q, :) = w;
                end
                U.data{end + 1} = r; if isempty(nn), U.names{end + 1} = matlab.lang.makeValidName(n{k}); else, U.names{end + 1} = nn{k}; end
            end
            U = put_names_(U, unique_names_(U.names));
        end

        % --- time ---
        function R = retime(T, to, varargin)
            a = varargin; how = 'fillwithmissing'; step = [];
            if ~isempty(a) && strcmpi(a{1}, 'TimeStep'), step = a{2}; a(1:2) = []; end
            if ~isempty(a), how = a{1}; if istext_(how), how = char(how); end, end
            T = sortrows(T); t = T.times;
            if isa(to, 'mstime_'), s = to(:); edges = false;
            else
                u = {'yearly', 'quarterly', 'monthly', 'weekly', 'daily', 'hourly', 'minutely', 'secondly', 'regular'}; k = find(strcmp(char(to), u));
                if isempty(k), error('MATLAB:timetable:retime:InvalidTimeStep', 'Unknown time basis ''%s''.', char(to)); end
                units = {'year', 'quarter', 'month', 'week', 'day', 'hour', 'minute', 'second'}; edges = true;
                if k == 9, s = (t(1):step:t(end)).';
                elseif isa(t, 'datetime')
                    steps = {calyears(1), calquarters(1), calmonths(1), calweeks(1), caldays(1), hours(1), minutes(1), seconds(1)};
                    s = (dateshift(t(1), 'start', units{k}):steps{k}:t(end)).';
                else, st = {years(1), [], [], days(7), days(1), hours(1), minutes(1), seconds(1)}; s = (floor(t(1) / st{k}) * st{k}:st{k}:t(end)).'; end
            end
            x = t.ms; y = s.ms; R = T; R.times = s; R.rows = numel(s);
            reduce = isa(how, 'function_handle') || any(strcmp(how, {'mean', 'sum', 'min', 'max', 'median', 'mode', 'count', 'firstvalue', 'lastvalue', 'prod', 'std', 'var'}));
            if reduce, b = sum(x >= y.', 2); end
            for j = 1:numel(T.data)
                v = T.data{j};
                if reduce
                    r = blank_like_(v, numel(y)); if strcmp(how, 'sum') || strcmp(how, 'count'), r = zeros(numel(y), size(v, 2)); end
                    for q = 1:numel(y), w = v(b == q, :); if isempty(w), continue, end, r(q, :) = reduce_(how, w); end
                else
                    switch how
                        case {'linear', 'spline', 'pchip', 'makima'}
                            if isnumeric(v), r = interp1(x, double(v), y, how, 'extrap'); else, r = blank_like_(v, numel(y)); end
                        case {'previous', 'next', 'nearest'}
                            k = interp1(x, (1:numel(x)).', y, how); r = blank_like_(v, numel(y)); f = ~isnan(k); r(f, :) = v(k(f), :);
                        otherwise
                            [f, k] = ismember(y, x); r = blank_like_(v, numel(y)); if strcmp(how, 'fillwithconstant'), r(:) = 0; end, r(f, :) = v(k(f), :);
                    end
                end
                R.data{j} = r;
            end
        end
        function R = synchronize(A, B, varargin)
            na = inputname(1); nb = inputname(2);
            if isempty(varargin), varargin = {'union'}; end
            if istext_(varargin{1}) && any(strcmp(varargin{1}, {'union', 'intersection', 'first', 'last'}))
                switch char(varargin{1})
                    case 'union', t = union(A.times, B.times); case 'intersection', t = intersect(A.times, B.times); case 'first', t = A.times; otherwise, t = B.times;
                end
                varargin{1} = t(:);
            elseif istext_(varargin{1})
                t = union(A.times, B.times); Z = timetable(t(:), zeros(numel(t), 1)); Z = retime(Z, varargin{1}); varargin{1} = Z.times;
            end
            A = retime(A, varargin{:}); B = retime(B, varargin{:}); k = (1:A.rows).';
            R = pair_rows_(A, B, k, k, 1:numel(A.data), 1:numel(B.data), na, nb);
        end
        function T = lag(T, n), if nargin < 2, n = 1; end, for j = 1:numel(T.data), k = (1:T.rows).' - n; k(k > T.rows | k < 1) = 0; T.data{j} = row_or_missing_(T.data{j}, k); end, end
        function [r, d] = isregular(T, varargin), q = diff(T.times.ms); r = isempty(q) || all(abs(q - q(1)) < 1e-6); d = duration(0, 0, 0, NaN); if r && ~isempty(q), d = duration(0, 0, 0, q(1)); end, end
        function varargout = plot(T, varargin)
            if isa(T, 'timetable') && isempty(varargin), [varargout{1:nargout}] = plot(T.times, concat_(T, find(cellfun(@isnumeric, T.data)))); legend(T.names(cellfun(@isnumeric, T.data)));
            elseif numel(varargin) >= 2, x = T.data{vars_(T, varargin{1})}; c = vars_(T, varargin{2}); [varargout{1:nargout}] = plot(x, concat_(T, c), varargin{3:end}); xlabel(varargin{1}); if isscalar(c), ylabel(T.names{c}); else, legend(T.names(c)); end
            else, error('MATLAB:table:plot', 'Name the variables to plot, as in plot(T, ''x'', ''y'').'); end
        end
    end
    methods (Hidden)
        function [T, c, new] = add_vars_(T, c, v)
            % Variables named in an assignment that do not exist yet.
            new = false;
            if istext_(c) && ~isequal(c, ':')
                c = cellstr(c); [f, k] = ismember(c, T.names); k = double(k); new = ~all(f);
                k(~f) = numel(T.data) + (1:sum(~f)); T.names = [T.names reshape(c(~f), 1, [])]; c = reshape(k, 1, []);
            elseif isnumeric(c) && any(c > numel(T.data))
                new = true; for k = numel(T.data) + 1:max(c), T.names{k} = sprintf('Var%d', k); end, c = reshape(c, 1, []);
            elseif isequal(c, ':') && isempty(T.data)
                new = true; if isa(v, 'tabular_'), T.names = v.names; else, T.names = arrayfun(@(k) sprintf('Var%d', k), 1:size(v, 2), 'UniformOutput', false); end, c = 1:numel(T.names);
            else
                c = vars_(T, c);
            end
            if ~new, return, end
            for k = numel(T.data) + 1:numel(T.names)
                j = find(c == k, 1);
                if isa(v, 'tabular_'), x = v.data{j}; elseif iscell(v) && size(v, 2) == numel(c), x = v{1, j}; if ischar(x), x = {x}; end, elseif iscell(v), x = {}; else, x = v; end
                T.data{k} = blank_like_(x, T.rows);
            end
        end
    end
end
