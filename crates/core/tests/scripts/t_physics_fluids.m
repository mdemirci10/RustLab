% Magnetic circuits, gas and isothermal liquid, checked against closed forms and balances.
near = @(a, b, tol) assert(max(abs(a(:) - b(:))) <= tol, sprintf('off by %g', max(abs(a(:) - b(:)))));
last = @(s) s.series.values(end);
S = {'Solver Configuration', 'S', {}};
E = {'Electrical Reference', 'G', {}; 'Magnetic Reference', 'H', {}};
in = @(n, v) {'Constant', ['c' n], {'Value', mat2str(v, 17)}; 'Simulink-PS Converter', n, {'FilteringAndDerivatives', 'zero'}};
mu0 = 1.25663706212e-6;

%% a coil on a core is an inductor of N^2/R
coil = {'DC Voltage Source', 'V', {'v0', '10'}; 'Resistor', 'R', {'R', '5'}; 'Electromagnetic Converter', 'C', {'N', '100'}};
w = {'V+R+'; 'R-C:L1'; 'V-C:L2 GS'; 'C:R1 K+'; 'K-C:R2 H'};
r = physnet('m', [coil; {'Fundamental Reluctance', 'K', {'reluctance', '1e4'}}; E; S], w, 1);
near(r.log.R.i.series.values, 2 * (1 - exp(-5 * r.t)), 1e-7);
g = 1e4 * mu0 * 0.01;
r = physnet('m', [coil; {'Reluctance', 'K', {'g', num2str(g, 17)}}; E; S], w, 1);
near(r.log.R.i.series.values, 2 * (1 - exp(-5 * r.t)), 1e-7);
r = physnet('m', [coil; in('X', g); {'Variable Reluctance', 'K', {}}; E; S], {w{1:3}, 'C:R1 K:L2', 'K-C:R2 H', '>cX>X', 'X K:L1'}, 1);
near(r.log.R.i.series.values, 2 * (1 - exp(-5 * r.t)), 1e-7);
% a core that levels off: 200 ampere turns on 0.2 m
r = physnet('m', [coil; {'Saturating Reluctance', 'K', {}}; E; S], w, 60, 'Solver', 'ode23t');
near(last(r.log.C.flux), 0.01 * (1.5 * tanh(2000 * mu0 * 1000 / 1.5) + mu0 * 1000), 1e-6);
% a gap pulls with half the flux squared over mu0*A
r = physnet('m', [{'DC Current Source', 'I', {'i0', '-3'}; 'Electromagnetic Converter', 'C', {'N', '100', 'flux0', num2str(300 * mu0 * 0.01 / 0.002, 17)}; 'Reluctance Force Actuator', 'K', {}; 'Ideal Force Sensor', 'F', {}; ...
    'Mechanical Translational Reference', 'Z', {}}; E; S], {'I+C:L1'; 'I-C:L2 GS'; 'C:R1 K:L1'; 'K:L2 C:R2 H'; 'K:R1 Z F:R2'; 'K:R2 F+'}, 1, 'Solver', 'ode23t');
near(abs(last(r.log.K.f_m)), 0.5 * mu0 * 0.01 * 300^2 / 0.002^2, 1e-6);
assert(last(r.log.K.f_m) > 0);

