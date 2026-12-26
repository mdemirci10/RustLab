% C and Rust code of models: it is compiled, run, and compared with the simulation at every step.
if ispc || mex('-setup') ~= 0 || system([tool() ' --version > /dev/null 2>&1']) ~= 0, disp('No C compiler: generated code is not tested.'), return, end
rust([]); old = cd; d = tempname; mkdir(d); cd(d); done = onCleanup(@() cd(old)); warning('off', 'all');
ex = fullfile(fileparts(which('CounterApp')), '..', '..', '..', '..', '..', 'examples');
s1 = {'s', 'Sources/Sine Wave', 'Frequency', '3'}; s2 = {'v', 'Sources/Sine Wave', 'Frequency', '2', 'Amplitude', '2', 'Phase', '1'}; s3 = {'b', 'Sources/Sine Wave', 'Frequency', '5', 'Bias', '0.2'};
sw = {'w', 'Sources/Sine Wave', 'Frequency', '[1 2 3]', 'Phase', '[0 1 2]'}; st = {'n', 'Sources/Repeating Sequence Stair', 'OutValues', '[1 3 2 -5 7 12 100.5 -77.5 3.3]', 'tsamp', '0.1'};

% --- blocks with one input, all in one model ---
M = 'Math Operations/'; D = 'Discontinuities/'; Z = 'Discrete/'; C = 'Continuous/'; L = 'Logic and Bit Operations/'; A = 'Signal Attributes/'; T = 'Lookup Tables/1-D Lookup Table';
pack({sw}, {{[M 'Gain'], 'Gain', '[1 -2 3]'}, {[M 'Gain'], 'Gain', '[1 2 3;4 5 6]', 'Multiplication', 'Matrix(K*u)'}, {[M 'Abs']}, {[M 'Sign']}, {[M 'Math Function'], 'Operator', 'exp'}, {[M 'Trigonometric Function'], 'Operator', 'atan'}, ...
  {[M 'Rounding Function'], 'Operator', 'fix'}, {[M 'Sqrt'], 'Operator', 'signedSqrt'}, {[M 'Sum of Elements']}, {[M 'MinMax'], 'Function', 'max', 'Inputs', '1'}, {[M 'Polynomial'], 'Coefs', '[1 -2 0.5]'}, ...
  {[D 'Saturation'], 'UpperLimit', '0.5', 'LowerLimit', '[-0.2 -0.3 -0.4]'}, {[D 'Dead Zone']}, {[D 'Relay'], 'OnSwitchValue', '0.5', 'OffSwitchValue', '-0.5'}, {[D 'Quantizer'], 'QuantizationInterval', '0.3'}, ...
  {[D 'Rate Limiter'], 'RisingSlewLimit', '0.5', 'FallingSlewLimit', '-0.7'}, {[D 'Backlash'], 'BacklashWidth', '0.4'}, {[D 'Hit Crossing'], 'HitCrossingOffset', '0.2'}, ...
  {[C 'Integrator'], 'InitialCondition', '[1 2 3]'}, {[C 'Integrator'], 'LimitOutput', 'on', 'UpperSaturationLimit', '0.5', 'LowerSaturationLimit', '-0.1'}, {[C 'Derivative']}, ...
  {[Z 'Unit Delay'], 'SampleTime', '0.2', 'InitialCondition', '[1 2 3]'}, {[Z 'Delay'], 'DelayLength', '4', 'SampleTime', '0.1'}, {[Z 'Memory'], 'InitialCondition', '4'}, {[Z 'Zero-Order Hold'], 'SampleTime', '0.3'}, {[Z 'First-Order Hold'], 'Ts', '0.3'}, ...
  {[Z 'Discrete-Time Integrator'], 'SampleTime', '0.2', 'IntegratorMethod', 'Integration: Trapezoidal', 'LimitOutput', 'on', 'UpperSaturationLimit', '0.4', 'LowerSaturationLimit', '0'}, {[Z 'Discrete Derivative'], 'SampleTime', '0.1'}, ...
  {[Z 'Discrete Filter'], 'Numerator', '[1 2]', 'Denominator', '[1 -0.5 0.1]', 'SampleTime', '0.1'}, {[Z 'Discrete FIR Filter'], 'Coefficients', '[0.5 0.3 0.2]', 'SampleTime', '0.1'}, {[Z 'Discrete Zero-Pole'], 'Zeros', '[0.3]', 'Poles', '[0 0.5]', 'Gain', '2', 'SampleTime', '0.1'}, ...
  {T, 'BreakpointsForDimension1', '[-1 0 0.5 1]', 'Table', '[3 1 4 1]'}, {T, 'BreakpointsForDimension1', '[-0.5 0 0.5 0.7]', 'Table', '[3 1 4 1]', 'ExtrapMethod', 'Clip'}, {T, 'BreakpointsForDimension1', '[-0.5 0 0.5 0.7]', 'Table', '[3 1 4 1]', 'InterpMethod', 'Cubic spline'}, ...
  {[L 'Compare To Constant'], 'relop', '>=', 'const', '0.3'}, {[L 'Detect Change']}, {[L 'Detect Rise Positive']}, {[L 'Logical Operator'], 'Operator', 'NOT'}, {[A 'IC'], 'Value', '7'}, {[A 'Width']}, {'Signal Routing/Selector', 'Indices', '[3 1]'}, ...
  {[A 'Data Type Conversion'], 'OutDataTypeStr', 'int8', 'RndMeth', 'Nearest'}, {[A 'Data Type Conversion'], 'OutDataTypeStr', 'single'}, {[A 'Data Type Conversion'], 'OutDataTypeStr', 'fixdt(1,8,3)', 'RndMeth', 'Convergent'}});
