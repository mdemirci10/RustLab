classdef dltape_ < handle
    % The operations of one dlfeval: for each result its operands and how gradients pass back.
    properties
        Base = 0
        N = 0
        P = cell(1, 256)
        B = cell(1, 256)
    end
end