%% gas: what goes into a closed volume keeps mass and energy
R = 287; cp = 1005; y = cp / (cp - R); cv = cp - R;
P = {'Gas Properties (G)', 'Q', {}};
fill = [{'Reservoir (G)', 'A', {'p', '1'}; 'Local Restriction (G)', 'N', {'area', '1e-5'}; 'Constant Volume Chamber (G)', 'C', {'volume', '0.01'}}; P; S];
r = physnet('g', fill, {'A N+'; 'N- C:L1 Q S'}, 1, 'Solver', 'ode23t', 'MaxStep', '1e-3');
near(r.log.N.mdot_A.series.values(1), 0.64 * 1e-5 * 1e6 * sqrt(y / R / 293.15) * (2 / (y + 1)) ^ ((y + 1) / 2 / (y - 1)), 1e-9);
p = r.log.C.p.series.values; T = r.log.C.T.series.values;
m = p * 0.01 ./ (R * T);
near(p * 0.01 / (y - 1) - p(1) * 0.01 / (y - 1), cp * 293.15 * (m - m(1)), 0.05);
f = @(t, x) flow(x, R, y, cp);
[~, x] = ode45(f, [0 0.2 0.5 1], [101325; 293.15], odeset('RelTol', 1e-8, 'AbsTol', 1e-6));
near(interp1(r.t, p, [0.2 0.5 1]) ./ x(2:4, 1)', 1, 1e-4);
near(interp1(r.t, T, [0.2 0.5 1]), x(2:4, 2), 0.02);
% what stays behind while gas escapes expands without heat
r = physnet('g', [{'Reservoir (G)', 'A', {}; 'Local Restriction (G)', 'N', {'area', '1e-5'}; 'Constant Volume Chamber (G)', 'C', {'volume', '0.01', 'p0', '1'}}; P; S], {'C:L1 N+'; 'N- A Q S'}, 1, 'Solver', 'ode23t', 'MaxStep', '1e-3');
near(r.log.C.T.series.values, 293.15 * (r.log.C.p.series.values / 1e6) .^ ((y - 1) / y), 0.02);
% heat into a closed volume
r = physnet('g', [{'Constant Volume Chamber (G)', 'C', {}; 'Heat Flow Rate Source', 'U', {'heat_flow', '2'}; 'Thermal Reference', 'Z', {}}; P; S], {'C:L1 Q S'; 'U- C:L2'; 'U+Z'}, 1);
near(r.log.C.T.series.values, 293.15 + 2 * r.t / (101325 * 0.001 / (R * 293.15) * cv), 1e-6);
% a piston that is pushed in: p*V^y stays
r = physnet('g', [{'Translational Mechanical Converter (G)', 'K', {'dead_volume', '1e-3', 'x0', '0.1'}; 'Ideal Translational Velocity Source', 'U', {}; 'Mechanical Translational Reference', 'Z', {}}; in('X', -0.1); P; S], ...
    {'K:L1 Q S'; '>cX>X'; 'X U:R1'; 'U:R2 K:R2'; 'U+K:R1 Z'}, 0.9);
V = 1e-3 + 0.01 * (0.1 - 0.1 * r.t);
near(r.log.K.p.series.values .* V .^ y / (101325 * 2e-3 ^ y), ones(size(V)), 1e-6);
near(r.log.K.f.series.values, -0.01 * (r.log.K.p.series.values - 101325), 1e-6);
% two volumes joined by a line come to one pressure, and together keep their mass
r = physnet('g', [{'Constant Volume Chamber (G)', 'A', {'p0', '0.3'}; 'Flow Resistance (G)', 'N', {'mdot_nom', '0.01'}; 'Constant Volume Chamber (G)', 'B', {'volume', '0.002', 'T0', '400'}}; P; S], {'A:L1 N+'; 'N- B:L1 Q S'}, 2, 'Solver', 'ode23t');
mass = @(c, V) c.p.series.values * V ./ (R * c.T.series.values);
m = mass(r.log.A, 0.001) + mass(r.log.B, 0.002);
near(m / m(1), ones(size(m)), 1e-5);
near([last(r.log.A.p), last(r.log.B.p)], (3e5 + 2 * 101325) / 3 * [1 1], 5);

%% liquid
rho = 998.2;
r = physnet('l', [{'Tank (IL)', 'T', {'area', '0.5', 'level0', '2'}; 'Local Restriction (IL)', 'N', {'p_cr', '1e-3'}; 'Reservoir (IL)', 'A', {}}; S], {'T+N+'; 'N- A S'}, 200);
near(r.log.T.level.series.values, (sqrt(2) - 0.64 * 1e-3 / 0.5 * sqrt(9.81 / 2) * r.t) .^ 2, 1e-5);
pipe = @(m, varargin) physnet('l', [{'Mass Flow Rate Source (IL)', 'M', {'mdot', num2str(m, 17)}; 'Pipe (IL)', 'N', [{'length_add', '0', 'Dh', '0.02'}, varargin]; 'Reservoir (IL)', 'A', {}}; S], {'M+A S'; 'M-N+'; 'N- A'}, 1);
r = pipe(0.01);
near(last(r.log.N.p), 128 * 1.0034e-6 * 5 * 0.01 / (pi * 0.02 ^ 4), 1e-9);
r = pipe(2, 'rise', '3');
re = 4 * 2 / (pi * 0.02 * rho * 1.0034e-6); f = (-1.8 * log10(6.9 / re + (15e-6 / 0.02 / 3.7) ^ 1.11)) ^ -2;
near(last(r.log.N.p) / (f * 5 / 0.02 * (2 / (pi * 1e-4)) ^ 2 / 2 / rho + rho * 9.81 * 3), 1, 1e-9);
r = physnet('l', [{'Pressure Source (IL)', 'M', {'dp', '1e-6'}; 'Pipe (IL)', 'N', {'length_add', '0', 'Dh', '0.02', 'inertia', 'on'}; 'Reservoir (IL)', 'A', {}}; S], {'M+A S'; 'M-N+'; 'N- A'}, 100);
k = 32 * 1.0034e-6 / 0.02 ^ 2;
near(r.log.N.mdot.series.values, pi * 1e-4 / 5 / k * (1 - exp(-k * r.t)), 1e-8);
r = physnet('l', [{'Mass Flow Rate Source (IL)', 'M', {'mdot', '0.001'}; 'Constant Volume Chamber (IL)', 'C', {}; 'Reservoir (IL)', 'A', {}}; S], {'M+A S'; 'M-C+'}, 1);
near(r.log.C.p.series.values, 101325 + 2.1791e9 / rho * r.t, 1e-3);
% a pump and a piston: volume in, volume out
r = physnet('l', [{'Fixed-Displacement Pump (IL)', 'U', {}; 'Ideal Angular Velocity Source', 'W', {}; 'Mechanical Rotational Reference', 'Y', {}; 'Translational Mechanical Converter (IL)', 'K', {}; ...
    'Translational Damper', 'D', {'D', '1000'}; 'Mechanical Translational Reference', 'Z', {}; 'Reservoir (IL)', 'A', {}}; in('X', 20); S], ...
    {'A U+ S'; '>cX>X'; 'X W:R1'; 'W:R2 U:R2'; 'W+U:R3 Y'; 'U:R1 K+'; 'K:R2 D+'; 'D-K:R1 Z'}, 1);
v = 30e-6 * 20 / (2 * pi) / 0.01;
near([last(r.log.K.v), last(r.log.D.f)], [v, 1000 * v], 1e-12);
near(abs(last(r.log.U.t_s) * 20), 1000 * v ^ 2, 1e-9);

%% what cannot be
bad = @(f, m) assert(threw(f, m), ['should fail: ' m]);
bad(@() physnet('g', [fill; {'Gas Properties (G)', 'Q2', {}}], {'A N+'; 'N- C:L1 Q Q2 S'}, 1), 'already has the properties');
bad(@() physnet('g', [{'Reservoir (G)', 'A', {}; 'Reservoir (IL)', 'B', {}}; S], {'A B S'}, 1), 'isothermal liquid');
bad(@() physnet('g', [{'Reservoir (G)', 'A', {}; 'Local Restriction (G)', 'N', {'B_lam', '0.1'}}; S], {'A N+S'; 'N- A'}, 1), 'between 0.6 and 1');
for k = {'fl_lib/Moist Air/Elements/Reservoir (MA)', 'fl_lib/Thermal Liquid/Elements/Pipe (TL)', 'fl_lib/Two-Phase Fluid/Elements/Pipe (2P)'}
    new_system('ma');
    bad(@() add_block(k{1}, 'ma/A'), 'not supported');
    close_system('ma', 0);
end

function d = flow(x, R, y, cp)
    q = max(x(1) / 1e6, (2 / (y + 1)) ^ (y / (y - 1)));
    m = 0.64 * 1e-5 * 1e6 / sqrt(R * 293.15) * sqrt(2 * y / (y - 1) * (q ^ (2 / y) - q ^ ((y + 1) / y)));
    dp = (y - 1) * cp * m * 293.15 / 0.01;
    d = [dp; x(2) * (dp / x(1) - m * R * x(2) / (x(1) * 0.01))];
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
