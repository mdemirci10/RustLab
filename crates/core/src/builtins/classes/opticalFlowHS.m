classdef opticalFlowHS < handle
    properties, Smoothness = 1; MaxIteration = 10; VelocityDifference = 0, end
    properties (Access = private), Old_ = []; end
    methods
        function o = opticalFlowHS(varargin), for k = 1:2:numel(varargin), o.(varargin{k}) = varargin{k+1}; end, end
        function reset(o), o.Old_ = []; end
        function f = flow_(o, I)
            I = imunit_(I); if ndims(I) > 2, error('vision:flow:gray', 'A grayscale image is expected.'); end, a = o.Old_; if isempty(a), a = I * 0; end, if ~isequal(size(a), size(I)), error('vision:flow:size', 'The size of the images must not change.'); end
            [u, v] = hornschunck_(a, I, o.Smoothness, o.MaxIteration, o.VelocityDifference);
            o.Old_ = I; f = opticalFlow(u, v);
        end
    end
end
