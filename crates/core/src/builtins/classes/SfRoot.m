classdef Root < handle
    % What sfroot returns: the way to all open models and their charts.
    methods
        function v = find(o, varargin)
            b = sfobject_('charts'); all = {}; depth = [];
            m = sfobject_('models');
            for k = 1:numel(m), all{end + 1, 1} = Simulink.BlockDiagram(m{k}); depth(end + 1, 1) = 1; end
            for k = 1:numel(b)
                [id, d] = sfobject_('list', b{k}, 0); all{end + 1, 1} = sfthing_(b{k}, 0); depth(end + 1, 1) = 2;
                for i = 1:numel(id), all{end + 1, 1} = sfthing_(b{k}, id(i)); depth(end + 1, 1) = 2 + d(i); end
            end
            v = sffind_(all, depth, varargin);
        end
        function disp(o), fprintf('  Root of all models and charts\n'); end
    end
end
