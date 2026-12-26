% Physical networks, checked against closed forms.
E = 'fl_lib/Electrical/Electrical Elements/';
SRC = 'fl_lib/Electrical/Electrical Sources/';
MT = 'fl_lib/Mechanical/Translational Elements/';
MR = 'fl_lib/Mechanical/Rotational Elements/';
MS = 'fl_lib/Mechanical/Mechanical Sources/';
MN = 'fl_lib/Mechanical/Mechanical Sensors/';
MM = 'fl_lib/Mechanical/Mechanisms/';
TE = 'fl_lib/Thermal/Thermal Elements/';
PS = 'fl_lib/Physical Signals/Functions/';
near = @(a, b, tol) assert(max(abs(a(:) - b(:))) <= tol, sprintf('off by %g', max(abs(a(:) - b(:)))));

%% series RLC circuit in all three cases of damping
R = 1000; L = 0.1; C = 1e-6;
for R = [100, 2 * sqrt(L / C), 2000]
    r = net('rlc', {[SRC 'DC Voltage Source'], 'V', {'v0', '10'}; [E 'Resistor'], 'R', {'R', num2str(R / 1000, 17), 'R_unit', 'kOhm'}; ...
        [E 'Inductor'], 'L', {'L', '100', 'L_unit', 'mH', 'g', '0'}; [E 'Capacitor'], 'C', {'C', '1', 'C_unit', 'uF', 'r', '0', 'vc', '2'}; ...
        [E 'Electrical Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, ...
        {'V+R+'; 'R-L+'; 'L-C+'; 'C-GV-S'}, {'C', 'vc'; 'L', 'i_L'}, 5e-3);
    s = roots([1, R / L, 1 / (L * C)]);
    if abs(s(1) - s(2)) < 1e-3 * abs(s(1))
        v = 10 - 8 * (1 - s(1) * r.t) .* exp(s(1) * r.t);
        tol = 1e-5;
    else
        v = 10 + real((-8 * s(2) * exp(s(1) * r.t) + 8 * s(1) * exp(s(2) * r.t)) / (s(2) - s(1)));
        tol = 1e-6;
    end
    near(r.C_vc, v, tol);
end
% energy taken from the source = stored + lost
e = r.log;
t = r.t;
put = trapz(t, 10 * e.R.i.series.values);
lost = trapz(t, e.R.i.series.values .^ 2 * 2000);
held = 0.5 * L * r.L_i_L(end) ^ 2 + 0.5 * C * (r.C_vc(end) ^ 2 - 4);
assert(abs(put - lost - held) < 1e-4 * put);
assert(strcmp(e.R.i.series.unit, 'A') && strcmp(e.C.vc.series.unit, 'V'));

%% half-wave rectifier with a resistor
r = net('half', {[SRC 'AC Voltage Source'], 'V', {'amp', '10', 'frequency', '50', 'shift', '30'}; [E 'Diode'], 'D', {'Goff', '0'}; [E 'Resistor'], 'R', {'R', '9.7'}; ...
    [E 'Electrical Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, {'V+D+'; 'D-R+'; 'R-GV-S'}, {'R', 'i'}, 0.05);
near(r.R_i, max(0, 10 * sin(100 * pi * r.t + pi / 6) - 0.6) / 10, 1e-12);

%% transformer: ratio, power, and the load as seen from the other side
r = net('trafo', {[SRC 'AC Voltage Source'], 'V', {'amp', '100', 'frequency', '50'}; [E 'Resistor'], 'R1', {'R', '4'}; [E 'Ideal Transformer'], 'T', {'n', '5'}; [E 'Resistor'], 'R2', {'R', '1'}; ...
    [E 'Electrical Reference'], 'G', {}; [E 'Electrical Reference'], 'G2', {}; 'Solver Configuration', 'S', {}}, ...
    {'V+R1+'; 'R1-T:L1'; 'T:L2 V-GS'; 'T:R1 R2+'; 'T:R2 R2-G2'}, {'R2', 'v'; 'T', 'i1'; 'T', 'v1'}, 0.04);
i1 = 100 * sin(100 * pi * r.t) / (4 + 25);
near(r.T_i1, i1, 1e-12);
near(r.R2_v, 5 * i1, 1e-12);
near(r.T_v1 .* r.T_i1, r.R2_v .^ 2, 1e-9);

%% mutual inductor with an open secondary, and one that is loaded
r = net('mutual', {[SRC 'DC Voltage Source'], 'V', {'v0', '3'}; [E 'Mutual Inductor'], 'M', {'L1', '2', 'L2', '0.5', 'k', '0.8'}; [E 'Resistor'], 'R', {'R', '1e9'}; ...
    [E 'Electrical Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, {'V+M:L1'; 'M:L2 V-GS R- M:R2'; 'M:R1 R+'}, {'M', 'i1'; 'M', 'v2'}, 1, 'Solver', 'ode15s');
near(r.M_i1, 1.5 * r.t, 1e-6);
assert(abs(r.M_v2(end) - 3 * 0.8 / 2) < 1e-6);

%% a gyrator turns a capacitor into an inductor: L = C/G^2
r = net('gyr', {[SRC 'DC Voltage Source'], 'V', {'v0', '1'}; [E 'Resistor'], 'R', {'R', '2'}; [E 'Gyrator'], 'Y', {'G', '0.1'}; [E 'Capacitor'], 'C', {'C', '0.01', 'r', '0'}; ...
    [E 'Electrical Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, {'V+R+'; 'R-Y:L1'; 'Y:L2 V-GS C- Y:R2'; 'Y:R1 C+'}, {'R', 'i'}, 3);
near(r.R_i, 0.5 * (1 - exp(-2 * r.t)), 1e-6);

%% op-amp as amplifier and as integrator
r = net('amp', {[SRC 'DC Voltage Source'], 'V', {'v0', '0.5'}; [E 'Resistor'], 'R1', {'R', '1', 'R_unit', 'kOhm'}; [E 'Resistor'], 'R2', {'R', '10000'}; [E 'Capacitor'], 'C', {'C', '100', 'C_unit', 'uF', 'r', '0'}; [E 'Resistor'], 'R3', {'R', '2000'}; ...
    [E 'Op-Amp'], 'A', {}; [E 'Op-Amp'], 'B', {}; [E 'Electrical Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, ...
    {'V+R1+'; 'V-GS A:L1 B:L1'; 'R1- A:L2 R2+'; 'R2- A:R1 R3+'; 'R3- B:L2 C+'; 'C- B:R1'}, {'R2', 'v'; 'C', 'vc'}, 2);
near(r.R2_v, 5, 1e-12);
near(r.C_vc, -5 / 2000 / 1e-4 * r.t, 1e-8);

%% capacitors in parallel and in a loop with a source; inductors in series
r = net('par', {[SRC 'DC Voltage Source'], 'V', {'v0', '6'}; [E 'Resistor'], 'R', {'R', '100'}; [E 'Capacitor'], 'C1', {'C', '1e-3', 'r', '0'}; [E 'Capacitor'], 'C2', {'C', '3e-3', 'r', '0'}; ...
    [E 'Capacitor'], 'C3', {'C', '4e-3', 'r', '0'}; [E 'Capacitor'], 'C4', {'C', '4e-3', 'r', '0'}; [E 'Electrical Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, ...
    {'V+R+'; 'R-C1+C2+C3+'; 'C3-C4+'; 'C1-C2-C4-GV-S'}, {'C1', 'vc'; 'C2', 'i'; 'C4', 'vc'}, 2);
v = 6 * (1 - exp(-r.t / 0.6));
near(r.C1_vc, v, 1e-6);
near(r.C4_vc, v / 2, 1e-6);
near(r.C2_i, 3e-3 * 6 / 0.6 * exp(-r.t / 0.6), 1e-8);
r = net('ser', {[SRC 'AC Current Source'], 'I', {'amp', '2', 'frequency', '1', 'shift', '90'}; [E 'Inductor'], 'L1', {'L', '0.3', 'g', '0'}; [E 'Inductor'], 'L2', {'L', '0.2', 'g', '0'}; [E 'Resistor'], 'R', {'R', '5'}; ...
    [E 'Electrical Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, {'I-L1+'; 'L1-L2+'; 'L2-R+'; 'R-GI+S'}, {'L1', 'v'; 'R', 'v'}, 1);
near(r.L1_v, -0.3 * 2 * 2 * pi * sin(2 * pi * r.t), 1e-9);
near(r.R_v, 10 * cos(2 * pi * r.t), 1e-9);

%% a switch opens and closes a circuit with an inductor
r = net('sw', {[SRC 'DC Voltage Source'], 'V', {'v0', '12'}; [E 'Switch'], 'K', {'R_closed', '1', 'G_open', '1e-3', 'Threshold', '0.5'}; [E 'Inductor'], 'L', {'L', '1', 'g', '0'}; [E 'Resistor'], 'R', {'R', '3'}; ...
    [E 'Electrical Reference'], 'G', {}; 'Solver Configuration', 'S', {}; 'simulink/Sources/Pulse Generator', 'P', {'Period', '4', 'PulseWidth', '50'}; 'Simulink-PS Converter', 'X', {}}, ...
    {'V+K:L2'; 'K:R1 L+'; 'L-R+'; 'R-GV-S'; 'X:R1 K:L1'; '>P>X'}, {'L', 'i_L'}, 3);
on = r.t < 2;
near(r.L_i_L(on), 3 * (1 - exp(-4 * r.t(on))), 1e-6);
i2 = 3 * (1 - exp(-8));
off = 12 / 1003;
near(r.L_i_L(~on), off + (i2 - off) * exp(-1003 * (r.t(~on) - 2)), 1e-5);

%% two masses on a spring: frequency, momentum and energy
r = net('two', {[MT 'Mass'], 'M1', {'mass', '2', 'v', '3'}; [MT 'Mass'], 'M2', {'mass', '1'}; [MT 'Translational Spring'], 'K', {'spr_rate', '0.6', 'spr_rate_unit', 'N/mm'}; 'Solver Configuration', 'S', {}}, ...
    {'M1:L1 K+ S'; 'M2:L1 K-'}, {'M1', 'v'; 'M2', 'v'; 'K', 'x'}, 1);
w = sqrt(600 * (1 / 2 + 1));
near(r.K_x, 3 / w * sin(w * r.t), 1e-6);
near(2 * r.M1_v + r.M2_v, 6, 1e-9);
near(r.M1_v .^ 2 + 0.5 * r.M2_v .^ 2 + 300 * r.K_x .^ 2, 9, 1e-5);

%% inertias joined by a gear and by a rigid shaft follow each other
r = net('gear', {[MS 'Ideal Torque Source'], 'T', {}; [MR 'Inertia'], 'J1', {'inertia', '100', 'inertia_unit', 'g*cm^2'}; [MR 'Inertia'], 'J2', {'inertia', '3e-5'}; [MM 'Gear Box'], 'N', {'ratio', '4'}; [MR 'Inertia'], 'J3', {'inertia', '8e-4'}; ...
    [MR 'Mechanical Rotational Reference'], 'G', {}; 'Solver Configuration', 'S', {}; 'simulink/Sources/Constant', 'C', {'Value', '20'}; 'Simulink-PS Converter', 'X', {'Unit', 'mN*m'}}, ...
    {'T:R2 J1:L1 J2:L1 N:L1'; 'N:R1 J3:L1'; 'T:L1 G S'; 'X:R1 T:R1'; '>C>X'}, {'J3', 'w'; 'J1', 'w'; 'N', 't_O'}, 1);
a = 0.02 / (1e-5 + 3e-5 + 8e-4 / 16);
near(r.J1_w, a * r.t, 1e-6);
near(r.J3_w, a / 4 * r.t, 1e-6);
near(r.N_t_O, -8e-4 * a / 4, 1e-9);

%% lever, wheel and axle
r = net('lever', {[MS 'Ideal Force Source'], 'F', {}; [MM 'Lever'], 'H', {'AC', '1', 'BC', '3'}; [MT 'Translational Damper'], 'D1', {'D', '10'}; [MT 'Translational Damper'], 'D2', {'D', '20'}; ...
    [MT 'Mechanical Translational Reference'], 'G', {}; 'Solver Configuration', 'S', {}; 'simulink/Sources/Constant', 'C', {'Value', '8'}; 'Simulink-PS Converter', 'X', {}}, ...
    {'F:R2 H:L1'; 'H:R1 D1+'; 'H:R2 D2+'; 'F:L1 D1- D2- G S'; 'X:R1 F:R1'; '>C>X'}, {'D1', 'v'; 'D2', 'v'; 'F', 'v'}, 1);
near(r.D1_v, 0.6, 1e-12);   % 3/4 of the force on the near end
near(r.D2_v, 0.1, 1e-12);
near(r.F_v, 0.75 * 0.6 + 0.25 * 0.1, 1e-12);
r = net('winch', {[MR 'Inertia'], 'J', {'inertia', '0.5', 'w', '60', 'w_unit', 'rpm'}; [MM 'Wheel and Axle'], 'W', {'radius', '20', 'radius_unit', 'cm'}; [MT 'Mass'], 'M', {'mass', '2'}; [MT 'Translational Damper'], 'D', {'D', '3'}; ...
    [MT 'Mechanical Translational Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, {'J:L1 W:L1'; 'W:R1 M:L1 D+'; 'D-GS'}, {'J', 'w'; 'M', 'v'}, 2);
near(r.J_w, 2 * pi * exp(-3 * 0.04 / (0.5 + 2 * 0.04) * r.t), 1e-6);
near(r.M_v, 0.2 * r.J_w, 1e-12);

%% a spring held by a moving end: position, force and motion sensors
r = net('sens', {[MS 'Ideal Translational Velocity Source'], 'U', {}; [MT 'Translational Spring'], 'K', {'spr_rate', '50', 'x', '1', 'x_unit', 'cm'}; [MN 'Ideal Force Sensor'], 'F', {}; [MN 'Ideal Translational Motion Sensor'], 'Q', {'offset', '5', 'offset_unit', 'mm'}; ...
    [MT 'Mechanical Translational Reference'], 'G', {}; 'Solver Configuration', 'S', {}; 'simulink/Sources/Sine Wave', 'C', {'Frequency', '3'}; 'Simulink-PS Converter', 'X', {}; ...
    'PS-Simulink Converter', 'Y1', {'Unit', 'N'}; 'PS-Simulink Converter', 'Y2', {'Unit', 'mm'}; 'simulink/Sinks/Out1', 'O1', {}; 'simulink/Sinks/Out1', 'O2', {}}, ...
    {'U:R2 F:L1 Q:L1'; 'F:R2 K+'; 'K- U:L1 Q:R3 G S'; 'X:R1 U:R1'; 'F:R1 Y1:L1'; 'Q:R2 Y2:L1'; '>C>X'; '>Y1>O1'; '>Y2>O2'}, {}, 2);
x = (1 - cos(3 * r.t)) / 3;
near(r.y(:, 1), 50 * (0.01 + x), 1e-6);
near(r.y(:, 2), 1000 * (0.005 + x), 1e-4);

%% DC motor against its transfer function
Ra = 2; La = 0.01; K = 0.1; J = 1e-3; B = 1e-4;
r = net('mot', {'simulink/Sources/Step', 'U', {'Time', '0', 'After', '12'}; 'Simulink-PS Converter', 'X', {'Unit', 'V'}; [SRC 'Controlled Voltage Source'], 'V', {}; [E 'Resistor'], 'R', {'R', '2'}; [E 'Inductor'], 'L', {'L', '10', 'L_unit', 'mH', 'g', '0'}; ...
    [E 'Rotational Electromechanical Converter'], 'M', {'K', '0.1'}; [MR 'Inertia'], 'J', {'inertia', '1e-3'}; [MR 'Rotational Damper'], 'B', {'D', '1e-4'}; [E 'Electrical Reference'], 'G', {}; [MR 'Mechanical Rotational Reference'], 'H', {}; ...
    [MN 'Ideal Rotational Motion Sensor'], 'W', {}; 'PS-Simulink Converter', 'Y', {'Unit', 'rpm'}; 'simulink/Sinks/Out1', 'O', {}; 'Solver Configuration', 'S', {}}, ...
    {'X:R1 V:R1'; 'V:L1 R+'; 'R-L+'; 'L- M:L1'; 'M:L2 V:R2 G S'; 'M:R2 J:L1 B+ W:L1'; 'M:R1 B- H W:R3'; 'W:R1 Y:L1'; '>U>X'; '>Y>O'}, {'L', 'i_L'}, 0.5);
p = roots([La * J, La * B + Ra * J, Ra * B + K ^ 2]);
w0 = 12 * K / (Ra * B + K ^ 2);
w = w0 * (1 + (p(2) * exp(p(1) * r.t) - p(1) * exp(p(2) * r.t)) / (p(1) - p(2)));
near(r.y, w * 60 / (2 * pi), 1e-3);
[A, Bm, Cm, D] = linmod('mot');
near(sort(eig(A)), sort(p), 1e-3);

%% cooling by convection and by radiation
r = net('cool', {[TE 'Thermal Mass'], 'M', {'mass', '200', 'mass_unit', 'g', 'sp_heat', '0.9', 'sp_heat_unit', 'kJ/(kg*K)', 'T', '80', 'T_unit', 'degC'}; [TE 'Convective Heat Transfer'], 'H', {'area', '100', 'area_unit', 'cm^2', 'heat_tr_coeff', '30'}; [TE 'Conductive Heat Transfer'], 'W', {'area', '100', 'area_unit', 'cm^2', 'thickness', '1', 'thickness_unit', 'cm', 'th_cond', '0.6'}; ...
    'fl_lib/Thermal/Thermal Sources/Temperature Source', 'A', {'temperature_difference', '20', 'temperature_difference_unit', 'degC'}; [TE 'Thermal Reference'], 'G', {}; 'Solver Configuration', 'S', {}; ...
    'fl_lib/Thermal/Thermal Sensors/Temperature Sensor', 'Z', {}; 'PS-Simulink Converter', 'Y', {'Unit', 'degC'}; 'simulink/Sinks/Out1', 'O', {}}, ...
    {'M:L1 H+ Z:L1'; 'H-W+'; 'W-A-'; 'A+GS Z:R2'; 'Z:R1 Y:L1'; '>Y>O'}, {}, 1500);
g = 1 / (1 / 0.3 + 1 / 0.6);
near(r.y, 20 + 60 * exp(-g / 180 * r.t), 1e-4);
r = net('rad', {[TE 'Thermal Mass'], 'M', {'mass', '1', 'sp_heat', '400', 'T', '900'}; [TE 'Radiative Heat Transfer'], 'H', {'area', '0.1', 'rad_tr_coeff', '5e-8'}; [TE 'Thermal Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, ...
    {'M:L1 H+'; 'H-GS'}, {'M', 'T'}, 2000);
near(r.M_T, (900 ^ -3 + 3 * 5e-9 / 400 * r.t) .^ (-1 / 3), 1e-3);

%% tank that drains: through a pipe, and through an orifice (Torricelli)
HE = 'fl_lib/Hydraulic/Hydraulic Elements/';
r = net('tank', {'rustlab_lib/Hydraulic/Hydraulic Tank', 'T', {'tank_area', '0.5', 'level', '2', 'density', '1000'}; [HE 'Linear Hydraulic Resistance'], 'R', {'resistance', '1e7'}; [HE 'Hydraulic Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, ...
    {'T:L1 R+'; 'R-GS'}, {'T', 'level'}, 500);
near(r.T_level, 2 * exp(-9810 / 1e7 / 0.5 * r.t), 1e-6);
r = net('torr', {'rustlab_lib/Hydraulic/Hydraulic Tank', 'T', {'tank_area', '0.5', 'level', '2', 'density', '1000'}; [HE 'Constant Area Hydraulic Orifice'], 'R', {'area', '10', 'area_unit', 'cm^2', 'C_d', '0.6', 'density', '1000', 'p_cr', '1e-3'}; [HE 'Hydraulic Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, ...
    {'T:L1 R+'; 'R-GS'}, {'T', 'level'}, 400);
near(r.T_level, (sqrt(2) - 0.6e-3 / 0.5 * sqrt(2 * 9.81) / 2 * r.t) .^ 2, 1e-6);

%% hydraulic cylinder that lifts a mass against a spring: static force
r = net('cyl', {'simulink/Sources/Constant', 'P', {'Value', '20'}; 'Simulink-PS Converter', 'X', {'Unit', 'bar'}; 'fl_lib/Hydraulic/Hydraulic Sources/Hydraulic Pressure Source', 'U', {}; [HE 'Translational Hydro-Mechanical Converter'], 'C', {'area', '5', 'area_unit', 'cm^2'}; ...
    [MT 'Mass'], 'M', {'mass', '1'}; [MT 'Translational Damper'], 'D', {'D', '500'}; [MT 'Translational Spring'], 'K', {'spr_rate', '1e4'}; [HE 'Hydraulic Reference'], 'G', {}; [MT 'Mechanical Translational Reference'], 'H', {}; 'Solver Configuration', 'S', {}}, ...
    {'X:R1 U:R1'; 'U:L1 C:L1'; 'U:R2 G S'; 'C:R2 M:L1 D+ K+'; 'C:R1 D- K- H'; '>P>X'}, {'K', 'x'}, 1);
assert(abs(r.K_x(end) - 20e5 * 5e-4 / 1e4) < 1e-6);

%% friction and hard stop
r = net('fric', {[MT 'Mass'], 'M', {'mass', '1', 'v', '10'}; [MT 'Translational Friction'], 'F', {'brkwy_frc', '5', 'Col_frc', '5', 'visc_coef', '0', 'brkwy_vel', '1e-3'}; [MT 'Mechanical Translational Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, ...
    {'M:L1 F+'; 'F-GS'}, {'M', 'v'}, 3, 'Solver', 'ode15s');
near(r.M_v, max(0, 10 - 5 * r.t), 2e-3);
r = net('stop', {[MT 'Mass'], 'M', {'mass', '2', 'v', '1'}; [MT 'Translational Hard Stop'], 'H', {'upper_bnd', '0.5', 'lower_bnd', '-0.5', 'stiff_up', '1e5', 'stiff_low', '1e5', 'D_up', '0', 'D_low', '0'}; [MT 'Mechanical Translational Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, ...
    {'M:L1 H+'; 'H-GS'}, {'M', 'v'; 'H', 'x'}, 5);
near(max(r.H_x), 0.5 + sqrt(2 / 1e5), 1e-5);   % energy into the stop
near(abs(r.M_v(end)), 1, 1e-5);
near(min(r.H_x), -0.5 - sqrt(2 / 1e5), 1e-5);
r = net('stop2', {[MT 'Mass'], 'M', {'mass', '2', 'v', '1'}; [MT 'Translational Hard Stop'], 'H', {'upper_bnd', '0.5', 'lower_bnd', '-0.5', 'stiff_up', '1e5', 'D_up', '300'}; [MT 'Mechanical Translational Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, ...
    {'M:L1 H+'; 'H-GS'}, {'M', 'v'}, 0.9);
z = 300 / 2 / sqrt(2e5);                        % damped on the way in, free on the way out
near(r.M_v(end), -exp(-z / sqrt(1 - z ^ 2) * acos(z)), 1e-5);

%% physical signals
PSN = 'fl_lib/Physical Signals/Nonlinear Operators/';
r = net('psig', {'simulink/Sources/Sine Wave', 'U', {'Amplitude', '2'}; 'Simulink-PS Converter', 'X', {}; [PS 'PS Gain'], 'A', {'gain', '3'}; 'fl_lib/Physical Signals/Sources/PS Constant', 'B', {'constant', '1'}; [PS 'PS Subtract'], 'C', {}; [PS 'PS Product'], 'D', {}; ...
    [PSN 'PS Saturation'], 'E', {'upper_limit', '4', 'lower_limit', '-1'}; 'fl_lib/Physical Signals/Lookup Tables/PS Lookup Table (1D)', 'F', {'x', '[-2 0 2]', 'f', '[4 0 8]'}; [PS 'PS Add'], 'H', {}; [PS 'PS Divide'], 'I', {}; 'PS-Simulink Converter', 'Y', {}; 'simulink/Sinks/Out1', 'O', {}}, ...
    {'X:R1 A:L1 D:L1 F:L1'; 'A:R1 C:L1'; 'B:R1 C:L2'; 'C:R1 D:L2'; 'D:R1 E:L1'; 'E:R1 H:L1'; 'F:R1 I:L1'; 'B:R1 I:L2'; 'I:R1 H:L2'; 'H:R1 Y:L1'; '>U>X'; '>Y>O'}, {}, 5);
u = 2 * sin(r.t);
near(r.y, min(4, max(-1, u .* (3 * u - 1))) + (u > 0) .* 4 .* u - (u <= 0) .* 2 .* u, 1e-9);

%% diode bridge with a capacitor, against a separate program (classic Runge-Kutta, 2 us)
r = net('bridge', {[SRC 'AC Voltage Source'], 'V', {'amp', '10', 'frequency', '50'}; [E 'Diode'], 'D1', {}; [E 'Diode'], 'D2', {}; [E 'Diode'], 'D3', {}; [E 'Diode'], 'D4', {}; [E 'Resistor'], 'R', {'R', '100'}; [E 'Capacitor'], 'C', {'C', '1e-4'}; [E 'Electrical Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, ...
    {'V+D1+D3-'; 'V-D2+D4-'; 'D1-D2-R+C+'; 'D3+D4+R-C-GS'}, {'R', 'v'}, 0.1, 'Solver', 'ode15s', 'MaxStep', '1e-4');
k = r.t > 0.088;
near(interp1(r.t(k), r.R_v(k), 0.09:0.001:0.1, 'spline'), [5.575806 5.045198 4.593981 6.736814 8.200146 8.744026 8.318129 7.526554 6.810307 6.162220 5.575806], 2e-6);

%% random networks of R, L and C against nodal analysis with complex numbers
rng(3);
for trial = 1:60
    n = randi([2 6]);
    if bdIsLoaded('z'), close_system('z', 0); end
    new_system('z');
    add_block([E 'Electrical Reference'], 'z/G');
    add_block('Solver Configuration', 'z/S');
    add_block('Controlled Voltage Source', 'z/V');
    add_block('Simulink-PS Converter', 'z/X');
    add_block('built-in/Inport', 'z/u');
    add_block([E 'Resistor'], 'z/Rs', 'R', '0.7');
    add_line('z', 'u/1', 'X/1');
    add_line('z', {'S/RConn1', 'X/RConn1', 'V/LConn1', 'V/RConn2'}, {'G/LConn1', 'V/RConn1', 'Rs/LConn1', 'G/LConn1'});
    at = cell(1, n + 1);                        % a port on each node; the last one is ground
    at{1} = 'Rs/RConn1';
    at{n + 1} = 'G/LConn1';
    w = 2.3;
    Y = zeros(n + 1);
    Y(1, 1) = 1 / 0.7;
    for k = 1:randi([n 3 * n])
        q = randi(n + 1, 1, 2);
        if k < n, q = [k, k + 1]; end
        if q(1) == q(2), continue, end
        v = 0.2 + 3 * rand;
        e = sprintf('E%d', k);
        val = num2str(v, 17);
        switch randi(3)
            case 1, add_block([E 'Resistor'], ['z/' e], 'R', val); y = 1 / v;
            case 2, add_block([E 'Capacitor'], ['z/' e], 'C', val, 'r', '0'); y = 1i * w * v;
            case 3, add_block([E 'Inductor'], ['z/' e], 'L', val, 'g', '0'); y = 1 / (1i * w * v);
        end
        p = {[e '/LConn1'], [e '/RConn1']};
        for j = 1:2
            if isempty(at{q(j)}), at{q(j)} = p{j}; else, add_line('z', at{q(j)}, p{j}); end
        end
        Y(q, q) = Y(q, q) + y * [1 -1; -1 1];
    end
    add_block('Voltage Sensor', 'z/M');
    add_block('PS-Simulink Converter', 'z/P');
    add_block('built-in/Outport', 'z/y');
    add_line('z', {'M/LConn1', 'M/RConn2', 'M/RConn1'}, {at{n}, 'G/LConn1', 'P/LConn1'});
    add_line('z', 'P/1', 'y/1');
    [A, Bm, Cm, D] = linmod('z');
    H = D;
    if ~isempty(A), H = D + Cm * ((1i * w * eye(size(A, 1)) - A) \ Bm); end
    v = Y(1:n, 1:n) \ [1 / 0.7; zeros(n - 1, 1)];
    assert(abs(H - v(n)) < 1e-12);
end
close_system('z', 0);

%% stick-slip and a step-down converter, against a separate program (classic Runge-Kutta)
r = net('slip', {[MS 'Ideal Translational Velocity Source'], 'U', {}; 'fl_lib/Physical Signals/Sources/PS Constant', 'V', {'constant', '0.1'}; [MT 'Translational Spring'], 'K', {'spr_rate', '100'}; [MT 'Mass'], 'M', {}; [MT 'Translational Friction'], 'F', {'brkwy_frc', '5', 'Col_frc', '3', 'visc_coef', '0.5', 'brkwy_vel', '0.02'}; ...
    [MT 'Mechanical Translational Reference'], 'G', {}; 'Solver Configuration', 'S', {}}, {'V:R1 U:R1'; 'U:R2 K+'; 'K-M:L1 F+'; 'F-G U:L1 S'}, {'K', 'x'; 'M', 'v'}, 2, 'Solver', 'ode15s', 'MaxStep', '1e-3');
near(interp1(r.t, r.K_x, 0.2:0.2:2, 'pchip'), [0.019874000 0.039312756 0.055588890 0.022473455 0.013207095 0.032857740 0.051190857 0.038442240 0.007433383 0.026287290], 1e-6);
near(interp1(r.t, r.M_v, [0.6 0.8 1.6 1.8], 'pchip'), [0.084422276 0.323632885 0.332231650 0.071864468], 1e-5);
r = net('buck', {[SRC 'DC Voltage Source'], 'V', {'v0', '12'}; [E 'Switch'], 'K', {'R_closed', '10', 'R_closed_unit', 'mOhm', 'G_open', '1e-3'}; [E 'Diode'], 'D', {'Ron', '0.05', 'Goff', '1e-3'}; [E 'Inductor'], 'L', {'L', '1', 'L_unit', 'mH', 'g', '0'}; [E 'Capacitor'], 'C', {'C', '100', 'C_unit', 'uF', 'r', '10', 'r_unit', 'mOhm'}; [E 'Resistor'], 'R', {'R', '5'}; ...
    [E 'Electrical Reference'], 'G', {}; 'Solver Configuration', 'S', {}; 'simulink/Sources/Pulse Generator', 'P', {'Period', '1e-3', 'PulseWidth', '40'}; 'Simulink-PS Converter', 'X', {}}, ...
    {'V+K:L2'; 'K:R1 D-L+'; 'L-C+R+'; 'V-D+C-R-GS'; 'X:R1 K:L1'; '>P>X'}, {'L', 'i'; 'R', 'v'}, 5e-3, 'Solver', 'ode15s', 'MaxStep', '1e-5', 'RelTol', '1e-7');
k = arrayfun(@(t) find(abs(r.t - t) < 1e-9, 1), (1:5) * 1e-3);
near(r.R_v(k), [5.1956527 3.7894387 4.1448220 4.0527804 4.0764801], 2e-6);

%% ready parts: a motor on a battery
r = net('drive', {'Battery', 'B', {'V0', '24', 'Ri', '0.2', 'Q', '0.001', 'dV', '4'}; 'DC Motor', 'M', {'Ra', '1', 'Km', '0.1', 'La', '1e-3', 'Jm', '1e-3', 'Bm', '1e-3'}; [E 'Electrical Reference'], 'G', {}; [MR 'Mechanical Rotational Reference'], 'H', {}; 'Solver Configuration', 'S', {}; ...
    'Voltage Sensor', 'U', {}; 'PS-Simulink Converter', 'Y', {'Unit', 'V'}; 'simulink/Sinks/Out1', 'O', {}}, ...
    {'B+M:L1 U+'; 'B-M:L2 G S U:R2'; 'M:R2 H'; 'U:R1 Y:L1'; '>Y>O'}, {}, 1);
b = r.log.B;
near(r.y, 24 - 4 * cumtrapz(r.t, b.Ri.i.series.values * -1) / 3.6 .* 1 + 0.2 * b.Ri.i.series.values, 2e-2);
m = r.log.M;
k = numel(r.t);
assert(abs(m.Converter.i.series.values(k) * 0.1 - 1e-3 * m.Bearing.w.series.values(k) - 1e-3 * (m.Rotor.w.series.values(k) - m.Rotor.w.series.values(k - 1)) / (r.t(k) - r.t(k - 1))) < 1e-4);

%% the example: the motor carries half of the brake torque through the gear, and its friction
o = sim(fullfile(fileparts(mfilename('fullpath')), '..', '..', '..', '..', 'examples', 'motor_speed.mdl'), 'StopTime', '6');
i = o.simlog.Motor.Converter.i.series.values(end);
w = o.simlog.Load.w.series.values(end);
near([w i], [60, (0.25 + 1e-4 * 120) / 0.1], 1e-3);

%% subsystems with Connection Ports, masks, files, and grouping
new_system('deep');
add_block('built-in/SubSystem', 'deep/RC');
delete_block({'deep/RC/In1', 'deep/RC/Out1'});
add_block('nesl_utility/Connection Port', 'deep/RC/p', 'Side', 'Left');
add_block('nesl_utility/Connection Port', 'deep/RC/n', 'Side', 'Right');
add_block([E 'Resistor'], 'deep/RC/R', 'R', 'Rs');
add_block([E 'Capacitor'], 'deep/RC/C', 'C', 'Cs', 'r', '0');
add_line('deep/RC', {'p/RConn1', 'R/RConn1', 'C/RConn1'}, {'R/LConn1', 'C/LConn1', 'n/RConn1'});
set_param('deep/RC', 'Mask', 'on', 'MaskVariables', 'Rs=@1;Cs=@2;', 'MaskValueString', '2|0.25', 'MaskPromptString', 'Resistance|Capacitance');
add_block([SRC 'DC Voltage Source'], 'deep/V', 'v0', '5');
add_block([E 'Electrical Reference'], 'deep/G');
add_block('Solver Configuration', 'deep/S');
add_block('fl_lib/Electrical/Electrical Sensors/Current Sensor', 'deep/I');
add_block('PS-Simulink Converter', 'deep/Y', 'Unit', 'mA');
add_block('built-in/Outport', 'deep/O');
add_line('deep', 'V/LConn1', 'I/LConn1');
add_line('deep', 'I/RConn2', 'RC/LConn1');
h = get_param('deep/RC', 'PortHandles');
g = get_param('deep/G', 'PortHandles');
assert(numel(h.LConn) == 1 && numel(h.RConn) == 1 && isempty(h.Inport));
add_line('deep', h.RConn(1), g.LConn(1));
add_line('deep', {'V/RConn1', 'S/RConn1', 'I/RConn1'}, {'G/LConn1', 'G/LConn1', 'Y/LConn1'});
add_line('deep', 'Y/1', 'O/1');
assert(isequal(get_param('deep/RC', 'Ports'), [0 0 0 0 0 1 1]));
set_param('deep', 'StopTime', '3', 'RelTol', '1e-9', 'AbsTol', '1e-9', 'SaveFormat', 'Array', 'SimscapeLogType', 'all', 'SimscapeLogName', 'inner');
r = sim('deep');
near(r.yout, 2500 * exp(-2 * r.tout), 1e-4);
d = tempname;
mkdir(d);
for ext = {'.slx', '.mdl'}
    f = fullfile(d, ['deep' ext{1}]);
    save_system('deep', f);
    close_system('deep', 0);
    load_system(f);
    q = sim('deep');
    assert(isequal(q.inner.RC.R.i.series.values, r.inner.RC.R.i.series.values));
    assert(isequal(q.yout, r.yout) && strcmp(get_param('deep/RC/R', 'BlockType'), 'Resistor') && strcmp(get_param('deep/RC/n', 'Side'), 'Right'));
end
s = fileread(f);
assert(contains(s, 'fl_lib/Electrical/Electrical Elements/Resistor') && contains(s, 'LineType') && contains(s, 'RConn1'));
close_system('deep', 0);
rmdir(d, 's');

%% filtered input across a capacitor, and why it needs the filter
base = {'simulink/Sources/Sine Wave', 'U', {}; 'Simulink-PS Converter', 'X', {}; [SRC 'Controlled Voltage Source'], 'V', {}; [E 'Capacitor'], 'C', {'C', '1', 'r', '0'}; [E 'Electrical Reference'], 'G', {}; 'Solver Configuration', 'S', {}};
wires = {'X:R1 V:R1'; 'V:L1 C+'; 'V:R2 C-GS'; '>U>X'};
fails('InputDerivative', @() net('dv', base, wires, {'C', 'i'}, 3));
base{2, 3} = {'FilteringAndDerivatives', 'filter', 'InputFilterTimeConstant', '0.1'};
r = net('dv', base, wires, {'C', 'i'}, 3);
% i = C*dw/dt with 0.1*w' + w = sin(t)
near(r.C_i, (cos(r.t) + 0.1 * sin(r.t) - exp(-10 * r.t)) / 1.01, 1e-6);

%% networks without a solution say so
G = {[E 'Electrical Reference'], 'G', {}};
S = {'Solver Configuration', 'S', {}};
V = @(n, v) {[SRC 'DC Voltage Source'], n, {'v0', v}};
Rr = {[E 'Resistor'], 'R', {}};
fails('SolverConfiguration', @() net('e', [V('V', '1'); Rr; G], {'V+R+'; 'V-R-G'}, {}, 1));
fails('NoReference', @() net('e', [V('V', '1'); Rr; S], {'V+R+'; 'V-R-S'}, {}, 1));
fails('NoSolution', @() net('e', [V('V', '1'); V('W', '2'); Rr; G; S], {'V+W+R+'; 'V-W-R-GS'}, {}, 1));
fails('NoSolution', @() net('e', [{[SRC 'DC Current Source'], 'V', {}}; {[SRC 'DC Current Source'], 'W', {}}; G; S], {'V+W-'; 'V-W+GS'}, {}, 1));
% A switch opened by its own voltage has no state that fits.
fails('NoConvergence', @() net('e', [V('V', '2'); {[E 'Resistor'], 'R1', {}; [E 'Switch'], 'K', {}; 'Voltage Sensor', 'M', {}}; G; S], {'V+R1+'; 'R1-K:L2 M:L1'; 'M:R1 K:L1'; 'K:R1 V-GS M:R2'}, {}, 1));
fails('NoSolution', @() net('e', [V('V', '1'); G; S], {'V+V-GS'}, {}, 1));
fails('Block', @() net('e', [V('V', '1'); {[E 'Capacitor'], 'R', {'C', '-1'}}; G; S], {'V+R+'; 'V-R-GS'}, {}, 1));
fails('', @() net('e', [V('V', '1'); {[E 'Resistor'], 'R', {'R_unit', 'kg'}}; G; S], {'V+R+'; 'V-R-GS'}, {}, 1));
fails('', @() net('e', [V('V', '1'); {[E 'Resistor'], 'R', {'R_unit', 'furlong'}}; G; S], {'V+R+'; 'V-R-GS'}, {}, 1));
fails('', @() net('e', [V('V', '1'); {[E 'Resistor'], 'R', {'R', '[1 2]'}}; G; S], {'V+R+'; 'V-R-GS'}, {}, 1));
new_system('bad');
add_block([E 'Resistor'], 'bad/R');
add_block([MT 'Mass'], 'bad/M');
add_block('built-in/Constant', 'bad/C');
add_block('built-in/Gain', 'bad/K');
fails('', @() add_line('bad', 'R/LConn1', 'M/LConn1'));
fails('', @() add_line('bad', 'C/1', 'R/LConn1'));
fails('', @() add_line('bad', 'R/LConn1', 'K/1'));
fails('', @() add_line('bad', 'R/LConn2', 'R/RConn1'));
fails('', @() add_line('bad', 'R/LConn1', 'R/LConn1'));
fails('', @() add_line('bad', 'R/LConn0', 'R/RConn1'));
fails('', @() delete_line('bad', 'R/LConn1', 'R/RConn1'));
add_line('bad', 'R/LConn1', 'R/RConn1');
delete_line('bad', 'R/RConn1', 'R/LConn1');
fails('', @() delete_line('bad', 'R/LConn1', 'R/RConn1'));
close_system('bad', 0);

% Build a model and run it. A line is a list of ports: `R+` and `R-` are the first ports on
% the left and right, `T:R2` any other one, a bare name the only one, `>A>B` a signal.
function r = net(name, blocks, lines, want, stop, varargin)
    if bdIsLoaded(name), close_system(name, 0); end
    new_system(name);
    for k = 1:size(blocks, 1)
        p = blocks{k, 3};
        add_block(blocks{k, 1}, [name '/' blocks{k, 2}], p{:});
    end
    names = blocks(:, 2);
    [~, i] = sort(cellfun(@numel, names), 'descend');
    alt = strjoin(names(i), '|');
    for k = 1:numel(lines)
        if lines{k}(1) == '>'
            n = strsplit(lines{k}(2:end), '>');
            add_line(name, [n{1} '/1'], [n{2} '/1']);
            continue
        end
        t = regexp(lines{k}, ['(' alt ')(\+|-|:[LR]\d)?'], 'tokens');
        for j = 1:numel(t)
            q = t{j};
            if numel(q) < 2, q{2} = ''; end
            switch q{2}
                case '+', c = 'LConn1';
                case '-', c = 'RConn1';
                case ''
                    c = 'LConn1';
                    if strcmp(get_param([name '/' q{1}], 'BlockType'), 'SolverConfiguration'), c = 'RConn1'; end
                otherwise, c = [q{2}(2) 'Conn' q{2}(3)];
            end
            port = [q{1} '/' c];
            if j > 1, add_line(name, first, port); else, first = port; end
        end
    end
    set_param(name, 'StopTime', num2str(stop, 17), 'RelTol', '1e-9', 'AbsTol', '1e-10', 'SaveFormat', 'Array', 'SimscapeLogType', 'all');
    if ~isempty(varargin), set_param(name, varargin{:}); end
    o = sim(name);
    r.t = o.tout;
    if any(strcmp(fieldnames(o), 'yout')), r.y = o.yout; end
    if any(strcmp(fieldnames(o), 'simlog')), r.log = o.simlog; end
    for k = 1:size(want, 1)
        r.([want{k, 1} '_' want{k, 2}]) = o.simlog.(want{k, 1}).(want{k, 2}).series.values;
    end
end
function fails(id, f)
    try
        f();
    catch e
        assert(isempty(id) || endsWith(e.identifier, [':' id]), [e.identifier ' ' e.message]);
        return
    end
    error('An error was expected.');
end
