classdef RunTimePort < handle
% One port, state or work vector of a level 2 S-function.
    properties
        Name = ''
        Data = 0
        Dimensions = 1
        DatatypeID = 0
        Complexity = 'Real'
        DirectFeedthrough = true
        SamplingMode = 'Sample'
        SampleTime = [-1 0]
        UsedAsDiscState = false
    end
    methods (Static)
        function p = many(n)
            p = Simulink.RunTimePort.empty;
            for k = 1:n
                q = Simulink.RunTimePort();
                if k == 1, p = q; else, p(k) = q; end
            end
        end
    end
end
