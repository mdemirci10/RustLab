% Aerospace functions and blocks, against published tables, closed forms and round trips.
near = @(a, b, tol) assert(isequal(size(a), size(b)) && max(abs(a(:) - b(:))) <= tol, 'off by %g', max(abs(a(:) - b(:))));
bad = @(f, id) assert(strcmp(caught(f), id), '%s', caught(f));

%% Atmosphere: U.S. Standard Atmosphere 1976 and ISA tables
h = [0 11000 20000 32000 47000 51000 71000];
[t, a, p, rho] = atmoscoesa(h);
near(t, [288.15 216.65 216.65 228.65 270.65 270.65 214.65], 1e-9);
near(p ./ [101325 22632.06 5474.889 868.0187 110.9063 66.93887 3.956420], ones(1, 7), 1e-6);
near([rho(1) a(1) rho(2)], [1.2250 340.294 0.363918], 1e-3);
[t, a, p, rho] = atmosisa([-5; 5000; 11000; 30000]);
near(t, [288.15; 255.65; 216.65; 216.65], 1e-9); near(p([2 3 4]), [54019.9; 22632; 5474.8], 1); near(rho(2), 0.73612, 1e-4);
bad(@() atmoscoesa(9e4, 'Error'), 'aero:atmoscoesa:Range');

%% Gravity: values of WGS84 at the equator and the pole, and the gradient of the potential
near(gravitywgs84([0 0], [0 90]), [9.7803253359 9.8321849378], 1e-9); near(gravitywgs84([0 0], [0 90], 0, 'Exact'), [9.7803253359 9.8321849378], 1e-8);
near(gravitywgs84([0 2000 3e4], 45, 0, 'Exact'), gravitywgs84([0 2000 3e4], 45), 1e-5);
P = {@(s) s, @(s) (3 * s ^ 2 - 1) / 2, @(s) (5 * s ^ 3 - 3 * s) / 2, @(s) (35 * s ^ 4 - 30 * s ^ 2 + 3) / 8}; J = [0 0.0010826269 -0.0000025323 -0.0000016204]; gm = 3.986004415e14; re = 6378136.3;
U = @(x) gm / norm(x) * (1 - sum(arrayfun(@(n) J(n) * (re / norm(x)) ^ n * P{n}(x(3) / norm(x)), 2:4)));
x = [4e6 -3e6 5e6]; [gx, gy, gz] = gravityzonal(x, 4); d = eye(3) * 100;
near([gx gy gz], arrayfun(@(k) (U(x + d(k, :)) - U(x - d(k, :))) / 200, 1:3), 1e-7);

%% Places
lla = [45 45 1000; -80 170 -500; 0 0 0; 90 0 10; 12 -100 4e5]; near(ecef2lla(lla2ecef(lla)), lla, 1e-7); near(lla2ecef([0 90 0]), [0 6378137 0], 1e-6); near(lla2ecef([90 0 0]), [0 0 6356752.3142], 1e-3);
[gc, r] = geod2geoc([30; -60], [1e4; 0]); near(geoc2geod(gc, r), [30; -60], 1e-10); near(tand(gc(2)), (1 - 1 / 298.257223563) ^ 2 * tand(-60), 1e-12);
f = lla2flat([0.1 44.95 1000], [0 45], 5, -100); near(f, 1e4 * [1.0530 -0.6509 -0.0900], 0.6); near(flat2lla(f, [0 45], 5, -100), [0.1 44.95 1000], 1e-10);
d = dcmecef2ned(45, -122); near(d * lla2ecef([45 -122 100])' - d * lla2ecef([45 -122 0])', [0; 0; -100], 1e-8); near(d * [0; 0; 1], [sqrt(.5); 0; -sqrt(.5)], 1e-12);

