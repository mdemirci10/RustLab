% Physical networks that start from a steady state, or take steps of their own.
near = @(a, b, tol) assert(max(abs(a(:) - b(:))) <= tol, sprintf('off by %g', max(abs(a(:) - b(:)))));
S = @(varargin) {'Electrical Reference', 'G', {}; 'Solver Configuration', 'S', varargin};
V = {'DC Voltage Source', 'V', {'v0', '10'}};
out = {'Voltage Sensor', 'M', {}; 'PS-Simulink Converter', 'P', {'Unit', 'V'}; 'Out1', 'O', {}};
how = {'NE_BACKWARD_EULER_ADVANCER', 'NE_TRAPEZOIDAL_ADVANCER'};
local = @(k, h) {'UseLocalSolver', 'on', 'LocalSolverChoice', how{k}, 'LocalSolverSampleTime', num2str(h, 17)};

%% the steps themselves: a charging capacitor follows the formula of each method exactly
rc = [V; {'Resistor', 'R', {'R', '100'}; 'Capacitor', 'C', {'C', '1e-3', 'r', '0', 'vc', '2'}}; out];
wires = {'V+R+'; 'R-C+M+'; 'V-C-M:R2 GS'; 'M:R1 P'; '>P>O'};
h = 0.02; z = h / 0.1;
g = {1 / (1 + z), (1 - z / 2) / (1 + z / 2)};
for k = 1:2
    c = local(k, h);
    r = physnet('n', [rc; S(c{:})], wires, 1);
    n = round(r.t / h);
    near(r.y, 10 - 8 * g{k} .^ floor(r.t / h + 1e-9), 1e-9);
    assert(max(n) == 50);
end
% a loop of coil and capacitor keeps its energy with trapezoids, and loses it with backward Euler
lc = {'Capacitor', 'C', {'C', '1', 'r', '0', 'vc', '1'}; 'Inductor', 'L', {'L', '1', 'g', '0'}};
for k = 1:2
    c = local(k, 0.1);
    r = physnet('n', [lc; S(c{:})], {'C+L+'; 'C-L-GS'}, 20);
    e = r.log.C.vc.series.values .^ 2 + r.log.L.i_L.series.values .^ 2;
    want = [1.01 ^ -200, 1];
    near(e(end), want(k), 1e-9);
end

%% a stiff network under an explicit solver with a large step
stiff = [V; {'Resistor', 'R', {'R', '1e-3'}; 'Capacitor', 'C', {'C', '1e-6', 'r', '0'}; 'Resistor', 'Q', {'R', '10'}; 'Capacitor', 'D', {'C', '0.01', 'r', '0'}}];
for m = {'ode1', 'ode4', 'ode45', 'FixedStepDiscrete'}
    c = local(1, 1e-3);
    r = physnet('n', [stiff; S(c{:})], {'V+R+'; 'R-C+Q+'; 'Q-D+'; 'V-C-D-GS'}, 0.5, 'Solver', m{1}, 'FixedStep', '1e-3');
    near(r.log.D.vc.series.values, 10 * (1 - exp(-r.t / 0.1)), 0.03);
end

%% a switched converter: the average of a buck converter, and the same with the solver of the model
buck = [V; {'Pulse Generator', 'U', {'Period', '1e-3', 'PulseWidth', '40'}; 'Simulink-PS Converter', 'D', {'FilteringAndDerivatives', 'zero'}; ...
    'Ideal Semiconductor Switch', 'K', {}; 'Diode', 'F', {'Vf', '0', 'Ron', '1e-3'}; 'Inductor', 'L', {'L', '5e-3'}; 'Capacitor', 'C', {'C', '1e-3'}; 'Resistor', 'R', {'R', '2'}}];
w = {'>U>D'; 'D K:L1'; 'V+K:L2'; 'K:R1 F- L+'; 'L-C+R+'; 'V-F+C-R-GS'};
c = local(1, 1e-5);
a = physnet('n', [buck; S(c{:})], w, 0.1, 'Solver', 'FixedStepDiscrete', 'FixedStep', '1e-5');
S0 = S();
b = physnet('n', [buck; S0], w, 0.1, 'Solver', 'ode23t', 'MaxStep', '1e-5');
near(a.log.R.v.series.values(end), 4, 0.03);
near(a.log.R.v.series.values(end), b.log.R.v.series.values(end), 0.01);

%% from a steady state: a motor under load stands at its speed from the first instant
motor = [V; {'Resistor', 'R', {'R', '2'}; 'Inductor', 'L', {'L', '1e-3', 'g', '0'}; 'Rotational Electromechanical Converter', 'E', {'K', '0.1'}; 'Inertia', 'J', {}; ...
    'Rotational Damper', 'B', {'D', '0.01'}; 'Mechanical Rotational Reference', 'Z', {}}];
w = {'V+R+'; 'R-L+'; 'L-E:L1'; 'E:L2 V-GS'; 'E:R2 J B+'; 'B-E:R1 Z'};
for k = 0:2
    c = {}; if k > 0, c = local(k, 1e-3); end
    r = physnet('n', [motor; S('DoDC', 'on', c{:})], w, 0.2);
    near(abs(r.log.J.w.series.values), 10 * 0.1 / (0.01 * 2 + 0.01) * ones(size(r.t)), 1e-6);
end
% with a diode, whose current solves v = Vt*log(1 + i/Is) + R*i
r = physnet('n', [V; {'Resistor', 'R', {'R', '100'}; 'Exponential Diode', 'D', {'RS', '0'}; 'Capacitor', 'C', {}}; S('DoDC', 'on')], {'V+R+'; 'R-D+C+'; 'V-D-C-GS'}, 1);
i = r.log.R.i.series.values;
near(10 - 100 * i, 8.617333262e-5 * 298.15 * log1p(i / 1e-12), 1e-7);
% a signal that leads back: v = 10 - 2*v
fb = {'Constant', 'U', {'Value', '10'}; 'Sum', 'A', {'Inputs', '+-'}; 'Gain', 'K', {'Gain', '0.5'}; 'Simulink-PS Converter', 'D', {}; 'Controlled Voltage Source', 'E', {}; 'Resistor', 'R', {}; 'Capacitor', 'C', {'C', '1', 'r', '0'}};
w = {'>U>A:1'; '>A>D'; 'D E:R1'; 'E+R+'; 'R-C+M+'; 'E:R2 C-M:R2 GS'; 'M:R1 P'; '>P>K'; '>K>A:2'; '>P>O'};
r = physnet('n', [fb; out; S('DoDC', 'on')], w, 1);
near(r.y, 10 / 1.5 * ones(size(r.y)), 1e-6);

%% what cannot be
bad = @(f, m) assert(threw(f, m), ['should fail: ' m]);
bad(@() physnet('n', [{'Ideal Torque Source', 'T', {}; 'Constant', 'U', {}; 'Simulink-PS Converter', 'D', {}; 'Inertia', 'J', {}; 'Mechanical Rotational Reference', 'Z', {}; 'Solver Configuration', 'S', {'DoDC', 'on'}}], ...
    {'>U>D'; 'D T:R1'; 'T:R2 J S'; 'T+Z'}, 1), 'steady state');
bad(@() physnet('n', [rc; S('UseLocalSolver', 'on', 'LocalSolverSampleTime', '0')], wires, 1), 'positive');

function y = threw(f, id)
    y = false;
    try
        f();
    catch e
        y = contains(e.message, id);
        if ~y, disp(e.message), end
    end
end
