% Semiconductors and other electrical parts, checked against equations written out here.
near = @(a, b, tol) assert(max(abs(a(:) - b(:))) <= tol, sprintf('off by %g', max(abs(a(:) - b(:)))));
G = {'Electrical Reference', 'G', {}; 'Solver Configuration', 'S', {}};
V = @(n, v) {'DC Voltage Source', n, {'v0', num2str(v, 17)}};
R = @(n, r) {'Resistor', n, {'R', num2str(r, 17)}};
AC = @(n, a, f) {'AC Voltage Source', n, {'amp', num2str(a, 17), 'frequency', num2str(f, 17)}};
CM = @(n) {'Constant', ['c' n], {'Value', '1'}; 'Simulink-PS Converter', n, {}};
last = @(s) s.series.values(end);
Vt = 8.617333262e-5 * 298.15;

%% junctions
for v = [0.3 5 -3 1e4]
    r = physnet('d', [V('V', v); R('R', 100); {'Exponential Diode', 'D', {'RS', '0'}}; G], {'V+R+'; 'R-D+'; 'D-V-GS'}, 1);
    i = last(r.log.D.i);
    if v < 0, near(i, -1e-12 * 4, 1e-15), continue, end
    near(v - 100 * i, Vt * log1p((i - 1e-12 * last(r.log.D.v)) / 1e-12), 1e-9 * max(1, v));
end
r = physnet('d', [V('V', -20); R('R', 100); {'Exponential Diode', 'D', {'BV', '6'}}; G], {'V+R+'; 'R-D+'; 'D-V-GS'}, 1);
i = -last(r.log.D.i);
near(20 - 100 * i, 6 + Vt * log1p(i / 1e-12) + 0.01 * i, 1e-6);
% two in series in reverse share the voltage
r = physnet('d', [V('V', -4); {'Exponential Diode', 'D1', {}; 'Exponential Diode', 'D2', {}}; G], {'V+D1+'; 'D1-D2+'; 'D2-V-GS'}, 1);
near(last(r.log.D1.v), -2, 1e-6);
r = physnet('d', [V('V', 12); R('R', 100); {'Zener Diode', 'Z', {'Rz', '1', 'Goff', '0'}}; R('L', 1000); G], {'V+R+'; 'R-Z-L+'; 'Z+L-V-GS'}, 1);
near(last(r.log.L.v), (12 / 100 + 5.1) / (1 / 100 + 1 + 1 / 1000), 1e-9);
r = physnet('d', [V('V', 5); R('R', 150); {'Light-Emitting Diode', 'D', {}; 'PS-Simulink Converter', 'P', {'Unit', 'mW'}; 'Out1', 'O', {}}; G], {'V+R+'; 'R-D+'; 'D:R2 V-GS'; 'D:R1 P'; '>P>O'}, 1);
near(r.y(end), 5 * last(r.log.D.i), 1e-9);
assert(last(r.log.D.v) > 1.5 && last(r.log.D.v) < 2.2);

%% solar cell: given points, and the curve between them
for load = [1e-6 0.5 1e6]
    r = physnet('sun', [{'Constant', 'cI', {'Value', '1000'}; 'Simulink-PS Converter', 'I', {'Unit', 'W/m^2'}; 'Solar Cell', 'C', {'N_series', '10'}}; R('L', load); G], {'>cI>I'; 'I C:L1'; 'C:L2 L+'; 'C- L-GS'}, 1);
    v = last(r.log.L.v);
    vt = 1.5 * Vt;
    near(v / load, 7.34 - 7.34 / expm1(0.6 / vt) * expm1(v / 10 / vt), 1e-5);
end
near(v, 6, 1e-4);

%% transistors: the same circuit for both polarities
for s = [1 -1]
    k = {'NPN Bipolar Transistor', 'PNP Bipolar Transistor'};
    r = physnet('q', [V('V', 10 * s); R('RB', 4.7e5); R('RC', 1000); {k{(3 - s) / 2}, 'Q', {'VAF', '50', 'RB', '0', 'RC', '0', 'RE', '0'}}; G], ...
        {'V+RB+RC+'; 'RB-Q:L1'; 'RC-Q:R1'; 'Q:R2 V-GS'}, 1);
    ic = s * last(r.log.RC.i); ib = s * last(r.log.RB.i);
    vce = 10 - 1000 * ic; vbe = 10 - 4.7e5 * ib;
    near(vbe, Vt * log1p(100 * ib / 1e-14), 1e-6);
    near(ic, 100 * ib * (1 - (vbe - vce) / 50), 1e-8);
    k = {'N-Channel MOSFET', 'P-Channel MOSFET'};
    for vg = [1 2.5 4]
        r = physnet('m', [V('V', 10 * s); V('E', vg * s); R('RD', 10); {k{(3 - s) / 2}, 'M', {'K', '0.5', 'lambda', '0.02', 'RD', '0', 'RS', '0', 'Cgs', '0', 'Cgd', '0'}}; G], ...
            {'V+RD+'; 'RD-M:R1'; 'E+M:L1'; 'M:R2 V-E-GS'}, 1);
        i = s * last(r.log.RD.i); v = 10 - 10 * i; o = max(vg - 1.7, 0);
        if v < o, want = 0.5 * (o * v - v^2 / 2) * (1 + 0.02 * v); else, want = 0.25 * o^2 * (1 + 0.02 * v); end
        near(i, want, 1e-9);
    end
