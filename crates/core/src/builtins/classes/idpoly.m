classdef idpoly < idmodel
    % Polynomial model A y = B/F u + C/D e in powers of z^-1.
    properties
        A = 1
        B = {}
        C = 1
        D = 1
        F = {}
    end
    methods
        function m = idpoly(A, B, C, D, F, v, ts, varargin)
            m.Ts = 1; if nargin == 0, return, end
            if nargin < 2, B = []; end
            if nargin < 3 || isempty(C), C = 1; end
            if nargin < 4 || isempty(D), D = 1; end
            if nargin < 5 || isempty(F), F = 1; end
            if nargin < 6 || isempty(v), v = 1; end
            if nargin < 7 || isempty(ts), ts = 1; end
            if isempty(A), A = 1; end
            if ~iscell(B), if isempty(B), B = {}; else, B = {B}; end, end
            if ~iscell(F), F = repmat({F}, 1, max(numel(B), ~isempty(B))); end
            if numel(F) ~= numel(B), error('Ident:idpoly:sizes', 'B and F must have one polynomial for each input.'); end
            for p = [{A, C, D}, F(:).'], if p{1}(1) ~= 1, error('Ident:idpoly:monic', 'The polynomials A, C, D and F must start with 1.'); end, end
            m.A = A(:).'; m.B = B; m.C = C(:).'; m.D = D(:).'; m.F = F; m.NoiseVariance = v; m.Ts = ts;
        end
        function g = plainmodel(m)
            n = numel(m.B); if ~n, error('Ident:idpoly:series', 'A model of a time series has no inputs.'); end
            num = cell(1, n); den = num;
            for k = 1:n
                b = m.B{k}(:).'; a = conv(m.A, m.F{k}); q = max(numel(a), numel(b)); num{k} = [b, zeros(1, q - numel(b))]; den{k} = [a, zeros(1, q - numel(a))];
            end
            g = tf(num, den, m.Ts); g.InputName = m.InputName; g.OutputName = m.OutputName;
        end
        function [a, b, c, d, f] = polydata(m)
            a = m.A; b = m.B; c = m.C; d = m.D; f = m.F; if numel(b) == 1, b = b{1}; f = f{1}; end
        end
        function v = subsref(m, s)
            v = subsref@lti(m, s(1));
            if strcmp(s(1).type, '.') && any(strcmpi(s(1).subs, {'B', 'F'})) && iscell(v) && isscalar(v), v = v{1}; if numel(s) > 1 && strcmp(s(2).type, '{}'), v = {v}; end, end
            if numel(s) > 1, v = subsref(v, s(2:end)); end
        end
        function disp(m)
            t = {'A', 'B', 'C', 'D', 'F'}; use = [~isequal(m.A, 1), ~isempty(m.B), ~isequal(m.C, 1), ~isequal(m.D, 1), any(cellfun(@numel, m.F) > 1)];
            l = ''; if use(1), l = 'A(z)'; end, l = [l 'y(t) = ']; if use(2), l = [l 'B(z)']; if use(5), l = [l '/F(z)']; end, l = [l ' u(t) + ']; end
            if use(3), l = [l 'C(z)']; end, if use(4), if ~use(3), l = [l '1']; end, l = [l '/D(z)']; end
            fprintf('Discrete-time polynomial model:  %s\n', [strtrim(regexprep(l, '\)y', ') y')), ' e(t)']);
            for k = find(use)
                p = m.(t{k}); if ~iscell(p), p = {p}; end
                for j = 1:numel(p), n = t{k}; if numel(p) > 1, n = sprintf('%s%d', n, j); end, fprintf('  %s(z) = %s\n', n, zpoly_(p{j})); end
            end
            fprintf('\nSample time: %g seconds\n', m.Ts); idfitline_(m);
        end
    end
end
