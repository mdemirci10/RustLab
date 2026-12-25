classdef MSFcnRunTimeBlock < handle
% What a level 2 S-function sees of its block.
    properties
        NumInputPorts = 0
        NumOutputPorts = 0
        NumDialogPrms = 0
        NumContStates = 0
        NumDworks = 0
        SampleTimes = [-1 0]
        SimStateCompliance = 'DefaultSimState'
        CurrentTime = 0
        NextTimeHit = Inf
        IsMajorTimeStep = true
        BlockHandle = ''
        InputPort
        OutputPort
        DialogPrm
        ContStates
        Derivatives
        Dwork
        Methods = struct()
        DialogPrmsTunable = {}
    end
    methods
        function set.NumInputPorts(o, n)
            o.NumInputPorts = n;
            o.InputPort = Simulink.RunTimePort.many(n);
        end
        function set.NumOutputPorts(o, n)
            o.NumOutputPorts = n;
            o.OutputPort = Simulink.RunTimePort.many(n);
        end
        function set.NumDworks(o, n)
            o.NumDworks = n;
            o.Dwork = Simulink.RunTimePort.many(n);
        end
        function set.NumContStates(o, n)
            o.NumContStates = n;
            o.ContStates = Simulink.RunTimePort.many(1);
            o.ContStates.Data = zeros(n, 1);
            o.Derivatives = Simulink.RunTimePort.many(1);
            o.Derivatives.Data = zeros(n, 1);
        end
        function RegBlockMethod(o, name, f)
            o.Methods.(name) = f;
        end
        function SetPreCompInpPortInfoToDynamic(o)
            for k = 1:o.NumInputPorts, o.InputPort(k).Dimensions = -1; end
        end
        function SetPreCompOutPortInfoToDynamic(o)
            for k = 1:o.NumOutputPorts, o.OutputPort(k).Dimensions = -1; end
        end
        function SetPreCompPortInfoToDefaults(o), end
        function SetAccelRunOnTLC(o, v), end
        function SetSimViewingDevice(o, v), end
        function AutoRegRuntimePrms(o), end
        function AutoUpdateRuntimePrms(o), end
    end
end
