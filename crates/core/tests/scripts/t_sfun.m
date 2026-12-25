% S-functions of level 2 written in C and C++.
if mex('-setup') ~= 0, disp('No C compiler: compiled S-functions are not tested.'), return, end
src = fullfile(fileparts(which('CounterApp')), '..', '..', 'fixtures', 'sfun');
d = tempname; mkdir(d); addpath(d);
f = dir(fullfile(src, 'sf_*.c*')); assert(numel(f) == 11)
for k = 1:numel(f), mex(fullfile(src, f(k).name), '-outdir', d, '-silent'); end
near = @(a, b, tol) assert(isequal(size(a), size(b)) && max(abs(double(a(:)) - double(b(:)))) <= tol, 'off by %g', max(abs(double(a(:)) - double(b(:)))));
try, sf_twice(1); error('x'); catch e, assert(contains(e.message, 'S-Function block')); end

% two blocks with the same file, vectors and scalars
sys = 'a1'; new_system(sys); set_param(sys, 'SaveFormat', 'Array', 'StopTime', '3');
add_block('built-in/Sin', 'a1/s', 'Amplitude', '[1 2 3]'); add_block('built-in/Clock', 'a1/c');
for k = 1:2, add_block('built-in/S-Function', sprintf('a1/f%d', k), 'FunctionName', 'sf_twice'); add_block('built-in/Outport', sprintf('a1/y%d', k)); end
assert(isequal(get_param('a1/f1', 'Ports'), [1 1]));
add_line(sys, {'s/1', 'c/1', 'f1/1', 'f2/1'}, {'f1/1', 'f2/1', 'y1/1', 'y2/1'});
o = sim(sys); near(o.yout, [2*sin(o.tout)*[1 2 3], 2*o.tout], 1e-14); close_system(sys, 0);

% continuous states; the matrices come from the workspace; two systems side by side
sys = 'a2'; new_system(sys); set_param(sys, 'SaveFormat', 'Array', 'StopTime', '5', 'RelTol', '1e-9', 'AbsTol', '1e-10');
A = [0 1; -4 0]; add_block('built-in/Constant', 'a2/u', 'Value', '1');
add_block('built-in/S-Function', 'a2/f', 'FunctionName', 'sf_state', 'Parameters', 'A, [0; 4], eye(2), zeros(2, 1), [2; 0]');
add_block('built-in/S-Function', 'a2/g', 'FunctionName', 'sf_state', 'Parameters', '-1, 1, 1, 3, 0');
add_block('built-in/Outport', 'a2/y'); add_block('built-in/Outport', 'a2/z'); add_line(sys, {'u/1', 'u/1', 'f/1', 'g/1'}, {'f/1', 'g/1', 'y/1', 'z/1'});
o = sim(sys); t = o.tout; near(o.yout, [1 + cos(2*t), -2*sin(2*t), 4 - exp(-t)], 1e-6);
o = sim(sys, 'Solver', 'ode4', 'FixedStep', '0.01'); t = o.tout; near(o.yout, [1 + cos(2*t), -2*sin(2*t), 4 - exp(-t)], 1e-6);
o = sim(sys, 'LoadInitialState', 'on', 'InitialState', '[1 0 1]'); near(o.yout, repmat([1 0 4], numel(o.tout), 1), 1e-9);
% mistakes in the parameters
set_param('a2/f', 'Parameters', '1, 2'); try, sim(sys); error('x'); catch e, assert(contains(e.message, 'expects 5 parameters, but 2 are given') && contains(e.message, 'a2/f')); end
set_param('a2/f', 'Parameters', '1, 2, ''a'', 4, 5'); try, sim(sys); error('x'); catch e, assert(contains(e.message, 'Parameter 3 must be a real matrix') && contains(e.message, 'sf_state')); end
set_param('a2/f', 'Parameters', '-1, [1 1], 1, [0 0], 0'); try, sim(sys); error('x'); catch e, assert(contains(e.message, 'width 1, but the S-function needs 2')); end
close_system(sys, 0);

