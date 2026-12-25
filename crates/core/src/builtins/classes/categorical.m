classdef (ArrayLike = 'codes') categorical
    properties (Hidden)
        codes = zeros(0, 0)     % position in cats, NaN when undefined
        cats = cell(0, 1)
        ordinal = false
        protected = false
    end
    methods
        function o = categorical(x, varargin)
            if nargin == 0, return, end
            a = varargin; set_ = []; names = {};
            k = find(cellfun(@(q) istext_(q) && ~iscell(q) && isrow(char(q)) && any(strcmpi(q, {'Ordinal', 'Protected'})), a), 1);
            if ~isempty(k)
                for i = k:2:numel(a) - 1, o.(lower(char(a{i}))) = logical(a{i + 1}); end
                a = a(1:k - 1);
            end
            if o.ordinal, o.protected = true; end
            if numel(a) > 0, set_ = a{1}; end
            if numel(a) > 1, names = cellstr(a{2}); names = names(:); end
            if isa(x, 'categorical')
                if isempty(a), or = o.ordinal; pr = o.protected; o = x; o.ordinal = or || x.ordinal; o.protected = pr || x.protected; return, end
                x = cellstr(x); x(strcmp(x, '<undefined>')) = {''};
            end
            if isa(x, 'mstime_'), x = string(x); end
            if ischar(x), x = cellstr(x); end
            if isa(set_, 'mstime_'), set_ = string(set_); end
            if isa(set_, 'categorical'), set_ = cellstr(set_); end
            if iscell(x) || isstring(x)
                sz = size(x); x = cellstr(x); x = strtrim(x(:));
                gone = cellfun(@isempty, x) | strcmp(x, '<missing>') | strcmp(x, '<undefined>');
                if isempty(a), v = unique(x(~gone)); v = v(:); if isempty(v), v = cell(0, 1); end, else, v = cellstr(set_); v = v(:); end
                [~, c] = ismember(x, v); c = double(c); c(c == 0 | gone) = NaN;
                if isempty(names), names = v; end
            elseif isnumeric(x) || islogical(x)
                sz = size(x); x = x(:);
                if isempty(a), v = unique(x(~isnan(x))); else, v = set_(:); end
                [~, c] = ismember(x, v); c = double(c); c(c == 0) = NaN;
                if isempty(names), names = cellstr(string(v)); names = names(:); end
            else
                error('MATLAB:categorical:InvalidData', 'Unable to make categories from values of class ''%s''.', class(x));
            end
            if numel(names) ~= numel(v), error('MATLAB:categorical:InvalidNames', 'The number of category names must match the number of values.'); end
            [u, ~, j] = unique(names, 'stable');
            if numel(u) < numel(names), k = ~isnan(c); c(k) = j(c(k)); names = u; end
            o.codes = reshape(c, sz); o.cats = names(:);
        end
        function c = categories(o), c = o.cats; end
        function d = double(o), d = o.codes; end
        function c = cellstr(o)
            n = [o.cats; {'<undefined>'}]; k = o.codes; k(isnan(k)) = numel(n);
            c = reshape(n(k), size(k));
        end
        function s = string(o), s = string(cellstr(o)); s(isnan(o.codes)) = missing; end
        function c = char(o), c = char(cellstr(o)); end
        function r = isundefined(o), r = isnan(o.codes); end
        function r = ismissing(o), r = isnan(o.codes); end
        function r = isordinal(o), r = o.ordinal; end
        function r = isprotected(o), r = o.protected; end
        function r = iscategory(o, n), r = ismember(cellstr(n), o.cats); end
        function o = addcats(o, n, varargin)
            n = cellstr(n); n = n(:); k = numel(o.cats);
            if any(ismember(n, o.cats)), error('MATLAB:categorical:addcats:AlreadyExists', 'A category with this name exists already.'); end
            if numel(varargin) == 2
                k = find(strcmp(o.cats, char(varargin{2})));
                if strcmpi(varargin{1}, 'Before'), k = k - 1; end
            end
            m = o.codes > k; o.codes(m) = o.codes(m) + numel(n);
            o.cats = [o.cats(1:k); n; o.cats(k + 1:end)];
        end
        function o = removecats(o, n)
            if nargin < 2, keep = ismember((1:numel(o.cats)).', o.codes); else, keep = ~ismember(o.cats, cellstr(n)); end
            o = keep_(o, find(keep));
        end
        function o = setcats(o, n)
            n = cellstr(n); n = n(:); [~, m] = ismember(o.cats, n); m = double(m); m(m == 0) = NaN;
            o = recode_(o, m); o.cats = n;
        end
        function o = reordercats(o, n)
            if nargin < 2, n = sort(o.cats); elseif isnumeric(n), n = o.cats(n); end
            n = cellstr(n);
            if ~isequal(sort(n(:)), sort(o.cats)), error('MATLAB:categorical:reordercats:InvalidNames', 'The names must be the categories of the array in another order.'); end
            o = setcats(o, n);
        end
        function o = renamecats(o, a, b)
            if nargin < 3
                b = cellstr(a); if numel(b) ~= numel(o.cats), error('MATLAB:categorical:renamecats:IncorrectNumNames', 'Specify one name for each category.'); end
                o.cats = b(:);
            else
                a = cellstr(a); b = cellstr(b); [f, k] = ismember(a, o.cats);
                if ~all(f), error('MATLAB:categorical:renamecats:InvalidNames', 'There is no category named ''%s''.', a{find(~f, 1)}); end
                o.cats(k) = b(:);
            end
            if numel(unique(o.cats)) < numel(o.cats), error('MATLAB:categorical:renamecats:DuplicateNames', 'The new names must be unique.'); end
        end
        function o = mergecats(o, a, b)
            a = cellstr(a); if nargin < 3, b = a{1}; end
            [f, k] = ismember(a, o.cats); k = k(f); if isempty(k), return, end
            m = (1:numel(o.cats)).'; m(k) = k(1); o = recode_(o, m); o.cats{k(1)} = char(b);
            q = setdiff(1:numel(o.cats), k(2:end)); o = keep_(o, q(:));
        end
        function n = countcats(o, d)
            if nargin < 2, d = 1 + (size(o.codes, 1) == 1); end
            m = numel(o.cats); c = o.codes; if d == 2, c = c.'; end
            n = zeros(m, size(c, 2));
            for k = 1:m, n(k, :) = sum(c == k, 1); end
            if d == 2, n = n.'; end
        end
        function varargout = histcounts(o, varargin), v = o(:); varargout = {countcats(v).', o.cats.'}; end
        function varargout = summary(o)
            n = countcats(o(:));
            if nargout, s = struct(); for k = 1:numel(n), s.(matlab.lang.makeValidName(o.cats{k})) = n(k); end, varargout = {s}; return, end
            t = [o.cats, arrayfun(@(v) sprintf('%d', v), n, 'UniformOutput', false)];
            if any(isnan(o.codes(:))), t = [t; {'<undefined>', sprintf('%d', sum(isnan(o.codes(:))))}]; end
            fprintf('%s', grid_text_(t));
        end
        function r = eq(a, b), [a, b] = pair_(a, b, false); r = a == b; end
        function r = ne(a, b), [a, b] = pair_(a, b, false); r = ~(a == b); end
        function r = lt(a, b), [a, b] = pair_(a, b, true); r = a < b; end
        function r = le(a, b), [a, b] = pair_(a, b, true); r = a <= b; end
        function r = gt(a, b), [a, b] = pair_(a, b, true); r = a > b; end
        function r = ge(a, b), [a, b] = pair_(a, b, true); r = a >= b; end
        function r = isequal(a, b, varargin)
            r = isequal(size(a), size(b)) && (isa(b, 'categorical') || istext_(b)) && all(reshape(eq(a, b), [], 1));
            if r && ~isempty(varargin), r = isequal(b, varargin{:}); end
        end
        function r = isequaln(a, b)
            r = isequal(size(a), size(b)) && isa(b, 'categorical') && all(reshape(eq(a, b) | (isnan(a.codes) & isnan(b.codes)), [], 1));
        end
        function [o, i] = sort(o, varargin), [o.codes, i] = sort(o.codes, varargin{:}); end
        function [o, i, j] = unique(o, varargin), [o.codes, i, j] = unique(o.codes, varargin{:}); end
        function [r, i] = ismember(a, b), [a, b] = pair_(a, b, false); [r, i] = ismember(a, b); end
        function o = min(o, varargin), need_order_(o, 'min'); o.codes = min(o.codes, varargin{:}); end
        function o = max(o, varargin), need_order_(o, 'max'); o.codes = max(o.codes, varargin{:}); end
        function o = median(o, varargin), need_order_(o, 'median'); o.codes = floor(median(o.codes, varargin{:})); end
        function o = mode(o, varargin), o.codes = mode(o.codes, varargin{:}); end
        function o = times(a, b)
            % All combinations of the categories of two arrays.
            o = a; n = numel(b.cats); o.codes = (a.codes - 1) .* n + b.codes; o.ordinal = false;
            o.cats = cell(numel(a.cats) * n, 1);
            for i = 1:numel(a.cats), for j = 1:n, o.cats{(i - 1) * n + j} = [a.cats{i} ' ' b.cats{j}]; end, end
        end
        function o = rmmissing(o), o.codes = o.codes(~isnan(o.codes)); end
        function o = fillmissing(o, ~, v), o(isnan(o.codes)) = v; end
        function o = horzcat(varargin), o = join_(first_object_(varargin), 2, varargin); end
        function o = vertcat(varargin), o = join_(first_object_(varargin), 1, varargin); end
        function o = cat(d, varargin), o = join_(first_object_(varargin), d, varargin); end
        function o = subsasgn(o, s, v)
            if strcmp(s(1).type, '()') && numel(s) == 1 && ~(isnumeric(v) && isempty(v))
                if isnumeric(o), o = categorical(cell(0, 0)); end
                v = like_(o, v, true); [o, c] = align_(o, v);
                k = o.codes; k = subsasgn(k, s, c); k(k == 0) = NaN; o.codes = k;
            else
                o = builtin('subsasgn', o, s, v);
            end
        end
        function varargout = bar(varargin), [varargout{1:nargout}] = category_plot_('bar', varargin{:}); end
        function varargout = barh(varargin), [varargout{1:nargout}] = category_plot_('barh', varargin{:}); end
        function varargout = plot(varargin), [varargout{1:nargout}] = category_plot_('plot', varargin{:}); end
        function varargout = scatter(varargin), [varargout{1:nargout}] = category_plot_('scatter', varargin{:}); end
        function varargout = stem(varargin), [varargout{1:nargout}] = category_plot_('stem', varargin{:}); end
        function varargout = boxplot(varargin), a = varargin; a{end} = a{end}.codes; [varargout{1:nargout}] = boxplot(a{:}); end
        function varargout = histogram(o, varargin)
            n = countcats(o(:)); [varargout{1:nargout}] = bar(1:numel(n), n); xticks(1:numel(n)); xticklabels(o.cats);
        end
        function varargout = pie(o, varargin), [varargout{1:nargout}] = pie(countcats(o(:)), varargin{:}, o.cats.'); end
        function disp(o)
            if ~isempty(o.codes), fprintf('%s', grid_text_(cellstr(o))); end
        end
        function head_(o)
            if isscalar(o.codes), fprintf('  categorical\n\n'); elseif isempty(o.codes), fprintf('  %s empty categorical array\n', dims_text_(o.codes)); else, fprintf('  %s categorical array\n\n', dims_text_(o.codes)); end
        end
    end
    methods (Hidden)
        function need_order_(o, f), if ~o.ordinal, error('MATLAB:categorical:NotOrdinal', 'The function ''%s'' needs an ordinal categorical array.', f); end, end
        function o = recode_(o, m)
            k = ~isnan(o.codes); o.codes(k) = m(o.codes(k));
        end
        function o = keep_(o, k)
            m = nan(numel(o.cats), 1); m(k) = 1:numel(k); o = recode_(o, m); o.cats = o.cats(k);
        end
        function r = like_(o, x, strict)
            % x as an array with the categories of o where they apply.
            if isa(x, 'categorical'), r = x; return, end
            if ~(istext_(x) || isa(x, 'mstime_')), error('MATLAB:categorical:InvalidComparisonTypes', 'Cannot combine or compare a categorical array with a value of class ''%s''.', class(x)); end
            r = categorical(x);
            if strict && isempty(o.cats) && ~o.protected, return, end
        end
        function [o, c] = align_(o, v)
            % Codes of v in the categories of o, which grow when they may.
            [f, m] = ismember(v.cats, o.cats); m = double(m);
            if ~all(f)
                if o.protected, error('MATLAB:categorical:ProtectedCategories', 'Cannot add the category ''%s'': the categories of the array are protected.', v.cats{find(~f, 1)}); end
                m(~f) = numel(o.cats) + (1:sum(~f)); o.cats = [o.cats; v.cats(~f)];
            end
            v = recode_(v, m); c = v.codes;
        end
        function [x, y] = pair_(a, b, order)
            if ~isa(a, 'categorical'), t = like_(b, a, false); o = b; a = t; elseif ~isa(b, 'categorical'), b = like_(a, b, false); o = a; else, o = a; end
            if order
                need_order_(o, 'relational operator');
                if ~all(ismember(a.cats, o.cats)) || ~all(ismember(b.cats, o.cats)), error('MATLAB:categorical:InvalidOrdinalComparison', 'The value is not one of the categories of the ordinal array.'); end
            end
            o.protected = false; [o, x] = align_(o, a); [~, y] = align_(o, b);
        end
        function o = join_(o, d, a)
            a = a(~cellfun(@(x) isnumeric(x) && isempty(x), a)); c = cell(size(a));
            for i = 1:numel(a), [o, c{i}] = align_(o, like_(o, a{i}, false)); end
            o.codes = cat(d, c{:});
        end
    end
end
