classdef BlobAnalysis < matlab.System
    properties, AreaOutputPort = true; CentroidOutputPort = true; BoundingBoxOutputPort = true; MajorAxisLengthOutputPort = false; MinorAxisLengthOutputPort = false; OrientationOutputPort = false; EccentricityOutputPort = false; PerimeterOutputPort = false; LabelMatrixOutputPort = false; Connectivity = 8; MinimumBlobArea = 0; MaximumBlobArea = Inf; MaximumCount = 50; ExcludeBorderBlobs = false; OutputDataType = 'double'; end
    methods
        function o = BlobAnalysis(varargin), setProperties(o, nargin, varargin{:}); end
    end
    methods (Access = protected)
        function varargout = stepImpl(o, b)
            if ~islogical(b), error('vision:BlobAnalysis:class', 'A logical image is expected.'); end, if o.ExcludeBorderBlobs, b = imclearborder(b, o.Connectivity); end, [L, n] = bwlabel(b, o.Connectivity); p = regionprops(L, 'Area', 'Centroid', 'BoundingBox', 'MajorAxisLength', 'MinorAxisLength', 'Orientation', 'Eccentricity', 'Perimeter');
            a = [p.Area].'; k = find(a >= o.MinimumBlobArea & a <= o.MaximumBlobArea); k = k(1:min(end, o.MaximumCount)); p = p(k); m = numel(k); r = {}; get = @(n, w) reshape([p.(n)], w, []).'; box = zeros(m, 4); if m, box = get('BoundingBox', 4); box(:, 1:2) = box(:, 1:2) + 0.5; end
            if o.AreaOutputPort, r{end+1} = int32(a(k)); end, if o.CentroidOutputPort, c = zeros(m, 2); if m, c = get('Centroid', 2); end, r{end+1} = c; end, if o.BoundingBoxOutputPort, r{end+1} = int32(box); end
            for q = {'MajorAxisLength', 'MinorAxisLength', 'Orientation', 'Eccentricity', 'Perimeter'}, if o.([q{1} 'OutputPort']), v = zeros(m, 1); if m, v = get(q{1}, 1); end, if strcmp(q{1}, 'Orientation'), v = deg2rad(v); end, r{end+1} = v; end, end
            if o.LabelMatrixOutputPort, t = zeros(n + 1, 1); t(k + 1) = 1:m; r{end+1} = uint8(t(L + 1)); end, varargout = r;
        end
    end
end