%% Attitude
for s = {'ZYX', 'ZYZ', 'ZXY', 'ZXZ', 'YXZ', 'YXY', 'YZX', 'YZY', 'XYZ', 'XYX', 'XZY', 'XZX'}
    m = angle2dcm([.3; 1], [.7; .2], [-1.1; 2], s{1}); [a, b, c] = dcm2angle(m, s{1}); near([a b c], [.3 .7 -1.1; 1 .2 2], 1e-12);
    q = angle2quat([.3; 1], [.7; .2], [-1.1; 2], s{1}); near(quat2dcm(q), m, 1e-12); near(abs(sum(dcm2quat(m) .* q, 2)), [1; 1], 1e-12);
    g = pi / 2 * (s{1}(1) ~= s{1}(3)); m = angle2dcm(.4, g, -.9, s{1}); [a, b, c] = dcm2angle(m, s{1}); near(angle2dcm(a, b, c, s{1}), m, 1e-9);
end
near(angle2dcm(.3, 0, 0), [cos(.3) sin(.3) 0; -sin(.3) cos(.3) 0; 0 0 1], 1e-15);
p = [1 2 3 4]; q = [2 -1 0 1]; near(quatmultiply(p, q), [0 6 0 12], 0); near(quatmultiply(p, quatinv(p)), [1 0 0 0], 1e-15); near(quatmultiply(q, quatdivide(p, q)), p, 1e-14);
near(quatnorm([1 0 1 0; 2 1 0.1 0.1]), [2; 5.02], 1e-12); near(quatrotate([cos(pi / 8) 0 0 sin(pi / 8)], [1 0 0]), [sqrt(.5) -sqrt(.5) 0], 1e-15);
near(quatinterp([1 0 0 0], [0 0 0 1], 1 / 3), [cos(pi / 6) 0 0 sin(pi / 6)], 1e-15); near(quatexp(quatlog(quatnormalize(p))), quatnormalize(p), 1e-15);
bad(@() quatmultiply([1 2 3], q), 'aero:input:Size'); bad(@() angle2dcm(1, 2, 3, 'XXY'), 'aero:angle:Sequence');

