% Gears, clutches, tyres, an engine and a vehicle, checked against balances written out here.
near = @(a, b, tol) assert(max(abs(a(:) - b(:))) <= tol, sprintf('off by %g', max(abs(a(:) - b(:)))));
last = @(s) s.series.values(end);
S = {'Solver Configuration', 'S', {}; 'Mechanical Rotational Reference', 'Z', {}};
Y = {'Mechanical Translational Reference', 'Y', {}};
in = @(n, v) {'Constant', ['c' n], {'Value', mat2str(v, 17)}; 'Simulink-PS Converter', n, {'FilteringAndDerivatives', 'zero'}};
J = @(n, j, w) {'Inertia', n, {'inertia', num2str(j, 17), 'w', num2str(w, 17)}};
D = @(n, d) {'Rotational Damper', n, {'D', num2str(d, 17)}};
torque = {'Ideal Torque Source', 'T', {}};
stiff = {'Solver', 'ode23t'};

%% gears: a torque at one port against dampers at the others
r = physnet('g', [in('X', 10); torque; {'Planetary Gear', 'P', {'ratio', '3'}}; D('A', 2); D('B', 5); S], {'>cX>X'; 'X T:R1'; 'T:R2 P:L1'; 'P:R1 A+'; 'P:R2 B+'; 'T+A-B-Z S'}, 1);
% T = 4*l on the carrier, 3*l on the ring, l on the sun
near([last(r.log.A.w), last(r.log.B.w)], [3 * 2.5 / 2, 2.5 / 5], 1e-9);
r = physnet('g', [in('X', 10); torque; {'Differential', 'P', {'ratio', '4'}}; D('A', 2); D('B', 5); S], {'>cX>X'; 'X T:R1'; 'T:R2 P:L1'; 'P:R1 A+'; 'P:R2 B+'; 'T+A-B-Z S'}, 1);
near([last(r.log.A.w), last(r.log.B.w)], [20 / 2, 20 / 5], 1e-9);
r = physnet('g', [in('X', 10); torque; {'Worm Gear', 'P', {}}; D('A', 50); S], {'>cX>X'; 'X T:R1'; 'T:R2 P+'; 'P- A+'; 'T+A-Z S'}, 1);
near(last(r.log.A.w), 10 * 25 * 0.7 / 50, 1e-9);
r = physnet('g', [in('X', 100); torque; {'Worm Gear', 'P', {}}; D('A', 0.01); S], {'>cX>X'; 'X T:R1'; 'T:R2 P-'; 'P+ A+'; 'T+A-Z S'}, 1);
near(last(r.log.A.w), 100 / 25 * 0.5 / 0.01, 1e-6);
r = physnet('g', [in('X', 1); torque; {'Leadscrew', 'P', {}; 'Translational Damper', 'A', {'D', '4000'}}; Y; S], {'>cX>X'; 'X T:R1'; 'T:R2 P+'; 'P- A+'; 'A-Y'; 'T+Z S'}, 1);
near(last(r.log.A.v), 2 * pi / 0.015 / 4000, 1e-9);
% a belt carries what friction allows
for t = [10 300]
    r = physnet('g', [in('X', t); torque; {'Belt Drive', 'P', {}}; D('A', 1); D('B', 1); S], {'>cX>X'; 'X T:R1'; 'T:R2 P+B+'; 'P- A+'; 'T+A-B-Z S'}, 1);
    most = 1000 * (exp(2.1) - 1) / (exp(2.1) + 1);
    if t == 10, near(last(r.log.A.w), 10 / 2.5, 2e-2); else, near(last(r.log.A.w), most * 0.1, 1e-6); end
end

%% clutch: two shafts slip with a constant torque until they turn together
r = physnet('c', [in('N', 100); {'Disc Friction Clutch', 'C', {'w_tol', '1e-3'}}; J('A', 2, 30); J('B', 1, 0); S(1, :)], {'>cN>N'; 'N C:L1'; 'A C:L2'; 'C- B S'}, 3, stiff{:});
T = 4 * 0.3 * 0.13 * 100; t1 = 30 / (T / 2 + T);
k = r.t < 0.99 * t1;
near(r.log.B.w.series.values(k), T * r.t(k), 1e-5);
near([last(r.log.A.w), last(r.log.B.w)], [20 20], 1e-2);
r = physnet('c', [in('N', 50); {'Disc Brake', 'C', {'w_tol', '1e-3'}}; J('A', 2, 30); S(1, :)], {'>cN>N'; 'N C:L1'; 'A C:L2 S'}, 1, stiff{:});
near(r.log.A.w.series.values, 30 - 2 * 0.4 * 0.13 * 50 / 2 * r.t, 1e-6);
r = physnet('c', [{'Unidirectional Clutch', 'C', {}}; J('A', 1, 5); J('B', 1, 10); S(1, :)], {'A C+'; 'C- B S'}, 1);
near([last(r.log.A.w), last(r.log.B.w)], [5 10], 1e-9);

