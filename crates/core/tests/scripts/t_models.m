% Block diagrams, checked against solutions known in closed form.
near = @(a, b, tol) assert(max(abs(a(:) - b(:))) <= tol, 'off by %g', max(abs(a(:) - b(:))));

%% First-order lag: 1 - exp(-t) after the step
new_system('lag'); set_param('lag', 'SaveFormat', 'Array');
add_block('simulink/Sources/Step', 'lag/Step', 'Time', '1');
add_block('simulink/Continuous/Transfer Fcn', 'lag/Plant', 'Denominator', '[1 1]');
add_block('simulink/Sinks/Out1', 'lag/Out1');
add_line('lag', 'Step/1', 'Plant/1', 'autorouting', 'on');
add_line('lag', 'Plant/1', 'Out1/1');
out = sim('lag', 'StopTime', '5', 'RelTol', '1e-8');
y = (out.tout > 1) .* (1 - exp(-(out.tout - 1)));
near(out.yout, y, 1e-7);
assert(any(out.tout == 1) && out.tout(end) == 5);
assert(strcmp(get_param('lag', 'StopTime'), '10.0'));
for s = {'ode1', 1e-1; 'ode2', 3e-3; 'ode3', 1e-4; 'ode4', 1e-5; 'ode23', 1e-3; 'ode23s', 5e-3; 'ode15s', 5e-3}'
    o = sim('lag', 'Solver', s{1}, 'FixedStep', '0.1');
    near(o.yout(end), 1 - exp(-9), s{2});
    near(o.yout, (o.tout > 1) .* (1 - exp(-(o.tout - 1))), s{2});
end
[t, x, y] = sim('lag', [0 3]);
assert(t(end) == 3 && isequal(size(x), size(y), size(t)));

%% Oscillator with vectors, in state space and as a loop of integrators
new_system('osc'); set_param('osc', 'SaveFormat', 'Array');
add_block('built-in/Integrator', 'osc/v', 'InitialCondition', '[0 1]');
add_block('built-in/Integrator', 'osc/x', 'InitialCondition', '[1; 0]');
add_block('built-in/Gain', 'osc/k', 'Gain', '-w^2');
add_block('built-in/Outport', 'osc/out');
add_line('osc', {'v/1', 'x/1', 'k/1', 'x/1'}, {'x/1', 'k/1', 'v/1', 'out/1'});
w = 2;
o = sim('osc', 'RelTol', '1e-9');
near(o.yout, [cos(2*o.tout), sin(2*o.tout)/2], 1e-6);
add_block('built-in/StateSpace', 'osc/ss', 'A', '[0 1; -4 0]', 'B', '[0; 0]', 'C', 'eye(2)', 'D', '0', 'InitialCondition', '[1 0]');
add_block('built-in/Ground', 'osc/g');
add_block('built-in/ToWorkspace', 'osc/ws', 'VariableName', 's');
add_line('osc', 'g/1', 'ss/1'); add_line('osc', 'ss/1', 'ws/1');
o = sim('osc', 'RelTol', '1e-9');
near(o.s.Data, [cos(2*o.s.Time), -2*sin(2*o.s.Time)], 1e-6);

%% Zero crossings: a thermostat and the sign of a sine
new_system('zc'); set_param('zc', 'SaveFormat', 'Array');
add_block('built-in/Sin', 'zc/sin');
add_block('built-in/Signum', 'zc/sign');
add_block('built-in/Integrator', 'zc/area');
add_block('built-in/Outport', 'zc/out');
add_line('zc', {'sin/1', 'sign/1', 'area/1'}, {'sign/1', 'area/1', 'out/1'});
o = sim('zc', 'StopTime', '2*pi');
near(max(o.yout), pi, 1e-9);
near(o.yout(end), 0, 1e-9);

%% Sliding: x' = -sign(x) must settle at zero, however crossings are treated
new_system('slide'); set_param('slide', 'SaveFormat', 'Array');
add_block('built-in/Signum', 'slide/s'); add_block('built-in/Gain', 'slide/g', 'Gain', '-1');
add_block('built-in/Integrator', 'slide/i', 'InitialCondition', '1'); add_block('built-in/Outport', 'slide/o');
add_line('slide', {'i/1', 's/1', 'g/1', 'i/1'}, {'s/1', 'g/1', 'i/1', 'o/1'});
warning('off', 'all');
for z = {'UseLocalSettings', 'off'}
    o = sim('slide', 'ZeroCrossControl', z{1});
    near(o.yout(o.tout > 1.1), zeros(nnz(o.tout > 1.1), 1), 1e-2);
end
warning('on', 'all');

%% Bouncing ball: energy falls by the square of the restitution
new_system('ball'); set_param('ball', 'SaveFormat', 'Array');
add_block('built-in/Constant', 'ball/g', 'Value', '-9.81');
add_block('built-in/Integrator', 'ball/v', 'ExternalReset', 'rising', 'InitialConditionSource', 'external', 'ShowStatePort', 'on');
add_block('built-in/Integrator', 'ball/h', 'InitialCondition', '10', 'LimitOutput', 'on', 'LowerSaturationLimit', '0');
add_block('built-in/Gain', 'ball/e', 'Gain', '-0.8');
add_block('built-in/CompareToZero', 'ball/hit', 'relop', '<=');
add_block('built-in/Outport', 'ball/out');
add_line('ball', {'g/1', 'v/1', 'h/1', 'h/1', 'hit/1', 'v/state', 'e/1'}, {'v/1', 'h/1', 'out/1', 'hit/1', 'v/2', 'e/1', 'v/3'});
o = sim('ball', 'StopTime', '4', 'RelTol', '1e-8');
t1 = sqrt(2*10/9.81);
near(min(abs(o.tout - t1)), 0, 1e-8);
k = o.tout > t1 & o.tout < t1 + 1.6*t1;
near(max(o.yout(k)), 6.4, 0.05);
v1 = 0.8*9.81*t1; s = o.tout(k) - t1;
near(o.yout(k), v1*s - 9.81/2*s.^2, 1e-6);
o = sim('ball', 'StopTime', '20');
assert(o.tout(end) == 20 && o.yout(end) < 0.01 && min(o.yout) >= 0);

