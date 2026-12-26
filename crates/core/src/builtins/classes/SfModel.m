classdef BlockDiagram < handle
    % An open model, as far as programs that look for charts need it.
    properties (SetAccess = private)
        Name = ''
        Path = ''
    end
    methods
        function o = BlockDiagram(n), o.Name = n; o.Path = n; end
        function v = find(o, varargin)
            b = sfobject_('charts', o.Name); all = {}; depth = [];
            for k = 1:numel(b)
                [id, d] = sfobject_('list', b{k}, 0); all{end + 1, 1} = sfthing_(b{k}, 0); depth(end + 1, 1) = 1;
                for i = 1:numel(id), all{end + 1, 1} = sfthing_(b{k}, id(i)); depth(end + 1, 1) = 1 + d(i); end
            end
            v = sffind_(all, depth, varargin);
        end
        function v = get(o, n), v = o.(n); end
        function tf = isprop(~, n), tf = any(strcmp(n, {'Name', 'Path'})); end
        function tf = eq(a, b), tf = isa(b, 'Simulink.BlockDiagram') && strcmp(a.Name, b.Name); end
    end
end
