classdef System < handle
    properties (Access = private)
        Running_ = false
    end
    methods
        function varargout = step(obj, varargin)
            if ~obj.Running_
                sysrun_(@() setupImpl(obj, varargin{:}), @() setupImpl(obj));
                resetImpl(obj);
                obj.Running_ = true;
            end
            [varargout{1:max(nargout, 1)}] = stepImpl(obj, varargin{:});
        end
        function setup(obj, varargin)
            sysrun_(@() setupImpl(obj, varargin{:}), @() setupImpl(obj));
            resetImpl(obj);
            obj.Running_ = true;
        end
        function release(obj)
            if obj.Running_, releaseImpl(obj); end
            obj.Running_ = false;
        end
        function reset(obj), resetImpl(obj); end
        function r = isLocked(obj), r = obj.Running_; end
        function r = isDone(obj), r = isDoneImpl(obj); end
        function varargout = subsref(obj, s)
            if strcmp(s(1).type, '()') && isscalar(obj)
                [varargout{1:max(nargout, 1)}] = step(obj, s(1).subs{:});
            else
                n = nargout;
                if n == 0 && isscalar(s) && isprop(obj, s.subs), n = 1; end
                [varargout{1:n}] = builtin('subsref', obj, s);
            end
        end
    end
    methods (Access = protected)
        function setupImpl(obj, varargin), end
        function resetImpl(obj), end
        function releaseImpl(obj), end
        function r = isDoneImpl(obj), r = false; end
        function setProperties(obj, n, varargin)
            for k = 1:2:n - 1, obj.(varargin{k}) = varargin{k + 1}; end
        end
    end
end
