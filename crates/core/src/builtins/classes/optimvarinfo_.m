classdef optimvarinfo_ < handle
    % The data of an optimization variable, shared by all expressions with it.
    properties
        Name = ''
        Size = [1 1]
        Type = 'continuous'
        Lower = []
        Upper = []
        Index = {}
    end
end
