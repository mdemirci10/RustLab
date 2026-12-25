classdef CounterApp < matlab.apps.AppBase
    % An app as App Designer writes it.
    properties (Access = public)
        UIFigure matlab.ui.Figure
        Button   matlab.ui.control.Button
        Label    matlab.ui.control.Label
    end
    properties (Access = public)
        Count = 0
    end
    methods (Access = private)
        function startupFcn(app, n)
            app.Count = n; app.show();
        end
        function ButtonPushed(app, event)
            app.Count = app.Count + 1; app.show();
        end
        function show(app)
            app.Label.Text = sprintf('Count: %d', app.Count);
        end
        function createComponents(app)
            app.UIFigure = uifigure('Visible', 'off');
            app.UIFigure.Position = [100 100 300 200];
            app.UIFigure.Name = 'Counter';
            app.Button = uibutton(app.UIFigure, 'push');
            app.Button.ButtonPushedFcn = createCallbackFcn(app, @ButtonPushed, true);
            app.Button.Position = [100 80 100 22];
            app.Label = uilabel(app.UIFigure);
            app.UIFigure.Visible = 'on';
        end
    end
    methods (Access = public)
        function app = CounterApp(varargin)
            createComponents(app)
            registerApp(app, app.UIFigure)
            runStartupFcn(app, @(app)startupFcn(app, varargin{:}))
            if nargout == 0
                clear app
            end
        end
        function delete(app)
            delete(app.UIFigure)
        end
    end
end
