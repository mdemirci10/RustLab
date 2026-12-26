% Physical lines, two-way connections and networks in subsystems that are switched on and off.
near = @(a, b, tol) assert(max(abs(a(:) - b(:))) <= tol, sprintf('off by %g', max(abs(a(:) - b(:)))));
bad = @(f, m) assert(threw(f, m), ['should fail: ' m]);
put = @(k, n, varargin) add_block(['built-in/' k], n, varargin{:});

%% handles of physical lines
new_system('pl');
put('DCVoltageSource', 'pl/V', 'v0', '10'); put('Resistor', 'pl/R', 'R', '5'); put('ElectricalReference', 'pl/G'); put('SolverConfiguration', 'pl/S');
h = add_line('pl', 'V/LConn1', 'R/LConn1');
k = add_line('pl', {'V/RConn1', 'G/LConn1'}, {'R/RConn1', 'V/RConn1'});
assert(isscalar(h) && numel(k) == 2 && k(1) == k(2) && h ~= k(1));
a = get_param('pl/R', 'LineHandles'); b = get_param('pl/V', 'LineHandles'); s = get_param('pl/S', 'LineHandles');
assert(a.LConn == h && b.LConn == h && a.RConn == k(1) && b.RConn == k(1) && s.RConn == -1);
delete_line(k(1));
a = get_param('pl/R', 'LineHandles'); assert(a.LConn == h && a.RConn == -1);
bad(@() set_param(h, 'Name', 'x'), 'no settings');

%% two Solver Configurations
add_line('pl', {'V/RConn1', 'G/LConn1', 'S/RConn1'}, {'R/RConn1', 'V/RConn1', 'V/RConn1'});
sim('pl', 'StopTime', '1');
put('SolverConfiguration', 'pl/S2'); add_line('pl', 'S2/RConn1', 'V/LConn1');
bad(@() sim('pl', 'StopTime', '1'), 'several Solver Configuration');
close_system('pl', 0);

%% signals that pass each other along one line, also out of a subsystem
new_system('tw'); put('SubSystem', 'tw/A'); delete_block('tw/A/In1'); delete_block('tw/A/Out1');
put('Constant', 'tw/A/c', 'Value', '[3 4]'); put('TwoWayConnection', 'tw/A/T'); put('Outport', 'tw/A/y'); put('PMIOPort', 'tw/A/P', 'Side', 'Right');
add_line('tw/A', {'c/1', 'T/1', 'T/RConn1'}, {'T/1', 'y/1', 'P/RConn1'});
put('Constant', 'tw/c', 'Value', '7'); put('TwoWayConnection', 'tw/T'); put('Outport', 'tw/y'); put('Outport', 'tw/z');
add_line('tw', {'c/1', 'T/1', 'A/1', 'A/RConn1'}, {'T/1', 'y/1', 'z/1', 'T/RConn1'});
f = [tempname '.slx']; save_system('tw', f); [~, m] = fileparts(f); close_system(m, 0); load_system(f);
o = sim(m, 'StopTime', '1');
near(o.yout{1}.Values.Data(end, :), [3 4], 0); near(o.yout{2}.Values.Data(end, :), 7, 0);
put('TwoWayConnection', [m '/X']); put('Resistor', [m '/R']);
bad(@() add_line(m, 'X/RConn1', 'T/RConn1'), 'only two');
bad(@() add_line(m, 'X/RConn1', 'R/LConn1'), 'different kinds');
close_system(m, 0); delete(f);

%% a circuit that rests while its subsystem is off, and goes on or starts anew
for how = {'held', 'reset'}
    new_system('en'); put('SubSystem', 'en/A'); delete_block('en/A/In1'); delete_block('en/A/Out1'); put('EnablePort', 'en/A/E', 'StatesWhenEnabling', how{1});
    put('DCVoltageSource', 'en/A/V', 'v0', '1'); put('Resistor', 'en/A/R', 'R', '1'); put('Capacitor', 'en/A/C', 'C', '1', 'r', '0');
    put('ElectricalReference', 'en/A/G'); put('SolverConfiguration', 'en/A/S'); put('VoltageSensor', 'en/A/M'); put('PSSimulinkConverter', 'en/A/P'); put('Outport', 'en/A/y');
    add_line('en/A', {'V/LConn1', 'R/RConn1', 'C/RConn1', 'G/LConn1', 'S/RConn1', 'M/LConn1', 'M/RConn2', 'M/RConn1'}, {'R/LConn1', 'C/LConn1', 'V/RConn1', 'V/RConn1', 'V/RConn1', 'C/LConn1', 'V/RConn1', 'P/LConn1'});
    add_line('en/A', 'P/1', 'y/1');
    put('DiscretePulseGenerator', 'en/g', 'PulseType', 'Time based', 'Period', '2', 'PulseWidth', '50'); put('Outport', 'en/y');
    add_line('en', {'g/1', 'A/1'}, {'A/Enable', 'y/1'});
    o = sim('en', 'StopTime', '3', 'RelTol', '1e-8', 'MaxStep', '0.05');
    v = o.yout{1}.Values; at = @(t) interp1(v.Time(diff([-1; v.Time]) > 0), v.Data(diff([-1; v.Time]) > 0), t);
    near(at(1.5), 1 - exp(-1), 1e-6);
    near(v.Data(end), 1 - exp(-1 - strcmp(how{1}, 'held')), 1e-6);
    close_system('en', 0);
end
new_system('ex'); put('SubSystem', 'ex/A'); delete_block('ex/A/In1'); delete_block('ex/A/Out1'); put('EnablePort', 'ex/A/E'); put('Resistor', 'ex/A/R'); put('PMIOPort', 'ex/A/P');
add_line('ex/A', 'P/RConn1', 'R/LConn1');
put('ElectricalReference', 'ex/G'); put('SolverConfiguration', 'ex/S'); put('Constant', 'ex/c'); add_line('ex', 'c/1', 'A/Enable'); add_line('ex', {'A/LConn1', 'S/RConn1'}, {'G/LConn1', 'G/LConn1'});
bad(@() sim('ex', 'StopTime', '1'), 'crosses the border');
close_system('ex', 0);

function y = threw(f, id)
    y = false;
    try
        f();
    catch e
        y = contains(e.message, id);
        if ~y, disp(e.message), end
    end
end