end
% gate charge delays the switching: v_GS = V*(1 - exp(-t/(RG*Cgs))) while the drain is free
r = physnet('m', [V('E', 5); {'N-Channel MOSFET', 'M', {'RG', '100', 'Cgs', '1000', 'Cgd', '0', 'Vth', '20'}}; R('RD', 1); G], {'E+M:L1'; 'M:R1 RD+'; 'M:R2 RD-E-GS'}, 5e-7);
near(r.log.M.v_GS.series.values, 5 * (1 - exp(-r.t / 1e-7)), 5e-6);

%% thyristor on a mains with resistive load, fired at 90 degrees
r = physnet('t', [AC('V', 100, 50); R('L', 10); {'Pulse Generator', 'P', {'Period', '0.02', 'PulseWidth', '5', 'PhaseDelay', '0.005', 'Amplitude', '5'}; ...
    'Simulink-PS Converter', 'D', {'FilteringAndDerivatives', 'zero'}; 'Controlled Voltage Source', 'E', {}; 'Thyristor', 'T', {'Vf', '0', 'Ron', '1e-6', 'Goff', '0', 'Ih', '0'}}; G], ...
    {'V+T:R1'; 'T:R2 L+E:R2'; 'E+T:L1'; 'L-V-GS'; '>P>D'; 'D E:R1'}, 0.04, 'MaxStep', '1e-4');
% The current jumps at the firing, so only the conducting part of the first period is integrated.
k = r.t >= 0.005 & r.t <= 0.0101;
assert(all(abs(r.log.L.i.series.values(k & r.log.E.v.series.values > 1)) > 5), 'fires at the instant of the gate');
near(trapz(r.t(k), r.log.L.i.series.values(k)) / 0.02, 10 / (2 * pi), 1e-3);
assert(max(abs(r.log.L.i.series.values(r.t < 0.0049))) < 1e-4);

%% ready converters: the average output, with what switch and diode take
pwm = {'Pulse Generator', 'cU', {'Period', '5e-5', 'PulseWidth', '40'}; 'Simulink-PS Converter', 'U', {}};
for k = {'Buck Converter', 'Boost Converter'}
    if k{1}(2) == 'u', v = 0.4 * 24 - 0.6 * 0.6; i = v / 8; else, v = 24 / 0.6 - 0.6; i = v / 8 / 0.6; end
    r = physnet('p', [V('V', 24); pwm; k, {'K'}, {{'v0', num2str(v, 17), 'i0', num2str(i, 17)}}; R('L', 8); G], {'>cU>U'; 'U K:L1'; 'V+K:L2'; 'K:R1 L+'; 'V-K:R2 L-G S'}, 0.02, 'MaxStep', '5e-6', 'RelTol', '1e-6');
    t = r.t; y = r.log.L.v.series.values; j = t >= 0.015;
    near(trapz(t(j), y(j)) / (t(end) - t(find(j, 1))), v, 0.03);
end
%% bridges: the average follows the duty cycle; dead time is carried by the diodes
gate = {'Pulse Generator', 'P', {'Period', '1e-3', 'PulseWidth', '30'}; 'Logical Operator', 'N', {'Operator', 'NOT', 'OutDataTypeStr', 'double'}};
r = physnet('b', [gate; {'Mux', 'M', {'Inputs', '2'}; 'Simulink-PS Converter', 'D', {'FilteringAndDerivatives', 'zero'}; 'Half Bridge', 'B', {}}; V('V', 100); R('R', 5); {'Inductor', 'L', {'L', '0.01', 'g', '0'}}; G], ...
    {'>P>M:1'; '>P>N'; '>N>M:2'; '>M>D'; 'D B:L1'; 'V+B:L2'; 'V-B:L3 R-GS'; 'B:R1 L+'; 'L-R+'}, 0.03, 'Solver', 'ode23t', 'MaxStep', '2e-5');
