classdef (ArrayLike = 'h') Graphics
    % Figures, axes, plotted objects and controls, known by their numbers.
    properties (Hidden)
        h = zeros(0, 0)
    end
    methods
        function o = Graphics(h), if nargin, o.h = double(h); end, end
        function varargout = subsref(o, s)
            n = 1;
            if strcmp(s(1).type, '()')
                v = o; v.h = o.h(s(1).subs{:});
            else
                f = s(1).subs;
                if numel(s) > 1 && strcmp(s(2).type, '()') && any(strcmp(f, {'get', 'set', 'delete', 'isvalid', 'findobj'}))
                    [varargout{1:nargout}] = feval(f, o, s(2).subs{:}); return
                end
                if isscalar(o.h)
                    v = get(o, f);
                elseif numel(s) == 1
                    varargout = cell(1, numel(o.h)); for k = 1:numel(o.h), varargout{k} = get(o.h(k), f); end, return
                else
                    error('MATLAB:graphics:NotScalar', 'Select one graphics object before using its property ''%s''.', f);
                end
            end
            if numel(s) > n, [varargout{1:max(nargout, 1)}] = subsref(v, s(n + 1:end)); else, varargout = {v}; end
        end
        function o = subsasgn(o, s, v)
            if strcmp(s(1).type, '()')
                if numel(s) == 1
                    if isnumeric(v) && isempty(v), o.h(s(1).subs{:}) = []; else, if isnumeric(o), o = matlab.graphics.Graphics(o); end, o.h(s(1).subs{:}) = double(v); end
                else
                    k = o.h(s(1).subs{:}); subsasgn(matlab.graphics.Graphics(k), s(2:end), v);
                end
                return
            end
            f = s(1).subs;
            if numel(s) > 1
                if ~isscalar(o.h), error('MATLAB:graphics:NotScalar', 'Select one graphics object before changing its property ''%s''.', f); end
                w = get(o, f);
                if isa(w, 'matlab.graphics.Graphics') && strcmp(s(2).type, '.'), subsasgn(w, s(2:end), v); return, end
                v = subsasgn(w, s(2:end), v);
            end
            set(o, f, v);
        end
        function d = double(o), d = o.h; end
        function r = eq(a, b), r = double(a) == double(b); end
        function r = ne(a, b), r = double(a) ~= double(b); end
        function r = isequal(a, b), r = isequal(double(a), double(b)); end
        function r = not(o), r = ~isvalid(o); end
        function r = logical(o), r = isvalid(o); end
        function o = unique(o), o.h = unique(o.h); end
        function o = sort(o, varargin), o.h = sort(o.h, varargin{:}); end
        function [r, i] = ismember(a, b), [r, i] = ismember(double(a), double(b)); end
        function disp(o)
            if isscalar(o.h), fprintf('%s', handle_text_(o.h)); elseif isempty(o.h), fprintf('  %s empty graphics array.\n', dims_text_(o.h));
            else, fprintf('  %s graphics array:\n\n', dims_text_(o.h)); t = arrayfun(@(k) kind_text_(k), o.h, 'UniformOutput', false); fprintf('%s', grid_text_(t)); end
        end
    end
end
