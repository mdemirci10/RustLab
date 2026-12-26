classdef OptimizationConstraint
    % Relations between expressions: every item is an expression that is <= 0 or == 0.
    properties
        Items = {}
        Relation = ''
        Sz = [1 1]
    end
    methods
        function c = OptimizationConstraint(e, rel, sz), if nargin == 0, return, end, c.Relation = rel; if isempty(e), c.Sz = sz; else, c.Items = {e}; c.Sz = size(e); end, end
        function varargout = size(c, varargin), varargout = {c.Sz}; if nargin > 1, varargout = {c.Sz(varargin{1})}; elseif nargout > 1, varargout = num2cell(c.Sz(1:nargout)); end, end
        function c = subsasgn(c, s, v)
            if ~strcmp(s(1).type, '()'), c = builtin('subsasgn', c, s, v); return, end, if ~isa(v, 'OptimizationConstraint'), error('optim:constr:assign', 'Assign a constraint such as x(1) <= 2.'); end
            if ~isempty(c.Relation) && ~strcmp(c.Relation, v.Relation), error('optim:constr:relation', 'All constraints of one array must have the same relation.'); end, c.Relation = v.Relation; c.Items = [c.Items, v.Items];
        end
        function c = vertcat(varargin), c = varargin{1}; for k = 2:nargin, if ~strcmp(c.Relation, varargin{k}.Relation), error('optim:constr:relation', 'All constraints of one array must have the same relation.'); end, c.Items = [c.Items, varargin{k}.Items]; end, end
        function c = horzcat(varargin), c = vertcat(varargin{:}); end
        function v = infeasibility(c, s), v = []; for k = 1:numel(c.Items), y = oxeval_(c.Items{k}, s); if strcmp(c.Relation, '=='), y = abs(y); else, y = max(y, 0); end, v = [v; y(:)]; end, if numel(v) == prod(c.Sz), v = reshape(v, c.Sz); end, end
        function show(c), r = c.Relation; if strcmp(r, '>='), r = '<='; end, for k = 1:numel(c.Items), t = strsplit(strtrim(oxtext_(c.Items{k})), char(10)); fprintf('  %s %s 0\n', [t; repmat({r}, 1, numel(t))]{:}); end, end
        function disp(c), fprintf('  %s OptimizationConstraint (%s)\n', strjoin(arrayfun(@num2str, c.Sz, 'UniformOutput', false), 'x'), c.Relation); show(c); end
    end
end
