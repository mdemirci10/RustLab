% External mode: the generated program runs on its own, sends signals and takes parameters.
if mex('-setup') ~= 0, disp('No C compiler: external mode is not tested.'), return, end
cache = tempname; mkdir(cache); old = getenv('RUSTLAB_CACHE'); setenv('RUSTLAB_CACHE', cache); back = onCleanup(@() setenv('RUSTLAB_CACHE', old));
cd(cache);
% A port that is most likely free; without a listener the program is built and started.
m = 'e1'; new_system(m); set_param(m, 'Solver', 'ode4', 'FixedStep', '0.01', 'StopTime', '2', 'SaveFormat', 'Array', 'ExtModePort', '45871', 'ExtModeRealTime', 'off');
for b = {{'s', 'Sources/Sine Wave', 'Frequency', '[1 2]'}, {'g', 'Math Operations/Gain', 'Gain', '2'}, {'x', 'Continuous/Integrator', 'InitialCondition', '1'}, {'c', 'Sources/Constant', 'Value', '1'}, {'y', 'Sinks/Out1'}, {'z', 'Sinks/Out1'}, {'sc', 'Sinks/Scope'}, {'ds', 'Sinks/Display'}, {'w', 'Sinks/To Workspace', 'VariableName', 'w', 'SaveFormat', 'Array'}}, add_block(['simulink/' b{1}{2}], [m '/' b{1}{1}], b{1}{3:end}); end
add_line(m, {'s/1', 'g/1', 'x/1', 'g/1', 'c/1', 'x/1', 'c/1'}, {'g/1', 'x/1', 'y/1', 'sc/1', 'z/1', 'w/1', 'ds/1'});
a = sim(m); b = sim(m, 'SimulationMode', 'external'); same(a, b); assert(strcmp(get_param(m, 'SimulationStatus'), 'stopped'))

% step by step: connect, start, change a parameter while it runs, stop
set_param(m, 'SimulationMode', 'external', 'StopTime', 'inf', 'ExtModeRealTime', 'on');
set_param(m, 'SimulationCommand', 'connect'); assert(strcmp(get_param(m, 'SimulationStatus'), 'connected'))
set_param(m, 'SimulationCommand', 'start'); assert(strcmp(get_param(m, 'SimulationStatus'), 'external'))
pause(0.3); set_param([m '/c'], 'Value', '5'); get_param(m, 'SimulationStatus'); pause(0.3); lastwarn('');
set_param([m '/c'], 'Value', '[5 6]'); get_param(m, 'SimulationStatus'); assert(contains(lastwarn, 'new program')); set_param([m '/c'], 'Value', '5');
try, set_param(m, 'SimulationCommand', 'pause'); error('x'); catch e, assert(contains(e.message, 'cannot be paused')), end
set_param(m, 'SimulationCommand', 'stop'); assert(strcmp(get_param(m, 'SimulationStatus'), 'connected'))
t = out.tout; v = out.yout(:, 3); assert(t(1) == 0 && numel(t) > 30 && t(end) < 30 && max(abs(diff(t) - 0.01)) < 1e-9); assert(v(1) == 1 && v(end) == 5 && nnz(diff(v)) == 1)
assert(max(abs(out.yout(:, 1) - (3 - 2*cos(t)))) < 1e-8) % x' = 2 sin(t), x(0) = 1
% another run begins anew, with the new value
set_param(m, 'SimulationCommand', 'start'); pause(0.1); set_param(m, 'SimulationCommand', 'disconnect'); assert(out.tout(1) == 0 && all(out.yout(:, 3) == 5) && strcmp(get_param(m, 'SimulationStatus'), 'stopped'))

% a program that was built and started by hand
set_param(m, 'ExtMode', 'on', 'StopTime', '1', 'ExtModeRealTime', 'off'); r = []; evalc('r = rtwbuild(m);'); assert(contains(fileread(fullfile(r.Folder, 'grt_main.c')), 'HELLO'))
if ~ispc
  system(['"' r.Program '" -w -once > /dev/null 2>&1 &']); pause(0.5); set_param(m, 'SimulationCommand', 'connect'); set_param(m, 'SimulationCommand', 'start');
  while strcmp(get_param(m, 'SimulationStatus'), 'external'), pause(0.01); end
  assert(numel(out.tout) == 101); set_param(m, 'SimulationCommand', 'disconnect');
  % a program of another model is not accepted
  system(['"' r.Program '" -w -once > /dev/null 2>&1 &']); pause(0.5); set_param([m '/x'], 'LimitOutput', 'on'); try, set_param(m, 'SimulationCommand', 'connect'); error('x'); catch e, assert(contains(e.message, 'Build it again'), '%s', e.message), end
  set_param([m '/x'], 'LimitOutput', 'off');
end
set_param(m, 'ExtModeHost', 'somewhere'); try, set_param(m, 'SimulationCommand', 'connect'); error('x'); catch e, assert(contains(e.message, 'IPv4')), end
set_param(m, 'ExtModeHost', '127.0.0.1', 'TargetLang', 'Rust'); try, rtwbuild(m); error('x'); catch e, assert(contains(e.message, 'in C only')), end
try, set_param('e1', 'SimulationCommand', 'stop'); set_param('e1', 'SimulationCommand', 'jump'); error('x'); catch e, assert(contains(e.message, 'jump')), end
close_system(m, 0);

function same(a, b)
assert(isequal(size(a.tout), size(b.tout)) && max(abs(a.tout - b.tout)) < 1e-12); assert(isequal(size(a.yout), size(b.yout)) && max(abs(a.yout(:) - b.yout(:))) < 1e-12); assert(max(abs(a.w(:) - b.w(:))) < 1e-12);
end