pack({s1}, {{[C 'Transfer Fcn'], 'Numerator', '[1 2]', 'Denominator', '[1 3 2]'}, {[C 'State-Space'], 'A', '[0 1;-2 -3]', 'B', '[0;1]', 'C', '[1 0;0 1]', 'D', '[0;1]'}, {[C 'Zero-Pole']}, {[C 'Transport Delay'], 'DelayTime', '0.35', 'InitialOutput', '3'}, ...
  {[C 'PID Controller'], 'D', '0.5', 'LimitOutput', 'on', 'UpperSaturationLimit', '1', 'LowerSaturationLimit', '-1', 'AntiWindupMode', 'clamping'}, {[Z 'Discrete PID Controller'], 'D', '0.5', 'SampleTime', '0.1'}, {[C 'Second-Order Integrator'], 'ICX', '1', 'LimitX', 'on', 'UpperLimitX', '1.2', 'LowerLimitX', '0'}, ...
  {[Z 'Discrete State-Space'], 'A', '[0 1;-0.2 -0.3]', 'B', '[0;1]', 'C', '[1 0]', 'D', '0', 'SampleTime', '0.2'}, {[Z 'Tapped Delay'], 'samptime', '0.1'}, {[A 'Rate Transition'], 'OutPortSampleTime', '0.3'}, {'Signal Processing/Analog Filter Design', 'N', '3'}, {'Control System/LTI System'}});

% --- two and three inputs; sources ---
pack({s1, s2}, {{[M 'Sum'], 'Inputs', '+-'}, {[M 'Product'], 'Inputs', '*/'}, {[M 'Math Function'], 'Operator', 'mod'}, {[M 'Trigonometric Function'], 'Operator', 'atan2'}, {[L 'Relational Operator'], 'Operator', '<'}, {[L 'Logical Operator'], 'Operator', 'XOR'}, ...
  {[M 'MinMax Running Resettable'], 'Function', 'max'}, {[M 'Dot Product']}, {[C 'Variable Transport Delay'], 'MaximumDelay', '3'}, {[C 'Integrator'], 'ExternalReset', 'rising'}, {[C 'Integrator'], 'InitialConditionSource', 'external'}, {[Z 'Delay'], 'ExternalReset', 'Rising', 'DelayLength', '3', 'SampleTime', '0.1'}, {'Lookup Tables/2-D Lookup Table'}});
pack({s1, s2, s3}, {{'Signal Routing/Switch', 'Threshold', '0.1'}, {[D 'Dead Zone Dynamic']}, {[D 'Saturation Dynamic']}, {[D 'Rate Limiter Dynamic']}, {[C 'Integrator'], 'ExternalReset', 'falling', 'InitialConditionSource', 'external'}});
pack({}, {{'Sources/Step', 'Time', '1', 'Before', '[1 2]'}, {'Sources/Ramp', 'start', '0.5', 'slope', '2'}, {'Sources/Constant', 'Value', '[1 2;3 4]'}, {'Sources/Constant', 'Value', 'int8([1 2 3])'}, {'Sources/Pulse Generator', 'Period', '0.7', 'PulseWidth', '30', 'PhaseDelay', '0.2'}, ...
  {'Sources/Signal Generator', 'WaveForm', 'sawtooth'}, {'Sources/Chirp Signal', 'T', '2'}, {'Sources/Clock'}, {'Sources/Digital Clock', 'SampleTime', '0.3'}, {'Sources/Random Number', 'Seed', '[1 2]', 'SampleTime', '0.3'}, {'Sources/Uniform Random Number'}, {'Sources/Counter Limited', 'uplimit', '5', 'tsamp', '0.2'}});

% --- complex numbers, buses, tags, stores ---
mk('m', {s1; s2; {'z', 'Math Operations/Real-Imag to Complex'}; {'e', 'Math Operations/Math Function', 'Operator', 'exp'}; {'p', 'Math Operations/Product', 'Inputs', '*/'}; {'q', 'Math Operations/Complex to Magnitude-Angle'}; {'bc', 'Signal Routing/Bus Creator'}; {'ba', 'Signal Routing/Bus Assignment', 'AssignedSignals', 'signal2'}; {'bs', 'Signal Routing/Bus Selector', 'OutputSignals', 'signal2,signal1'}; ...
  {'g', 'Signal Routing/Goto'}; {'f', 'Signal Routing/From'}; {'mm', 'Signal Routing/Data Store Memory', 'InitialValue', '2'}; {'r', 'Signal Routing/Data Store Read'}; {'wr', 'Signal Routing/Data Store Write'}; {'su', 'Math Operations/Sum'}}, ...
  {'s/1', 'z/1'; 'v/1', 'z/2'; 'z/1', 'e/1'; 'e/1', 'p/1'; 'z/1', 'p/2'; 'p/1', 'q/1'; 's/1', 'bc/1'; 'v/1', 'bc/2'; 'bc/1', 'ba/1'; 's/1', 'ba/2'; 'ba/1', 'bs/1'; 's/1', 'g/1'; 'r/1', 'su/1'; 'f/1', 'su/2'; 'su/1', 'wr/1'}, {'q/1', 'q/2', 'bs/1', 'bs/2', 'r/1'}); cg('m');