% a discrete filter with its state in two places
sys = 'a3'; new_system(sys); set_param(sys, 'SaveFormat', 'Array', 'StopTime', '4');
add_block('built-in/Step', 'a3/u', 'After', '[1 2]'); add_block('built-in/DiscreteFilter', 'a3/r', 'Numerator', '[1 0.5]', 'Denominator', '[1 -0.8]', 'SampleTime', '0.2'); add_block('built-in/Outport', 'a3/y3');
for k = 1:2, add_block('built-in/S-Function', sprintf('a3/f%d', k), 'FunctionName', 'sf_filter', 'Parameters', sprintf('1, 0.5, -0.8, %d, 0.2', k - 1)); add_block('built-in/Outport', sprintf('a3/y%d', k)); add_line(sys, {'u/1', sprintf('f%d/1', k)}, {sprintf('f%d/1', k), sprintf('y%d/1', k)}); end
add_line(sys, {'u/1', 'r/1'}, {'r/1', 'y3/1'}); o = sim(sys); assert(numel(o.tout) == 21 || any(o.yout(:, 1) > 1)); near(o.yout(:, 3:4), o.yout(:, 1:2), 1e-12); near(o.yout(:, 5:6), o.yout(:, 1:2), 1e-12);
% inherited: the rate of the block in front decides, and works in a loop through a delay
set_param('a3/f1', 'Parameters', '1, 0.5, -0.8, 1, -1'); add_block('built-in/ZeroOrderHold', 'a3/z', 'SampleTime', '0.2'); delete_line(sys, 'u/1', 'f1/1'); add_line(sys, {'u/1', 'z/1'}, {'z/1', 'f1/1'});
o = sim(sys); near(o.yout(:, 3:4), o.yout(:, 1:2), 1e-12); close_system(sys, 0);

% continuous and sampled tasks in one block
sys = 'a4'; new_system(sys); set_param(sys, 'SaveFormat', 'Array', 'StopTime', '3'); add_block('built-in/Constant', 'a4/u', 'Value', '2');
add_block('built-in/S-Function', 'a4/f', 'FunctionName', 'sf_mixed', 'Parameters', '0.5, 0.25'); add_block('built-in/Outport', 'a4/y'); add_block('built-in/Outport', 'a4/z'); add_line(sys, {'u/1', 'f/1', 'f/2'}, {'f/1', 'y/1', 'z/1'});
for s = {'ode45', 'ode3'}, o = sim(sys, 'Solver', s{1}, 'FixedStep', '0.05'); t = o.tout; k = floor((t - 0.25)/0.5 + 1e-6); near(o.yout(:, 2), 1 + 2*t, 1e-9); near(o.yout(:, 1), (k == 0) + (k > 0).*(1 + 2*(0.25 + 0.5*(k - 1))), 1e-9); assert(all(ismember(round((0.25:0.5:3)*1e6), round(t*1e6)))); end
close_system(sys, 0);

% zero crossings are found, so the corner is a step of its own
sys = 'a5'; new_system(sys); set_param(sys, 'SaveFormat', 'Array', 'StopTime', '10', 'MaxStep', '0.7'); add_block('built-in/Sin', 'a5/s', 'Phase', '[0 0.5]'); add_block('built-in/S-Function', 'a5/f', 'FunctionName', 'sf_abs'); add_block('built-in/Outport', 'a5/y'); add_line(sys, {'s/1', 'f/1'}, {'f/1', 'y/1'});
o = sim(sys); near(o.yout, abs(sin([o.tout, o.tout + 0.5])), 1e-9); for t = [pi, 2*pi, 3*pi, pi - 0.5], assert(min(abs(o.tout - t)) < 1e-10); end
close_system(sys, 0);

