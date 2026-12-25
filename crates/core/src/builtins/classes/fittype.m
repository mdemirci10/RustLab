classdef fittype
    % A model for fit: a name from the library, a formula, a list of linear terms or a function handle.
    properties
        name = 'custom'
        kind = 'custom'
        text = ''
        coeffs = {}
        indep = {'x'}
        dep = 'y'
        problem = {}
        linear = false
        fun = []
        options = []
    end
    methods
        function t = fittype(model, varargin)
            if nargin == 0, return, end
            if isa(model, 'fittype'), t = model; return, end
            t = fitmodel_(t, model, varargin);
        end
        function n = coeffnames(t), n = t.coeffs(:); end
        function n = numcoeffs(t), n = numel(t.coeffs); end
        function n = indepnames(t), n = t.indep(:); end
        function n = dependnames(t), n = {t.dep}; end
        function n = probnames(t), n = t.problem(:); end
        function n = numargs(t), n = numel(t.coeffs) + numel(t.problem) + numel(t.indep); end
        function n = argnames(t), n = [t.coeffs(:); t.problem(:); t.indep(:)]; end
        function s = formula(t), s = t.text; end
        function s = type(t), s = t.name; end
        function b = islinear(t), b = t.linear; end
        function y = feval(t, varargin)
            if numel(varargin) ~= numargs(t), error('curvefit:fittype:feval', 'The model needs %d inputs: %s.', numargs(t), strjoin(argnames(t), ', ')); end
            y = t.fun(varargin{:});
        end
        function varargout = subsref(t, s)
            if strcmp(s(1).type, '()'), r = feval(t, s(1).subs{:}); if numel(s) > 1, r = subsref(r, s(2:end)); end
            else, r = builtin('subsref', t, s); end
            varargout{1} = r;
        end
        function disp(t), fprintf('     %s:\n     %s\n', fittitle_(t), fithead_(t, 'f', true)); end
    end
end
