classdef AppBase < handle
    % What programs made with App Designer are derived from.
    properties (Hidden)
        figure_ = []
    end
    methods
        function f = createCallbackFcn(app, fcn, withEvent)
            if nargin < 3, withEvent = false; end
            if withEvent, f = @(src, evt) fcn(app, evt); else, f = @(src, evt) fcn(app); end
        end
        function registerApp(app, fig), app.figure_ = fig; end
        function runStartupFcn(app, fcn), fcn(app); end
        function runRunningAppStartupFcn(app, fcn), fcn(app); end
        function setAutoResize(varargin), end
        function delete(app)
            if ~isempty(app.figure_) && isvalid(app.figure_), delete(app.figure_); end
        end
    end
end