k = r.t > 0.02;
near(trapz(r.t(k), r.log.R.v.series.values(k)) / (r.t(end) - min(r.t(k))), 30, 0.05);
r = physnet('b', [{'Constant', 'C', {'Value', '[1 0 0 1]'}; 'Simulink-PS Converter', 'D', {}; 'Full Bridge', 'B', {'Ron', '0.5', 'Goff', '0'}}; V('V', 100); R('R', 9); G], ...
    {'>C>D'; 'D B:L1'; 'V+B:L2'; 'V-B:L3 GS'; 'B:R1 R+'; 'B:R2 R-'}, 1);
near(last(r.log.R.i), 10, 1e-9);

%% things with a memory
r = physnet('f', [V('V', 20); R('R', 10); {'Fuse', 'F', {'tau', '0.5', 'R_closed', '1e-9'}}; G], {'V+F+'; 'F-R+'; 'R-V-GS'}, 1);
near(max(r.t(r.log.R.i.series.values > 1)), -0.5 * log(1 - 1 / 4), 1e-3);
assert(abs(last(r.log.R.i)) < 1e-6);
r = physnet('f', [V('V', 9.9); R('R', 10); {'Fuse', 'F', {'tau', '0.01'}}; G], {'V+F+'; 'F-R+'; 'R-V-GS'}, 1);
assert(last(r.log.R.i) > 0.98);
% relay with hysteresis on a slow triangle
r = physnet('k', [{'Repeating Sequence', 'T', {'rep_seq_t', '[0 1 2]', 'rep_seq_y', '[0 10 0]'}; 'Simulink-PS Converter', 'D', {'Unit', 'V'}; 'Controlled Voltage Source', 'E', {}; ...
    'SPDT Relay', 'K', {'L_coil', '1e-4'}}; V('V', 1); R('A', 1); R('B', 1); G], {'>T>D'; 'D E:R1'; 'E+K:L1'; 'E:R2 K:L2 V-A-B-GS'; 'V+K:L3'; 'K:R1 A+'; 'K:R2 B+'}, 2, 'MaxStep', '1e-3');
b = r.log.B.v.series.values > 0.5;
near([min(r.t(b)), max(r.t(b))], [0.6 1.8], 2e-3);
assert(all(b | r.log.A.v.series.values > 0.5));

%% transformers
r = physnet('w', [V('V', 12); {'Three-Winding Transformer', 'T', {'N1', '100', 'N2', '50', 'N3', '25'}}; R('A', 2); R('B', 3); G], {'V+T:L1'; 'V-T:L2 A-B-GS'; 'T:R1 A+'; 'T:R2 A-'; 'T:R3 B+'; 'T:R4 B-'}, 1);
near([last(r.log.A.v), last(r.log.B.v), last(r.log.V.i) * -12], [6 3 36 / 2 + 9 / 3], 1e-9);
w = 2 * pi * 50; n = 2;
r = physnet('w', [AC('V', 100, 50); {'Nonideal Transformer', 'T', {'N1', '200', 'N2', '100', 'R1', '1', 'L1', '1e-3', 'R2', '0.5', 'L2', '2e-3', 'Rm', '500', 'Lm', '0.2'}}; R('A', 5); G], ...
    {'V+T:L1'; 'V-T:L2 A-GS'; 'T:R1 A+'; 'T:R2 A-'}, 1.2, 'Solver', 'ode23t', 'MaxStep', '2e-4', 'RelTol', '1e-7');
zs = n^2 * (5.5 + 1i * w * 2e-3); zm = 1 / (1 / 500 + 1 / (1i * w * 0.2)); zp = 1 / (1 / zs + 1 / zm);
want = abs(100 * zp / (zp + 1 + 1i * w * 1e-3) / zs * n) * 5;
k = r.t > 1.15;
near(max(abs(r.log.A.v.series.values(k))), want, 0.02);

%% variable parts
r = physnet('p', [CM('X'); {'Potentiometer', 'P', {}}; V('V', 8); R('L', 500); G], {'>cX>X'; 'X P:L1'; 'V+P:L2'; 'V-P:R2 L-GS'; 'P:R1 L+'}, 1);
near(last(r.log.L.v), 0, 1e-4);
set_param('p/cX', 'Value', '0.25');
o = sim('p');
near(last(o.simlog.L.v), 8 * (1 / (1 / 750 + 1 / 500)) / (250 + 1 / (1 / 750 + 1 / 500)), 1e-9);
r = physnet('c', [{'Ramp', 'cX', {'slope', '1e-6', 'InitialOutput', '1e-6'}; 'Simulink-PS Converter', 'X', {'Unit', 'F'}; 'Variable Capacitor', 'C', {'q0', '1e-5'}; 'Voltage Sensor', 'M', {}}; G], ...
    {'>cX>X'; 'X C:L1'; 'C:L2 M+'; 'C- M:R2 GS'}, 1);
