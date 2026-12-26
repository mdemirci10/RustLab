% Three-phase parts and machines, checked against phasors and against equations in other axes.
near = @(a, b, tol) assert(max(abs(a(:) - b(:))) <= tol, sprintf('off by %g', max(abs(a(:) - b(:)))));
G = {'Electrical Reference', 'G', {}; 'Solver Configuration', 'S', {}};
V = {'Voltage Source (Three-Phase)', 'V', {}};
get3 = @(s, n) [s.([n 'a']).series.values, s.([n 'b']).series.values, s.([n 'c']).series.values];
rows = @(m, k) m(k, :);
stiff = {'Solver', 'ode23t', 'MaxStep', '1e-4', 'RelTol', '1e-7'};
A = 400 * sqrt(2 / 3); w = 2 * pi * 50; ph = [0 -1 1] * 2 * pi / 3;
sine = @(z, t) imag(exp(1i * (w * t + ph)) .* z);

%% loads in star and delta, against phasors
r = physnet('l', [V; {'Wye-Connected Load', 'L', {'structure', 'Series RL', 'R', '10', 'L', '0.02'}}; G], {'V+L+'; 'V-L-GS'}, 0.1, 'MaxStep', '2e-4');
k = r.t > 0.06;
near(rows(get3(r.log.L, 'i'), k), sine(A / (10 + 1i * w * 0.02), r.t(k)), 1e-6);
C = {'Current Sensor (Three-Phase)', 'M', {}; 'PS-Simulink Converter', 'P', {}; 'Out1', 'O', {}};
s = {{'Series RLC', 10 + 1i * w * 0.02 + 1 / (1i * w * 1e-3)}, {'Parallel RLC', 1 / (1 / 10 + 1 / (1i * w * 0.02) + 1i * w * 1e-3)}, {'R', 10}, {'Series RC', 10 + 1 / (1i * w * 1e-3)}, {'Parallel RC', 1 / (0.1 + 1i * w * 1e-3)}};
for j = 1:numel(s)
    for d = [1 3]
        kind = {'Wye-Connected Load', 'Delta-Connected Load'};
        last = {'V-GS', 'V-L-GS'};
        r = physnet('l', [{'Voltage Source (Three-Phase)', 'V', {'R', '1'}; kind{1 + (d == 3)}, 'L', {'structure', s{j}{1}, 'R', '10', 'L', '0.02', 'C', '1e-3'}}; C; G], ...
            {'V+M+'; 'M:R2 L+'; 'M:R1 P'; '>P>O'; last{1 + (d == 1)}}, 0.4, stiff{:});
        k = r.t > 0.38;
        z = s{j}{2} / d;
        near(r.y(k, :), sine(A / (z + 1), r.t(k)), 0.03);
    end
end

%% transformers: ratio and the turn between the sides
for c = {{'Wye', 'Wye', 0}, {'Wye', 'Delta 1 o''clock', -30}, {'Wye', 'Delta 11 o''clock', 30}, {'Delta 11 o''clock', 'Wye', -30}, {'Delta 1 o''clock', 'Delta 1 o''clock', 0}}
    q = c{1};
    r = physnet('t', [V; {'Two-Winding Transformer (Three-Phase)', 'T', {'winding1', q{1}, 'winding2', q{2}, 'V2', '100', 'R', '1e-6', 'L', '0', 'Rm', '1e7'}; 'Wye-Connected Load', 'L', {'R', '5'}}; G], ...
        {'V+T:L1'; 'T:R1 L+'; 'V-L-GS'}, 0.04, 'MaxStep', '5e-4');
    near(get3(r.log.L, 'v'), sine(A / 4 * exp(1i * q{3} * pi / 180), r.t), 1e-3);
    core = 400^2 / 1e7 * (1 + 2 * ~strcmp(q{1}, 'Wye'));   % a delta winding sees the whole line voltage
    near(sum(get3(r.log.L, 'v') .* get3(r.log.L, 'i'), 2), -sum(get3(r.log.V, 'e') .* get3(r.log.V, 'i'), 2) - core, 1e-3);
end

%% a breaker opens each phase when its own current passes zero
r = physnet('b', [V; {'Step', 'U', {'Time', '0.0312', 'Before', '1', 'After', '0'}; 'Simulink-PS Converter', 'D', {'FilteringAndDerivatives', 'zero'}; 'Circuit Breaker (Three-Phase)', 'B', {'G_open', '0'}; ...
    'Wye-Connected Load', 'L', {'R', '10'}}; G], {'>U>D'; 'D B:L1'; 'V+B:L2'; 'B:R1 L+'; 'V-L-GS'}, 0.06, 'MaxStep', '1e-4');
