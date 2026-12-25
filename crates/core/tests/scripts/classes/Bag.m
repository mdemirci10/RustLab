classdef Bag
    properties
        Items = struct()
        Log = 0
    end
    methods
        function varargout = subsref(obj, s)
            if strcmp(s(1).type, '()')
                varargout{1} = obj.Items.(s(1).subs{1});
                if numel(s) > 1, varargout{1} = subsref(varargout{1}, s(2:end)); end
            else
                [varargout{1:max(nargout, 1)}] = builtin('subsref', obj, s);
            end
        end
        function obj = subsasgn(obj, s, v)
            if strcmp(s(1).type, '()')
                obj.Items.(s(1).subs{1}) = v;
                obj.Log = obj.Log + 1;
            else
                obj = builtin('subsasgn', obj, s, v);
            end
        end
        function n = numel(~, varargin), n = 1; end
    end
end
