classdef lti
    % What transfer functions, zero-pole-gain and state-space models have in common.
    properties
        Ts = 0
        InputDelay = 0
        InputName = {}
        OutputName = {}
        Name = ''
    end
    methods
        function c = plus(a, b), c = ltiop_('+', a, b); end
        function c = minus(a, b), c = ltiop_('+', a, ltiop_('*', -1, b)); end
        function c = mtimes(a, b), c = ltiop_('*', a, b); end
        function c = times(a, b), c = ltiop_('*', a, b); end
        function c = mrdivide(a, b), c = ltiop_('/', a, b); end
        function c = rdivide(a, b), c = ltiop_('/', a, b); end
        function c = mldivide(a, b), c = ltiop_('\', a, b); end
        function c = uminus(a), c = ltiop_('*', -1, a); end
        function c = uplus(a), c = a; end
        function c = inv(a), c = ltiop_('/', 1, a); end
        function c = mpower(a, n), c = ltipow_(a, n); end
        function c = power(a, n), c = ltipow_(a, n); end
        function c = transpose(a), c = ltitranspose_(a, false); end
        function c = ctranspose(a), c = ltitranspose_(a, true); end
        function c = horzcat(varargin), c = ltijoin_(2, varargin{:}); end
        function c = vertcat(varargin), c = ltijoin_(1, varargin{:}); end
        function c = blkdiag(varargin), c = append(varargin{:}); end
        function varargout = size(a, d)
            s = ltisize_(a);
            if nargin > 1
                varargout{1} = 1;
                if d <= 2, varargout{1} = s(d); end
            elseif nargout > 1
                varargout = {s(1), s(2)};
                varargout(3:nargout) = {1};
            elseif nargout == 1
                varargout{1} = s;
            else
                fprintf('%s with %d outputs and %d inputs.\n', ltikind_(a), s(1), s(2));
            end
        end
        function n = order(a), n = size(ltiss_(a), 1); end
        function e = eig(a), e = pole(a); end
        function [n, w] = norm(a, kind)
            if nargin < 2, kind = 2; end
            [n, w] = ltinorm_(a, kind);
        end
        function varargout = subsref(a, s)
            switch s(1).type
                case '()'
                    r = ltichannel_(a, s(1).subs{:});
                case '.'
                    if ~isprop(a, s(1).subs) && ismethod(a, s(1).subs)
                        % sys.step() style calls
                        args = {};
                        if numel(s) > 1 && strcmp(s(2).type, '()'), args = s(2).subs; s(2) = []; end
                        r = feval(s(1).subs, a, args{:});
                    else
                        r = builtin('subsref', a, substruct('.', ltiname_(a, s(1).subs)));
                    end
                otherwise
                    error('Models cannot be indexed with braces.');
            end
            if numel(s) > 1, r = subsref(r, s(2:end)); end
            varargout{1} = r;
        end
        function a = subsasgn(a, s, v)
            if ~strcmp(s(1).type, '.'), error('Models cannot be assigned by channel.'); end
            n = ltiname_(a, s(1).subs);
            if numel(s) > 1
                v = subsasgn(builtin('subsref', a, substruct('.', n)), s(2:end), v);
            end
            if any(strcmp(n, {'Numerator', 'Denominator', 'Z', 'P'})) && ~iscell(v), v = {v(:).'}; end
            a = builtin('subsasgn', a, substruct('.', n), v);
        end
        function a = set(a, varargin)
            for k = 1:2:numel(varargin), a = subsasgn(a, substruct('.', varargin{k}), varargin{k+1}); end
        end
        function v = get(a, n), v = subsref(a, substruct('.', n)); end
        function disp(a), ltidisp_(a); end
    end
end