%% Flight parameters
v = [100 10 20]; [a, b] = alphabeta(v); near(dcmbody2wind(a, b) * v', [norm(v); 0; 0], 1e-12); [a2, b2] = dcm2alphabeta(dcmbody2wind(a, b)); near([a2 b2], [a b], 1e-14);
near(dpressure(v, 1.2), 0.6 * 10500, 1e-9); near(machnumber(v, 300), norm(v) / 300, 1e-14);
near([rrtheta(273.15, .5, 1.4) rrdelta(101325, .5, 1.4) rrsigma(1.225, .5, 1.4)], [273.15 / 288.15 * 1.05, 1.05 ^ 3.5, 1.05 ^ 2.5], 1e-12);
near(correctairspeed([50 150 300], 340.294, 101325, 'TAS', 'CAS'), [50 150 300], 1e-6); [~, a, p] = atmosisa(11000); near(correctairspeed(correctairspeed([200 600], a, p, 'TAS', 'CAS'), a, p, 'CAS', 'TAS'), [200 600], 1e-6);
near(correctairspeed(200, a, p, 'TAS', 'EAS'), 200 * sqrt(0.36392 / 1.225), 0.01);

%% Gas tables for a ratio of 1.4
[~, t, p, r, s] = flowisentropic(1.4, 2); near([t p r s], [0.5556 0.1278 0.2300 1.6875], 6e-5); near([flowisentropic(1.4, 1.6875, 'sub') flowisentropic(1.4, 1.6875, 'sup')], [0.3722 2], 1e-4);
[~, t, p, r, d, p0, p1] = flownormalshock(1.4, 2); near([t p r d p0 p1], [1.6875 4.5 2.6667 0.5774 0.7209 0.1773], 6e-5); near(flownormalshock(1.4, 0.7208738615, 'totalp'), 2, 1e-7);
[~, nu, mu] = flowprandtlmeyer(1.4, 2); near([nu mu], [26.3798 30], 1e-4); near(flowprandtlmeyer(1.4, nu, 'nu'), 2, 1e-9);
[~, t, p, r, v, t0, p0] = flowrayleigh(1.4, 2); near([t p r v t0 p0], [0.5289 0.3636 0.6875 1.4545 0.7934 1.5031], 6e-5); near(flowrayleigh(1.4, t0, 'totaltsup'), 2, 1e-9);
[~, t, p, r, v, p0, l] = flowfanno(1.4, 2); near([t p r v p0 l], [0.6667 0.4082 0.6124 1.6330 1.6875 0.3050], 6e-5); near([flowfanno(1.4, l, 'fannosup') flowfanno(1.4, 1.6330, 'velo')], [2 2], 1e-3);
bad(@() flownormalshock(1.4, 0.5), 'aero:gas:Range');

%% Orbits, dates and units
[r, v] = keplerian2ijk(7e6, .1, 50, 30, 40, 60); [a, e, i, o, w, n] = ijk2keplerian(r, v); near([a / 1e6 e i o w n], [7 .1 50 30 40 60], 1e-9); near(norm(v), sqrt(3.986004418e14 * (2 / norm(r) - 1 / 7e6)), 1e-8);
[r, v] = keplerian2ijk(4.2e7, 0, 0, [], [], [], 'truelon', 100); [~, ~, ~, ~, ~, ~, l] = ijk2keplerian(r, v); near(l, 100, 1e-9);
near([juliandate(2000, 1, 1, 12, 0, 0) mjuliandate(2000, 1, 1) juliandate(datetime(2000, 1, 1, 12, 0, 0))], [2451545 51544 2451545], 0); near(decyear([2020 7 2]), 2020.5, 1e-12); assert(isequal(leapyear([1900 2000 2023 2024]), logical([0 1 0 1])));
near([convtemp([0 100], 'C', 'F'), convvel(1, 'kts', 'm/s'), convlength(1, 'naut mi', 'ft'), convmass(1, 'slug', 'lbm'), convpres(1, 'atm', 'psi'), convang(1, 'rev', 'deg'), convacc(1, 'G''s', 'ft/s^2'), convdensity(1, 'slug/ft^3', 'kg/m^3')], [32 212 1852 / 3600 6076.1155 32.17405 14.69595 360 32.17405 515.3788], 1e-4);
bad(@() convvel(1, 'm/s', 'mach'), 'aero:unit:Name'); near(pagemtimes(cat(3, eye(2), [0 1; 1 0]), [1; 2]), cat(3, [1; 2], [2; 1]), 0);

%% Blocks without memory
c = {
    'ISA Atmosphere Model', {}, {5000}, 'atmosisa(5000)'
    'COESA Atmosphere Model', {}, {5e4}, 'atmoscoesa(5e4)'
    'WGS84 Gravity Model', {'model', 'WGS84 Exact'}, {1000, 30}, 'gravitywgs84(1000, 30, 0, ''Exact'')'
    'Zonal Harmonic Gravity Model', {}, {[7e6; 1; 2]}, 'gravityzonal([7e6 1 2])'
    'Dynamic Pressure', {}, {[3; 4; 0], 2}, '25'
    'Mach Number', {}, {[3; 4; 0], 10}, '0.5'
    'Incidence & Airspeed', {}, {[3; 4]}, 'deal(atan2(4, 3), 5)'
    'Incidence, Sideslip, & Airspeed', {}, {[3; 0; 4]}, 'deal(atan2(4, 3), 0, 5)'
    'Relative Ratio', {}, {0, 1.4, 288.15, 101325, 1.225}, 'deal(1, 1, 1)'
    'Ideal Airspeed Correction', {'out_type', 'EAS'}, {100, 340.294, 101325 / 4}, '50'
    'Rotation Angles to Direction Cosine Matrix', {}, {[.1 .2 .3]}, 'angle2dcm(.1, .2, .3)'
    'Direction Cosine Matrix to Rotation Angles', {'seq', 'ZXZ'}, {angle2dcm(.1, .2, .3, 'ZXZ')}, '[.1; .2; .3]'
    'Rotation Angles to Quaternions', {}, {[.1 .2 .3]}, 'angle2quat(.1, .2, .3)''';
    'Quaternions to Rotation Angles', {}, {angle2quat(.1, .2, .3)}, '[.1; .2; .3]'
    'Quaternions to Direction Cosine Matrix', {}, {angle2quat(.1, .2, .3)}, 'angle2dcm(.1, .2, .3)'
    'Direction Cosine Matrix to Quaternions', {}, {angle2dcm(.1, .2, .3)}, 'angle2quat(.1, .2, .3)'''
    'Direction Cosine Matrix Body to Wind', {}, {[.1; .2]}, 'dcmbody2wind(.1, .2)'
    'Direction Cosine Matrix Body to Wind to Alpha and Beta', {}, {dcmbody2wind(.1, .2)}, '[.1; .2]'
    'Direction Cosine Matrix ECEF to NED', {}, {[45; -122]}, 'dcmecef2ned(45, -122)'
    'ECEF Position to LLA', {}, {lla2ecef([10 20 300])}, 'deal([10; 20], 300)'
    'LLA to ECEF Position', {}, {[10; 20], 300}, 'lla2ecef([10 20 300])'''
    'Flat Earth to LLA', {}, {[0; 0; -50]}, 'deal([0; 10], 50)'
    'LLA to Flat Earth', {}, {[0; 10], 50}, '[0; 0; -50]'
    'Geodetic to Geocentric Latitude', {}, {30, 100}, 'geod2geoc(30, 100)'
    'Geocentric to Geodetic Latitude', {}, {30, 7e6}, 'geoc2geod(30, 7e6)'
    'Quaternion Conjugate', {}, {[1; 2; 3; 4]}, '[1; -2; -3; -4]'
    'Quaternion Division', {}, {[1; 2; 3; 4], [2; -1; 0; 1]}, 'quatdivide([1 2 3 4], [2 -1 0 1])'''
    'Quaternion Inverse', {}, {[0; 2; 0; 0]}, '[0; -.5; 0; 0]'
    'Quaternion Modulus', {}, {[0; 3; 4; 0]}, '5'
    'Quaternion Multiplication', {}, {[1; 2; 3; 4], [2; -1; 0; 1]}, '[0; 6; 0; 12]'
    'Quaternion Norm', {}, {[0; 3; 4; 0]}, '25'
    'Quaternion Normalize', {}, {[0; 3; 4; 0]}, '[0; .6; .8; 0]'
    'Quaternion Rotation', {}, {[0; 1; 0; 0], [1; 2; 3]}, '[1; -2; -3]'
    'Quaternion Interpolation', {}, {[1; 0; 0; 0], [0; 0; 0; 1], .5}, '[sqrt(.5); 0; 0; sqrt(.5)]'
    'Wind Shear Model', {'W20', '10'}, {20 * .3048, eye(3)}, '[-10; 0; 0]'
    'Aerodynamic Forces and Moments', {'S', '2', 'b', '3', 'cbar', '4'}, {(1:6)', 10, [0; 0; 0], [1; 0; 0]}, 'deal([20; 40; 60], [240; 400 - 60; 360 + 40])'
    'Aerodynamic Forces and Moments', {'in_ax', 'Wind'}, {[1; 0; 2; 0; 0; 0], 1, [0; 0; 0], [0; 0; 0], [.1; .2]}, 'deal(dcmbody2wind(.1, .2)'' * [-1; 0; -2], [0; 0; 0])'
    'Acceleration Conversion', {}, {[1; 2]}, '[1; 2] * .3048'
    'Angle Conversion', {}, {180}, 'pi'
    'Angular Acceleration Conversion', {}, {180}, 'pi'
    'Angular Velocity Conversion', {'OU', 'rpm'}, {360}, '60'
    'Density Conversion', {}, {1}, 'convdensity(1, ''lbm/ft^3'', ''kg/m^3'')'
    'Force Conversion', {}, {1}, '4.4482216152605'
    'Length Conversion', {'IU', 'mi'}, {1}, '1609.344'
    'Mass Conversion', {}, {1}, '.45359237'
    'Pressure Conversion', {'IU', 'atm'}, {1}, '101325'
    'Temperature Conversion', {'IU', 'F'}, {32}, '273.15'
    'Velocity Conversion', {}, {1}, '.3048'
    };
for k = 1:size(c, 1)
    y = run(c{k, 1}, c{k, 2}, c{k, 3}, 0, 0); e = cell(1, numel(y));
    if strcmp(c{k, 1}, 'Zonal Harmonic Gravity Model'), [gx, gy, gz] = eval(c{k, 4}); e = {[gx; gy; gz]}; else, [e{:}] = eval(c{k, 4}); end
    for i = 1:numel(e), assert(numel(y{i}) == numel(e{i}) && max(abs(y{i}(:) - e{i}(:))) <= 1e-7 * max(1, max(abs(e{i}(:)))), '%s: %s', c{k, 1}, mat2str(y{i})); end
end

%% Rigid bodies
% Free fall with a start to the right.
y = run('6DOF (Euler Angles)', {'mass', '2', 'Vm_0', '[10 3 0]', 'xme_0', '[1 2 -100]'}, {[0; 0; 2 * 9.81], [0; 0; 0]}, 2, 3); near(y{2}, [21; 8; -100 + 9.81 * 2], 1e-6); near(y{1}, [10; 3; 19.62], 1e-7); near(y{8}, [0; 0; 9.81], 1e-9);
% A top without torque: rates turn about the axis of symmetry with (I3-I1)/I1*r, and the momentum stays.
for kind = {'6DOF (Euler Angles)', '6DOF (Quaternion)'}
    y = run(kind{1}, {'inertia', 'diag([2 2 3])', 'pm_0', '[0.3 0 2]', 'eul_0', '[0.1 0.2 0.3]'}, {[0; 0; 0], [0; 0; 0]}, 5, 0); w = (3 - 2) / 2 * 2; near(y{6}, [.3 * cos(w * 5); .3 * sin(w * 5); 2], 1e-6);
    I = diag([2 2 3]); near(y{4}' * I * y{6}, angle2dcm(.3, .2, .1)' * I * [.3; 0; 2], 1e-6); near(y{4}, angle2dcm(y{3}(3), y{3}(2), y{3}(1)), 1e-9); near(y{7}, [-w * y{6}(2); w * y{6}(1); 0], 1e-9);
end
% A full loop in pitch, which Euler angles refuse.
y = run('6DOF (Quaternion)', {'pm_0', '[0 1 0]'}, {[0; 0; 0], [0; 0; 0]}, 2 * pi, 0); near(y{4}, eye(3), 1e-6);
assert(contains(caught(@() run('6DOF (Euler Angles)', {'eul_0', '[0 pi/2 0]'}, {[0; 0; 0], [0; 0; 0]}, 1, 0)), 'pitch'));
% Mass that flows out: v = F/k*log(m0/m), until the tank is empty.
y = run('6DOF (Quaternion)', {'mtype', 'Simple Variable', 'mass', '2', 'mass_e', '1', 'mass_f', '2', 'inertia_e', 'eye(3)', 'inertia_f', '2*eye(3)'}, {[6; 0; 0], [0; 0; 0], -.5}, 3, 0); near(y{5}, [6 / .5 * log(2) + 6; 0; 0], 1e-5); near(y{9}, 1, 1e-9);
y = run('6DOF (Euler Angles)', {'mtype', 'Custom Variable'}, {[6; 0; 0], [0; 0; 4], 0, 3, zeros(3), 2 * eye(3)}, 1, 0); near([y{1}; y{6}(3)], [2 * integral(@(t) cos(t .^ 2), 0, 1); 2 * integral(@(t) sin(t .^ 2), 0, 1); 0; 2], 1e-6);
y = run('3DOF (Body Axes)', {'Vm_0', '20', 'theta_0', '0.5', 'mass', '2'}, {0, 0, 0}, 2, 0); near(y{4}, [20 * cos(.5) * 2; -20 * sin(.5) * 2 + 9.81 * 2], 1e-6); near(y{6}, 9.81 * [-sin(.5); cos(.5)], 1e-9);
y = run('4th Order Point Mass (Longitudinal)', {'gamma_0', '0.5', 'V_0', '20'}, {0, 0}, 2, 0); near([y{3} y{4}], [20 * cos(.5) * 2, 20 * sin(.5) * 2 - 9.81 * 2], 1e-4);
y = run('6th Order Point Mass (Coordinated Flight)', {'V_0', '10'}, {0, 20, 9.81}, pi / 2 / 2, 0); near([y{2} y{4} y{5}], [pi / 2 5 5], 1e-4);

%% Orbits: one revolution, a quarter in time, and the drift of the node by J2
T = 2 * pi * sqrt(7e6 ^ 3 / 3.986004418e14); el = {'semiMajorAxis', '7e6', 'eccentricity', '0.1', 'inclination', '50', 'raan', '30', 'argPeriapsis', '40', 'trueAnomaly', '0'}; [r, v] = keplerian2ijk(7e6, .1, 50, 30, 40, 0);
y = run('Orbit Propagator', el, {}, 3 * T, 0); near(y{1}, r, 1e-3); y = run('Orbit Propagator', el, {}, T / 2, 0); near(norm(y{1}), 7.7e6, 1e-3); near(y{2}, -v * .9 / 1.1, 1e-6);
o = ode45(@(t, x) [x(4:6); -3.986004418e14 * x(1:3) / norm(x(1:3)) ^ 3], [0 2500], [r; v], odeset('RelTol', 1e-11, 'AbsTol', 1e-6)); y = run('Orbit Propagator', el, {}, 2500, 0); near(y{1}, o.y(1:3, end), .1);
y = run('Orbit Propagator', [{'propagator', 'Oblate Earth (J2)'} el], {}, 10 * T, 0); [~, ~, ~, o] = ijk2keplerian(y{1}, y{2}); near(o, 30 - 1.5 * 0.0010826269 * (6378136.3 / (7e6 * .99)) ^ 2 * cosd(50) * 3600, .03);

%% Wind, sensors, actuators, engine and controllers
y = run('Discrete Wind Gust Model', {'t_0', '1'}, {40}, 2.5, 0); near(y{1}, [3.5 / 2; 3.5 / 2; 3 / 2 * (1 - cos(pi * 60 / 80))], 1e-6); y = run('Discrete Wind Gust Model', {'t_0', '1'}, {40}, 9, 0); near(y{1}, [3.5; 3.5; 3], 1e-9);
s = series('Dryden Wind Turbulence Model (Continuous)', {'sigma', '2'}, {1000, 200, eye(3)}, 1500); near(std(s{1}), [2 2 2], .3);
s = series('Dryden Wind Turbulence Model (Continuous)', {'W20', '20'}, {100 * .3048, 20, eye(3)}, 1200); near(std(s{1}(:, 3)), 2, .3); near(std(s{2}(:, 1)), 2 * sqrt(.8 * pi ^ 2 / 80 * (pi / 40) ^ (1 / 3) / 30.48 ^ (2 / 3)), .02); near(std(s{1}(:, 1)), 2 / (0.177 + 0.0823) ^ .4, .7);
y = run('Three-Axis Accelerometer', {'imu', '[1 0 0]', 'dyn_on', 'off', 'a_bias', '[0 0 .5]'}, {[1; 2; 3], [0; 0; 2], [0; 0; 5], [0; 0; 0], [0; 0; 9.81]}, 0, 0); near(y{1}, [1 - 4; 2 + 5; 3 - 9.81 + .5], 1e-12);
y = run('Three-Axis Gyroscope', {'g_sat', '[-1 -1 -1 1 1 1]', 'g_sens', '[.1 0 0]'}, {[.5; 2; -3], [2; 0; 0]}, 1, 0); near(y{1}, [.7; 1; -1], 1e-6);
s = series('Three-Axis Inertial Measurement Unit', {'dyn_on', 'off', 'noise_on', 'on'}, {[0; 0; 0], [0; 0; 0], [0; 0; 0], [0; 0; 0], [0; 0; 0]}, 40); near(std(s{1}), sqrt(.1) * [1 1 1], .02); near(std(s{2}), .1 * [1 1 1], .007);
y = run('Linear Second-Order Actuator', {'w_n', '2', 'zeta', '0.5'}, {1}, 1, 0); near(y{1}, 1 - exp(-1) * (cos(sqrt(3)) + sin(sqrt(3)) / sqrt(3)), 1e-6);
s = series('Nonlinear Second-Order Actuator', {'r_max', '1', 'p_max', '.3'}, {1}, 1); y = s{1}; assert(max(y) == .3 && max(diff(y) ./ diff(s{end})) < 1.0001); near(interp1(s{end}, y, .2), .2 - 1 / 150 / 2, .01);
y = run('Turbofan Engine System', {}, {1, 0, 0}, 50, 0); near([y{:}], [45000 .45], 1e-6);
y = run('1D Controller [A(v),B(v),C(v),D(v)]', {}, {1, .5}, 20, 0); near(y{1}, 1 / 1.5, 1e-6); y = run('2D Controller [A(v),B(v),C(v),D(v)]', {'D', 'reshape([0 1 2 3],1,1,2,2)'}, {1, .5, .25}, 30, 0); near(y{1}, 1 + 1, 1e-6);
bad(@() run('6DOF (Quaternion)', {}, {[1; 2], [0; 0; 0]}, 1, 0), 'Simulink:Engine:Dimensions'); assert(contains(caught(@() run('6DOF (Quaternion)', {'inertia', 'zeros(3)'}, {[1; 2; 3], [0; 0; 0]}, 1, 0)), 'singular'));

%% Variable mass, forces from velocities without an algebraic loop, and instruments
new_system('ae'); add_block('aero/6DOF (Quaternion)', 'ae/b', 'Vm_0', '[10 0 0]'); add_block('built-in/Gain', 'ae/g', 'Gain', '-0.5'); add_block('built-in/Constant', 'ae/m', 'Value', '[0;0;0]'); add_block('built-in/Outport', 'ae/y');
add_block('aero/Altimeter Indicator', 'ae/i'); add_block('built-in/Constant', 'ae/h', 'Value', '1500'); add_line('ae', {'b/5', 'g/1', 'm/1', 'b/5', 'h/1'}, {'g/1', 'b/1', 'b/2', 'y/1', 'i/1'});
o = sim('ae', 'StopTime', '2', 'RelTol', '1e-9'); near(squeeze(o.yout{1}.Values.Data(end, :, :)), [10 * exp(-1) 0 0], 1e-6);
set_param('ae', 'Solver', 'ode4', 'FixedStep', '0.01'); s = caught(@() rtwbuild('ae')); assert(contains(s, "a block of type 'SixDOFQuaternion' is not supported"), '%s', s); close_system('ae', 0);

function s = caught(f)
    s = 'no error'; try, f(); catch e, s = e.identifier; if isempty(s) || contains(s, {'RustLab', 'RTW'}), s = e.message; end, end
end
function build(kind, p, u, tol)
    if bdIsLoaded('one'), close_system('one', 0); end
    new_system('one'); add_block(['aero/' strrep(kind, '/', '//')], 'one/b', p{:}); n = get_param('one/b', 'Ports'); set_param('one', 'RelTol', num2str(10 ^ -(tol + 9)), 'AbsTol', '1e-9');
    assert(n(1) == numel(u), '%s has %d inputs', kind, n(1));
    for k = 1:n(1), add_block('built-in/Constant', sprintf('one/u%d', k), 'Value', mat2str(u{k}, 17), 'VectorParams1D', 'off'); add_line('one', sprintf('u%d/1', k), sprintf('b/%d', k)); end
    for k = 1:n(2), add_block('built-in/Outport', sprintf('one/y%d', k)); add_line('one', sprintf('b/%d', k), sprintf('y%d/1', k)); end
end
function y = run(kind, p, u, t, tol)
    build(kind, p, u, tol); o = sim('one', 'StopTime', num2str(t, 17)); y = cell(1, o.yout.numElements);
    for k = 1:numel(y), d = o.yout{k}.Values.Data; if ndims(d) == 3, y{k} = d(:, :, end); else, y{k} = d(end, :).'; end, end
    close_system('one', 0);
end
function y = series(kind, p, u, t)
    build(kind, p, u, 0); set_param('one', 'RelTol', '1e-3', 'AbsTol', 'auto'); o = sim('one', 'StopTime', num2str(t, 17)); y = {};
    for k = 1:o.yout.numElements, y{k} = o.yout{k}.Values.Data; end
    y{end + 1} = o.tout; close_system('one', 0);
end
