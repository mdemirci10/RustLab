classdef Object < handle
    % Something in a chart: the block of the chart, and its number there; 0 is the chart itself.
    properties (Hidden)
        block_ = ''
        id_ = 0
    end
    methods
        function o = Object(class, up, id)
            % From a program: Stateflow.State(chart). From here: the block and the number.
            if nargin == 3
                o.block_ = up; o.id_ = id;
            elseif nargin == 2
                if ~isa(up, 'Stateflow.Object') || ~isscalar(up)
                    error('Stateflow:object', 'A new %s needs the chart or state that it belongs to.', class);
                end
                o.block_ = up.block_; o.id_ = sfobject_('new', up.block_, up.id_, class);
            elseif nargin == 1
                error('Stateflow:object', 'A new %s needs the chart or state that it belongs to.', class);
            end
        end
        function varargout = subsref(o, s)
            if strcmp(s(1).type, '()')
                v = builtin('subsref', o, s(1));
                if isscalar(v)
                    % Lists of several kinds of things hold them as one class.
                    v = sfthing_(v.block_, v.id_);
                end
                s(1) = [];
                if isempty(s), varargout = {v}; else, [varargout{1:nargout}] = subsref(v, s); end
                return
            end
            n = s(1).subs;
            if ~strcmp(s(1).type, '.')
                error('MATLAB:badsubscript', 'Objects of a chart are indexed with () only.');
            end
            args = {};
            if numel(s) > 1 && strcmp(s(2).type, '()'), args = s(2).subs; end
            if any(strcmp(n, {'delete', 'view', 'set'}))
                if strcmp(n, 'delete'), n = 'erase_'; end
                feval(n, o, args{:}); varargout = {};
                return
            elseif any(strcmp(n, {'block_', 'id_'}))
                varargout = cell(1, numel(o));
                for k = 1:numel(o), varargout{k} = builtin('subsref', builtin('subsref', o, substruct('()', {k})), s); end
                return
            elseif any(strcmp(n, {'find', 'get', 'getParent', 'up', 'getChildren', 'isvalid', 'defaultTransitions', 'outerTransitions', 'innerTransitions', 'sourcedTransitions', 'sinkedTransitions'}))
                v = {feval(n, o, args{:})}; rest = s(2 + (numel(s) > 1 && strcmp(s(2).type, '()')):end);
            else
                v = cell(1, numel(o)); rest = s(2:end);
                for k = 1:numel(o), v{k} = get(builtin('subsref', o, substruct('()', {k})), n); end
            end
            if ~isempty(rest)
                if numel(v) ~= 1, error('MATLAB:index:expected_one_output_from_intermediate_indexing', 'Expected one output from a curly brace or dot indexing expression, but there were %d results.', numel(v)); end
                v = {subsref(v{1}, rest)};
            end
            varargout = v;
        end
        function o = subsasgn(o, s, v)
            if any(strcmp(s(1).type, {'()', '{}'}))
                if isscalar(s), o = builtin('subsasgn', o, s, v); return, end
                subsasgn(subsref(o, s(1)), s(2:end), v);
                return
            end
            n = s(1).subs;
            if any(strcmp(n, {'block_', 'id_'})), o = builtin('subsasgn', o, s, v); return, end
            if numel(s) > 1, v = subsasgn(get(o, n), s(2:end), v); end
            set(o, n, v);
        end
        function v = get(o, n)
            if strcmp(n, 'Chart')
                v = sfthing_(o.block_, 0);
                return
            end
            v = sfobject_('get', o.block_, o.id_, n);
            if any(strcmp(n, {'Source', 'Destination'}))
                if v == 0, v = []; else, v = sfthing_(o.block_, v); end
            end
        end
        function set(o, varargin)
            for k = 1:2:numel(varargin) - 1
                v = varargin{k + 1};
                if isa(v, 'Stateflow.Object')
                    if ~strcmp(v.block_, o.block_), error('Stateflow:object', 'A transition cannot leave its chart.'); end
                    v = v.id_;
                end
                for j = 1:numel(o), x = builtin('subsref', o, substruct('()', {j})); sfobject_('set', x.block_, x.id_, varargin{k}, v); end
            end
        end
        function tf = isprop(o, n)
            tf = any(strcmp(n, {'Id', 'SSIdNumber', 'Chart'})) || sfobject_('has', o.block_, o.id_, n);
        end
        function erase_(o)
            for k = 1:numel(o)
                x = builtin('subsref', o, substruct('()', {k}));
                if isvalid(x), sfobject_('delete', x.block_, x.id_); end
            end
        end
        function tf = isvalid(o)
            tf = false(size(o));
            for k = 1:numel(o)
                x = builtin('subsref', o, substruct('()', {k}));
                try, sfobject_('class', x.block_, x.id_); tf(k) = true; catch, end
            end
        end
        function p = getParent(o)
            u = sfobject_('up', o.block_, o.id_);
            if isempty(u), p = Simulink.BlockDiagram(strtok(o.block_, '/')); else, p = sfthing_(o.block_, u); end
        end
        function p = up(o), p = getParent(o); end
        function v = getChildren(o), v = find(o, '-depth', 1); v = v(~arrayfun(@(k) subsref(v, substruct('()', {k})) == o, 1:numel(v))); end
        function v = find(o, varargin)
            v = [];
            for k = 1:numel(o)
                x = builtin('subsref', o, substruct('()', {k}));
                [id, depth] = sfobject_('list', x.block_, x.id_);
                v = [v; sffind_([{x}; arrayfun(@(i) sfthing_(x.block_, i), id, 'UniformOutput', false)], [0; depth], varargin)];
            end
        end
        function v = defaultTransitions(o), v = ways_(o, @(t) isempty(get(t, 'Source')) && getParent(t) == o); end
        function v = sourcedTransitions(o), v = ways_(get(o, 'Chart'), @(t) isequal(get(t, 'Source'), o)); end
        function v = sinkedTransitions(o), v = ways_(get(o, 'Chart'), @(t) isequal(get(t, 'Destination'), o)); end
        function v = innerTransitions(o), v = ways_(get(o, 'Chart'), @(t) isequal(get(t, 'Source'), o) && getParent(t) == o); end
        function v = outerTransitions(o), v = ways_(get(o, 'Chart'), @(t) isequal(get(t, 'Source'), o) && getParent(t) ~= o); end
        function view(o), open_system(strtok(o.block_, '/')); end
        function tf = eq(a, b)
            tf = isa(a, 'Stateflow.Object') && isa(b, 'Stateflow.Object') && isscalar(a) && isscalar(b) && strcmp(a.block_, b.block_) && a.id_ == b.id_;
        end
        function tf = ne(a, b), tf = ~eq(a, b); end
        function tf = isequal(a, b), tf = eq(a, b); end
        function disp(o)
            for k = 1:numel(o)
                x = builtin('subsref', o, substruct('()', {k}));
                if ~isvalid(x), fprintf('  deleted object\n'); continue, end
                c = sfobject_('class', x.block_, x.id_);
                if x.id_ == 0, t = x.block_; elseif isprop(x, 'Name'), t = get(x, 'Name'); elseif isprop(x, 'LabelString'), t = get(x, 'LabelString'); else, t = ''; end
                fprintf('  Stateflow.%s %s\n', c, t);
            end
        end
    end
end
function v = ways_(o, f)
t = find(o, '-isa', 'Stateflow.Transition'); k = false(size(t));
for i = 1:numel(t), k(i) = f(builtin('subsref', t, substruct('()', {i}))); end
v = builtin('subsref', t, substruct('()', {k}));
if isempty(v), v = []; end
end
