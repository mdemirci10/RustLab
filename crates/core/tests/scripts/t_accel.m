% Accelerator and rapid accelerator give what normal mode gives.
if mex('-setup') ~= 0, disp('No C compiler: the accelerator modes are not tested.'), return, end
cache = tempname; mkdir(cache); old = getenv('RUSTLAB_CACHE'); setenv('RUSTLAB_CACHE', cache); back = onCleanup(@() setenv('RUSTLAB_CACHE', old));
files = @() numel(dir(fullfile(cache, 'models', 'a*_*')));
new_system('a1'); set_param('a1', 'Solver', 'ode4', 'FixedStep', '0.01', 'StopTime', '5', 'SaveFormat', 'Array', 'SaveState', 'on');
assert(strcmp(get_param('a1', 'SimulationMode'), 'normal'))
B = {{'s', 'Sources/Sine Wave', 'Frequency', '[1 2 3]'}, {'g', 'Math Operations/Gain', 'Gain', '2'}, {'x', 'Continuous/Integrator', 'InitialCondition', '[1 2 3]'}, {'d', 'Discrete/Discrete Filter', 'Numerator', '[1 2]', 'Denominator', '[1 -0.5]', 'SampleTime', '0.1'}, {'i', 'Signal Attributes/Data Type Conversion', 'OutDataTypeStr', 'int8'}, ...
  {'c', 'Math Operations/Real-Imag to Complex'}, {'y', 'Sinks/Out1'}, {'y2', 'Sinks/Out1'}, {'sc', 'Sinks/Scope'}, {'ds', 'Sinks/Display'}, {'w', 'Sinks/To Workspace', 'VariableName', 'w', 'SaveFormat', 'Array'}, {'w2', 'Sinks/To Workspace', 'VariableName', 'w2', 'SaveFormat', 'Structure With Time'}};
for b = B, add_block(['simulink/' b{1}{2}], ['a1/' b{1}{1}], b{1}{3:end}); end
add_line('a1', {'s/1', 'g/1', 'x/1', 's/1', 'd/1', 'g/1', 'x/1', 's/1', 'd/1', 'i/1', 'c/1', 'x/1'}, {'g/1', 'x/1', 'y/1', 'd/1', 'i/1', 'sc/1', 'c/1', 'c/2', 'y2/1', 'w/1', 'w2/1', 'ds/1'});
a = sim('a1'); u = get_param('a1/ds', 'RuntimeObject'); modes = {'accelerator', 'rapid-accelerator'};
for m = modes
  lastwarn(''); b = sim('a1', 'SimulationMode', m{1}); assert(isempty(lastwarn), '%s', lastwarn); near(a, b)
  % Another value needs no new code; another structure does.
  n = files(); set_param('a1/g', 'Gain', '-3.5'); near(sim('a1'), sim('a1', 'SimulationMode', m{1})); set_param('a1', 'StopTime', '2'); near(sim('a1'), sim('a1', 'SimulationMode', m{1})); assert(files() == n && n > 0)
  set_param('a1/g', 'Gain', '[1 2 3]'); near(sim('a1'), sim('a1', 'SimulationMode', m{1})); assert(files() == n + 1)
  set_param('a1/g', 'Gain', '2'); set_param('a1', 'StopTime', '5');
end
% the setting of the model counts as well, and what cannot be compiled runs all the same
set_param('a1', 'SimulationMode', 'accelerator'); near(a, sim('a1')); lastwarn(''); b = sim('a1', 'Solver', 'ode45'); assert(contains(lastwarn, 'normal mode') && contains(lastwarn, 'ode45')); assert(numel(b.tout) ~= numel(a.tout))
lastwarn(''); sim('a1', 'StopTime', '1.005'); assert(contains(lastwarn, 'multiple')); lastwarn('');
try, set_param('a1', 'SimulationMode', 'fast'); error('x'); catch e, assert(contains(e.message, 'fast')), end
close_system('a1', 0);

% inputs from outside, a Stop block, and errors at run time
new_system('a2'); set_param('a2', 'Solver', 'ode3', 'FixedStep', '0.1', 'StopTime', '4', 'SaveFormat', 'Array', 'LoadExternalInput', 'on', 'ExternalInput', '[0 1 0; 2 5 1; 4 0 3]');
for b = {{'u', 'Sources/In1'}, {'v', 'Sources/In1'}, {'x', 'Continuous/Integrator'}, {'p', 'Math Operations/Product'}, {'y', 'Sinks/Out1'}, {'q', 'Logic and Bit Operations/Compare To Constant', 'relop', '>', 'const', '6'}, {'st', 'Sinks/Stop Simulation'}}, add_block(['simulink/' b{1}{2}], ['a2/' b{1}{1}], b{1}{3:end}); end
add_line('a2', {'u/1', 'x/1', 'v/1', 'p/1'}, {'x/1', 'p/1', 'p/2', 'y/1'}); a = sim('a2'); assert(numel(a.tout) == 41)
for m = modes, near(a, sim('a2', 'SimulationMode', m{1})); end
add_line('a2', {'x/1', 'q/1'}, {'q/1', 'st/1'}); a = sim('a2'); assert(numel(a.tout) < 41); for m = modes, near(a, sim('a2', 'SimulationMode', m{1})); end
add_block('simulink/User-Defined Functions/MATLAB Function', 'a2/f', 'Script', sprintf('function y = f(u)\nv = [1 2 3]; y = v(floor(u) + 1);\nend')); add_block('simulink/Sinks/Out1', 'a2/z'); add_line('a2', {'x/1', 'f/1'}, {'f/1', 'z/1'});
for m = modes, try, sim('a2', 'SimulationMode', m{1}); error('x'); catch e, assert(contains(e.message, 'ndex') && contains(e.message, 'time'), '%s', e.message), end, end
close_system('a2', 0);

function near(a, b)
f = {'tout', 'yout', 'xout', 'w'};
for k = 1:numel(f)
  if ~isprop(a, f{k}) && ~any(strcmp(a.who, f{k})), continue, end
  x = a.get(f{k}); y = b.get(f{k}); assert(isequal(size(x), size(y)) && strcmp(class(x), class(y)), '%s: size or class', f{k}); assert(max(abs(double(x(:)) - double(y(:)))) < 1e-10, '%s differs', f{k});
end
end