% --- types: rounding, wrapping and saturation ---
b = {st}; l = cell(0, 2); o = {}; k = 0; sat = {'on', 'off'};
for ty = {'int8', 'uint8', 'int32', 'uint32', 'single', 'fixdt(1,8,2)', 'fixdt(1,16,0.1,2)'}
  for r = {'Floor', 'Nearest', 'Zero', 'Convergent'}
    k = k + 1; q = sprintf('%d', k); a = {'RndMeth', r{1}, 'SaturateOnIntegerOverflow', sat{mod(k, 2) + 1}};
    b(end + 1:end + 3, 1) = {{['a' q], [A 'Data Type Conversion'], 'OutDataTypeStr', ty{1}, a{:}}; {['g' q], [M 'Gain'], 'Gain', '1.7', a{:}}; {['y' q], [M 'Sum'], a{:}}};
    l(end + 1:end + 4, :) = {'n/1', ['a' q '/1']; ['a' q '/1'], ['g' q '/1']; ['a' q '/1'], ['y' q '/1']; ['g' q '/1'], ['y' q '/2']}; o(end + 1:end + 2) = {['g' q '/1'], ['y' q '/1']};
  end
end
mk('m', b, l, o); cg('m');

% --- solvers and sample times ---
for s = {'ode1', 'ode2', 'ode3', 'ode4', 'ode5', 'FixedStepDiscrete'}
  if s{1}(1) == 'F', x = {'x', 'Discrete/Unit Delay', 'SampleTime', '0.1'}; else, x = {'x', 'Continuous/Transfer Fcn', 'Denominator', '[1 0.3 4]'}; end
  mk('m', {s1; x; {'z', 'Discrete/Zero-Order Hold', 'SampleTime', '0.2'}; {'u', 'Discrete/Unit Delay', 'SampleTime', '[0.3 0.1]'}}, {'s/1', 'x/1'; 'x/1', 'z/1'; 'z/1', 'u/1'}, {'x/1', 'z/1', 'u/1'}); set_param('m', 'Solver', s{1}, 'FixedStep', '0.05', 'StartTime', '0.5'); cg('m');
end
% The exact solution of x'' + x = 0 is met without the simulation.
mk('m', {{'i', [C 'Integrator'], 'InitialCondition', '1'}; {'j', [C 'Integrator']}; {'g', [M 'Unary Minus']}}, {'i/1', 'j/1'; 'j/1', 'g/1'; 'g/1', 'i/1'}, {'i/1', 'j/1'}); set_param('m', 'Solver', 'ode4', 'FixedStep', '0.01');
y = cg('m'); assert(max(abs(y(:, 2) - cos(y(:, 1)))) < 1e-9 && max(abs(y(:, 3) - sin(y(:, 1)))) < 1e-9 && size(y, 1) == 301)

% --- subsystems that run under conditions ---
for w = {'Enabled Subsystem', 'Triggered Subsystem', 'Enabled and Triggered Subsystem'}
  mk('m', {s1; s2; s3; {'t', ['Ports & Subsystems/' w{1}]}}, {'s/1', 't/1'}, {'t/1'}); if w{1}(1) == 'E', add_line('m', 'v/1', 't/Enable'); end, if contains(w{1}, 'Trig'), add_line('m', 'b/1', 't/Trigger'); end
  inner('m/t'); cg('m');
end
mk('m', {s1; {'p', 'Ports & Subsystems/Function-Call Generator', 'sample_time', '0.2'}; {'t', 'Ports & Subsystems/Function-Call Subsystem'}}, {'s/1', 't/1'; 'p/1', 't/Trigger'}, {'t/1'}); inner('m/t'); cg('m');
mk('m', {s1; s2; {'i', 'Ports & Subsystems/If', 'NumInputs', '1', 'IfExpression', 'u1 > 0.3'}; {'t1', 'Ports & Subsystems/If Action Subsystem'}; {'t2', 'Ports & Subsystems/If Action Subsystem'}; {'g', 'Signal Routing/Merge'}}, {'s/1', 'i/1'; 'i/1', 't1/Ifaction'; 'i/2', 't2/Ifaction'; 'v/1', 't1/1'; 's/1', 't2/1'; 't1/1', 'g/1'; 't2/1', 'g/2'}, {'g/1'}); inner('m/t1'); cg('m');
for w = {'For Iterator Subsystem', 'While Iterator Subsystem'}
  mk('m', {s1; {'t', ['Ports & Subsystems/' w{1}]}}, {'s/1', 't/1'}, {'t/1'}); cg('m');
end