% work vectors, an object of C++, and the end; each block has its own
sys = 'a6'; new_system(sys); set_param(sys, 'SaveFormat', 'Array', 'StopTime', '4', 'Solver', 'FixedStepDiscrete'); for k = 1:2, add_block('built-in/S-Function', sprintf('a6/f%d', k), 'FunctionName', 'sf_work', 'Parameters', sprintf('%d', k)); add_block('built-in/Outport', sprintf('a6/y%d', k)); add_line(sys, sprintf('f%d/1', k), sprintf('y%d/1', k)); end
assert(isequal(get_param('a6/f1', 'Ports'), [0 1]));
for r = 1:2, s = evalc('o = sim(sys);'); k = (0:4)'; near(o.yout, [2.^k - 1, 100 + k, 2.^k, 2*(2.^k - 1), 100 + k, 2*2.^k], 0); assert(contains(s, 'gone a6/f1') && contains(s, 'gone a6/f2')); end
close_system(sys, 0);

% data types, matrices, complex signals and run-time parameters
sys = 'a7'; new_system(sys); set_param(sys, 'SaveFormat', 'Array', 'StopTime', '0'); add_block('built-in/Constant', 'a7/a', 'Value', 'int16([1 2 3; 4 5 -6])'); add_block('built-in/Constant', 'a7/b', 'Value', 'uint8([1 2; 3 4])'); add_block('built-in/Constant', 'a7/c', 'Value', '[1+2i 3-4i]');
add_block('built-in/S-Function', 'a7/f', 'FunctionName', 'sf_types', 'Parameters', '3'); add_line(sys, {'a/1', 'b/1', 'c/1'}, {'f/1', 'f/2', 'f/3'}); for k = 1:3, add_block('built-in/ToWorkspace', sprintf('a7/w%d', k), 'VariableName', sprintf('w%d', k), 'SaveFormat', 'Array'); add_line(sys, sprintf('f/%d', k), sprintf('w%d/1', k)); end
o = sim(sys); assert(isequal(squeeze(o.w1), int16([1 2 3; 4 5 -6]')) && isa(o.w1, 'int16') && isequal(squeeze(o.w2), uint8([3 6; 9 12])) && isequal(o.w3(:), [2+1i; -4+3i]));
set_param('a7/b', 'Value', 'single(0.5)'); o = sim(sys); assert(isa(o.w2, 'single') && o.w2 == 1.5);
set_param('a7/b', 'Value', '1'); try, sim(sys); error('x'); catch e, assert(contains(e.message, 'Only single and uint8')); end
set_param('a7/a', 'Value', '[1 2 3; 4 5 6]'); try, sim(sys); error('x'); catch e, assert(contains(e.message, 'data type double, but the S-function needs int16')); end
close_system(sys, 0);

% every way to fail comes back as an error, and mdlTerminate still runs once the block has started
sys = 'a8'; new_system(sys); set_param(sys, 'SaveFormat', 'Array', 'StopTime', '4'); add_block('built-in/Constant', 'a8/u'); add_block('built-in/S-Function', 'a8/f', 'FunctionName', 'sf_fail', 'Parameters', '''none'''); add_block('built-in/Outport', 'a8/y'); add_line(sys, {'u/1', 'f/1'}, {'f/1', 'y/1'});
q = {'sizes', 'bad sizes', 0; 'time', 'sample time -7', 0; 'start', 'bad start', 1; 'outputs', 'bad outputs', 1; 'mex', 'Stopped at 1.', 1; 'throw', 'exception', 1; 'call', 'nosuch_function', 1};
for k = 1:size(q, 1), set_param('a8/f', 'Parameters', ['''' q{k, 1} '''']); m = ''; s = evalc('try, sim(sys); catch e, m = e.message; end'); assert(contains(m, q{k, 2}) && contains(m, 'a8/f'), '%s: %s', q{k, 1}, m); end
set_param('a8/f', 'Parameters', '''stop'''); s = evalc('o = sim(sys);'); assert(o.tout(end) == 1 && contains(s, 'end'));
set_param('a8/f', 'FunctionName', 'sf_none'); try, sim(sys); error('x'); catch e, assert(contains(e.message, 'no S-function ''sf_none''')); end
i = fopen(fullfile(d, 'sf_plain.c'), 'w'); fprintf(i, '#include "mex.h"\nvoid mexFunction(int l, mxArray *p[], int r, const mxArray *q[]) {}\n'); fclose(i); mex(fullfile(d, 'sf_plain.c'), '-outdir', d, '-silent');
set_param('a8/f', 'FunctionName', 'sf_plain'); try, sim(sys); error('x'); catch e, assert(contains(e.message, 'not an S-function')); end
i = fopen(fullfile(d, 'sf_old.c'), 'w'); fprintf(i, '#define S_FUNCTION_NAME sf_old\n#include "simstruc.h"\n#include "simulink.c"\n'); fclose(i); try, mex(fullfile(d, 'sf_old.c'), '-outdir', d); error('x'); catch e, assert(contains(e.message, 'S_FUNCTION_LEVEL 2')); end
close_system(sys, 0);

% function calls
sys = 'a9'; new_system(sys); set_param(sys, 'SaveFormat', 'Array', 'StopTime', '4', 'Solver', 'FixedStepDiscrete', 'FixedStep', '0.5'); n_calls = [0:4; 1 0 2 3 1]'; add_block('built-in/FromWorkspace', 'a9/u', 'VariableName', 'n_calls');
add_block('built-in/S-Function', 'a9/f', 'FunctionName', 'sf_calls', 'Parameters', '0'); add_block('simulink/Ports & Subsystems/Function-Call Subsystem', 'a9/s'); b = find_system('a9/s', 'SearchDepth', 1, 'BlockType', 'Inport'); 
add_block('built-in/UnitDelay', 'a9/s/z'); add_block('built-in/Bias', 'a9/s/b', 'Bias', '1'); delete_line('a9/s', 'In1/1', 'Out1/1'); add_line('a9/s', {'z/1', 'b/1', 'b/1'}, {'b/1', 'z/1', 'Out1/1'});
add_block('built-in/Outport', 'a9/y'); add_block('built-in/Outport', 'a9/z'); add_line(sys, {'u/1', 'f/1', 's/1', 'f/2'}, {'f/1', 's/Trigger', 'y/1', 'z/1'}); set_param(sys, 'UnconnectedInputMsg', 'none');
o = sim(sys); k = [1 1 1 1 3 3 6 6 7]'; near(o.yout, [k, floor(o.tout)], 0);
set_param('a9/f', 'Parameters', '1'); try, sim(sys); error('x'); catch e, assert(contains(e.message, 'changes its outputs after it called')); end
close_system(sys, 0);

% sample times that move, and sample times of ports
sys = 'aa'; new_system(sys); set_param(sys, 'SaveFormat', 'Array', 'StopTime', '5'); add_block('built-in/S-Function', 'aa/f', 'FunctionName', 'sf_next'); add_block('built-in/Outport', 'aa/y'); add_line(sys, 'f/1', 'y/1');
o = sim(sys); h = [0 0.125 0.375 0.875 1.875 3.875]; near(unique(o.yout)', h, 1e-12); assert(all(min(abs(o.tout - h)) < 1e-9));
try, sim(sys, 'Solver', 'ode4'); error('x'); catch e, assert(contains(e.message, 'variable-step solver')); end
close_system(sys, 0);
sys = 'ab'; new_system(sys); set_param(sys, 'SaveFormat', 'Array', 'StopTime', '3'); add_block('built-in/Clock', 'ab/c'); add_block('built-in/S-Function', 'ab/f', 'FunctionName', 'sf_ports', 'Parameters', '[0.5 0.75]'); add_block('built-in/Outport', 'ab/y'); add_line(sys, {'c/1', 'c/1', 'f/1'}, {'f/1', 'f/2', 'y/1'});
o = sim(sys); t = o.tout + 1e-9; near(o.yout, [0.5*floor(t/0.5), 0.75*floor(t/0.75)], 1e-8);
set_param('ab/f', 'Parameters', '[0.5 -1]'); try, sim(sys); error('x'); catch e, assert(contains(e.message, 'sample time of its own')); end
close_system(sys, 0);
clear mex, rmpath(d); rmdir(d, 's');