near(r.log.C.v.series.values, 10 ./ (1 + r.t), 1e-9);
r = physnet('h', [V('V', 5); {'Thermistor', 'T', {}; 'Thermal Mass', 'M', {'mass', '1', 'sp_heat', '10', 'T', '298.15'}}; G], {'V+T:L2'; 'T- V-GS'; 'T:L1 M+'}, 100);
T = r.log.M.T.series.values;
near(10 * (T - T(1)), cumtrapz(r.t, 25 ./ (1000 * exp(3500 * (1 ./ T - 1 / 298.15)))), 1e-4);
r = physnet('s', [{'DC Current Source', 'I', {'i0', '-0.1'}; 'Supercapacitor', 'C', {'Rdischarge', 'inf'}}; G], {'I+C+'; 'I-C-GS'}, 20, 'Solver', 'ode23t', 'MaxStep', '0.1');
q = 0;
for j = 1:3, c = [2 1.5 4]; v = last(r.log.C.(sprintf('vc%d', j))); q = q + c(j) * v + (j == 1) * 0.95 * v^2 / 2; end
near(q, 2, 1e-3);

%% amplifiers: the gain with feedback, the limits and the bandwidth
A = {'Finite-Gain Op-Amp', 'A', {'Rout', '0', 'Rin', '1e12'}};
for v = [0.5 3]
    r = physnet('a', [V('V', v); A; R('F', 9000); R('E', 1000); G], {'V+A:L1'; 'A:L2 F- E+'; 'A- F+'; 'E- V-GS'}, 1);
    o = min(v * 1000 / 101, 15);
    % The input resistance carries a little current into the divider when the output is at its limit.
    near(last(r.log.F.v), 0.9 * o - 900 * (v - o / 10) / 1e12, 1e-10);
end
r = physnet('a', [V('V', 0.5); {'Band-Limited Op-Amp', 'A', {'Rout', '0', 'Rin', '1e12', 'f3', '10'}}; R('F', 9000); R('E', 1000); G], {'V+A:L1'; 'A:L2 F- E+'; 'A- F+'; 'E- V-GS'}, 1e-3);
near(r.log.A.v_o.series.values, 500 / 101 * (1 - exp(-2 * pi * 10 * 101 * r.t)), 1e-6);

%% signals with several elements, and settings that cannot be
r = physnet('v', [{'Constant', 'C', {'Value', '[1 2 3]'}; 'Simulink-PS Converter', 'A', {'Unit', 'km'}; 'PS Gain', 'K', {'gain', '2'}; 'PS-Simulink Converter', 'B', {'Unit', 'm'}; 'Out1', 'O', {}}], ...
    {'>C>A'; 'A K+'; 'K- B'; '>B>O'}, 1);
near(r.y(end, :), [2000 4000 6000], 1e-9);
fails = @(id, f) assert(isequal(threw(f, id), true), 'should fail');
one = @(k, p) physnet('x', [V('V', 1); {k, 'X', p}; R('R', 1); G], {'V+R+'; 'R-X+'; 'X-V-GS'}, 1);
fails('must be', @() one('Exponential Diode', {'IS', '0'}));
fails('must be', @() one('Zener Diode', {'Ron', '-1'}));
fails('must be', @() one('Supercapacitor', {'C1', 'NaN'}));
fails('', @() one('Fuse', {'I_rated', '[1 2]'}));
fails('', @() one('Fuse', {'I_rated', 'nothing_here'}));
fails('drop-out', @() physnet('x', [V('V', 1); {'SPDT Relay', 'K', {'I_off', '1'}}; R('A', 1); G], {'V+K:L1 K:L3'; 'K:R1 A+'; 'V-K:L2 A-GS K:R2'}, 1));
fails('minimum output', @() physnet('x', [V('V', 1); {'Finite-Gain Op-Amp', 'A', {'Vmin', '20'}}; R('R', 1); G], {'V+A:L1'; 'A:L2 A- R+'; 'V-R-GS'}, 1));
fails('elements', @() physnet('x', [{'Constant', 'C', {'Value', '[1 0 0]'}; 'Simulink-PS Converter', 'D', {}; 'Full Bridge', 'B', {}}; V('V', 1); R('R', 1); G], ...
    {'>C>D'; 'D B:L1'; 'V+B:L2'; 'V-B:L3 GS'; 'B:R1 R+'; 'B:R2 R-'}, 1));

function y = threw(f, id)
    y = false;
    try
        f();
    catch e
        y = contains(e.message, id);
        if ~y, disp(e.message), end
    end
end
