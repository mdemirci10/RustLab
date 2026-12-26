classdef cameraIntrinsics
    properties, FocalLength = [1 1]; PrincipalPoint = [0 0]; ImageSize = [1 1]; RadialDistortion = [0 0]; TangentialDistortion = [0 0]; Skew = 0; end
    properties (Dependent), K, IntrinsicMatrix, end
    methods
        function c = cameraIntrinsics(f, p, s, varargin)
            if ~nargin, return, end, if isscalar(f), f = [f f]; end, c.FocalLength = double(f); c.PrincipalPoint = double(p); c.ImageSize = double(s);
            o = imoptions_(struct('RadialDistortion', [0 0], 'TangentialDistortion', [0 0], 'Skew', 0), varargin); c.RadialDistortion = o.RadialDistortion; c.TangentialDistortion = o.TangentialDistortion; c.Skew = o.Skew;
        end
        function k = get.K(c), k = [c.FocalLength(1) c.Skew c.PrincipalPoint(1); 0 c.FocalLength(2) c.PrincipalPoint(2); 0 0 1]; end
        function k = get.IntrinsicMatrix(c), k = c.K.'; end
    end
end
