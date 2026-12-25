% Block diagrams, checked against solutions known in closed form.
near = @(a, b, tol) assert(max(abs(a(:) - b(:))) <= tol, 'off by %g', max(abs(a(:) - b(:))));

%% First-order lag: 1 - exp(-t) after the step
new_system('lag');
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
new_system('osc');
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
new_system('zc');
add_block('built-in/Sin', 'zc/sin');
add_block('built-in/Signum', 'zc/sign');
add_block('built-in/Integrator', 'zc/area');
add_block('built-in/Outport', 'zc/out');
add_line('zc', {'sin/1', 'sign/1', 'area/1'}, {'sign/1', 'area/1', 'out/1'});
o = sim('zc', 'StopTime', '2*pi');
near(max(o.yout), pi, 1e-9);
near(o.yout(end), 0, 1e-9);

%% Sliding: x' = -sign(x) must settle at zero, however crossings are treated
new_system('slide');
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
new_system('ball');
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
new_system('d');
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

new_system('dt');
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
new_system('loop');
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
new_system('subs');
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
new_system('trig');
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
new_system('each');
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
new_system('two');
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
new_system('mix');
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
new_system('ramp');
add_block('built-in/Step', 'ramp/s'); add_block('built-in/RateLimiter', 'ramp/rl', 'RisingSlewLimit', '0.5');
add_block('built-in/Backlash', 'ramp/bl', 'BacklashWidth', '0'); add_block('built-in/Gain', 'ramp/g', 'Gain', '2');
add_block('built-in/Integrator', 'ramp/i'); add_block('built-in/Outport', 'ramp/o');
add_line('ramp', {'s/1', 'rl/1', 'bl/1', 'g/1', 'i/1'}, {'rl/1', 'bl/1', 'g/1', 'i/1', 'o/1'});
o = sim('ramp', 'StopTime', '2.8');
near(o.yout(end), 1.8^2 / 2, 1e-9);
new_system('ctl');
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
new_system('lin');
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
