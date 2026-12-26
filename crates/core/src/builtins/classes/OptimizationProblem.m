classdef OptimizationProblem
    % A problem written with variables; solve finds the solver that fits.
    properties
        Description = ''
        ObjectiveSense = 'minimize'
        Objective = []
        Constraints = struct()
        Equations = []
    end
    methods
        function varargout = subsref(p, s)
            if strcmp(s(1).type, '.') && strcmp(s(1).subs, 'Variables'), V = opvars_(p); r = struct(); for k = 1:numel(V), r.(V{k}.Name) = oxofvar_(V{k}); end, if numel(s) > 1, r = subsref(r, s(2:end)); end, varargout{1} = r; return, end
            if strcmp(s(1).type, '.') && ismethod(p, s(1).subs) && ~isprop(p, s(1).subs), a = {}; if numel(s) > 1, a = s(2).subs; end, [varargout{1:max(nargout, 1)}] = feval(s(1).subs, p, a{:}); return, end
            varargout{1} = builtin('subsref', p, s);
        end
        function p = subsasgn(p, s, v)
            if strcmp(s(1).type, '.') && isscalar(s)
                switch s.subs
                    case 'ObjectiveSense', i = find(strcmpi(v, {'minimize', 'min', 'maximize', 'max'})); if isempty(i), error('optim:problem:sense', 'The sense must be ''minimize'' or ''maximize''.'); end, v = {'minimize', 'maximize'}{1 + (i > 2)};
                    case 'Objective', if ~isempty(v) && ~isa(v, 'OptimizationExpression') && ~isnumeric(v), error('optim:problem:objective', 'The objective must be an expression.'); end, if prod(size(v)) > 1, error('optim:problem:objective', 'The objective must be a scalar expression.'); end
                end
            end
            p = builtin('subsasgn', p, s, v);
        end
        function varargout = solve(p, varargin), [varargout{1:max(nargout, 1)}] = opsolve_(p, varargin{:}); end
        function s = prob2struct(p, varargin), s = opstruct_(p, varargin{:}); end
        function varargout = varindex(p, name), V = opvars_(p); at = 0; r = struct(); for k = 1:numel(V), n = prod(V{k}.Size); r.(V{k}.Name) = at + (1:n); at = at + n; end, if nargin > 1, r = r.(char(name)); end, varargout{1} = r; end
        function s = optimoptions(p, varargin), s = optimoptions(opsolver_(p), varargin{:}); end
        function show(p)
            fprintf('\n  OptimizationProblem : %s\n\n', p.Description); V = opvars_(p); fprintf('\tSolve for:\n       %s\n', strjoin(cellfun(@(v) v.Name, V, 'UniformOutput', false), ', ')); if ~isempty(p.Objective), fprintf('\n\t%s:\n%s', p.ObjectiveSense, oxtext_(p.Objective)); end
            c = oplist_(p); if ~isempty(c), fprintf('\n\tsubject to:\n'); for k = 1:numel(c), show(c{k}); end, end, fprintf('\n');
        end
        function disp(p), fprintf('  OptimizationProblem with properties:\n\n       Description: ''%s''\n    ObjectiveSense: ''%s''\n         Variables: %d\n       Constraints: %d\n', p.Description, p.ObjectiveSense, numel(opvars_(p)), numel(oplist_(p))); end
    end
end
