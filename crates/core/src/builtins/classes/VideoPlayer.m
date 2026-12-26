classdef VideoPlayer < matlab.System
    properties, Name = 'Video'; Position = []; end
    methods
        function o = VideoPlayer(varargin), setProperties(o, nargin, varargin{:}); end
        function show(o), end
        function r = isOpen(o), r = ~isempty(findobj('Type', 'figure', 'Name', o.Name)); end
    end
    methods (Access = protected)
        function varargout = stepImpl(o, I), videoshow_(I, o.Name); varargout = cell(1, nargout); end
    end
end
