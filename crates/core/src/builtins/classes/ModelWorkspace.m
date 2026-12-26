classdef ModelWorkspace < handle
    % Variables that only the blocks of one model see.
    properties (SetAccess = private), Model = ''; end
    properties (Dependent), DataSource, MATLABCode, end
    methods
        function w = ModelWorkspace(m), w.Model = m; end
        function assignin(w, n, v)
            if ~isvarname(n), error('Simulink:Workspace:Name', 'Give the name of a variable.'); end, [~, ~, s] = modelws_(w.Model); s.(n) = v; modelws_(w.Model, s);
        end
        function varargout = evalin(w, code)
            % New and changed variables stay in the workspace.
            s = modelws_(w.Model); [varargout{1:nargout}, t] = wsrun_(s, code, nargout); [~, ~, k] = modelws_(w.Model); any_ = false;
            for n = fieldnames(t)', if ~isfield(s, n{1}) || ~isequaln(s.(n{1}), t.(n{1})) || ~strcmp(class(s.(n{1})), class(t.(n{1}))), k.(n{1}) = t.(n{1}); any_ = true; end, end
            if any_, modelws_(w.Model, k); end
        end
        function v = getVariable(w, n), s = modelws_(w.Model); if ~isfield(s, n), error('Simulink:Workspace:Undefined', 'The workspace of model ''%s'' has no variable ''%s''.', w.Model, n); end, v = s.(n); end
        function setVariable(w, n, v), assignin(w, n, v); end
        function r = hasVariable(w, n), r = isfield(modelws_(w.Model), n); end
        function varargout = whos(w)
            s = modelws_(w.Model); n = fieldnames(s); o = struct('name', n, 'size', cellfun(@(k) size(s.(k)), n, 'UniformOutput', false), 'class', cellfun(@(k) class(s.(k)), n, 'UniformOutput', false));
            if nargout, varargout{1} = o; else, for k = 1:numel(o), fprintf('  %-16s %-12s %s\n', o(k).name, strjoin(string(o(k).size), 'x'), o(k).class); end, end
        end
        function clear(w, varargin)
            [~, ~, k] = modelws_(w.Model); if nargin < 2, k = struct(); set_param(w.Model, 'ModelWorkspaceCode', ''); else, for n = varargin, if isfield(k, n{1}), k = rmfield(k, n{1}); end, end, end, modelws_(w.Model, k);
        end
        function reload(w), if ~isempty(w.MATLABCode), modelws_(w.Model, struct()); end, end
        function save(w, f), s = modelws_(w.Model); save(f, '-struct', 's'); end
        function v = get.DataSource(w), if isempty(w.MATLABCode), v = 'Model File'; else, v = 'MATLAB Code'; end, end
        function set.DataSource(w, v), if strcmpi(v, 'Model File'), s = modelws_(w.Model); set_param(w.Model, 'ModelWorkspaceCode', ''); modelws_(w.Model, s); elseif ~any(strcmpi(v, {'MATLAB Code', 'M-Code'})), error('Simulink:Workspace:Source', 'DataSource must be ''Model File'' or ''MATLAB Code''.'); end, end
        function v = get.MATLABCode(w), v = get_param(w.Model, 'ModelWorkspaceCode'); end
        function set.MATLABCode(w, v), set_param(w.Model, 'ModelWorkspaceCode', v); end
        function disp(w), fprintf('  Simulink.ModelWorkspace of ''%s'' (%s)\n\n', w.Model, w.DataSource); whos(w); end
    end
end
