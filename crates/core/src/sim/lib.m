function r = simsizes(s)
n = {'NumContStates', 'NumDiscStates', 'NumOutputs', 'NumInputs', 'NumRoots', 'DirFeedthrough', 'NumSampleTimes'};
if nargin && isstruct(s)
    r = zeros(1, 7); for k = 1:7, if isfield(s, n{k}), r(k) = double(s.(n{k})); end, end
elseif nargin
    if ~isnumeric(s) || numel(s) < 6, error('Simulink:Simsizes:Input', 'simsizes needs a structure or a vector of sizes.'); end
    if numel(s) == 6, s(7) = 0; end
    for k = [1:4 6 7], r.(n{k}) = s(k); end
else
    for k = [1:4 6 7], r.(n{k}) = 0; end
end
end
