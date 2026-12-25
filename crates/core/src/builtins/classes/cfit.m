classdef cfit
    % A fitted curve or surface: call it with points, read its coefficients by name.
    properties
        model
        values = []
        given = {}
        centre = 0
        scale = 1
        normalized = false
        R = []
        dfe = 0
        mse = 0
        fixed = []
        pp = []
        data = {}
    end
    methods
        function f = cfit(t, varargin)
            if nargin == 0, return, end
            if isstruct(t), n = fieldnames(t); for k = 1:numel(n), f.(n{k}) = t.(n{k}); end, return, end
            f.model = t; n = numcoeffs(t); f.centre = zeros(1, numel(indepnames(t))); f.scale = 1 + f.centre;
            if ~isempty(varargin)
                if numel(varargin) ~= n + numel(probnames(t)), error('curvefit:cfit:values', 'A value for each of the %d coefficients is needed.', n); end
                f.values = [varargin{1:n}]; f.given = varargin(n+1:end);
            end
        end
        function y = feval(f, x, y2)
            if nargin > 2, x = {x, y2}; elseif numel(f.model.indep) == 2, x = {x(:, 1), x(:, 2)}; else, x = {x}; end
            for k = 1:numel(x), x{k} = (double(x{k}) - f.centre(k)) / f.scale(k); end
            if numel(x) == 2 && ~isequal(size(x{1}), size(x{2})), [x{1}, x{2}] = deal(x{1} + 0 * x{2}, x{2} + 0 * x{1}); end
            if ~isempty(f.pp), y = fitpp_(f.pp, x{1}); else, b = num2cell(f.values); y = f.model.fun(b{:}, f.given{:}, x{:}); if isscalar(y), y = repmat(y, size(x{1})); end, end
        end
        function v = coeffvalues(f), v = f.values(:).'; end
        function n = coeffnames(f), n = coeffnames(f.model); end
        function n = numcoeffs(f), n = numcoeffs(f.model); end
        function n = indepnames(f), n = indepnames(f.model); end
        function n = dependnames(f), n = dependnames(f.model); end
        function n = argnames(f), n = argnames(f.model); end
        function n = probnames(f), n = probnames(f.model); end
        function v = probvalues(f), v = [f.given{:}]; end
        function s = formula(f), s = formula(f.model); end
        function s = type(f), s = type(f.model); end
        function b = islinear(f), b = islinear(f.model); end
        function c = confint(f, level)
            if nargin < 2, level = 0.95; end
            if isempty(f.R), error('curvefit:cfit:confint', 'Confidence bounds need a parametric model fitted to data.'); end
            if f.dfe < 1, error('curvefit:cfit:confint', 'Confidence bounds need more points than coefficients.'); end
            se = zeros(1, numel(f.values)); k = ~f.fixed; q = fitinv_(f.R); se(k) = sqrt(f.mse * sum(q .^ 2, 2)); h = tinv((1 + level) / 2, f.dfe) * se; h(f.fixed) = NaN; v = f.values(:).'; c = [v - h; v + h];
        end
        function [ci, y] = predint(f, x, level, kind, together)
            if nargin < 3 || isempty(level), level = 0.95; end
            if nargin < 4, kind = 'observation'; end
            if nargin < 5, together = 'off'; end
            if isempty(f.R) || f.dfe < 1, error('curvefit:cfit:predint', 'Prediction bounds need a parametric model and more points than coefficients.'); end
            if numel(f.model.indep) == 1, x = x(:); end
            y = feval(f, x); J = fitjac_(@(b) feval(fitset_(f, b), x), f.values, f.model.linear); v = sum((J(:, ~f.fixed) * fitinv_(f.R)) .^ 2, 2); obs = strncmpi(kind, 'o', 1); p = sum(~f.fixed);
            if strcmpi(together, 'on'), t = sqrt((p + obs) * finv(level, p + obs, f.dfe)); else, t = tinv((1 + level) / 2, f.dfe); end
            h = t * sqrt(f.mse * (v + obs)); ci = [y(:) - h, y(:) + h];
        end
        function f = fitset_(f, b), f.values = b; end
        function [d, d2] = differentiate(f, x, y)
            if numel(f.model.indep) == 2
                if nargin < 3, y = x(:, 2); x = x(:, 1); end
                d = fitdiff_(@(v) feval(f, v, y), x); d2 = fitdiff_(@(v) feval(f, x, v), y); return
            end
            x = x(:);
            if ~isempty(f.pp), g = fnder(f.pp); t = (x - f.centre) / f.scale; d = fitpp_(g, t) / f.scale; d2 = fitpp_(fnder(g), t) / f.scale ^ 2;
            else, [d, d2] = fitdiff_(@(v) feval(f, v), x); end
        end
        function s = integrate(f, x, x0), s = zeros(size(x)); for k = 1:numel(x), s(k) = integral(@(t) feval(f, t), x0, x(k), 'AbsTol', 1e-12, 'RelTol', 1e-10); end, end
        function h = plot(f, varargin), h = fitplot_(f, varargin); if nargout == 0, clear h, end, end
        function s = fitraw_(f), s = struct('model', f.model, 'values', f.values, 'given', {f.given}, 'centre', f.centre, 'scale', f.scale, 'normalized', f.normalized, 'R', f.R, 'dfe', f.dfe, 'mse', f.mse, 'fixed', f.fixed, 'pp', f.pp, 'data', {f.data}); end
        function varargout = subsref(f, s)
            switch s(1).type
                case '()', r = feval(f, s(1).subs{:});
                case '.'
                    n = s(1).subs; k = find(strcmp(n, f.model.coeffs)); q = find(strcmp(n, f.model.problem));
                    if ~isempty(k), r = f.values(k); elseif ~isempty(q), r = f.given{q}; elseif strcmp(n, 'p') && ~isempty(f.pp), r = f.pp;
                    elseif ismethod(f, n), a = {}; if numel(s) > 1 && strcmp(s(2).type, '()'), a = s(2).subs; s(2) = []; end, r = feval(n, f, a{:});
                    else, error('curvefit:cfit:name', 'The name ''%s'' is not a coefficient or a problem parameter. Use coeffnames(f) to see the names.', n); end
                otherwise, error('curvefit:cfit:braces', 'Fits cannot be indexed with braces.');
            end
            if numel(s) > 1, r = subsref(r, s(2:end)); end
            varargout{1} = r;
        end
        function f = subsasgn(f, s, v)
            k = []; if strcmp(s(1).type, '.') && isscalar(s), k = find(strcmp(s.subs, f.model.coeffs)); end
            if isempty(k), error('curvefit:cfit:assign', 'Only the coefficients of a fit can be changed.'); end
            f.values(k) = v; f.R = [];
        end
        function disp(f), fitshow_(f); end
    end
end