% --- blocks that change the rate, filters that adapt, transforms, modulation ---
P = 'Signal Processing/'; d1 = {'s', 'Sources/Sine Wave', 'Frequency', '[3 1]', 'Phase', '[0 1]', 'SampleTime', '0.1'}; K = {'Control System/Kalman Filter', 'A', '[1 0.1;-0.2 0.9]', 'B', '[0;1]', 'C', '[1 0]', 'Q', '0.1', 'R', '0.2', 'SampleTime', '0.1'};
pack({d1}, {{[P 'Downsample'], 'N', '3', 'phase', '1', 'ic', '7'}, {[P 'Upsample'], 'N', '2'}, {[P 'Buffer'], 'N', '5', 'V', '2', 'ic', '3'}, {[P 'FIR Decimation'], 'D', '3', 'h', '[1 2 3 4]/10'}, {[P 'FIR Interpolation'], 'L', '2', 'h', '[1 2 3 4 5]/10'}}, '0.05');
d1{4} = '3'; d1{6} = '0'; d2 = [{'v'} d1(2:3) {'2'} d1(5:end)];
pack({d1, d2}, {{[P 'LMS Filter'], 'L', '4'}, {[P 'LMS Filter'], 'Algo', 'Normalized LMS', 'L', '4'}, K, [K {'UseCurrentEstimator', 'on', 'P0', '[2 0.5;0.5 1]', 'X0', '[1;-1]'}]});
mk('m', {d1; {'x', [P 'Buffer'], 'N', '4'}; {'y', [P 'Unbuffer'], 'N', '4'}; {'f', [P 'FFT']}; {'r', [M 'Complex to Real-Imag']}; {'i', [P 'IFFT']}; {'q', [M 'Complex to Real-Imag']}}, {'s/1', 'x/1'; 'x/1', 'y/1'; 'x/1', 'f/1'; 'f/1', 'r/1'; 'f/1', 'i/1'; 'i/1', 'q/1'}, {'y/1', 'r/1', 'r/2', 'q/1', 'x/1'}); d = cg('m');
assert(max(max(abs(d(:, 11:14) - d(:, 15:18)))) < 1e-14) % there and back
pack({{'w', 'Sources/Sine Wave', 'Frequency', '[1 2 3 4 5]', 'Phase', '[0 1 2 3 4]'}}, {{[P 'Magnitude FFT']}, {[P 'DCT']}, {[P 'IDCT']}, {[P 'Autocorrelation'], 'maxLag', '3'}, {[P 'Histogram'], 'umin', '-1', 'umax', '1', 'nbins', '4'}, {[P 'Pseudoinverse']}});
Q = 'Communications/'; a = {'M', '8', 'Dec', 'Gray'}; g = {'M', '16', 'Dec', 'Gray'}; N = [Q 'Rectangular QAM '];
mk('m', {{'s', 'Sources/Repeating Sequence Stair', 'OutValues', '0:7', 'tsamp', '0.1'}; [{'a', [Q 'M-PSK Modulator Baseband']} a]; [{'b', [Q 'M-PSK Demodulator Baseband']} a]; [{'c', [N 'Modulator Baseband']} g]; [{'e', [N 'Demodulator Baseband']} g]; {'r', [M 'Complex to Real-Imag']}}, ...
  {'s/1', 'a/1'; 'a/1', 'b/1'; 's/1', 'c/1'; 'c/1', 'e/1'; 'c/1', 'r/1'}, {'b/1', 'e/1', 'r/1', 'r/2'}); d = cg('m'); assert(isequal(d(:, 2), d(:, 3), mod((0:30)', 8)))

% --- algebraic loops ---
mk('m', {d1; {'a', [M 'Sum'], 'Inputs', '+-'}; {'g', [M 'Gain'], 'Gain', '3'}; {'f', [M 'Trigonometric Function'], 'Operator', 'tanh'}; {'c', [M 'Sum'], 'Inputs', '+-'}; {'t', [C 'Transfer Fcn'], 'Numerator', '[2 1]', 'Denominator', '[1 3]'}; {'i', [C 'Integrator']}}, ...
  {'s/1', 'a/1'; 'a/1', 'g/1'; 'g/1', 'f/1'; 'f/1', 'a/2'; 's/1', 'c/1'; 'c/1', 't/1'; 't/1', 'c/2'; 'c/1', 'i/1'}, {'a/1', 'i/1'}); d = cg('m'); u = sin(3*(0:0.1:3))'; assert(max(abs(d(:, 2) + tanh(3*d(:, 2)) - u)) < 1e-9)
mk('m', {{'z', [M 'Algebraic Constraint'], 'InitialGuess', '1'}; {'y', [M 'Algebraic Constraint'], 'InitialGuess', '2'}; {'k', 'Sources/Clock'}; {'p', [M 'Product']}; {'a', [M 'Sum'], 'Inputs', '++-'}; {'b', [M 'Sum'], 'Inputs', '+--'}; {'e', 'Sources/Constant', 'Value', '-1'}}, ...
  {'z/1', 'p/1'; 'z/1', 'p/2'; 'p/1', 'a/1'; 'y/1', 'a/2'; 'k/1', 'a/3'; 'a/1', 'z/1'; 'y/1', 'b/1'; 'z/1', 'b/2'; 'e/1', 'b/3'; 'b/1', 'y/1'}, {'z/1', 'y/1'}); d = cg('m'); assert(max(abs(d(:, 2).^2 + d(:, 3) - d(:, 1))) < 1e-9 && max(abs(d(:, 3) - d(:, 2) + 1)) < 1e-9)

% --- S-functions become part of the C program ---
sd = tempname; mkdir(sd); addpath(sd); f = {'sf_state', 'sf_filter', 'sf_mixed', 'sf_types'}; for k = 1:4, copyfile(fullfile(fileparts(ex), 'crates', 'core', 'tests', 'fixtures', 'sfun', [f{k} '.c']), sd); mex(fullfile(sd, [f{k} '.c']), '-outdir', sd, '-silent'); end
q = 'User-Defined Functions/S-Function'; mk('m', {s1; {'z', [Z 'Zero-Order Hold'], 'SampleTime', '0.2'}; {'a', q, 'FunctionName', 'sf_state', 'Parameters', '[0 1;-4 0], [0; 4], eye(2), zeros(2, 1), [2; 0]'}; {'b', q, 'FunctionName', 'sf_state', 'Parameters', '-1, 1, 1, 3, 0'}; {'c', q, 'FunctionName', 'sf_filter', 'Parameters', '1, 0.5, -0.8, 1, -1'}; ...
  {'d', q, 'FunctionName', 'sf_mixed', 'Parameters', '0.5, 0.2'}; {'i', 'Sources/Constant', 'Value', 'int16([1 2 3; 4 5 -6])'}; {'j', 'Sources/Constant', 'Value', 'uint8([1 2; 3 4])'}; {'k', 'Sources/Constant', 'Value', '[1+2i 3-4i]'}; {'e', q, 'FunctionName', 'sf_types', 'Parameters', '3'}; {'r', [M 'Complex to Real-Imag']}}, ...
  {'s/1', 'a/1'; 's/1', 'b/1'; 's/1', 'z/1'; 'z/1', 'c/1'; 's/1', 'd/1'; 'i/1', 'e/1'; 'j/1', 'e/2'; 'k/1', 'e/3'; 'e/3', 'r/1'}, {'a/1', 'b/1', 'c/1', 'd/1', 'd/2', 'e/1', 'e/2', 'r/1', 'r/2'});
r = make('m', false); [q, t] = system(['"' r.Program '" > out.csv']); assert(q == 0, '%s', t); d = readmatrix('out.csv'); o = sim('m'); d = d - [o.tout double(o.yout)]; assert(max(abs(d(:))) < 1e-12)
set_param('m', 'TargetLang', 'Rust'); bad(@() make('m'), 'S-functions'); delete(fullfile(sd, 'sf_mixed.c')); set_param('m', 'TargetLang', 'C'); bad(@() make('m'), 'sf_mixed.c'); rmpath(sd);

% --- MATLAB Function blocks ---
F = {'y = 0; if u > 0.5, y = 1; elseif u < -0.5, y = -1; else, y = u^2; end', 'persistent n; if isempty(n), n = 0; end, n = n + 1; y = n * u;', 'y = zeros(1,4); for k = 1:4, y(k) = u*k; end', 'y = 0; k = 0; while k < 7, k = k + 1; if mod(k,2) == 0, continue, end, y = y + sin(k*u); end', ...
  'switch round(3*u), case 0, y = 5; case {1,2}, y = 6; otherwise, y = 7; end', 'A = [1 u 0;-u 2 1;0 1 4]; y = inv(A)*[1;2;3];', 'A = eye(3)*u; A(2,:) = [1 2 3]; A(:,1) = A(:,1)+1; y = A(:);', '[m,i] = max([u;0.2;-u]); y = [m;i];', 'y = double(int8(100*u) + int8(50));', ...
  ['y = helper(u) + helper(2*u); end' newline 'function r = helper(x)' newline 'r = x^3 - 1;'], 'f = @(x) x.^2 + u; y = f(3) + sum(f([1 2 3]));', 's.a = u; s.b = [1 2 3]; s.a = s.a + 1; y = s.a * s.b;', 'y = sort([u -u 0.1 2*u]);', 'y = interp1([0 1 2],[3 u 5], 1 + u);', 'z = u + 2i; y = [real(z*z) imag(z^2) abs(z) angle(z)];', 'y = u; y(y > 0) = 0;', ...
  'c = {u, [1 2 3], ''a''}; c{1} = 2 * c{1}; y = c{1} * c{2} + numel(c);', ['y = total(1, u, [2 3]) + total(u); end' newline 'function r = total(varargin)' newline 'r = 0; for k = 1:nargin, r = r + sum(varargin{k}); end'], 'A = [1 u;2 3;u 4]; B = pinv(A); y = [B(:); norm(A)];'};
b = {s1}; l = {}; o = {};
for k = 1:numel(F), q = sprintf('x%d', k); b{end + 1, 1} = {q, 'User-Defined Functions/MATLAB Function', 'SampleTime', '0.1', 'Script', ['function y = f(u)' newline F{k} newline 'end']}; l(end + 1, :) = {'s/1', [q '/1']}; o{end + 1} = [q '/1']; end
mk('m', b, l, o); cg('m');
% An index that goes wrong stops the program instead of giving a number.
mk('m', {s1; {'x', 'User-Defined Functions/MATLAB Function', 'Script', sprintf('function y = f(u)\nv = [1 2 3]; y = v(round(3*u) + 1);\nend')}}, {'s/1', 'x/1'}, {'x/1'}); r = make('m', false); [q, t] = system(['"' r.Program '"']); assert(q ~= 0 && contains(t, 'ndex'), '%s', t)

% --- state charts ---
c = sprintf(['input u\noutput y = 0\noutput n = 0\noutput a active Work.Fast\nlocal k int8 = 0\nevent E local\nstate Work\n during: n = n + 1; if n == 9, E; end\n exit: y = -1;\n on every(3, tick): n = n + twice(u);\n history H\n state Slow\n  entry: k = k + 50; y = k;\n end\n state Fast\n  entry: y = 100;\n end\n -> Slow\n' ...
  ' Slow -> Fast [u > 0.5]{n = n + 1;}\n Fast -> Slow after(0.35, sec)\nend\nstate Rest\n parallel\n state P\n  du: y = y + in(Rest.Q.Q2);\n end\n state Q\n  state Q1\n  end\n  state Q2\n  end\n  -> Q1\n  Q1 -> Q2 [hasChanged(u) && u > -0.9]\n end\nend\njunction J\n-> Work\nWork -> J [u < 0]/n = n + 0.5;\nJ -> Rest [u < -0.5]\nWork -> Rest E\nRest -> Work [u > 0]\n' ...
  'function r = twice(x)\n junction A\n -> A {r = 2*x;}\nend\n']);
mk('m', {s1; {'c', 'User-Defined Functions/Chart', 'Chart', c}}, {'s/1', 'c/1'}, {'c/1', 'c/2', 'c/3'}); set_param('m', 'StopTime', '8'); y = cg('m'); assert(numel(unique(y(:, 2))) > 5 && any(y(:, 4)) && ~all(y(:, 4)))
c = sprintf('option C\ninput u\noutput y (2) = 0\nevent up rising\nevent go output\nstate A\n on up: y[0]++; go;\nend\nstate B\n en: y[1] += 1;\nend\n-> A\nA -> B after(2, up)\nB -> A up\n');
mk('m', {s1; s2; {'c', 'User-Defined Functions/Chart', 'Chart', c}; {'t', 'Ports & Subsystems/Function-Call Subsystem'}}, {'s/1', 'c/1'; 'v/1', 'c/Trigger'; 'c/2', 't/Trigger'; 'c/1', 't/1'}, {'c/1', 't/1'}); set_param('m', 'StopTime', '20'); cg('m');
% Atomic subcharts, state transition tables and truth tables; what charts have that C code has not is named.
c = sprintf('input u\noutput y = 0\noutput z = 0\nlocal k = 100\nstate Off\n du: k = k + 1;\nend\nstate On\n atomic\n map v = 2*u\n map w = y\n map p = 3\n en: z = k;\nend\n-> Off\nOff -> On after(3, tick)\nOn -> Off after(5, tick)\n');
mk('m', {s1; {'c', 'User-Defined Functions/Chart', 'Chart', c}}, {'s/1', 'c/1'}, {'c/1', 'c/2'}); set_param('m/c/On', 'Chart', sprintf('input v\noutput w\nlocal k = 0\nparameter p\nstate A\n du: k = k + 1; w = v + p*k;\nend\nstate B\n en: w = -k;\nend\n-> A\nA -> B [k == 2]\n')); y = cg('m'); assert(max(y(:, 3)) > 105 && any(y(:, 2) < 0));
mk('m', {s1; {'c', 'User-Defined Functions/State Transition Table'}; {'t', 'User-Defined Functions/Truth Table'}}, {'s/1', 'c/1'; 's/1', 't/1'}, {'c/1', 't/1'}); y = cg('m'); assert(any(y(:, 2)) && ~all(y(:, 3)));
for x = {'count(u > 0) > 2', 'count'; 'rising(u)', 'rising'}'
  mk('m', {s1; {'c', 'User-Defined Functions/Chart', 'Chart', sprintf('input u\noutput y = 0\nstate A\n du: y = y + 1;\nend\nstate B\nend\n-> A\nA -> B [%s]\n', x{1})}}, {'s/1', 'c/1'}, {'c/1'}); bad(@() make('m'), 'not supported in generated code');
end
mk('m', {s1; {'f', 'User-Defined Functions/Simulink Function'}; {'c', 'User-Defined Functions/Function Caller'}}, {'s/1', 'c/1'}, {'c/1'}); bad(@() make('m'), 'm/c');

% --- the examples ---
for x = {'bouncing_ball.mdl', 'pid_control.mdl', 'heating.slx', 'crossing.mdl'; {'Height/1', 'Velocity/1'}, {'Plant/1', 'Actuator/1'}, {'Room/1', 'Controller/1'}, {'Crossing/1', 'Crossing/2'}}
  load_system(fullfile(ex, x{1})); [~, m] = fileparts(x{1}); set_param(m, 'Solver', 'ode4', 'FixedStep', '0.01', 'StopTime', '30', 'SaveFormat', 'Array');
  for k = 1:2, n = sprintf('o_%d', k); add_block('built-in/Outport', [m '/' n]); add_line(m, x{2}{k}, [n '/1']); end
  y = cg(m); assert(size(y, 2) > 2 && any(diff(y(:, 2)))); close_system(m, 0);
end

% --- what is made, and options ---
mk('m', {s1; {'x', [C 'Integrator']}}, {'s/1', 'x/1'}, {'x/1'}); t = evalc('r = slbuild(''m'', ''GenerateCodeOnly'', true);'); assert(isempty(r.Program) && contains(t, 'm.c') && strcmp(r.Model, 'm'))
for f = {'m.h', 'm.c', 'm_data.c', 'Makefile', 'CMakeLists.txt'}, assert(exist(fullfile(r.Folder, f{1}), 'file') == 2, '%s', f{1}); end
if system('make --version > /dev/null 2>&1') == 0, [q, t] = system(['cd "' r.Folder '" && make 2>&1']); assert(q == 0, '%s', t); end
set_param('m', 'SystemTargetFile', 'ert.tlc', 'GenCodeOnly', 'on'); r = make('m'); assert(isempty(r.Program) && any(endsWith(r.Files, 'ert_main.c')) && contains(r.Folder, 'ert'))

% Any name of a block does.
mk('m', {s1; {['*// "x"' newline '%d\'], [M 'Gain'], 'Gain', '2'}; {'int', [M 'Bias'], 'Bias', '1'}; {'main', [M 'Abs']}; {'1 a', [C 'Integrator']}; {'m_step', [Z 'Memory']}; {char([287 252 351]), 'User-Defined Functions/MATLAB Function', 'Script', sprintf('function double = f(int)\ndouble = int + 1;\nend')}}, ...
  {'s/1', ['*// "x"' newline '%d\/1']; ['*// "x"' newline '%d\/1'], 'int/1'; 'int/1', 'main/1'; 'main/1', '1 a/1'; '1 a/1', 'm_step/1'; 'm_step/1', [char([287 252 351]) '/1']}, {'1 a/1', 'm_step/1', [char([287 252 351]) '/1']}); cg('m');

% --- System objects: the state after 31 steps by hand, and the program ---
mk('m', {{'s', 'Sources/Sine Wave', 'SampleTime', '0.1', 'Amplitude', '[1 2]'}; {'o', 'User-Defined Functions/MATLAB System', 'System', 'Recent', 'Gain', '3'}}, {'s/1', 'o/1'}, {'o/1', 'o/2'}); set_param('m', 'Solver', 'FixedStepDiscrete', 'FixedStep', '0.1', 'StopTime', '3', 'SaveFormat', 'Array');
h = Recent; h.Gain = 3; y = []; for k = 1:31, [v, n] = step(h, sin(0.1*(k-1))*[1; 2]); y(k, :) = [v' n]; end
a = sim('m'); assert(max(max(abs(a.yout - y))) < 1e-14); cg('m');

% --- what is refused names the block ---
set_param('m', 'Solver', 'ode45'); bad(@() rtwbuild('m'), 'fixed-step'); bad(@() rtwbuild('nobody'), 'nobody');
mk('m', {s1; {'x y', 'User-Defined Functions/MATLAB Function', 'Script', sprintf('function y = f(u)\ny = rand + u;\nend')}}, {'s/1', 'x y/1'}, {'x y/1'}); bad(@() make('m'), 'm/x y');
mk('m', {s1; {'c', 'User-Defined Functions/Chart', 'Chart', sprintf('option continuous\ninput u\noutput y = 0\nlocal h continuous = 1\nstate A\n du: h_dot = u; y = h;\nend\n-> A\n')}}, {'s/1', 'c/1'}, {'c/1'}); bad(@() make('m'), 'm/c');
close_system('m', 0);

% --- plain functions ---
fid = fopen('addup.m', 'w'); fprintf(fid, 'function [s, m] = addup(x, k)\ns = 0;\nfor i = 1:numel(x), s = s + k*x(i); end\nm = max(x);\nend\n'); fclose(fid);
t = evalc('codegen addup -args {zeros(1,4), 0}'); assert(contains(t, 'addup'), '%s', t); c = fileread(fullfile('codegen', 'lib', 'addup', 'addup.c')); assert(contains(c, 'addup('))
bad(@() codegen('addup'), 'args'); bad(@() codegen('nothing_here', '-args', {1}), 'nothing_here'); bad(@() codegen('addup', '-args', {1, 2}, '-lang:ada'), 'ada');

% --- Rust: the same models in one program ---
mk('m', {s1; {'x', [C 'Integrator']}}, {'s/1', 'x/1'}, {'x/1'}); set_param('m', 'TargetLang', 'Rust'); r = make('m'); assert(contains(r.Folder, 'm_rust_rtw') && isequal(r.Files(:)', {'Cargo.toml', 'src/lib.rs', 'src/main.rs'}))
c = fileread(fullfile(r.Folder, 'src', 'lib.rs')); assert(contains(c, 'pub fn step(&mut self)') && ~contains(c, 'unsafe {'))
evalc('codegen addup -args {zeros(1,4), 0} -lang:rust'); c = fileread(fullfile('codegen', 'rust', 'addup', 'src', 'lib.rs')); assert(contains(c, 'pub fn addup('))
i = fopen('held.m', 'w'); fprintf(i, 'function y = held(u, k)\npersistent s\nif isempty(s), s = zeros(3, 1); end\ns = [u; s(1:2)]; y = k*mean(s) + sum(s.^2);\nend\n'); fclose(i); rehash
evalc('codegen held -args {0, 0} -lang:rust'); f = fullfile('codegen', 'rust', 'held', 'src'); w = fileread(fullfile(f, 'lib.rs')); assert(contains(w, 'self.dw.held_s['))
if hasrust()
    i = fopen('held_main.rs', 'w'); fprintf(i, '#[path = "%s"]\nmod held;\nfn main() { let mut m = held::%s::new(); for v in [1.0, 2.5, -3.0, 4.0] { println!("{:.17}", m.held(v, 2.0)); } }\n', strrep(fullfile(f, 'lib.rs'), '\', '/'), char(regexp(w, 'impl (\w+) \{', 'tokens', 'once'))); fclose(i);
    [q, t] = system('rustc -A warnings -o held_main held_main.rs'); assert(q == 0, '%s', t); [q, t] = system(fullfile('.', 'held_main')); clear held
    y = zeros(4, 1); v = [1 2.5 -3 4]; for k = 1:4, y(k) = held(v(k), 2); end, assert(max(abs(sscanf(t, '%f') - y)) < 1e-14)
end
if ~hasrust(), disp('No Rust compiler: Rust code is not tested.'), return, end
rust('run', {'addup', c, 'let (mut s, mut m) = (0.0, 0.0); addup::addup(&[1.0, 5.0, 2.0, -1.0], 2.0, &mut s, &mut m); assert!(s == 14.0 && m == 5.0);'});
r = make('m', false); assert(isfile(r.Program)); [q, t] = system(['"' r.Program '" 1']); assert(q == 0 && startsWith(t, 'time,') && numel(strfind(t, newline)) == 12, '%s', t)
mk('m', {s1; {'x', 'User-Defined Functions/MATLAB Function', 'Script', sprintf('function y = f(u)\nv = [1 2 3]; y = v(round(3*u) + 1);\nend')}}, {'s/1', 'x/1'}, {'x/1'}); set_param('m', 'TargetLang', 'Rust'); r = make('m', false); [q, t] = system(['"' r.Program '"']); assert(q == 1 && contains(t, 'ndex') && ~contains(t, 'panic'), '%s', t)

function pack(in, list, step)
% Many blocks side by side, each with its own output.
b = in(:); l = cell(0, 2); o = {};
for k = 1:numel(list)
  q = sprintf('x%d', k); b{end + 1, 1} = [{q} list{k}]; o{end + 1} = [q '/1'];
  for j = 1:numel(in), l(end + 1, :) = {[in{j}{1} '/1'], sprintf('%s/%d', q, j)}; end
end
mk('m', b, l, o); if nargin > 2, set_param('m', 'FixedStep', step); end
cg('m');
end
function mk(m, blocks, lines, outs)
if bdIsLoaded(m), close_system(m, 0); end
new_system(m); set_param(m, 'Solver', 'ode3', 'FixedStep', '0.1', 'StopTime', '3', 'SaveFormat', 'Array');
for k = 1:numel(blocks), b = blocks{k}; add_block(char("simulink/" + b{2}), [m '/' b{1}], b{3:end}); end
for k = 1:numel(outs), add_block('simulink/Sinks/Out1', sprintf('%s/o_%d', m, k)); lines(end + 1, :) = {outs{k}, sprintf('o_%d/1', k)}; end
for k = 1:size(lines, 1), add_line(m, lines{k, 1}, lines{k, 2}); end
end
function inner(s)
% Something with memory inside.
delete_line(s, 'In1/1', 'Out1/1'); add_block('simulink/Discrete/Unit Delay', [s '/d'], 'SampleTime', '-1'); add_block('simulink/Math Operations/Sum', [s '/a']);
add_line(s, {'In1/1', 'd/1', 'a/1', 'a/1'}, {'a/1', 'a/2', 'd/1', 'Out1/1'});
end
function r = make(m, only)
if nargin < 2, only = true; end
r = []; evalc('r = rtwbuild(m, ''GenerateCodeOnly'', only);');
end
function d = cg(m)
r = make(m); c = r.Files(endsWith(r.Files, '.c')); p = fullfile(r.Folder, 'prog'); 
[cc, how] = tool(); q = strjoin(cellfun(@(f) ['"' fullfile(r.Folder, f) '"'], c(:)', 'UniformOutput', false), ' ');
[s, t] = system([cc ' ' how ' -o "' p '" ' q ' -lm 2>&1']); assert(s == 0, '%s', t);
[s, t] = system(['"' p '" > out.csv']); assert(s == 0, '%s', t); d = readmatrix('out.csv');
o = sim(m); n = size(d, 1); assert(numel(o.tout) == n, '%s: %d steps, not %d', m, n, numel(o.tout));
y = [o.tout double(o.yout)]; d = d(:, 1:size(y, 2)); % scopes follow the outputs
e = abs(d - y) ./ max(1, abs(y)); e(d == y | isnan(d) & isnan(y)) = 0; [w, i] = max(max(e, [], 1)); assert(w < 1e-10, '%s: output %d differs by %g', m, i - 1, w);
rust(m, y);
end
function y = hasrust()
persistent p
if isempty(p), p = system('rustc --version > /dev/null 2>&1') == 0; end
y = p;
end
function rust(m, y)
% Keep the Rust code of a model with what it must give; at the end all of them become one program.
persistent all
if isempty(m), all = {}; return, end
if ~hasrust(), return, end
if ~strcmp(m, 'run')
  set_param(m, 'TargetLang', 'Rust'); r = make(m); set_param(m, 'TargetLang', 'C');
  n = numel(all) + 1; d = sprintf('r%d', n); mkdir(d); all{n} = y;
  put(fullfile(d, 'lib.rs'), fileread(fullfile(r.Folder, 'src', 'lib.rs'))); f = fullfile(d, 'main.rs'); c = fileread(fullfile(r.Folder, 'src', 'main.rs')); c = regexprep(c, 'use \w+::Model;', 'use super::lib::Model;'); c = strrep(c, 'fn main()', 'pub fn main()'); put(f, c); return
end
mkdir(y{1}); put(fullfile(y{1}, 'mod.rs'), y{2}); c = sprintf('mod %s;\n', y{1}); d = '';
for k = 1:numel(all)
  c = [c sprintf('mod r%d { pub mod lib; pub mod main; }\n', k)]; d = [d sprintf('"r%d" => r%d::main::main(),\n', k, k)];
end
put('all.rs', [c sprintf('fn main() {\nmatch std::env::args().nth(1).unwrap().as_str() {\n%s_ => { %s }\n}\n}\n', d, y{3})]);
[s, t] = system('rustc --edition 2021 -D warnings -C debug-assertions=on -o all all.rs 2>&1'); assert(s == 0, '%s', t);
[s, t] = system(['"' fullfile(cd, 'all') '" 0 2>&1']); assert(s == 0, '%s', t);
for k = 1:numel(all)
  [s, t] = system(sprintf('"%s" r%d > out.csv', fullfile(cd, 'all'), k)); assert(s == 0, '%s', t); d = readmatrix('out.csv'); y = all{k}; d = d(:, 1:size(y, 2));
  e = abs(d - y) ./ max(1, abs(y)); e(d == y | isnan(d) & isnan(y)) = 0; [w, i] = max(max(e, [], 1)); assert(w < 1e-10, 'Rust %d: output %d differs by %g', k, i - 1, w);
end
end
function put(f, c)
h = fopen(f, 'w'); fprintf(h, '%s', c); fclose(h);
end
function [cc, how] = tool()
cc = getenv('CC'); if isempty(cc), cc = 'cc'; end
how = '-std=c99 -Wall -Wextra -Werror -ffp-contract=off';
end
function bad(f, w)
try, f(); catch e, assert(contains(e.message, w), '%s', e.message); return, end
error('no error where %s was expected', w);
end
