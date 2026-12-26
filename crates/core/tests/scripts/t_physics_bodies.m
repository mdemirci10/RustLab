% Mechanisms of rigid bodies, checked against equations of motion written out by other means.
near = @(a, b, tol) assert(max(abs(a(:) - b(:))) <= tol, sprintf('off by %g', max(abs(a(:) - b(:)))));
at = @(r, s, t) interp1(r.t, s.series.values, t, 'spline');
g = 9.80665; opt = odeset('RelTol', 1e-10, 'AbsTol', 1e-11);
% Gravity along -Y, so that joints about Z swing.
S = {'World Frame', 'W', {}; 'Solver Configuration', 'S', {}; 'Mechanism Configuration', 'G', {'GravityVector', '[0 -9.80665 0]'}};
off = @(n, v) {'Rigid Transform', n, {'TranslationMethod', 'Cartesian', 'TranslationCartesianOffset', mat2str(v, 17)}};
rod = @(n, l, m) {'Brick Solid', n, {'BrickDimensions', mat2str([l 0.02 0.03], 17), 'BasedOnType', 'Mass', 'Mass', num2str(m, 17)}};
rev = @(n, q, w) {'Revolute Joint', n, {'PositionTargetValue', num2str(q, 17), 'VelocityTargetValue', num2str(w, 17)}};
I = @(l, m) m * (l ^ 2 + 0.02 ^ 2) / 12;
in = @(n, v) {'Constant', ['c' n], {'Value', mat2str(v, 17)}; 'Simulink-PS Converter', n, {}};
t = [0.3 0.7 1.1 2];

%% a rod that swings from its end, let go level
r = physnet('b', [S; rev('J', 0, 0); off('A', [0.25 0 0]); rod('B', 0.5, 2)], {'W S G J+'; 'J:R1 A+'; 'A- B+'}, 2);
f = @(t, x) [x(2); -2 * g * 0.25 * cos(x(1)) / (I(0.5, 2) + 2 * 0.25 ^ 2)];
[~, x] = ode45(f, [0 t], [0; 0], opt);
near(at(r, r.log.J.q, t), x(2:end, 1), 1e-7);
% the same with the joint drawn from the body to the world
r = physnet('b', [S; rev('J', 0, 0); off('A', [0.25 0 0]); rod('B', 0.5, 2)], {'W S G J:R1'; 'J+A+'; 'A- B+'}, 2);
near(at(r, r.log.J.q, t), -x(2:end, 1), 1e-7);

%% two rods, against the equations of the double pendulum in absolute angles
r = physnet('b', [S; rev('J', 0, 0); off('A', [0.25 0 0]); rod('B', 0.5, 2); off('C', [0.5 0 0]); rev('K', 30, -60); off('D', [0.2 0 0]); rod('E', 0.4, 1.5)], ...
    {'W S G J+'; 'J:R1 A+C+'; 'A- B+'; 'C- K+'; 'K:R1 D+'; 'D- E+'}, 2);
f = @(t, x) double_pendulum(x, 0.5, 0.25, 2, I(0.5, 2), 0.2, 1.5, I(0.4, 1.5), g);
[~, x] = ode45(f, [0 t], [0; pi / 6; 0; -pi / 3], opt);
near(at(r, r.log.J.q, t), x(2:end, 1), 1e-6);
near(at(r, r.log.K.q, t), x(2:end, 2) - x(2:end, 1), 1e-6);

%% a closed loop: crank, rod and a slider, against one equation for the crank angle
a = 0.1; l = 0.3; m = [1 0.8 0.5];
r = physnet('b', [S; rev('J', 60, 200); off('A', [a / 2 0 0]); rod('B', a, m(1)); off('C', [a 0 0]); {'Revolute Joint', 'K', {'PositionTargetValue', '-80'}}; off('D', [l / 2 0 0]); rod('E', l, m(2)); ...
    off('F', [l 0 0]); {'Revolute Joint', 'L', {'PositionTargetValue', '20'}; 'Rigid Transform', 'X', {'RotationMethod', 'StandardAxis', 'RotationStandardAxis', '+Y', 'RotationAngle', '90'}; ...
    'Prismatic Joint', 'P', {'PositionTargetValue', '0.3'}; 'Rigid Transform', 'Y', {'RotationMethod', 'StandardAxis', 'RotationStandardAxis', '-Y', 'RotationAngle', '90'}}; rod('H', 0.05, m(3))], ...
    {'W S G J+X+'; 'J:R1 A+C+'; 'A- B+'; 'C- K+'; 'K:R1 D+F+'; 'D- E+'; 'F- L+'; 'L:R1 Y- H+'; 'X- P+'; 'P:R1 Y+'}, 2, 'Solver', 'ode45');