i = get3(r.log.L, 'i');
for j = 1:3
    zero = ((0:20) * pi - ph(j)) / w;
    near(max(r.t(abs(i(:, j)) > 1e-3)), min(zero(zero > 0.0312)), 1.1e-4);
end

%% transforms
ang = 0.7; x = [3 -1 0.5];
T = 2 / 3 * [cos(ang + ph); -sin(ang + ph); 0.5 0.5 0.5];
in = @(n, v) {'Constant', ['c' n], {'Value', mat2str(v, 17)}; 'Simulink-PS Converter', n, {'FilteringAndDerivatives', 'zero'}};
out = {'PS-Simulink Converter', 'P', {}; 'Out1', 'O', {}};
r = physnet('p', [in('X', x); in('H', ang); {'Park Transform', 'K', {}}; out], {'>cX>X'; '>cH>H'; 'X K:L1'; 'H K:L2'; 'K:R1 P'; '>P>O'}, 1);
near(r.y(end, :), T * x', 1e-12);
r = physnet('p', [in('X', (T * x')'); in('H', ang); {'Inverse Park Transform', 'K', {}}; out], {'>cX>X'; '>cH>H'; 'X K:L1'; 'H K:L2'; 'K:R1 P'; '>P>O'}, 1);
near(r.y(end, :), x, 1e-12);
r = physnet('p', [in('X', x); in('H', ang); {'Park Transform', 'K', {'alignment', 'Q-axis'}}; out], {'>cX>X'; '>cH>H'; 'X K:L1'; 'H K:L2'; 'K:R1 P'; '>P>O'}, 1);
near(r.y(end, :), 2 / 3 * [sin(ang + ph); cos(ang + ph); 0.5 0.5 0.5] * x', 1e-12);
r = physnet('p', [in('X', x); {'Clarke Transform', 'K', {}; 'Inverse Clarke Transform', 'I', {}}; out], {'>cX>X'; 'X K:L1'; 'K:R1 I:L1'; 'I:R1 P'; '>P>O'}, 1);
near(r.y(end, :), x, 1e-12);
r = physnet('p', [in('X', x); {'Clarke Transform', 'K', {}}; out], {'>cX>X'; 'X K:L1'; 'K:R1 P'; '>P>O'}, 1);
near(r.y(end, :), [2/3 -1/3 -1/3; 0 1/sqrt(3) -1/sqrt(3); 1/3 1/3 1/3] * x', 1e-12);

%% six diodes: the average of a rectified line voltage
r = physnet('d', [V; {'Rectifier (Three-Phase)', 'D', {'Vf', '0', 'Ron', '1e-5', 'Goff', '1e-9'}; 'Resistor', 'R', {'R', '10'}}; G], {'V+D+'; 'D:R1 R+'; 'D:R2 R-'; 'V-GS'}, 0.04, 'MaxStep', '5e-5');
near(trapz(r.t, r.log.R.v.series.values) / 0.04, 3 * sqrt(2) / pi * 400, 0.05);

%% inverter: voltages of a star load for one state of the switches
r = physnet('i', [in('X', [1 0 0 1 0 1]); {'Converter (Three-Phase)', 'B', {'Goff', '1e-9', 'Ron', '1e-6'}; 'DC Voltage Source', 'E', {'v0', '300'}; 'Wye-Connected Load', 'L', {'R', '5'}}; G], ...
    {'>cX>X'; 'X B:L1'; 'B:L2 L+'; 'E+B:R1'; 'E-B:R2 GS'}, 1);
near(rows(get3(r.log.L, 'v'), numel(r.t)), [200 -100 -100], 1e-3);

%% induction machine: torque at a driven speed from the equivalent circuit, then a free start
% against the same machine written in axes that turn with the supply
Rs = 0.25; Rr = 0.2; Ll = 0.0013; Lm = 0.04; p = 2; Ls = Ll + Lm; D = Ls^2 - Lm^2;
M = {'Induction Machine Squirrel Cage', 'M', {'w0', '150'}};
r = physnet('m', [V; M; in('W', 150); {'Ideal Angular Velocity Source', 'W2', {}; 'Mechanical Rotational Reference', 'Z', {}}; G], {'V+M+'; '>cW>W'; 'W W2:R1'; 'W2:R2 M:R1'; 'W2+M:R2 Z'; 'V-GS'}, 1.5, stiff{:});
s = 1 - 150 * p / w; E = 400 / sqrt(3);
zr = Rr / s + 1i * w * Ll; zm = 1i * w * Lm; zs = Rs + 1i * w * Ll;
Ir = E / (zs + zm * zr / (zm + zr)) * zm / (zm + zr);
near(r.log.M.torque.series.values(end), 3 * p / w * abs(Ir)^2 * Rr / s, 0.02);
r = physnet('m', [V; {'Induction Machine Squirrel Cage', 'M', {'J', '0.05', 'D', '0.02'}; 'Mechanical Rotational Reference', 'Z', {}}; G], {'V+M+'; 'M:R2 Z'; 'V-GS'}, 0.5, stiff{:});
% x = [stator flux, rotor flux, speed]; the voltage stands still at -j*A
cur = @(x) [Ls * x(1) - Lm * x(2), Ls * x(2) - Lm * x(1)] / D;
f = @(t, q) machine(q, cur, A, w, Rs, Rr, p, 0.05, 0.02);
[~, q] = ode45(f, [0 0.05 0.1 0.2 0.5], zeros(5, 1), odeset('RelTol', 1e-9, 'AbsTol', 1e-9));
near(interp1(r.t, r.log.M.w.series.values, [0.05 0.1 0.2 0.5]), q(2:5, 5), 0.02);

%% permanent magnets: steady torque from the equations in d and q
pp = 4; we = 100 * pp; vd = -20; vq = 60; R1 = 0.5; Ld = 2e-3; Lq = 5e-3; psi = 0.1;
i = [R1, -we * Lq; we * Ld, R1] \ [vd; vq - we * psi];
src = {'vline_rms', num2str(hypot(vd, vq) * sqrt(3 / 2), 17), 'freq', num2str(we / 2 / pi, 17), 'shift', num2str(atan2d(vq, vd) + 90, 17)};
r = physnet('q', [{'Voltage Source (Three-Phase)', 'V', src; 'Permanent Magnet Synchronous Motor', 'M', {'Rs', '0.5', 'Ld', '2e-3', 'Lq', '5e-3', 'w0', '100'}}; in('W', 100); ...
    {'Ideal Angular Velocity Source', 'W2', {}; 'Mechanical Rotational Reference', 'Z', {}}; G], {'V+M+'; '>cW>W'; 'W W2:R1'; 'W2:R2 M:R1'; 'W2+M:R2 Z'; 'V-GS'}, 0.15, stiff{:});
near(r.log.M.torque.series.values(end), 1.5 * pp * (psi * i(2) + (Ld - Lq) * i(1) * i(2)), 5e-3);
% driven without a load on its lines, it gives p*w*flux
r = physnet('q', [{'Wye-Connected Load', 'L', {'R', '1e5'}; 'Permanent Magnet Synchronous Motor', 'M', {'w0', '100'}}; in('W', 100); ...
    {'Ideal Angular Velocity Source', 'W2', {}; 'Mechanical Rotational Reference', 'Z', {}}; G], {'L+M+'; '>cW>W'; 'W W2:R1'; 'W2:R2 M:R1'; 'W2+M:R2 Z'; 'L-GS'}, 0.05, stiff{:});
near(r.log.L.va.series.values, -we * psi * sin(we * r.t), 0.05);

%% what cannot be
bad = @(f, m) assert(threw(f, m), ['should fail: ' m]);
bad(@() physnet('x', [{'Voltage Source (Three-Phase)', 'V', {}; 'Resistor', 'R', {}}; G], {'V+R+'; 'V-R-GS'}, 1), 'three-phase');
bad(@() physnet('x', [V; {'Induction Machine Squirrel Cage', 'M', {'nPolePairs', '1.5'}; 'Mechanical Rotational Reference', 'Z', {}}; G], {'V+M+'; 'M:R2 Z'; 'V-GS'}, 1), 'whole number');
bad(@() physnet('x', [V; {'Two-Winding Transformer (Three-Phase)', 'T', {'winding2', 'Delta 1 o''clock'}; 'Wye-Connected Load', 'L', {}}; G], {'V+T:L1'; 'T:R1 L+'; 'T:R2 V-L-GS'}, 1), 'no neutral');
bad(@() physnet('x', [V; in('X', [1 2]); {'Converter (Three-Phase)', 'B', {}; 'DC Voltage Source', 'E', {}}; G], {'>cX>X'; 'X B:L1'; 'B:L2 V+'; 'E+B:R1'; 'V-E-B:R2 GS'}, 1), 'elements');

function d = machine(q, cur, A, w, Rs, Rr, p, J, B)
    x = [q(1) + 1i * q(2), q(3) + 1i * q(4)];
    i = cur(x);
    d1 = -1i * A - Rs * i(1) - 1i * w * x(1);
    d2 = -Rr * i(2) - 1i * (w - p * q(5)) * x(2);
    T = 1.5 * p * imag(conj(x(1)) * i(1));
    d = [real(d1); imag(d1); real(d2); imag(d2); (T - B * q(5)) / J];
end
function y = threw(f, id)
    y = false;
    try
        f();
    catch e
        y = contains(e.message, id);
        if ~y, disp(e.message), end
    end
end
