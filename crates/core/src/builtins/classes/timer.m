classdef timer < handle
    % Runs a function after a delay, or again and again.
    properties
        Name = ''
        TimerFcn = ''
        StartFcn = ''
        StopFcn = ''
        ErrorFcn = ''
        Period = 1
        StartDelay = 0
        ExecutionMode = 'singleShot'
        BusyMode = 'drop'
        TasksToExecute = Inf
        UserData = []
        Tag = ''
    end
    properties (SetAccess = private)
        Running = 'off'
        TasksExecuted = 0
        AveragePeriod = NaN
    end
    properties (Hidden, Access = private)
        id = 0
    end
    methods
        function t = timer(varargin)
            for k = 1:2:numel(varargin), t.(name_(varargin{k})) = varargin{k + 1}; end
            if isempty(t.Name), t.Name = 'timer'; end
        end
        function start(t)
            for k = 1:numel(t)
                if strcmp(t(k).Running, 'on'), error('MATLAB:timer:start:alreadyRunning', 'Cannot start timer because it is already running.'); end
                t(k).TasksExecuted = 0; t(k).Running = 'on';
                run_(t(k), t(k).StartFcn, 'StartFcn');
                t(k).id = timer_start_(t(k), t(k).StartDelay);
            end
        end
        function stop(t)
            for k = 1:numel(t)
                if strcmp(t(k).Running, 'on')
                    timer_stop_(t(k).id); t(k).Running = 'off'; run_(t(k), t(k).StopFcn, 'StopFcn');
                end
            end
        end
        function wait(t)
            while any(arrayfun(@(x) strcmp(x.Running, 'on'), t)), serve_ui_(0.02); end
        end
        function delete(t), if strcmp(t.Running, 'on'), timer_stop_(t.id); t.Running = 'off'; end, end
        function p = tick_(t)
            % Time to the next run, 0 when done.
            p = 0;
            t.TasksExecuted = t.TasksExecuted + 1;
            try
                run_(t, t.TimerFcn, 'TimerFcn');
            catch e
                t.Running = 'off'; run_(t, t.ErrorFcn, 'ErrorFcn'); run_(t, t.StopFcn, 'StopFcn'); rethrow(e);
            end
            if strcmp(t.Running, 'off'), return, end
            if strcmpi(t.ExecutionMode, 'singleShot') || t.TasksExecuted >= t.TasksToExecute, t.Running = 'off'; run_(t, t.StopFcn, 'StopFcn'); return, end
            p = max(t.Period, 0.001);
        end
        function disp(t)
            fprintf('   Timer Object: %s\n\n   Timer Settings\n      ExecutionMode: %s\n             Period: %g\n           BusyMode: %s\n            Running: %s\n\n', t.Name, t.ExecutionMode, t.Period, t.BusyMode, t.Running);
        end
    end
    methods (Access = private)
        function run_(t, f, kind)
            if isempty(f) && ~isa(f, 'function_handle'), return, end
            if ischar(f) || isstring(f), evalin('base', char(f)); return, end
            e = struct('Type', kind, 'Data', struct('time', clock));
            if iscell(f), f{1}(t, e, f{2:end}); elseif nargin(f) == 0, f(); else, f(t, e); end
        end
    end
end
function n = name_(s)
    p = {'Name', 'TimerFcn', 'StartFcn', 'StopFcn', 'ErrorFcn', 'Period', 'StartDelay', 'ExecutionMode', 'BusyMode', 'TasksToExecute', 'UserData', 'Tag'};
    k = find(strcmpi(s, p));
    if isempty(k), error('MATLAB:timer:unrecognizedProperty', 'Unrecognized property ''%s'' for a timer.', s); end
    n = p{k};
end
