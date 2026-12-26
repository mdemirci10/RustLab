% Data types of block diagrams.
function t = fixdt(varargin)
    if nargin == 0 || nargin > 5, error('Simulink:fixdt:Input', 'fixdt needs a type name, or signedness, word length and scaling.'); end
    a = varargin{1}; t = Simulink.NumericType;
    if isa(a, 'Simulink.NumericType'), t = a; return, end
    if ischar(a) || isstring(a), t = namedtype_(char(a)); return, end
    if nargin < 2 || ~all(cellfun(@(x) isnumeric(x) || islogical(x), varargin)) || ~all(cellfun(@isscalar, varargin)), error('Simulink:fixdt:Input', 'fixdt needs scalar numbers: fixdt(signed, word length, fraction length).'); end
    v = cellfun(@double, varargin); if any(~isfinite(v)), error('Simulink:fixdt:Input', 'The arguments of fixdt must be finite.'); end
    if v(2) ~= round(v(2)) || v(2) < 1 || v(2) > 128, error('Simulink:fixdt:WordLength', 'The word length must be a whole number from 1 to 128.'); end
    if v(1), t.Signedness = 'Signed'; else, t.Signedness = 'Unsigned'; end
    t.WordLength = v(2);
    switch nargin
        case 2, t.DataTypeMode = 'Fixed-point: unspecified scaling';
        case 3
            if v(3) ~= round(v(3)), error('Simulink:fixdt:FractionLength', 'The fraction length must be a whole number.'); end
            t.DataTypeMode = 'Fixed-point: binary point scaling'; t.FractionLength = v(3); t.Slope = 2 ^ -v(3);
        otherwise
            if nargin == 5, s = v(3) * 2 ^ v(4); else, s = v(3); end
            if s <= 0, error('Simulink:fixdt:Slope', 'The slope must be positive.'); end
            t.DataTypeMode = 'Fixed-point: slope and bias scaling'; t.Slope = s; t.Bias = v(end); t.FractionLength = -log2(s);
    end
end
function t = namedtype_(n)
    t = Simulink.NumericType; n = strtrim(n);
    plain = struct('double', 'Double', 'single', 'Single', 'boolean', 'Boolean', 'logical', 'Boolean');
    if isfield(plain, n), t.DataTypeMode = plain.(n); return, end
    q = regexp(n, '^(u?)int(8|16|32|64)$', 'tokens', 'once');
    if ~isempty(q), t = fixdt(isempty(q{1}), str2double(q{2}), 0); return, end
    q = regexp(n, '^([su])fix(\d+)((?:_[A-Za-z][^_]*)*)$', 'tokens', 'once');
    if isempty(q), error('Simulink:fixdt:Name', 'Unknown data type ''%s''.', n); end
    slope = 1; bias = 0; frac = 0; general = false;
    for p = regexp(q{3}, '_([A-Z][a-z]*)([^_]+)', 'tokens')
        x = str2double(strrep(strrep(strrep(p{1}{2}, 'n', '-'), 'p', '.'), 'e', 'e'));
        switch p{1}{1}
            case 'En', frac = str2double(p{1}{2}); slope = slope * 2 ^ -frac;
            case 'E', frac = -x; slope = slope * 2 ^ x;
            case 'S', slope = slope * x; general = true;
            case 'F', slope = slope * x; general = true;
            case 'B', bias = x; general = true;
            otherwise, error('Simulink:fixdt:Name', 'Unknown data type ''%s''.', n);
        end
    end
    if isnan(slope) || isnan(bias), error('Simulink:fixdt:Name', 'Unknown data type ''%s''.', n); end
    if general, t = fixdt(q{1} == 's', str2double(q{2}), slope, bias); else, t = fixdt(q{1} == 's', str2double(q{2}), frac); end
end
function r = typespec_(t)
    % For the block diagrams: a class name, or [signed, bits, slope, bias] with slope 0 for unspecified scaling.
    if isa(t, 'Simulink.AliasType'), t = t.BaseType; end
    if ischar(t) || isstring(t), t = fixdt(char(t)); end
    if ~isa(t, 'Simulink.NumericType'), error('Simulink:DataType:Invalid', 'It is not a data type.'); end
    switch t.DataTypeMode
        case 'Double', r = 'double';
        case 'Single', r = 'single';
        case 'Boolean', r = 'logical';
        case 'Fixed-point: unspecified scaling', r = [strcmp(t.Signedness, 'Signed'), t.WordLength, 0, 0];
        otherwise, r = [strcmp(t.Signedness, 'Signed'), t.WordLength, t.Slope, t.Bias];
    end
end
function sysrun_(full, plain)
    % setupImpl may leave out the inputs.
    try, full(); catch e
        if ~strcmp(e.identifier, 'MATLAB:TooManyInputs'), rethrow(e); end
        plain();
    end
end