%% Discrete: counter, filter against filter(), two rates
new_system('d'); set_param('d', 'SaveFormat', 'Array');
add_block('built-in/Constant', 'd/one');
add_block('built-in/Sum', 'd/sum', 'Inputs', '++');
add_block('built-in/UnitDelay', 'd/z', 'SampleTime', '0.5');
add_block('built-in/Outport', 'd/out');
add_line('d', {'one/1', 'z/1', 'sum/1', 'z/1'}, {'sum/1', 'sum/2', 'z/1', 'out/1'});
o = sim('d', 'StopTime', '3');
assert(isequal(o.tout, (0:0.5:3)') && isequal(o.yout, (0:6)'));
set_param('d/z', 'SampleTime', '-1');
o = sim('d', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '4');
assert(isequal(o.yout, (0:4)'));

new_system('dt'); set_param('dt', 'SaveFormat', 'Array');
add_block('built-in/RandomNumber', 'dt/noise', 'SampleTime', '0.1', 'Seed', '3');
add_block('built-in/DiscreteTransferFcn', 'dt/f', 'Numerator', '[0.2 0.1]', 'Denominator', '[1 -0.5 0.2]');
add_block('built-in/DiscreteIntegrator', 'dt/i', 'SampleTime', '0.1', 'IntegratorMethod', 'Integration: Trapezoidal');
add_block('built-in/Mux', 'dt/m', 'Inputs', '3');
add_block('built-in/Outport', 'dt/out');
add_line('dt', {'noise/1', 'f/1', 'noise/1', 'noise/1', 'i/1', 'm/1'}, {'f/1', 'm/2', 'm/1', 'i/1', 'm/3', 'out/1'});
o = sim('dt');
assert(size(o.yout, 1) == 101);
u = o.yout(:, 1);
near(o.yout(:, 2), filter([0 0.2 0.1], [1 -0.5 0.2], u), 1e-12);
near(o.yout(:, 3), 0.1 * (cumtrapz(u) + u(1) / 2), 1e-12);

%% Algebraic loop: y = 1 - 3y, and a nonlinear one x = cos(x)
new_system('loop'); set_param('loop', 'SaveFormat', 'Array');
add_block('built-in/Constant', 'loop/c');
add_block('built-in/Sum', 'loop/s', 'Inputs', '+-');
add_block('built-in/Gain', 'loop/g', 'Gain', '3');
add_block('built-in/Outport', 'loop/o1');
add_block('built-in/Trigonometry', 'loop/cos', 'Operator', 'cos');
add_block('built-in/Outport', 'loop/o2');
add_line('loop', {'c/1', 'g/1', 's/1', 's/1', 'cos/1', 'cos/1'}, {'s/1', 's/2', 'g/1', 'o1/1', 'cos/1', 'o2/1'});
set_param('loop', 'AlgebraicLoopMsg', 'none');
o = sim('loop');
near(o.yout(end, :), [0.25, fzero(@(x) cos(x) - x, 1)], 1e-9);
set_param('loop', 'AlgebraicLoopMsg', 'error');
try, sim('loop'); error('no'); catch e, assert(contains(e.message, 'algebraic loop')); end

%% Subsystems: nested, enabled and triggered
new_system('subs'); set_param('subs', 'SaveFormat', 'Array');
add_block('built-in/SubSystem', 'subs/S');
assert(isequal(sort(get_param('subs/S', 'Blocks')), {'In1'; 'Out1'}));
delete_line('subs/S', 'In1/1', 'Out1/1');
add_block('built-in/Integrator', 'subs/S/I');
add_line('subs/S', {'In1/1', 'I/1'}, {'I/1', 'Out1/1'});
add_block('built-in/EnablePort', 'subs/S/Enable');
add_block('built-in/Constant', 'subs/c');
add_block('built-in/DiscretePulseGenerator', 'subs/p', 'Period', '2', 'PulseWidth', '50');
add_block('built-in/Outport', 'subs/out');
add_line('subs', {'c/1', 'p/1', 'S/1'}, {'S/1', 'S/Enable', 'out/1'});
o = sim('subs', 'StopTime', '6');
near(o.yout(end), 3, 1e-9);
near(interp1(o.tout + (0:numel(o.tout)-1)'*1e-12, o.yout, [0.5 1.5 2.5]), [0.5 1 1.5], 1e-6);
set_param('subs/S/Enable', 'StatesWhenEnabling', 'reset');
o = sim('subs', 'StopTime', '5.5');
near(o.yout(end), 1, 1e-9);
new_system('trig'); set_param('trig', 'SaveFormat', 'Array');
add_block('built-in/SubSystem', 'trig/S');
add_block('built-in/TriggerPort', 'trig/S/Trigger');
add_block('built-in/Clock', 'trig/t');
add_block('built-in/DiscretePulseGenerator', 'trig/p', 'Period', '2', 'PulseWidth', '50', 'PhaseDelay', '1');
add_block('built-in/Outport', 'trig/out');
add_line('trig', {'t/1', 'p/1', 'S/1'}, {'S/1', 'S/Trigger', 'out/1'});
o = sim('trig', 'StopTime', '6');
assert(isequal(unique(o.yout)', [0 1 3 5]));

%% Every other block once, against the same formula in code
w = 0.7;
c = {'Abs', {}, @(u) abs(u); 'Bias', {'Bias', '2'}, @(u) u + 2
    'Saturate', {}, @(u) min(max(u, -.5), .5); 'DeadZone', {}, @(u) sign(u) .* max(abs(u) - .5, 0)
    'Quantizer', {}, @(u) .5 * round(u / .5); 'Coulomb', {'gain', '2'}, @(u) sign(u) .* (2 * abs(u) + 1)
    'Math', {'Operator', 'square'}, @(u) u.^2; 'Rounding', {'Operator', 'ceil'}, @(u) ceil(u)
    'Trigonometry', {'Operator', 'tanh'}, @(u) tanh(u); 'CompareToConstant', {'const', '0.2'}, @(u) u <= .2
    'Lookup_n-D', {'BreakpointsForDimension1', '[-2 0 1]', 'Table', '[4 0 3]'}, @(u) interp1([-2 0 1], [4 0 3], u, 'linear', 'extrap')
    'Fcn', {'Expr', 'u(1)^2 + w'}, @(u) u.^2 + .7; 'MATLABFcn', {'MATLABFcn', 'atan'}, @(u) atan(u)
    'MATLABFunction', {'Script', sprintf('function y = f(u)\ny = g(u) + 1;\nend\nfunction z = g(u)\nz = 3*u;\nend')}, @(u) 3 * u + 1};
new_system('each'); set_param('each', 'SaveFormat', 'Array');
add_block('built-in/Sin', 'each/in', 'Amplitude', '2');
add_block('built-in/Outport', 'each/ref'); add_line('each', 'in/1', 'ref/1');
for i = 1:size(c, 1)
    n = sprintf('b%d', i);
    add_block(['built-in/' c{i, 1}], ['each/' n], c{i, 2}{:});
    add_block('built-in/Outport', ['each/o' n]);
    add_line('each', {'in/1', [n '/1']}, {[n '/1'], ['o' n '/1']});
end
o = sim('each');
near(o.yout(:, 1), 2 * sin(o.tout), 1e-12);
for i = 1:size(c, 1)
    e = abs(o.yout(:, i + 1) - c{i, 3}(o.yout(:, 1)));
    assert(max(e) < 1e-9, '%s: %g', c{i, 1}, max(e));
end
new_system('two'); set_param('two', 'SaveFormat', 'Array');
add_block('built-in/Constant', 'two/a', 'Value', '[1 -2 3]');
add_block('built-in/Constant', 'two/b', 'Value', '[4 5 -6]');
d = {'Sum', {'Inputs', '+-'}, [-3 -7 9]; 'Product', {'Inputs', '*/'}, [1/4 -2/5 -1/2]; 'MinMax', {'Inputs', '2', 'Function', 'max'}, [4 5 3]
    'DotProduct', {}, -24; 'RelationalOperator', {'Operator', '>'}, [0 0 1]; 'Math', {'Operator', 'mod'}, mod([1 -2 3], [4 5 -6])
    'Logic', {'Operator', 'XOR'}, [0 0 0]; 'Mux', {}, [1 -2 3 4 5 -6]};
for i = 1:size(d, 1)
    n = sprintf('b%d', i);
    add_block(['built-in/' d{i, 1}], ['two/' n], d{i, 2}{:});
    add_block('built-in/ToWorkspace', ['two/w' n], 'VariableName', n, 'SaveFormat', 'Array');
    add_line('two', {'a/1', 'b/1', [n '/1']}, {[n '/1'], [n '/2'], ['w' n '/1']});
end
add_block('built-in/Demux', 'two/dm', 'Outputs', '2'); add_block('built-in/Selector', 'two/sel', 'Indices', '[3 1]');
add_block('built-in/Gain', 'two/mat', 'Gain', '[1 1 1; 0 1 0]', 'Multiplication', 'Matrix(K*u)');
add_block('built-in/ToWorkspace', 'two/w1', 'VariableName', 'p', 'SaveFormat', 'Array');
add_block('built-in/ToWorkspace', 'two/w2', 'VariableName', 'q', 'SaveFormat', 'Array');
add_block('built-in/ToWorkspace', 'two/w3', 'VariableName', 'r', 'SaveFormat', 'Array');
add_line('two', {'a/1', 'dm/1', 'a/1', 'sel/1', 'a/1', 'mat/1'}, {'dm/1', 'w1/1', 'sel/1', 'w2/1', 'mat/1', 'w3/1'});
o = sim('two');
for i = 1:size(d, 1)
    near(o.(sprintf('b%d', i))(end, :), double(d{i, 3}), 1e-12);
end
assert(isequal(o.p(1, :), [1 -2]) && isequal(o.q(1, :), [3 1]) && isequal(o.r(1, :), [2 -2]));

%% Delays, limits on rate, relay, routing, PID
new_system('mix'); set_param('mix', 'SaveFormat', 'Array');
add_block('built-in/Ramp', 'mix/r');
add_block('built-in/TransportDelay', 'mix/td', 'DelayTime', '1.5', 'InitialOutput', '-1');
add_block('built-in/Derivative', 'mix/dt');
add_block('built-in/Goto', 'mix/G', 'GotoTag', 'sig'); add_block('built-in/From', 'mix/F', 'GotoTag', 'sig');
add_block('built-in/Constant', 'mix/k', 'Value', '7');
add_block('built-in/Switch', 'mix/sw', 'Threshold', '4');
add_block('built-in/RateLimiter', 'mix/rl', 'RisingSlewLimit', '0.5');
for i = 1:4, add_block('built-in/Outport', sprintf('mix/o%d', i)); end
add_line('mix', {'r/1', 'td/1', 'r/1', 'dt/1', 'r/1', 'k/1', 'F/1', 'F/1', 'sw/1', 'r/1', 'rl/1'}, {'td/1', 'o1/1', 'dt/1', 'o2/1', 'G/1', 'sw/1', 'sw/2', 'sw/3', 'o3/1', 'rl/1', 'o4/1'});
o = sim('mix'); t = o.tout;
near(o.yout(:, 1), (t < 1.5) .* -1 + (t >= 1.5) .* (t - 1.5), 1e-9);
near(o.yout(2:end, 2), ones(numel(t) - 1, 1), 1e-9);
near(o.yout(:, 3), (t < 4) .* t + (t >= 4) * 7, 1e-9);
near(o.yout(:, 4), t / 2, 1e-9);
assert(min(abs(t - 4)) < 1e-9);
new_system('ramp'); set_param('ramp', 'SaveFormat', 'Array');
add_block('built-in/Step', 'ramp/s'); add_block('built-in/RateLimiter', 'ramp/rl', 'RisingSlewLimit', '0.5');
add_block('built-in/Backlash', 'ramp/bl', 'BacklashWidth', '0'); add_block('built-in/Gain', 'ramp/g', 'Gain', '2');
add_block('built-in/Integrator', 'ramp/i'); add_block('built-in/Outport', 'ramp/o');
add_line('ramp', {'s/1', 'rl/1', 'bl/1', 'g/1', 'i/1'}, {'rl/1', 'bl/1', 'g/1', 'i/1', 'o/1'});
o = sim('ramp', 'StopTime', '2.8');
near(o.yout(end), 1.8^2 / 2, 1e-9);
new_system('ctl'); set_param('ctl', 'SaveFormat', 'Array');
add_block('built-in/Step', 'ctl/r', 'Time', '0');
add_block('built-in/Sum', 'ctl/e', 'Inputs', '|+-');
add_block('built-in/PIDController', 'ctl/pid', 'P', '6', 'I', '4', 'D', '1');
add_block('built-in/TransferFcn', 'ctl/G', 'Denominator', '[1 2 1]');
add_block('built-in/Outport', 'ctl/y');
add_line('ctl', {'r/1', 'e/1', 'pid/1', 'G/1', 'G/1'}, {'e/1', 'pid/1', 'G/1', 'e/2', 'y/1'});
o = sim('ctl', 'RelTol', '1e-7', 'StopTime', '30');
near(o.yout(end), 1, 1e-6);
% the same loop as one linear system
num = [106 604 400]; den = conv([1 100 0], [1 2 1]) + [0 0 num];
p = roots(den); q = 1;
for i = 1:numel(p), q = q + polyval(num, p(i)) / (p(i) * polyval(polyder(den), p(i))) * exp(p(i) * o.tout); end
near(o.yout, real(q), 1e-5);

% a jump is recorded on both sides
o = sim('ctl', 'StopTime', '3'); set_param('ctl/r', 'Time', '1');
add_block('built-in/Outport', 'ctl/u'); add_line('ctl', 'pid/1', 'u/1');
o = sim('ctl', 'StopTime', '3'); k = find(o.tout == 1);
assert(numel(k) == 1 && o.tout(k) - o.tout(k-1) < 1e-12 && all(diff(o.tout) > 0));
near(o.yout(k-1:k, 2), [0; 106], 1e-9);
delete_block('ctl/u'); set_param('ctl/r', 'Time', '0');
o = sim('ctl', 'RelTol', '1e-7', 'StopTime', '30');

%% External inputs and linear models
new_system('lin'); set_param('lin', 'SaveFormat', 'Array');
add_block('built-in/Inport', 'lin/u'); add_block('built-in/TransferFcn', 'lin/G', 'Numerator', '[3]', 'Denominator', '[1 5 6]');
add_block('built-in/Outport', 'lin/y');
add_line('lin', {'u/1', 'G/1'}, {'G/1', 'y/1'});
[A, B, C, D] = linmod('lin');
near(sort(eig(A)), [-3; -2], 1e-6); near(D - C * (A \ B), 0.5, 1e-6);
[t, ~, y] = sim('lin', 20, [], [0 1; 20 1]);
near(y(end), 0.5, 1e-4);

%% Files and changes
save_system('ctl', fullfile(tempdir, 'rl_ctl.mdl')); close_system('rl_ctl');
load_system(fullfile(tempdir, 'rl_ctl.mdl'));
o2 = sim('rl_ctl', 'RelTol', '1e-7', 'StopTime', '30');
assert(isequal(o2, o));
assert(isequal(find_system('rl_ctl', 'BlockType', 'PIDController'), {'rl_ctl/pid'}));
save_system('subs', fullfile(tempdir, 'rl_subs.mdl')); close_system('rl_subs'); load_system(fullfile(tempdir, 'rl_subs.mdl'));
a = sim('rl_subs', 'StopTime', '5.5'); near(a.yout(end), 1, 1e-9);
delete(fullfile(tempdir, 'rl_ctl.mdl')); delete(fullfile(tempdir, 'rl_subs.mdl'));
set_param('two/b8', 'Inputs', '1');
delete_block('two/a');
bad = {'add_block(''x/y/Nope'', ''two/z'')', 'set_param(''two/b1'', ''Nope'', ''1'')', 'sim(''nosuchmodel'')', 'add_line(''two'', ''b/2'', ''b1/1'')', 'set_param(''two'', ''Solver'', ''ode99'')', 'add_block(''built-in/Gain'', ''two/b1'')', 'close_system(''two'')', 'sim(''lag'', ''Solver'', ''ode99'')'};
for i = 1:numel(bad)
    ok = false; try, eval(bad{i}); catch, ok = true; end
    assert(ok, bad{i});
end
set_param('osc/k', 'Gain', 'nosuchvar');
try, sim('osc'); error('no'); catch e, assert(contains(e.message, 'osc/k') && contains(e.message, 'nosuchvar')); end

% --- all solvers against closed-form solutions ---
new_system('osz'); set_param('osz', 'SaveFormat', 'Array'); add_block('built-in/Integrator', 'osz/v', 'InitialCondition', '0'); add_block('built-in/Integrator', 'osz/x', 'InitialCondition', '1'); add_block('built-in/Gain', 'osz/k', 'Gain', '-4');
add_block('built-in/Outport', 'osz/y'); add_line('osz', {'v/1', 'x/1', 'k/1', 'x/1'}, {'x/1', 'k/1', 'v/1', 'y/1'});
for s = {'ode45', 'ode23', 'ode113', 'ode15s', 'ode23s', 'ode23t', 'ode23tb'}
    o = sim('osz', 'Solver', s{1}, 'RelTol', '1e-7', 'AbsTol', '1e-9', 'StopTime', '5'); chk(o.yout, cos(2*o.tout), 2e-4);
    p = sim('osz', 'Solver', s{1}, 'RelTol', '1e-4', 'AbsTol', '1e-6', 'StopTime', '5'); assert(numel(p.tout) < numel(o.tout), s{1});
end
% Halving the step of a method of order p divides the error by 2^p.
for s = {'ode1', 1; 'ode2', 2; 'ode3', 3; 'ode4', 4; 'ode5', 5; 'ode8', 8; 'ode14x', 4}'
    e = zeros(1, 2); for k = 1:2, o = sim('osz', 'Solver', s{1}, 'FixedStep', num2str(0.2/k), 'StopTime', '4'); e(k) = max(abs(o.yout - cos(2*o.tout))); end
    assert(log2(e(1)/e(2)) > s{2} - 0.45, sprintf('%s: order %g', s{1}, log2(e(1)/e(2))));
end
% A stiff problem: y' = -1000(y - cos t) - sin t, y = cos t. Stiff methods need few steps.
new_system('st'); set_param('st', 'SaveFormat', 'Array'); add_block('built-in/Clock', 'st/t'); add_block('built-in/Fcn', 'st/f', 'Expr', '-1000*(u(1) - cos(u(2))) - sin(u(2))'); add_block('built-in/Mux', 'st/m'); add_block('built-in/Integrator', 'st/i', 'InitialCondition', '1'); add_block('built-in/Outport', 'st/y');
add_line('st', {'i/1', 't/1', 'm/1', 'f/1', 'i/1'}, {'m/1', 'm/2', 'f/1', 'i/1', 'y/1'}); n = [];
for s = {'ode15s', 'ode23s', 'ode23t', 'ode23tb', 'ode45'}, o = sim('st', 'Solver', s{1}, 'StopTime', '10', 'RelTol', '1e-5', 'AbsTol', '1e-7'); chk(o.yout, cos(o.tout), 1e-4); n(end+1) = numel(o.tout); end
assert(all(n([1 3 4]) < n(5) / 4) && n(2) < n(5) / 2, mat2str(n)); o = sim('st', 'Solver', 'ode14x', 'FixedStep', '0.1', 'StopTime', '10'); chk(o.yout, cos(o.tout), 1e-3); close_system('st', 0);

% --- ways to call sim, what it returns, logging and states ---
P.StopTime = '1'; P.SaveState = 'on'; o = sim('osz', P); assert(o.tout(end) == 1 && size(o.xout, 2) == 2 && strcmp(class(o), 'Simulink.SimulationOutput'));
o = sim('osz', 'StopTime', '1', 'SaveFormat', 'StructureWithTime'); chk(o.yout.signals(1).values, cos(2*o.yout.time), 1e-3); assert(strcmp(o.yout.signals(1).blockName, 'osz/y'));
in = Simulink.SimulationInput('osz'); in = in.setModelParameter('StopTime', '2', 'RelTol', '1e-8'); in = in.setBlockParameter('osz/k', 'Gain', '-zw^2'); in = in.setVariable('zw', 3);
o = sim(in); chk(o.yout(end), cos(6), 1e-5); assert(o.tout(end) == 2 && ~exist('zw', 'var') && strcmp(get_param('osz/k', 'Gain'), '-4'));
o = sim('osz', 'LoadInitialState', 'on', 'InitialState', '[0 2]', 'StopTime', '1', 'RelTol', '1e-8'); chk(o.yout(end), 2*cos(2), 1e-6);
h = get_param('osz/x', 'PortHandles'); set_param(h.Outport, 'DataLogging', 'on', 'DataLoggingName', 'pos'); o = sim('osz'); l = o.logsout; assert(l.numElements == 1 && strcmp(l{1}.Name, 'pos') && isequal(l.getElement('pos').Values.Data, o.yout) && strcmp(l{1}.BlockPath, 'osz/x'));
log_n = 0; set_param('osz', 'InitFcn', 'log_n = 1;', 'StartFcn', 'log_n = log_n*10 + 2;', 'StopFcn', 'log_n = log_n*10 + 3;', 'SimulationCommand', 'start'); assert(log_n == 123 && numel(out.tout) > 10 && strcmp(get_param('osz', 'SimulationStatus'), 'stopped')); close_system('osz', 0);
% A point of rest: x' = -x + u^2 ... with the output held at 4.
new_system('tr'); set_param('tr', 'SaveFormat', 'Array'); add_block('built-in/Inport', 'tr/u'); add_block('built-in/Math', 'tr/q', 'Operator', 'square'); add_block('built-in/TransferFcn', 'tr/g'); add_block('built-in/Outport', 'tr/y'); add_line('tr', {'u/1', 'q/1', 'g/1'}, {'q/1', 'g/1', 'y/1'});
[x, u, y, dx] = trim('tr', 0, 1, 4, [], [], 1); chk([x u y dx], [4 2 4 0], 1e-8); close_system('tr', 0);
% Several rates: a slow sampler of a fast counter.
new_system('mr'); set_param('mr', 'SaveFormat', 'Array'); add_block('built-in/CounterLimited', 'mr/c', 'uplimit', '1000', 'tsamp', '0.1'); add_block('built-in/ZeroOrderHold', 'mr/z', 'SampleTime', '0.25'); add_block('built-in/Outport', 'mr/y'); add_line('mr', {'c/1', 'z/1'}, {'z/1', 'y/1'});
o = sim('mr', 'Solver', 'VariableStepDiscrete', 'StopTime', '1'); k = zeros(1, 5); for j = 1:5, [~, k(j)] = min(abs(o.tout - (j - 1)/4)); end, chk(double(o.yout(k))', [0 2 5 7 10]); close_system('mr', 0);

% --- S-functions of both levels ---
d = tempname; mkdir(d);
w = @(n, t) fclose_after(fullfile(d, [n '.m']), t);
w('sf1', {'function [sys, x0, str, ts] = sf1(t, x, u, flag, a)', 'str = []; ts = [0 0]; x0 = [];', 'switch flag', 'case 0', 's = simsizes; s.NumContStates = 1; s.NumOutputs = 2; s.NumInputs = 1; s.NumSampleTimes = 1; s.DirFeedthrough = 1;', 'sys = simsizes(s); x0 = 1;', 'case 1, sys = -a*x + u;', 'case 3, sys = [x; u];', 'otherwise, sys = [];', 'end'});
w('sf2', {'function sf2(block), setup(block);', 'function setup(block)', 'block.NumDialogPrms = 1; block.NumInputPorts = 1; block.NumOutputPorts = 2;', 'block.InputPort(1).Dimensions = 1; block.InputPort(1).DirectFeedthrough = true; block.OutputPort(1).Dimensions = 1; block.OutputPort(2).Dimensions = 2;', 'block.SampleTimes = [0.5 0]; block.RegBlockMethod(''PostPropagationSetup'', @post); block.RegBlockMethod(''Start'', @start); block.RegBlockMethod(''Outputs'', @out); block.RegBlockMethod(''Update'', @upd);', ...
    'function post(block)', 'block.NumDworks = 1; block.Dwork(1).Name = ''n''; block.Dwork(1).Dimensions = 1;', 'function start(block)', 'block.Dwork(1).Data = block.DialogPrm(1).Data;', 'function out(block)', 'block.OutputPort(1).Data = block.Dwork(1).Data; block.OutputPort(2).Data = [block.InputPort(1).Data; block.CurrentTime];', 'function upd(block)', 'block.Dwork(1).Data = block.Dwork(1).Data + 1;'});
w('sf3', {'function sf3(block)', 'block.NumInputPorts = 1; block.NumOutputPorts = 1; block.SetPreCompInpPortInfoToDynamic; block.SetPreCompOutPortInfoToDynamic; block.NumContStates = 1; block.SampleTimes = [0 0]; block.InputPort(1).DirectFeedthrough = false;', 'block.RegBlockMethod(''InitializeConditions'', @ic); block.RegBlockMethod(''Outputs'', @(b) o(b)); block.RegBlockMethod(''Derivatives'', @der);', 'function ic(b), b.ContStates.Data = 2;', 'function o(b), b.OutputPort(1).Data = b.ContStates.Data;', 'function der(b), b.Derivatives.Data = -b.ContStates.Data + b.InputPort(1).Data;'});
addpath(d);
new_system('sf'); set_param('sf', 'SaveFormat', 'Array'); add_block('built-in/Constant', 'sf/c', 'Value', '2'); add_block('built-in/S-Function', 'sf/a', 'FunctionName', 'sf1', 'Parameters', '4'); add_block('simulink/User-Defined Functions/Level-2 MATLAB S-Function', 'sf/b', 'FunctionName', 'sf2', 'Parameters', '10'); add_block('built-in/M-S-Function', 'sf/d', 'FunctionName', 'sf3');
assert(isequal(get_param('sf/b', 'Ports'), [1 2]));
for k = 1:4, add_block('built-in/Outport', sprintf('sf/y%d', k)); end
add_line('sf', {'c/1', 'c/1', 'c/1', 'a/1', 'b/1', 'b/2', 'd/1'}, {'a/1', 'b/1', 'd/1', 'y1/1', 'y2/1', 'y3/1', 'y4/1'}); o = sim('sf', 'StopTime', '2', 'RelTol', '1e-8', 'AbsTol', '1e-9'); t = o.tout;
chk(o.yout(:, 1), 0.5 + 0.5*exp(-4*t), 1e-6); chk(o.yout(:, 2), 2); chk(o.yout(end, 3:5), [14 2 2], 1e-9); chk(o.yout(:, 6), 2, 1e-6); close_system('sf', 0);
rmpath(d); rmdir(d, 's');

% --- charts ---
new_system('ct'); set_param('ct', 'SaveFormat', 'Array'); add_block('built-in/Sin', 'ct/s'); add_block('simulink/User-Defined Functions/Chart', 'ct/h'); add_block('built-in/Outport', 'ct/y'); add_line('ct', {'s/1', 'h/1'}, {'h/1', 'y/1'});
o = sim('ct', 'StopTime', '10', 'MaxStep', '0.01'); k = abs(sin(o.tout)) > 0.02; chk(o.yout(k), sin(o.tout(k)) > 0); close_system('ct', 0);
new_system('tl'); set_param('tl', 'SaveFormat', 'Array'); add_block('built-in/Chart', 'tl/c', 'Chart', sprintf('output y = 0\n'));
add_state('tl/c', 'Red', 'Entry', 'y = 1;'); add_state('tl/c', 'Green', 'Entry', 'y = 2;'); add_transition('tl/c', '', 'Red'); add_transition('tl/c', 'Red', 'Green', 'after(3, sec)'); add_transition('tl/c', 'Green', 'Red', 'after(2, sec)');
add_block('built-in/Outport', 'tl/y'); add_line('tl', 'c/1', 'y/1'); o = sim('tl', 'StopTime', '12'); t = mod(o.tout, 5); k = abs(t - 3) > 1e-6 & min(t, 5 - t) > 1e-6; chk(o.yout(k), 1 + (t(k) > 3)); close_system('tl', 0);
% Hierarchy, during and exit actions, junctions and conditions, on samples.
c = sprintf(['input u\noutput y = 0\noutput n = 0\nlocal k = 0\nstate Work\n  during: n = n + 1;\n  exit: y = -1;\n  state Slow\n    entry: k = k + 1; y = k;\n  end\n  state Fast\n    entry: y = 100;\n  end\n  -> Slow\n  Slow -> Fast [u > 1]\n  Fast -> Slow [u < 1]\nend\nstate Rest\nend\n' ...
    'junction J\n-> Work\nWork -> J [u < 0]\nJ -> Rest [u < -5]\nRest -> Work [u > 0]\n']);
new_system('hi'); set_param('hi', 'SaveFormat', 'Array'); uu = [0:6; 0 2 0 -1 -9 -9 3]'; add_block('built-in/FromWorkspace', 'hi/u', 'VariableName', 'uu'); add_block('built-in/Chart', 'hi/c', 'Chart', c, 'SampleTime', '1'); add_line('hi', 'u/1', 'c/1');
for k = 1:2, add_block('built-in/Outport', sprintf('hi/y%d', k)); add_line('hi', sprintf('c/%d', k), sprintf('y%d/1', k)); end
o = sim('hi', 'Solver', 'FixedStepDiscrete', 'FixedStep', '1', 'StopTime', '6'); chk(o.yout, [1 0; 100 1; 2 2; 2 3; -1 3; -1 3; 3 3]); close_system('hi', 0);

% --- masks and algebraic constraints ---
new_system('mk'); set_param('mk', 'SaveFormat', 'Array'); add_block('built-in/SubSystem', 'mk/s'); delete_line('mk/s', 'In1/1', 'Out1/1'); add_block('built-in/Constant', 'mk/s/c', 'Value', 'two*a'); add_line('mk/s', 'c/1', 'Out1/1');
set_param('mk/s', 'Mask', 'on', 'MaskVariables', 'a=@1;', 'MaskPrompts', {'A'}, 'MaskValues', {'w0 + 1'}, 'MaskInitialization', 'two = 2;'); w0 = 4; add_block('built-in/Outport', 'mk/y'); add_line('mk', 's/1', 'y/1'); set_param('mk', 'UnconnectedInputMsg', 'none');
o = sim('mk', 'StopTime', '0'); chk(o.yout, 10); set_param('mk/s', 'a', '7'); o = sim('mk', 'StopTime', '0'); chk(o.yout, 14); s = lasts(@() set_param('mk/s', 'zz', '1')); assert(contains(s.message, 'zz'));
v = get_param('mk/s', 'MaskWSVariables'); assert(any(strcmp({v.Name}, 'two'))); close_system('mk', 0);
new_system('ac'); set_param('ac', 'SaveFormat', 'Array'); add_block('built-in/AlgebraicConstraint', 'ac/z', 'InitialGuess', '1'); add_block('built-in/Fcn', 'ac/f', 'Expr', 'u^2 - 2'); add_block('built-in/Outport', 'ac/y'); add_line('ac', {'z/1', 'f/1', 'z/1'}, {'f/1', 'z/1', 'y/1'}); set_param('ac', 'AlgebraicLoopMsg', 'none');
o = sim('ac', 'StopTime', '1'); chk(o.yout, sqrt(2), 1e-9); close_system('ac', 0);

function chk(a, b, tol)
if nargin < 3, tol = 1e-10; end
assert(max(abs(double(a(:)) - double(b(:)))) <= tol, 'off by %g', max(abs(double(a(:)) - double(b(:)))));
end
function fclose_after(f, t), h = fopen(f, 'w'); fprintf(h, '%s\n', t{:}); fclose(h); end
function s = lasts(f), s = []; try, f(); catch s, end, assert(~isempty(s)); end
% outputs come as a dataset unless the model asks for something else
new_system('dflt'); add_block('built-in/Clock', 'dflt/c'); add_block('built-in/Outport', 'dflt/time'); add_block('built-in/Gain', 'dflt/g', 'Gain', '2'); add_block('built-in/Outport', 'dflt/twice');
add_line('dflt', 'c/1', 'time/1'); add_line('dflt', 'c/1', 'g/1'); add_line('dflt', 'g/1', 'twice/1');
o = sim('dflt', 'StopTime', '2'); assert(isa(o.yout, 'Simulink.SimulationData.Dataset') && o.yout.numElements == 2)
assert(isequal(o.yout{2}.Values.Data, 2 * o.tout) && isequal(o.yout{1}.Values.Time, o.tout)); close_system('dflt', 0);

% --- model workspaces ---
new_system('wm'); w = get_param('wm', 'ModelWorkspace'); assignin(w, 'k', 3); assignin(w, 'a', [1 2; 3 4]); assert(hasVariable(w, 'k') && ~hasVariable(w, 'q') && isequal(getVariable(w, 'a'), [1 2; 3 4]) && evalin(w, 'k + 1') == 4)
evalin(w, 'b = k * 2;'); assert(getVariable(w, 'b') == 6 && ~exist('b', 'var')); k = 100; add_block('simulink/x/Constant', 'wm/C', 'Value', 'k'); add_block('simulink/x/Outport', 'wm/O'); add_line('wm', 'C/1', 'O/1'); o = sim('wm', 'StopTime', '1'); assert(o.yout{1}.Values.Data(end) == 3)
add_block('simulink/x/SubSystem', 'wm/S'); assert(strcmp(w.DataSource, 'Model File')); f = tempname; mkdir(f); old = cd(f);
for e = {'slx', 'mdl'}, save_system('wm', ['wm.' e{1}]); close_system('wm', 0); load_system(['wm.' e{1}]); w = get_param('wm', 'ModelWorkspace'); assert(isequal(getVariable(w, 'a'), [1 2; 3 4])); o = sim('wm', 'StopTime', '1'); assert(o.yout{1}.Values.Data(end) == 3); end
set_param('wm', 'ParameterArgumentNames', 'k'); save_system('wm'); new_system('wt'); add_block('simulink/x/Model', 'wt/M', 'ModelName', 'wm', 'ParameterArgumentValues', 'struct(''k'', k / 10)'); add_block('simulink/x/Outport', 'wt/O'); add_line('wt', 'M/1', 'O/1'); o = sim('wt', 'StopTime', '1'); assert(o.yout{1}.Values.Data(end) == 10)
set_param('wt/M', 'ParameterArgumentValues', 'struct(''z'', 1)'); threw = 0; try, sim('wt'); catch e, threw = contains(e.message, 'z'); end, assert(threw); close_system('wt', 0)
w.MATLABCode = "g = 7; k = g + 1;"; clear(w, 'k'); assert(getVariable(w, 'k') == 8 && strcmp(w.DataSource, 'MATLAB Code')); assignin(w, 'k', 1); assert(getVariable(w, 'k') == 1); reload(w); assert(getVariable(w, 'k') == 8 && numel(whos(w)) == 2); clear(w); assert(isempty(whos(w))); close_system('wm', 0); cd(old); rmdir(f, 's')

% --- triggers of scopes ---
new_system('ws'); set_param('ws', 'StopTime', '10', 'MaxStep', '0.01'); add_block('simulink/x/Sine Wave', 'ws/S', 'Frequency', '2*pi'); add_block('simulink/x/Scope', 'ws/P', 'TimeSpan', '2', 'TriggerMode', 'Normal'); add_line('ws', 'S/1', 'P/1'); sim('ws');
open_system('ws/P'); assert(norm(xlim - [8 10]) < 1e-3); set_param('ws/P', 'TriggerPolarity', 'Falling', 'TriggerLevel', '0.5', 'TriggerPosition', '0'); open_system('ws/P'); x = xlim; assert(norm(x - 7 - 5/12 - [0 2]) < 1e-3)
set_param('ws/P', 'TriggerMode', 'Once', 'TriggerPolarity', 'Rising', 'TriggerDelay', '0.25'); open_system('ws/P'); x = xlim; assert(abs(x(1) - 1/12 - 0.25) < 1e-3); set_param('ws/P', 'TriggerLevel', '3', 'TriggerMode', 'Normal'); open_system('ws/P'); a = gca; assert(strcmp(a.Title.String, 'Waiting for a trigger'))
set_param('ws/P', 'TriggerMode', 'Off'); open_system('ws/P'); assert(norm(xlim - [8 10]) < 1e-6); set_param('ws/P', 'TimeSpan', 'auto'); open_system('ws/P'); assert(isequal(xlim, [0 10])); close all; close_system('ws', 0)