%% slider and crank: speed and power
r = physnet('k', [in('X', 10); {'Ideal Angular Velocity Source', 'W', {}; 'Slider-Crank', 'K', {}; 'Translational Damper', 'A', {'D', '7'}}; Y; S], {'>cX>X'; 'X W:R1'; 'W:R2 K+'; 'W+Z S'; 'K- A+'; 'A-Y'}, 1, 'MaxStep', '1e-3');
x = 0.05 * cos(10 * r.t) + sqrt(0.15 ^ 2 - 0.05 ^ 2 * sin(10 * r.t) .^ 2);
near(cumtrapz(r.t, r.log.A.v.series.values), x - x(1), 1e-6);
near(r.log.K.t.series.values * 10, 7 * r.log.A.v.series.values .^ 2, 1e-9);

%% engine: power at its peak, and a table
r = physnet('e', [in('X', 0.5); in('U', 4500 * pi / 30); {'Generic Engine', 'E', {}; 'Ideal Angular Velocity Source', 'W', {}}; S], {'>cX>X'; '>cU>U'; 'X E:L1'; 'U W:R1'; 'W:R2 E:R1'; 'W+E:L2 Z S'}, 1);
near(last(r.log.E.torque) * 4500 * pi / 30, 75e3, 1e-6);
r = physnet('e', [in('X', 1); in('U', 2500 * pi / 30); {'Generic Engine', 'E', {'model', 'Tabulated torque'}; 'Ideal Angular Velocity Source', 'W', {}}; S], {'>cX>X'; '>cU>U'; 'X E:L1'; 'U W:R1'; 'W:R2 E:R1'; 'W+E:L2 Z S'}, 1);
near(last(r.log.E.torque), 185, 1e-9);

%% vehicle: coasting against drag, a slope, and driving on four tyres
r = physnet('v', [in('W', 0); in('B', 0); {'Vehicle Body', 'K', {'v0', '30'}}; S(1, :)], {'>cW>W'; '>cB>B'; 'W K:L1'; 'B K:L2'; 'K:L3 S'}, 20);
c = 0.5 * 1.18 * 0.4 * 3 / 1200;
near(cumsum([30; diff(cumtrapz(r.t, r.log.K.a.series.values))]), 30 ./ (1 + 30 * c * r.t), 1e-3);
r = physnet('v', [in('W', 0); in('B', 0.1); {'Vehicle Body', 'K', {'Cd', '0'}}; S(1, :)], {'>cW>W'; '>cB>B'; 'W K:L1'; 'B K:L2'; 'K:L3 S'}, 1);
near(last(r.log.K.a), -9.81 * sin(0.1), 1e-9);
r = physnet('v', [in('W', 0); in('B', 0); in('X', 600); torque; {'Vehicle Body', 'K', {'Cd', '0'}; 'Tire (Magic Formula)', 'A', {}; 'PS Gain', 'N', {'gain', '2'}; 'PS-Simulink Converter', 'P', {}; 'PS-Simulink Converter', 'Q', {}; 'PS-Simulink Converter', 'V', {}; 'Mux', 'M', {'Inputs', '3'}; 'Out1', 'O', {}}; J('I', 1, 0); S], ...
    {'>cW>W'; '>cB>B'; '>cX>X'; 'W K:L1'; 'B K:L2'; 'X T:R1'; 'T+Z S'; 'T:R2 I A:L2'; 'A:R1 K:L3'; 'K:R3 N+'; 'N- A:L1 P'; 'A:R2 Q'; 'K:R1 V'; '>P>M:1'; '>Q>M:2'; '>V>M:3'; '>M>O'}, 3, stiff{:});
N = r.y(end, 1); s = r.y(end, 2); v = r.y(end, 3); a = last(r.log.K.a); F = 1200 * a;
near(N, 1200 * (1.4 * 9.81 + 0.5 * a) / 3, 1e-6);
near(F, N * sin(1.9 * atan(10 * s - 0.97 * (10 * s - atan(10 * s)))), 1e-6);
near((last(r.log.I.w) * 0.3 - v) / v, s, 1e-9);

%% what cannot be
bad = @(f, m) assert(threw(f, m), ['should fail: ' m]);
bad(@() physnet('g', [{'Planetary Gear', 'P', {'ratio', '0.5'}}; J('A', 1, 0); S(1, :)], {'A P+ S'}, 1), 'greater than 1');
bad(@() physnet('g', [{'Slider-Crank', 'P', {'rod', '0.01'}}; J('A', 1, 0); Y; S(1:2, :)], {'A P+Z S'; 'P- Y'}, 1), 'longer than the crank');

function y = threw(f, id)
    y = false;
    try
        f();
    catch e
        y = contains(e.message, id);
        if ~y, disp(e.message), end
    end
end