q = r.log.J.q.series.values; w = r.log.J.w.series.values;
near(q(1), pi / 3, 0.3);
s = @(q) a * cos(q) + sqrt(l ^ 2 - a ^ 2 * sin(q) .^ 2);
near(r.log.P.q.series.values, s(q), 1e-7);
f = @(t, x) crank(x, a, l, m, [I(a, m(1)), I(l, m(2))], g);
[~, x] = ode45(f, [0 t], [q(1); w(1)], opt);
near(at(r, r.log.J.q, t), x(2:end, 1), 1e-4);

%% a free body with three different inertias keeps its spin and its energy
D = [1 2 2.5]; w0 = [0.1 3 0.2];
r = physnet('b', [S(1:2, :); {'Mechanism Configuration', 'G', {'UniformGravity', 'None'}; '6-DOF Joint', 'J', {'AngularVelocityTarget', mat2str(w0), 'PxVelocityTargetValue', '0.5', 'RotationAxisTarget', '[1 1 0]', 'RotationAngleTarget', '40'}; ...
    'Inertia (Body)', 'B', {'MomentsOfInertia', mat2str(D)}}], {'W S G J+'; 'J:R1 B+'}, 8);
f = @(t, w) [(D(2) - D(3)) * w(2) * w(3) / D(1); (D(3) - D(1)) * w(3) * w(1) / D(2); (D(1) - D(2)) * w(1) * w(2) / D(3)];
[~, x] = ode45(f, [0 2 5 8], w0', opt);
W = [r.log.J.Sw1.series.values, r.log.J.Sw2.series.values, r.log.J.Sw3.series.values];
near(interp1(r.t, W, [2 5 8], 'spline'), x(2:end, :), 1e-6);
Q = zeros(numel(r.t), 4);
for k = 1:4, Q(:, k) = r.log.J.(sprintf('Sq%d', k)).series.values; end
near(sum(Q .^ 2, 2), ones(size(r.t)), 1e-8);
L = zeros(numel(r.t), 3);
for k = 1:numel(r.t)
    b = Q(k, 2:4); v = D .* W(k, :);
    L(k, :) = v + 2 * cross(b, cross(b, v) + Q(k, 1) * v);
end
near(L - L(1, :), zeros(size(L)), 1e-6);
near(r.log.J.Pxq.series.values, 0.5 * r.t, 1e-9);

%% drives, springs, loads and sensors
out = {'PS-Simulink Converter', 'P', {}; 'Out1', 'O', {}};
r = physnet('b', [S; in('T', 0.6); {'Revolute Joint', 'J', {'SpringStiffness', '4', 'DampingCoefficient', '0.5', 'EquilibriumPosition', '90'}}; {'Cylindrical Solid', 'B', {'CylinderRadius', '0.2', 'BasedOnType', 'Mass', 'Mass', '3'}}; out], ...
    {'W S G J+'; 'J:R1 B+'; '>cT>T'; 'T J:L2'; 'J:R2 P'; '>P>O'}, 3);
f = @(t, x) [x(2); (0.6 - 4 * (x(1) - pi / 2) - 0.5 * x(2)) / (3 * 0.2 ^ 2 / 2)];
[~, x] = ode45(f, [0 t], [0; 0], opt);
near(interp1(r.t, r.y, t, 'spline'), x(2:end, 1), 1e-6);
% a load at the end of a turned arm, and what a sensor there tells
r = physnet('b', [S(1:2, :); {'Mechanism Configuration', 'G', {'UniformGravity', 'None'}}; in('F', [0 5 0]); in('T', [0 0 0.1]); rev('J', 0, 0); off('A', [0.5 0 0]); {'Spherical Solid', 'B', {'SphereRadius', '0.1', 'BasedOnType', 'Mass', 'Mass', '2'}; ...
    'External Force and Torque', 'E', {'ForceResolutionFrame', 'AttachedFrame'}; 'Transform Sensor', 'M', {}}; out], ...
    {'W S G J+M+'; 'J:R1 A+'; 'A- B+E- M:R1'; '>cF>F'; '>cT>T'; 'F E:L1'; 'T E:L2'; 'M:R2 P'; '>P>O'}, 1);
q = (5 * 0.5 + 0.1) / (2 * 0.25 + 0.4 * 2 * 0.01) * r.t .^ 2 / 2;
near(r.y, [0.5 * cos(q), 0.5 * sin(q), 0 * q], 1e-7);
% a ball on a spring along a turned axis falls
r = physnet('b', [S; {'Rigid Transform', 'X', {'RotationMethod', 'StandardAxis', 'RotationStandardAxis', '-X', 'RotationAngle', '90'}; 'Prismatic Joint', 'J', {'SpringStiffness', '200'}; 'Spherical Solid', 'B', {'BasedOnType', 'Mass', 'Mass', '2'}}], {'W S G X+'; 'X- J+'; 'J:R1 B+'}, 1);
near(r.log.J.q.series.values, -2 * g / 200 * (1 - cos(10 * r.t)), 1e-7);

%% what cannot be
bad = @(f, m) assert(threw(f, m), ['should fail: ' m]);
bad(@() physnet('b', [S; rev('J', 0, 0)], {'W S G J+'}, 1), 'nothing with a mass');
bad(@() physnet('b', [S(1:2, :); rev('J', 0, 0); {'Brick Solid', 'B', {'BrickDimensions', '[1 1]'}}], {'W S J+'; 'J:R1 B+'}, 1), 'vector of 3');
bad(@() physnet('b', [S(2, :); rev('J', 0, 0); rod('B', 1, 1)], {'S J+'; 'J:R1 B+'}, 1), 'World Frame');
bad(@() physnet('b', [S; {'Inertia (Body)', 'B', {'MomentsOfInertia', '[1 1 3]'}}; rev('J', 0, 0)], {'W S G J+'; 'J:R1 B+'}, 1), 'moments of inertia');
bad(@() physnet('b', [S; rev('J', 0, 0); off('A', [1 0 0]); rod('B', 1, 1); rev('K', 0, 0); off('C', [3 0 0])], {'W S G J+C+'; 'J:R1 A+'; 'A- B+K+'; 'K:R1 C-'}, 1), 'cannot be closed');

function d = double_pendulum(x, l, c1, m1, i1, c2, m2, i2, g)
    a = x(1); b = x(2); k = m2 * l * c2;
    M = [m1 * c1 ^ 2 + i1 + m2 * l ^ 2, k * cos(a - b); k * cos(a - b), m2 * c2 ^ 2 + i2];
    f = [-k * sin(a - b) * x(4) ^ 2 - (m1 * c1 + m2 * l) * g * cos(a); k * sin(a - b) * x(3) ^ 2 - m2 * c2 * g * cos(b)];
    d = [x(3); x(4); M \ f];
end
function d = crank(x, a, l, m, I, g)
    % Kinetic energy M(q)*w^2/2 and potential energy V(q), differenced
    h = 1e-5;
    dM = (inertia(x(1) + h, a, l, m, I) - inertia(x(1) - h, a, l, m, I)) / (2 * h);
    dV = g * (m(1) + m(2)) * a / 2 * cos(x(1));
    d = [x(2); (-dM * x(2) ^ 2 / 2 - dV) / inertia(x(1), a, l, m, I)];
end
function M = inertia(q, a, l, m, I)
    c = a * cos(q); s = a * sin(q); r = sqrt(l ^ 2 - s ^ 2);
    dx = -s - s * c / r;           % of the slider
    M = m(1) * a ^ 2 / 4 + I(1) + m(3) * dx ^ 2 + I(2) * (c / r) ^ 2 + m(2) * (((-s + dx) / 2) ^ 2 + c ^ 2 / 4);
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
